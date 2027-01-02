//! Check bit-level floating contracts and retain successful local receipts.

use super::{
    floating_body::{clauses, list, Body, Environment, PremiseEvidence, Precondition, VerifiedBodies, VerifiedRefinements},
    floating_terms::{describe, invalid, Formula, Kind, Symbol},
    run_timing,
    z3_solver::{Outcome, Solver},
    Result, ServerError,
};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
#[path = "floating_workers.rs"]
mod workers;
use workers::Workers;

const DENSE_CASES: usize = 10;

fn string(value: &Value) -> Result<&str> {
    value
        .as_str()
        .ok_or_else(|| invalid("invalid floating proof input"))
}

fn digest(value: Value) -> Option<String> {
    Some(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&value).ok()?)
    ))
}

struct ReceiptCache {
    directory: PathBuf,
    scope: String,
    semantics: Value,
}

impl ReceiptCache {
    fn new(request: &Value, solver: &Solver) -> Option<Self> {
        let settings = &request["proof_cache"];
        let directory = PathBuf::from(settings["directory"].as_str()?);
        let fingerprint = solver.fingerprint.as_ref()?;
        let mut environment: Vec<_> = std::env::vars_os()
            .map(|(key, value)| (key.as_bytes().to_vec(), value.as_bytes().to_vec()))
            .collect();
        environment.sort_unstable();
        let scope = digest(json!([
            "llmlang-rust-floating-proof/v3",
            settings["server_digest"],
            std::env::consts::ARCH,
            std::env::consts::OS,
            fingerprint,
            super::z3_solver::FLOATING_CHECK.as_secs(),
            DENSE_CASES,
            environment,
        ]))?;
        let semantics = json!([
            request["language_version"], request["language_component_registry_digest"],
        ]);
        Some(Self { directory, scope, semantics })
    }

    fn key(&self, job: &Value) -> Option<String> {
        super::proof_receipts::receipt_key(&self.scope, &json!([
            "llmlang-floating-query/v1", self.semantics, job,
        ]))
    }

    fn guard_key(
        &self, job_key: &str, assertions: &str, bitvectors: bool, uses_summary: bool,
    ) -> Option<String> {
        self.key(&json!([
            "llmlang-rust-floating-guard-unsat/v1",
            job_key,
            bitvectors,
            uses_summary,
            format!("{:x}", Sha256::digest(assertions.as_bytes())),
        ]))
    }

    fn read(&self, key: &str) -> Option<Value> {
        let proof = super::proof_receipts::read_receipt(&self.directory, key, "proof")?;
        let row = proof.as_object()?;
        (row.get("status").is_some_and(|status| status == "VERIFIED")
            && !row.contains_key("primitive_assumptions"))
        .then_some(proof)
    }

    fn proved(&self, key: &str) -> bool {
        super::cache_stats::verdict(self.read(key).filter(|row| row == &json!({"status":"VERIFIED"}))).is_some()
    }

    fn save(&self, key: &str, row: &Value) {
        super::proof_receipts::save_receipt(&self.directory, key, "proof", row);
    }
}

fn describe_env(values: &Environment, model: &BTreeMap<Symbol, Value>) -> Result<Value> {
    Ok(Value::Object(
        values
            .iter()
            .map(|(name, value)| Ok((name.clone(), describe(*value, model)?)))
            .collect::<Result<Map<_, _>>>()?,
    ))
}

type Rule<'a> = (&'a Value, Symbol);

struct Job<'a> {
    row: Value,
    formula: Formula,
    inputs: Environment,
    output: super::floating_terms::Term,
    provided_domain: Symbol,
    required_domain: Symbol,
    provided_guarantees: Vec<Rule<'a>>,
    required_guarantees: Vec<Rule<'a>>,
}

fn proof_row(job: &Value) -> Value {
    Value::Object(
            [
                "implementation_hash",
                "contract_hash",
                "provided_contract_hash",
                "kind",
                "interface_hash",
                "caller_impl_hash",
                "callee_impl_hash",
            ]
            .into_iter()
            .filter_map(|field| Some((field.into(), job.get(field)?.clone())))
            .collect(),
    )
}

impl<'a> Job<'a> {
    fn prepare(job: &'a Value) -> Result<Self> {
        let mut formula = Formula::default();
        let signature = &job["signature"];
        let mut inputs = Environment::new();
        for parameter in list(&signature["parameters"])? {
            let name = string(&parameter["name"])?;
            if name == "result" {
                return Err(invalid(
                    "result is reserved for floating-point postconditions",
                ));
            }
            let kind = Kind::parse(string(&parameter["type"])?)?;
            inputs.insert(name.to_owned(), formula.input(kind)?);
        }
        let output = formula.input(Kind::parse(string(&signature["result"])?)?)?;
        let mut with_result = inputs.clone();
        with_result.insert("result".into(), output);
        let provided = &job["provided_rules"];
        let required = &job["required_rules"];
        let provided_requires = clauses(&mut formula, provided, "requires", &inputs)?;
        let required_requires = clauses(&mut formula, required, "requires", &inputs)?;
        let provided_domain = formula.and(
            &provided_requires
                .iter()
                .map(|(_, term)| *term)
                .collect::<Vec<_>>(),
        );
        let required_domain = formula.and(
            &required_requires
                .iter()
                .map(|(_, term)| *term)
                .collect::<Vec<_>>(),
        );
        let provided_guarantees = clauses(&mut formula, provided, "ensures", &with_result)?;
        let required_guarantees = clauses(&mut formula, required, "ensures", &with_result)?;
        Ok(Self {
            row: proof_row(job),
            formula,
            inputs,
            output,
            provided_domain,
            required_domain,
            provided_guarantees,
            required_guarantees,
        })
    }

    fn dense_case_count(&self) -> usize {
        let count = self
            .provided_guarantees
            .iter()
            .filter(|(_, term)| self.formula.has_fixed_case(*term))
            .count();
        if self.row["kind"] == "body_conformance" && count >= DENSE_CASES {
            count
        } else {
            0
        }
    }

    fn verify(
        mut self, job: &'a Value, solver: &mut Solver,
        evidence: &'a PremiseEvidence<'a>,
        receipt: Option<(&ReceiptCache, &str)>,
        public_plan: Option<(&PublicInput, &super::proof_derivations::Derivations<Value>)>,
        unsat: &mut LocalUnsat,
    ) -> Result<Value> {
        let dense_cases = self.dense_case_count() > 0;
        let mut body = Body::new(job, evidence);
        let checks_body = matches!(
            job["kind"].as_str(),
            Some("body_conformance" | "callee_precondition")
        );
        if list(&job["provided_rules"])?
            .iter()
            .chain(list(&job["required_rules"])?)
            .any(|rule| !matches!(rule["kind"].as_str(), Some("requires" | "ensures")))
        {
            return Ok(status(
                self.row,
                "UNSUPPORTED",
                Some("floating-point proofs support requires and ensures rules"),
            ));
        }
        if checks_body {
            let result =
                run_timing::measure("backend-detail", "expand floating scalar body", || {
                    let always = self.formula.boolean(true);
                    self.output = body.evaluate(
                        &mut self.formula,
                        string(&job["implementation_hash"])?,
                        &self.inputs,
                        always,
                    )?;
                    if job["kind"] == "body_conformance" {
                        let mut with_result = self.inputs.clone();
                        with_result.insert("result".into(), self.output);
                        self.provided_guarantees = clauses(
                            &mut self.formula,
                            &job["provided_rules"],
                            "ensures",
                            &with_result,
                        )?;
                    }
                    Ok::<_, ServerError>(())
                });
            if let Err(error) = result {
                if error.code == "UnsupportedPlatformPremise" {
                    self.row["declared_scope"] = job["proof_scope"].clone();
                    self.row["platform_premise"] = json!(super::proof_platform::Fact::LinuxX86_64GuardedFloating);
                }
                let code = if error.code == "FloatingExpansionLimit" {
                    "UNKNOWN"
                } else {
                    "UNSUPPORTED"
                };
                return Ok(status(self.row, code, Some(&error.message)));
            }
            // The limb identities must hold even without caller assumptions
            // or postconditions. Never use a summary to prove its own lemma.
            for &lemma in &body.limb_lemmas {
                let yes = self.formula.boolean(true);
                let no = self.formula.not(lemma);
                let query = self.formula.specialize_input_assertions([yes, no]);
                match solver.check_bitvectors(&query, &[], false)? {
                    Outcome::Unsat(_) => (),
                    Outcome::Sat(_) => return Ok(status(self.row, "UNKNOWN", Some("limb equivalence has a counterexample"))),
                    Outcome::Unknown(reason) => return Ok(status(self.row, "UNKNOWN", Some(&reason))),
                }
            }
            if !body.primitive_assumptions.is_empty() {
                self.row["primitive_assumptions"] = json!(body.primitive_assumptions);
            }
            if !body.summarized_bodies.is_empty() {
                self.row["summarized_bodies"] = json!(body.summarized_bodies);
            }
            if !body.direct_summaries.is_empty() {
                self.row["direct_summaries"] = json!(body.direct_summaries);
            }
            if !body.bound_premises.is_empty() {
                self.row["bound_premises"] = json!(body.bound_premises);
            }
        }
        let mut domains = vec![(
            "provided",
            self.provided_domain,
            &job["provided_contract_hash"],
        )];
        if !checks_body && job["contract_hash"] != job["provided_contract_hash"] {
            domains.push(("required", self.required_domain, &job["contract_hash"]));
        }
        // Expansion only supplies public summaries with current provider evidence.
        // Keep the exact query separate from the provider evidence and toolchain.
        let public_receipt = receipt.filter(|_| {
            !body.bound_premises.is_empty() && body.primitive_assumptions.is_empty()
        }).and_then(|(cache, _)| {
            let selected_preconditions = body.preconditions.iter().filter(|precondition| {
                job["kind"] != "callee_precondition"
                    || (precondition.site["caller_impl_hash"] == self.row["implementation_hash"]
                        && precondition.site["callee_impl_hash"] == self.row["callee_impl_hash"]
                        && precondition.rule["contract_hash"] == self.row["contract_hash"])
            }).map(|pre| (pre.path.to_string(), pre.guarantee.to_string())).collect::<Vec<_>>();
            let symbols = |terms: &[Symbol]| terms.iter().map(ToString::to_string).collect::<Vec<_>>();
            let query = run_timing::measure("generator", "floating public caller obligations", || Ok::<_, std::convert::Infallible>(json!([
                "llmlang-floating-public-caller/v1", job["kind"], job["signature"],
                self.formula.proof_declarations(),
                domains.iter().map(|(_, term, _)| term.to_string()).collect::<Vec<_>>(),
                body.definedness.iter().map(|(path, terms)| {
                    (path.to_string(), terms.iter().map(ToString::to_string).collect::<Vec<_>>())
                }).collect::<Vec<_>>(),
                symbols(&body.constraints), selected_preconditions,
                self.provided_guarantees.iter().map(|(_, term)| term.to_string()).collect::<Vec<_>>(),
                body.exact_calls,
                body.bound_premises.iter().map(|(provider, _, public)| {
                    (&job["functions"][provider]["signature"], public)
                }).map(|(signature, public)| (signature.to_string(), public)).collect::<BTreeSet<_>>(),
            ]))).expect("serializing a typed floating query");
            if let Some((input, derivations)) = public_plan {
                if body.exact_calls.is_empty() && body.bound_premises == input.premises {
                    derivations.save(input.key.clone(), std::sync::Arc::new(query.clone()));
                }
            }
            cache.key(&query).map(|key| (cache, key))
        });
        if let Some((cache, key)) = &public_receipt {
            if cache.proved(key) {
                self.row["reused"] = json!(true);
                return Ok(status(self.row, "VERIFIED", None));
            }
        }
        for (role, term, contract_hash) in domains {
            // Domain rules mention inputs only. Constraints produced by the
            // implementation are relevant to its proof, not domain inhabitation.
            let query = self.formula.specialize_assertions([term]);
            match solver.check_floating(&query, &[])? {
                Outcome::Unknown(reason) => return Ok(status(self.row, "UNKNOWN", Some(&reason))),
                Outcome::Unsat(_) => {
                    let mut row = status(
                        self.row,
                        "REJECTED",
                        Some(&format!("the {role} contract has no admissible inputs")),
                    );
                    row["contract_hash"] = contract_hash.clone();
                    row["failed"] = json!("empty-domain");
                    return Ok(row);
                }
                Outcome::Sat(_) => {}
            }
        }

        let mut with_result = self.inputs.clone();
        with_result.insert("result".into(), self.output);
        let workers = Workers::new();
        let mut prover = Prover::new(
            &mut self.formula,
            &body,
            &self.row,
            solver,
            &workers,
            dense_cases,
            receipt.filter(|_| body.primitive_assumptions.is_empty()),
            unsat,
        )?;
        if checks_body {
            for (&path, obligations) in &body.definedness {
                let assumptions = prover.formula.and(&[self.provided_domain, path]);
                let guarantee = prover
                    .formula
                    .and(&obligations.iter().copied().collect::<Vec<_>>());
                if let Some(failure) = prover.prove(
                    assumptions,
                    guarantee,
                    "word-definedness",
                    &self.inputs,
                    None,
                    None,
                )? {
                    return Ok(failure);
                }
            }
            let inputs = Formula::input_ids(self.inputs.values().map(|value| value.bits));
            let mut required_call = false;
            for precondition in &body.preconditions {
                if job["kind"] == "callee_precondition" {
                    if precondition.site["caller_impl_hash"] != self.row["implementation_hash"]
                        || precondition.site["callee_impl_hash"] != self.row["callee_impl_hash"]
                        || precondition.rule["contract_hash"] != self.row["contract_hash"]
                    {
                        continue;
                    }
                    required_call = true;
                }
                let assumptions = prover
                    .formula
                    .and(&[self.provided_domain, precondition.path]);
                if !body.constraints.is_empty()
                    && prover.formula.uses_only_inputs(assumptions, &inputs)
                    && prover.formula.uses_only_inputs(precondition.guarantee, &inputs)
                    && prover.prove_without_body(assumptions, precondition.guarantee)?
                {
                    continue;
                }
                if let Some(failure) = prover.prove(
                    assumptions,
                    precondition.guarantee,
                    "callee-precondition",
                    &self.inputs,
                    Some(precondition.rule),
                    Some(precondition),
                )? {
                    return Ok(failure);
                }
            }
            if job["kind"] == "callee_precondition" {
                if !required_call {
                    return Ok(status(
                        self.row,
                        "UNSUPPORTED",
                        Some("unresolved floating-point call site"),
                    ));
                }
            } else if !prover.prove_public_root_group(
                self.provided_domain,
                &self.provided_guarantees,
                &with_result,
            )? {
                if dense_cases {
                    if !body.summarized_bodies.is_empty() {
                        if let Some(query) = prover.formula.normal_root_query() {
                            prover.formula.normal_root_proved = prover.prove_auxiliary(&query)?;
                        }
                    }
                    let failure = prover.batch(self.provided_guarantees.len(), |part, i| {
                        let (rule, guarantee) = self.provided_guarantees[i];
                        part.prove_body_guarantee(self.provided_domain, guarantee, &with_result, rule)
                    })?;
                    if let Some(failure) = failure {
                        return Ok(failure);
                    }
                } else {
                    for (rule, guarantee) in self.provided_guarantees {
                        if let Some(failure) = prover.prove_body_guarantee(
                            self.provided_domain,
                            guarantee,
                            &with_result,
                            rule,
                        )? {
                            return Ok(failure);
                        }
                    }
                }
            }
        } else {
            if let Some(failure) = prover.prove(
                self.required_domain,
                self.provided_domain,
                "provider-precondition",
                &self.inputs,
                None,
                None,
            )? {
                return Ok(failure);
            }
            let assumptions = prover.formula.and(
                &std::iter::once(self.required_domain)
                    .chain(
                        self.provided_guarantees
                            .into_iter()
                            .map(|(_, guarantee)| guarantee),
                    )
                    .collect::<Vec<_>>(),
            );
            for (rule, guarantee) in self.required_guarantees {
                if let Some(failure) = prover.prove(
                    assumptions,
                    guarantee,
                    "provider-guarantee",
                    &with_result,
                    Some(rule),
                    None,
                )? {
                    return Ok(failure);
                }
            }
        }
        if let Some((cache, key)) = public_receipt {
            cache.save(&key, &json!({"status":"VERIFIED"}));
        }
        Ok(status(self.row, "VERIFIED", None))
    }
}

fn status(mut row: Value, status: &str, diagnostic: Option<&str>) -> Value {
    row["status"] = json!(status);
    if let Some(diagnostic) = diagnostic {
        row["diagnostic"] = json!(diagnostic);
    }
    row
}

/// Share a solver answer only during one run with its frozen inputs and
/// single solver fingerprint. Both jobs must expand their own selected
/// calls and check all preconditions, definedness and refinements. The
/// key includes every assertion, declaration and consumed summary. A
/// forwarding caller can therefore share a provider's *identical* query
/// without taking its private contract as an assumption.
#[derive(Default)]
struct LocalUnsat {
    queries: BTreeSet<(String, String)>,
    bytes: usize,
}

impl LocalUnsat {
    fn remember(&mut self, context: String, assertions: String) {
        let size = context.len() + assertions.len();
        if self.queries.len() < 4096 && size <= 32 * 1024 * 1024 - self.bytes
            && self.queries.insert((context, assertions))
        {
            self.bytes += size;
        }
    }
}

/// Input-only SMT scripts have no binders except top-level declarations.
/// Rename complete v<digits> tokens bijectively in first occurrence order.
/// Keep constants, operators, sorts, fixed-bit fragments and all assertions.
/// Never use this key for a summary, provider result or model.
fn input_lemma_key(query: &str) -> (String, String) {
    let mut names = BTreeMap::new();
    let mut key = String::with_capacity(query.len());
    let boundary = |c: char| c == '(' || c == ')' || c.is_ascii_whitespace();
    for part in query.split_inclusive(boundary) {
        let token = part.trim_end_matches(boundary);
        if token.strip_prefix('v').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
            let next = names.len();
            let index = names.entry(token).or_insert(next);
            key.push_str(&format!("v{index}"));
            key.push_str(&part[token.len()..]);
        } else {
            key.push_str(part);
        }
    }
    ("floating-input-only/v1".to_owned(), key)
}

struct Prover<'a, 'b> {
    unsat: &'a mut LocalUnsat,
    formula: &'a mut Formula,
    body: &'a Body<'b>,
    row: &'a Value,
    solver: &'a mut Solver,
    workers: &'a Workers,
    observed: Vec<[Symbol; 4]>,
    dense_cases: bool,
    cache_part: bool,
    receipt: Option<(&'a ReceiptCache, &'a str)>,
}

impl<'a, 'b> Prover<'a, 'b> {
    fn new(
        formula: &'a mut Formula,
        body: &'a Body<'b>,
        row: &'a Value,
        solver: &'a mut Solver,
        workers: &'a Workers,
        dense_cases: bool,
        receipt: Option<(&'a ReceiptCache, &'a str)>,
        unsat: &'a mut LocalUnsat,
    ) -> Result<Self> {
        let observed = body
            .observations
            .iter()
            .map(|observation| {
                Ok([
                    observation.path,
                    observation.value.bits,
                    formula.is_nan(observation.value)?,
                    formula.is_finite(observation.value)?,
                ])
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            formula,
            body,
            row,
            solver,
            workers,
            observed,
            cache_part: dense_cases,
            dense_cases,
            receipt,
            unsat,
        })
    }

    // A bound F32 root exposes a small public relation. Ask whether that
    // relation entails *all* caller cases together, keeping the actual
    // operand, path guards and caller domain. This is a scheduling hint only.
    // SAT and inconclusive results need the ordinary per-rule diagnostics.
    fn prove_public_root_group(
        &mut self,
        domain: Symbol,
        guarantees: &[Rule<'_>],
        values: &Environment,
    ) -> Result<bool> {
        if self.row["kind"] != "body_conformance"
            || self.body.bound_premises.len() != 1
            || !self.body.exact_calls.is_empty()
            || !self.body.primitive_assumptions.is_empty()
            || values.len() != 2
            || !values.values().all(|v| v.kind == Kind("F32"))
            || guarantees.len() < 2
            || !guarantees.iter().any(|(rule, _)| {
                rule["predicate"].as_str().is_some_and(|p| p.contains("sqrt("))
            })
        {
            return Ok(false);
        }
        let mut premises = self.body.constraints.clone();
        premises.push(domain);
        let assumptions = self.formula.and(&premises);
        let goal = self.formula.and(&guarantees.iter().map(|(_, g)| *g).collect::<Vec<_>>());
        let negated = self.formula.not(goal);
        let query = self.formula.specialize_input_assertions([assumptions, negated]);
        let outcome = self.solver.check_floating(&query, &[])?;
        if self.solver.stopped() {
            resume_solver(self.solver)?;
        }
        if matches!(outcome, Outcome::Unsat(_)) {
            return run_timing::measure("backend-detail", "public F32 root group UNSAT", || Ok(true));
        }
        Ok(false)
    }

    fn batch(
        &mut self, count: usize,
        check: impl Fn(&mut Prover<'_, 'b>, usize) -> Result<Option<Value>> + Sync,
    ) -> Result<Option<Value>> {
        if count == 1 {
            return check(self, 0);
        }
        let formula = &*self.formula;
        let (body, row, workers, dense, receipt) =
            (self.body, self.row, self.workers, self.dense_cases, self.receipt);
        let results = workers.map(self.solver, count, |solver, i| {
            // Identical symbol numbering and receipts on every schedule.
            let mut local = formula.clone();
            let mut memo = LocalUnsat::default();
            let mut part = Prover::new(
                &mut local, body, row, solver, workers, dense, receipt, &mut memo,
            )?;
            part.cache_part = true;
            check(&mut part, i)
        })?;
        Ok(results.into_iter().flatten().min_by_key(|row| row["status"] != "REJECTED"))
    }

    fn check_parts(&mut self, queries: &[String; 4], names: &[&str]) -> Result<Outcome> {
        let receipt = self.receipt;
        let outcomes = self.workers.map(self.solver, queries.len(), |solver, i| {
            let query = &queries[i];
            let part = receipt.and_then(|(cache, job)| {
                cache.guard_key(job, query, true, true).map(|key| (cache, key))
            });
            if let Some((cache, key)) = &part {
                if cache.proved(key) {
                    return Ok(Outcome::Unsat(Vec::new()));
                }
            }
            let result = solver.check_bitvectors(query, names, true)?;
            if matches!(result, Outcome::Unsat(_)) {
                if let Some((cache, key)) = part {
                    cache.save(&key, &json!({"status":"VERIFIED"}));
                }
            }
            Ok(result)
        })?;
        Ok(combine_parts(outcomes))
    }

    fn prove_body_guarantee(
        &mut self,
        domain: Symbol,
        guarantee: Symbol,
        values: &Environment,
        rule: &Value,
    ) -> Result<Option<Value>> {
        // The 64-bit checked result couples the floating range test to a
        // wide variable shift. Keep the complete postcondition and body in
        // every query, but specialize the high exponent bits so the solver
        // sees at most four shift distances in each ordinary case.
        if values.len() == 2
            && values.get("result").is_some_and(|r| matches!(r.kind, Kind("Option<I64>" | "Option<U64>")))
            && rule["predicate"].as_str().is_some_and(|p| p.starts_with("checked_integral_conversion("))
        {
            if let Some(input) = values.values().find(|t| t.kind == Kind("F80")) {
                // Packed F80 has sign at 78 and exponent at 77..63.
                // Cover biased exponents 0x4000..=0x403f in groups of four.
                // The complement includes zero, +/-1, NaNs and infinities.
                let high = self.formula.extract(input.bits, 77, 65);
                let mut groups: Vec<_> = (0x1000..=0x100f).map(|prefix| {
                    let literal = self.formula.bv(13, prefix);
                    self.formula.equal(high, literal)
                }).collect();
                let excluded: Vec<_> = groups.iter().map(|&g| self.formula.not(g)).collect();
                let rest = self.formula.and(&excluded);
                groups.push(rest);
                return self.batch(groups.len(), |part, i| {
                    let assumptions = part.formula.and(&[domain, groups[i]]);
                    part.prove(assumptions, guarantee, "body-postcondition", values, Some(rule), None)
                });
            }
        }
        let inputs = Formula::input_ids(
            values
                .iter()
                .filter_map(|(name, value)| (name != "result").then_some(value.bits)),
        );
        let guarantees = self
            .formula
            .guarded_conjuncts(guarantee)
            .unwrap_or_else(|| vec![guarantee]);
        // The caller must establish the full clause from its bound public
        // relation, even when the provider promises the same private clause.
        // First prove the input-only normalization identity without any body
        // or summary. Then check the whole implication under the current
        // public constraints, abstracting the now-related square roots.
        if self.dense_cases && !self.body.bound_premises.is_empty()
            && self.body.direct_summaries.is_empty() && self.body.primitive_assumptions.is_empty()
            && values.get("result").is_some_and(|v| v.kind == Kind("F64"))
            && self.formula.has_fixed_case(guarantee)
            && rule["predicate"].as_str().is_some_and(|p| p.contains("canonical_bits(sqrt("))
        {
            let mut terms = self.body.constraints.clone();
            terms.push(domain);
            for &clause in &guarantees {
                if self.formula.uses_only_inputs(clause, &inputs)
                    && self.prove_without_body(domain, clause)?
                {
                    terms.push(clause);
                }
            }
            terms.push(self.formula.not(guarantee));
            let query = self.formula.abstract_sqrt_query(&terms);
            let outcome = self.solver.check_floating(&query, &[])?;
            if self.solver.stopped() {
                resume_solver(self.solver)?;
            }
            if matches!(outcome, Outcome::Unsat(_)) {
                return run_timing::measure("backend-detail", "public sqrt implication UNSAT", || Ok(None));
            }
            // An abstract SAT witness can be spurious. Keep the concrete
            // proof and counterexample route on either SAT or UNKNOWN.
        }
        // Check D -> A, D & A -> B, ... independently. Their conjunction
        // proves the whole rule only when every obligation succeeds.
        self.batch(guarantees.len(), |part, i| {
            let guarantee = guarantees[i];
            if !part.body.constraints.is_empty()
                && part.formula.uses_only_inputs(guarantee, &inputs)
                && part.prove_without_body(domain, guarantee)?
            {
                return Ok(None);
            }
            let mut prefix = vec![domain];
            prefix.extend_from_slice(&guarantees[..i]);
            let assumptions = part.formula.and(&prefix);
            part.prove(assumptions, guarantee, "body-postcondition", values, Some(rule), None)
        })
    }

    fn prove_without_body(&mut self, domain: Symbol, guarantee: Symbol) -> Result<bool> {
        let negated = self.formula.not(guarantee);
        let query = self.formula.specialize_input_assertions([domain, negated]);
        let key = (self.dense_cases && self.solver.fingerprint.is_some()
            && self.body.primitive_assumptions.is_empty() && query.contains("(fp.sqrt "))
            .then(|| input_lemma_key(&query));
        if let Some(key) = &key {
            if self.unsat.queries.contains(key) {
                return run_timing::measure("backend-detail", "input sqrt lemma UNSAT", || Ok(true));
            }
        }
        let proved = self.prove_auxiliary(&query)?;
        if proved {
            if let Some((context, query)) = key {
                self.unsat.remember(context, query);
            }
        }
        Ok(proved)
    }

    fn prove_auxiliary(&mut self, query: &str) -> Result<bool> {
        let receipt = self.receipt.filter(|_| self.cache_part).and_then(|(cache, job)| {
            cache.guard_key(job, query, false, false).map(|key| (cache, key))
        });
        if receipt.as_ref().is_some_and(|(cache, key)| cache.proved(key)) {
            return Ok(true);
        }
        // With fewer assertions, UNSAT still proves the original goal.
        // SAT and UNKNOWN must proceed to the full proof, which can report a model.
        let outcome = self.solver.check_floating(query, &[])?;
        if self.solver.stopped() {
            resume_solver(self.solver)?;
        }
        if matches!(outcome, Outcome::Unsat(_)) {
            if let Some((cache, key)) = receipt {
                cache.save(&key, &json!({"status":"VERIFIED"}));
            }
        }
        Ok(matches!(outcome, Outcome::Unsat(_)))
    }

    fn prove(
        &mut self,
        assumptions: Symbol,
        guarantee: Symbol,
        failure: &str,
        values: &Environment,
        rule: Option<&Value>,
        call: Option<&Precondition<'_>>,
    ) -> Result<Option<Value>> {
        let negated = self.formula.not(guarantee);
        if matches!(failure, "word-definedness" | "callee-precondition") {
            // Removing constraints only enlarges the model set. Use the
            // original query for counterexamples and inconclusive slices.
            if let Some(query) = self.formula.reduced_query(
                &self.body.constraints, [assumptions, negated],
            ) {
                let outcome = self.solver.check_bitvectors(&query, &[], true)?;
                if matches!(outcome, Outcome::Unsat(_)) {
                    return Ok(None);
                }
                if self.solver.stopped() {
                    resume_solver(self.solver)?;
                }
            }
        }
        if failure == "provider-guarantee" {
            let mut terms = self.body.constraints.clone();
            terms.extend([assumptions, negated]);
            let projected = self.formula.boolean_assertions(&terms);
            // Treating theory predicates as independent increases the number
            // of models. Only UNSAT proves a refinement in this projection.
            if matches!(self.solver.check_floating(&projected, &[])?, Outcome::Unsat(_)) {
                return Ok(None);
            }
            if self.solver.stopped() {
                resume_solver(self.solver)?;
            }
        }
        let mut observed = values
            .values()
            .map(|value| value.bits)
            .collect::<BTreeSet<_>>();
        observed.extend(self.observed.iter().flatten().copied());
        if let Some(call) = call {
            observed.extend(call.arguments.values().map(|argument| argument.bits));
        }
        let share = failure == "body-postcondition"
            && self.row["kind"] == "body_conformance"
            && values.get("result").is_some_and(|t| t.kind == Kind("F64"))
            && self.body.primitive_assumptions.is_empty()
            && !self.dense_cases
            && !self.body.direct_summaries.is_empty()
            && self.body.bound_premises.is_empty()
            && self.solver.fingerprint.is_some();
        let terms = self.body.constraints.iter().copied().chain([assumptions, negated]);
        let assertions = self.formula.specialize_assertions(terms);
        let names = observed.iter().map(ToString::to_string).collect::<Vec<_>>();
        let names = names.iter().map(String::as_str).collect::<Vec<_>>();
        let uses_summary = !self.body.summarized_bodies.is_empty();
        let fixed_guard = self.formula.has_fixed_case(guarantee);
        let fixed_input = uses_summary && self.formula.has_fixed_inputs(assumptions);
        let bitvectors = ((self.dense_cases || uses_summary) && fixed_guard) || fixed_input;
        // Exact assertions include the current guard, preceding conjuncts and
        // body constraints, including any summaries selected for this attempt.
        let guard_receipt = self.receipt
            .filter(|_| self.cache_part && failure == "body-postcondition")
            .and_then(|(cache, job)| {
                cache.guard_key(job, &assertions, bitvectors, uses_summary)
                    .map(|key| (cache, key))
            });
        if let Some((cache, key)) = &guard_receipt {
            if cache.proved(key) {
                return run_timing::measure("backend-detail", "reuse floating guard UNSAT", || Ok(None));
            }
        }
        // Only schedule this partition for the unary truncation-summary
        // floor/ceil proofs. The spelling is a performance hint. Even if
        // it matches another expression, every assertion remains in force.
        let partition = share && values.len() == 2
            && matches!(rule.and_then(|r| r["predicate"].as_str()),
                Some("bits(result) == bits(floor(value))" | "bits(result) == bits(ceil(value))"))
            && assertions.contains("(fp.roundToIntegral RTZ ");
        let local = share.then(|| json!([
            self.row["provided_contract_hash"], self.body.direct_summaries,
            self.body.bound_premises, self.dense_cases, bitvectors, partition, names,
        ]).to_string());
        if let Some(context) = &local {
            if self.unsat.queries.contains(&(context.clone(), assertions.clone())) {
                return run_timing::measure("backend-detail", "identical F64 query UNSAT", || Ok(None));
            }
        }
        let quarters = if partition {
            let terms = self.body.constraints.iter().copied()
                .chain([assumptions, negated]).collect::<Vec<_>>();
            values.get("value").filter(|t| t.kind == Kind("F64"))
                .and_then(|input| self.formula.f64_quarters(input.bits, &terms))
        } else {
            None
        };
        // Congruence suffices for many summary implications. A model of
        // the abstract function need not be a real square-root model.
        if self.dense_cases && uses_summary && fixed_guard && failure == "body-postcondition"
            && values.get("result").is_some_and(|v| v.kind == Kind("F80"))
            && assertions.contains("(fp.sqrt RNE ")
        {
            let mut terms = self.body.constraints.clone();
            terms.extend([assumptions, negated]);
            let query = self.formula.abstract_sqrt_query(&terms);
            if matches!(self.solver.check_floating(&query, &[])?, Outcome::Unsat(_)) {
                if let Some((cache, key)) = guard_receipt {
                    cache.save(&key, &json!({"status":"VERIFIED"}));
                }
                return Ok(None);
            }
            if self.solver.stopped() {
                resume_solver(self.solver)?;
            }
        }
        let outcome = if let Some(queries) = quarters {
            self.check_parts(&queries, &names)?
        } else if bitvectors {
            self.solver.check_bitvectors(
                &assertions,
                &names,
                uses_summary,
            )?
        } else {
            self.solver
                .check_floating(&assertions, &names)?
        };
        // For dense normalized F80 summaries, try the complete partition
        // on the two leading fraction bits after an inconclusive check.
        // Never use a partial partition, or suppress a counterexample.
        let mut outcome = outcome;
        if matches!(outcome, Outcome::Unknown(_)) && self.dense_cases && uses_summary
            && fixed_guard && failure == "body-postcondition"
            && values.get("result").is_some_and(|v| v.kind == Kind("F80"))
        {
            let mut terms = self.body.constraints.clone();
            terms.extend([assumptions, negated]);
            if let Some(quarters) = self.formula.f80_quarters(&terms) {
                outcome = self.check_parts(&quarters, &names)?;
            }
        }
        let model = match outcome {
            Outcome::Unsat(_) => {
                if let Some(context) = local {
                    self.unsat.remember(context, assertions);
                }
                if let Some((cache, key)) = guard_receipt {
                    cache.save(&key, &json!({"status":"VERIFIED"}));
                }
                return Ok(None);
            }
            Outcome::Unknown(reason) => {
                let mut row = status(self.row.clone(), "UNKNOWN", Some(&reason));
                if let Some(rule) = rule {
                    row["rule_hash"] = rule["rule_hash"].clone();
                    row["predicate"] = rule["predicate"].clone();
                }
                return Ok(Some(row));
            }
            Outcome::Sat(values) => observed.into_iter().zip(values).collect::<BTreeMap<_, _>>(),
        };
        let mut row = status(self.row.clone(), "REJECTED", None);
        row["failed"] = json!(failure);
        row["counterexample"] = describe_env(values, &model)?;
        if !self.observed.is_empty() {
            let mut intermediates = Vec::new();
            for (observation, [path, _, nan, finite]) in
                self.body.observations.iter().zip(&self.observed)
            {
                if model.get(path).and_then(Value::as_bool) != Some(true) {
                    continue;
                }
                let mut site = observation.site.clone();
                let encoding = describe(observation.value, &model)?;
                for (field, value) in encoding.as_object().expect("typed bit observation") {
                    site[field] = value.clone();
                }
                let classification = if model.get(nan).and_then(Value::as_bool) == Some(true) {
                    "nan"
                } else if model.get(finite).and_then(Value::as_bool) == Some(true) {
                    "finite"
                } else {
                    "infinite"
                };
                site["classification"] = json!(classification);
                intermediates.push(site);
            }
            row["intermediates"] = json!(intermediates);
        }
        if let Some(rule) = rule {
            row["rule_hash"] = rule["rule_hash"].clone();
            row["predicate"] = rule["predicate"].clone();
        }
        if let Some(call) = call {
            let mut site = call.site.clone();
            site["contract_hash"] = call.rule["contract_hash"].clone();
            site["arguments"] = describe_env(&call.arguments, &model)?;
            row["call"] = site;
        }
        Ok(Some(row))
    }
}

// A counterexample from any part refutes the rule. Every part must
// be UNSAT to prove it, including when some receipts were reused.
fn combine_parts(outcomes: Vec<Outcome>) -> Outcome {
    outcomes.into_iter().min_by_key(|result| match result {
        Outcome::Sat(_) => 0,
        Outcome::Unknown(_) => 1,
        Outcome::Unsat(_) => 2,
    }).expect("nonempty partition")
}

fn resume_solver(solver: &mut Solver) -> Result<()> {
    let unresolved_identity = || {
        ServerError::new(
            "ToolError",
            "could not confirm Z3 toolchain identity after timeout",
        )
    };
    let expected_fingerprint = solver
        .fingerprint
        .as_ref()
        .ok_or_else(unresolved_identity)?;
    let replacement = run_timing::measure("backend-detail", "restart floating Z3 solver", || {
        Solver::spawn()
    })?;
    let replacement_fingerprint = replacement
        .fingerprint
        .as_ref()
        .ok_or_else(unresolved_identity)?;
    if solver.version != replacement.version || expected_fingerprint != replacement_fingerprint {
        return Err(ServerError::new(
            "ToolError",
            "Z3 toolchain changed during verification",
        ));
    }
    *solver = replacement;
    Ok(())
}

fn body_job_order(jobs: &[Value]) -> Vec<&Value> {
    let is_body_job = |job: &Value| job["kind"] == "body_conformance";
    let mut bodies = jobs.iter().filter(|job| is_body_job(job)).collect::<Vec<_>>();
    let known = bodies.iter().filter_map(|job| job["implementation_hash"].as_str()).collect::<BTreeSet<_>>();
    if !bodies.iter().any(|job| {
        job["functions"].as_object().is_some_and(|functions| functions.keys().any(|hash| {
            job["implementation_hash"].as_str() != Some(hash.as_str()) && known.contains(hash.as_str())
        }))
    }) {
        return jobs.iter().collect();
    }
    // Each job projects the complete resolved call closure. Acyclic
    // callees have a strictly smaller closure than their callers.
    bodies.sort_by_key(|job| job["functions"].as_object().map_or(0, Map::len));
    // Prove callees first so callers can use their checked summaries.
    let prerequisite = |job: &Value| {
        matches!(job["kind"].as_str(), Some("public_refinement" | "call_refinement"))
            && job["contract_hash"] != job["provided_contract_hash"]
    };
    let mut ordered = jobs.iter().filter(|job| prerequisite(job)).collect::<Vec<_>>();
    ordered.extend(bodies);
    ordered.extend(jobs.iter().filter(|job| !is_body_job(job) && !prerequisite(job)));
    ordered
}

fn remember_verified_body(bodies: &mut VerifiedBodies, public_bodies: &mut VerifiedBodies, row: &Value) {
    if row["kind"] == "body_conformance" && row["status"] == "VERIFIED" {
        if let (Some(implementation), Some(provided)) =
            (row["implementation_hash"].as_str(), row["provided_contract_hash"].as_str())
        {
            // A binding can use the public contract of an admitted provider
            // whose own check recorded applicable native premises.
            public_bodies.insert(implementation.into(), provided.into());
            if row.get("primitive_assumptions").is_none() {
                bodies.insert(implementation.into(), provided.into());
            }
        }
    }
}

fn remember_refinement(refinements: &mut VerifiedRefinements, row: &Value) {
    if row["status"] == "VERIFIED"
        && matches!(row["kind"].as_str(), Some("public_refinement" | "call_refinement"))
    {
        if let (Some(implementation), Some(required)) =
            (row["implementation_hash"].as_str(), row["contract_hash"].as_str())
        {
            refinements.insert((implementation.into(), required.into()));
        }
    }
}

fn current_premises(row: &Value, evidence: &PremiseEvidence<'_>) -> bool {
    let mut public = BTreeMap::new();
    for premise in row["bound_premises"].as_array().into_iter().flatten() {
        let Some([provider, provided, required]) = premise.as_array().map(Vec::as_slice) else {
            return false;
        };
        let Some((provider, provided, required)) =
            provider.as_str().zip(provided.as_str()).zip(required.as_str())
                .map(|((provider, provided), required)| (provider, provided, required))
        else {
            return false;
        };
        if !evidence.admits_binding(provider, provided, required) {
            return false;
        }
        public.insert(provider, provided);
    }
    let direct_match = row["direct_summaries"].as_object().is_none_or(|summaries| {
        summaries.iter().all(|(implementation, required)| {
            evidence.bodies.get(implementation).map(String::as_str) == required.as_str()
        })
    });
    direct_match && row["summarized_bodies"].as_object().is_none_or(|summaries| {
        summaries.iter().all(|(implementation, required)| {
            evidence.bodies.get(implementation).map(String::as_str) == required.as_str()
                || public.get(implementation.as_str()).copied() == required.as_str()
        })
    })
}

struct PublicInput {
    key: String,
    premises: BTreeSet<(String, String, String)>,
}

fn has_exact_call(node: &Value) -> bool {
    node.as_array().is_some_and(|children| {
        children.first().is_some_and(|tag| tag == "direct_call" || tag == "primitive")
            || children.iter().any(has_exact_call)
    })
}

impl PublicInput {
    fn from_job(job: &Value, semantics: &Value, evidence: &PremiseEvidence<'_>) -> Option<Self> {
        let kind = job["kind"].as_str()?;
        if !matches!(kind, "body_conformance" | "callee_precondition") {
            return None;
        }
        let function = &job["functions"][job["implementation_hash"].as_str()?];
        if has_exact_call(&function["body"]) {
            return None;
        }
        let mut premises = BTreeSet::new();
        let mut interfaces = BTreeMap::new();
        let mut selected_calls = BTreeSet::new();
        for (name, pin) in function["named_calls"].as_object()? {
            let [provider, public] = pin.as_array()?.as_slice() else { return None };
            let (provider, public) = (provider.as_str()?, public.as_str()?);
            let provider_function = &job["functions"][provider];
            let provided = provider_function["provided_contract"].as_str()?;
            let rules = job["contracts"][public].as_array()?;
            if !evidence.admits_binding(provider, provided, public)
                || !rules.iter().any(|rule| rule["kind"] == "ensures")
            {
                return None;
            }
            premises.insert((provider.into(), provided.into(), public.into()));
            if job["callee_impl_hash"] == provider && job["contract_hash"] == public {
                selected_calls.insert(name);
            }
            interfaces.insert(name, (&provider_function["signature"], public, rules));
        }
        if premises.is_empty() || (kind == "callee_precondition" && selected_calls.is_empty()) {
            return None;
        }
        let key = super::hash(&(
            "llmlang-floating-public-generator-input/v1", semantics, kind, selected_calls,
            &job["signature"], &job["provided_rules"], &job["required_rules"],
            &function["body"], interfaces,
        )).ok()?;
        Some(Self { key, premises })
    }

    fn reused_row(&self, job: &Value) -> Value {
        let mut row = proof_row(job);
        row["bound_premises"] = json!(self.premises);
        row["summarized_bodies"] = json!(self.premises.iter().map(|(provider, provided, _)| {
            (provider, provided)
        }).collect::<BTreeMap<_, _>>());
        row["reused"] = json!(true);
        status(row, "VERIFIED", None)
    }
}

// Diagnostic scheduling for the unpublished conformance server. Restrict
// solver work without trimming the revision, validation, or proof graph.
// A deferred check must never supply a receipt, summary or successful status.
#[cfg(any(any(), test))]
struct Focus(BTreeSet<String>);

#[cfg(any(any(), test))]
impl Focus {
    fn parse(spec: &str) -> Result<Self> {
        let mut entries = BTreeSet::new();
        for entry in spec.split(',') {
            let pin = entry.strip_prefix("public:").unwrap_or(entry);
            if pin.len() != 64 || !pin.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) {
                return Err(invalid("invalid floating diagnostic selection"));
            }
            entries.insert(entry.to_owned());
        }
        Ok(Self(entries))
    }

    fn includes(&self, job: &Value) -> bool {
        // A call refinement belongs to its caller, even though the
        // implementation being compared in this job is the callee.
        let subject = if job["kind"] == "call_refinement" {
            &job["caller_impl_hash"]
        } else {
            &job["implementation_hash"]
        };
        subject.as_str().is_some_and(|hash| {
            self.0.contains(hash)
                || (job["kind"] == "public_refinement" && self.0.contains(&format!("public:{hash}")))
        })
    }
}

pub(super) fn run(
    request: &Value, solver: Option<&mut Solver>,
    public_queries: &super::proof_derivations::Derivations<Value>,
) -> Result<Value> {
    run_in_context(request, solver, public_queries, None)
}

pub(super) fn run_in_context(
    request: &Value, mut solver: Option<&mut Solver>,
    public_queries: &super::proof_derivations::Derivations<Value>,
    history: Option<&crate::verification_runs::History<'_>>,
) -> Result<Value> {
    let jobs = list(&request["floating_jobs"])?;
    #[cfg(any())]
    let focus = std::env::var_os("LLMLANG_FLOAT_PROOF_FOCUS")
        .map(|spec| Focus::parse(spec.to_str().unwrap_or_default()))
        .transpose()?;
    let cache = solver
        .as_ref()
        .and_then(|solver| ReceiptCache::new(request, solver));
    let mut checks = Vec::new();
    let mut restart_failure = None;
    let mut unsat = LocalUnsat::default();
    let mut verified_bodies = VerifiedBodies::new();
    let mut public_bodies = VerifiedBodies::new();
    let mut verified_refinements = VerifiedRefinements::new();
    for job in body_job_order(jobs) {
        #[cfg(any())]
        if solver.is_some() && focus.as_ref().is_some_and(|f| !f.includes(job)) {
            let checked = Job::prepare(job)?;
            checks.push(status(checked.row, "UNKNOWN", Some("deferred by floating proof focus")));
            continue;
        }
        let evidence = PremiseEvidence {
            bodies: &verified_bodies,
            public_bodies: &public_bodies,
            refinements: &verified_refinements,
            allow_public_contracts: true,
        };
        let key = cache.as_ref().and_then(|cache| cache.key(job));
        let trace = |row: &Value, decision| {
            super::ci_trace::record(|| {
                use super::ci_trace::{digest, status, Event};
                let cache = cache.as_ref()?;
                let context = digest(&(&cache.semantics, &row["bound_premises"],
                    &row["direct_summaries"], &row["summarized_bodies"], &row["primitive_assumptions"]))?;
                Some(Event::new("floating", (digest(job)?, context), cache.scope.clone(),
                    decision, status(row)))
            });
        };
        let mut miss = "miss";
        if let (Some(cache), Some(key)) = (&cache, &key) {
            let proof = cache.read(key).filter(|row| {
                let current = current_premises(row, &evidence);
                if !current {
                    miss = "stale_premises";
                }
                current
            });
            if let Some(mut proof) = super::cache_stats::verdict(proof) {
                proof["reused"] = json!(true);
                remember_verified_body(&mut verified_bodies, &mut public_bodies, &proof);
                remember_refinement(&mut verified_refinements, &proof);
                trace(&proof, "receipt");
                checks.push(proof);
                continue;
            }
        }
        let public_input = cache.as_ref().and_then(|cache| PublicInput::from_job(job, &cache.semantics, &evidence));
        if let (Some(input), Some(cache)) = (&public_input, &cache) {
            let hit = public_queries.get(&input.key)
                .and_then(|query| cache.key(&query))
                .and_then(|key| super::cache_stats::verdict(cache.read(&key)
                    .filter(|row| row == &json!({"status":"VERIFIED"}))))
                .is_some();
            if hit {
                let proof = input.reused_row(job);
                remember_verified_body(&mut verified_bodies, &mut public_bodies, &proof);
                trace(&proof, "public_receipt");
                checks.push(proof);
                continue;
            }
        }
        let checked = run_timing::measure(
            "generator",
            "floating contract obligations",
            || Job::prepare(job),
        )
        .map_err(|error| {
            invalid(format!(
                "floating contract {} on {}: {}",
                job["contract_hash"], job["implementation_hash"], error.message,
            ))
        })?;
        if let Some(solver) = solver.as_deref_mut() {
            if let Some((history, run)) = history.and_then(|h| Some((h, h.ordinary(&checked.row)?))) {
                let mut proof = checked.row;
                history.accept(&mut proof, run);
                remember_verified_body(&mut verified_bodies, &mut public_bodies, &proof);
                remember_refinement(&mut verified_refinements, &proof);
                checks.push(proof);
                continue;
            }
            if restart_failure.is_none() && solver.stopped() {
                restart_failure = resume_solver(solver)
                    .err()
                    .map(|error| error.message);
            }
            let row = if let Some(reason) = &restart_failure {
                status(checked.row, "UNKNOWN", Some(reason))
            } else {
                let receipt = cache.as_ref().zip(key.as_deref());
                let public_plan = public_input.as_ref().map(|input| (input, public_queries));
                let proof = checked.verify(job, solver, &evidence, receipt, public_plan, &mut unsat)?;
                if proof["status"] != "VERIFIED"
                    && proof.get("summarized_bodies").is_some()
                    && (!solver.stopped() || resume_solver(solver).is_ok())
                {
                    // A proven contract may be too weak for this caller.
                    // Retry the original exact inline proof if needed.
                    let inline_evidence = PremiseEvidence {
                        bodies: &VerifiedBodies::new(),
                        public_bodies: &VerifiedBodies::new(),
                        refinements: &VerifiedRefinements::new(),
                        allow_public_contracts: false,
                    };
                    let mut inline = Job::prepare(job)?
                        .verify(job, solver, &inline_evidence, receipt, None, &mut unsat)?;
                    if inline["status"] != "VERIFIED" {
                        inline["summary_attempt"] = json!({
                            "status": proof["status"],
                            "failed": proof["failed"],
                            "diagnostic": proof["diagnostic"],
                            "rule_hash": proof["rule_hash"],
                            "predicate": proof["predicate"],
                            "summarized_bodies": proof["summarized_bodies"],
                        });
                    }
                    inline
                } else {
                    proof
                }
            };
            if let (Some(cache), Some(key)) = (&cache, &key) {
                if row["status"] == "VERIFIED" && row.get("primitive_assumptions").is_none() {
                    cache.save(key, &row);
                }
            }
            remember_verified_body(&mut verified_bodies, &mut public_bodies, &row);
            remember_refinement(&mut verified_refinements, &row);
            trace(&row, if row["reused"] == true { "public_receipt" } else { miss });
            checks.push(row);
        }
    }
    Ok(if let Some(solver) = solver {
        json!({"ok":true, "floating_checks":checks, "floating_solver":{"name":"Z3", "version":solver.version}})
    } else {
        json!({"ok":true})
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_keeps_caller_and_provider_separate() {
        let provider = "aa".repeat(32);
        let caller = "bb".repeat(32);
        let focus = Focus::parse(&format!("{caller},public:{provider}")).unwrap();
        for (kind, expected) in [
            ("body_conformance", false),
            ("public_refinement", true),
            ("callee_precondition", false),
        ] {
            assert_eq!(focus.includes(&json!({
                "kind":kind, "implementation_hash":provider,
            })), expected);
        }
        assert!(focus.includes(&json!({
            "kind":"call_refinement", "implementation_hash":provider, "caller_impl_hash":caller,
        })));
        assert!(!focus.includes(&json!({
            "kind":"call_refinement", "implementation_hash":caller, "caller_impl_hash":provider,
        })));
        for invalid in ["", "public:", "aa", &"A".repeat(64), &format!("{provider},")] {
            assert!(Focus::parse(invalid).is_err());
        }
    }

    #[test]
    fn input_lemma_keys_preserve_equalities_domains_and_constants() {
        let first = "(declare-const v1 Bool)\n(declare-const v21 Bool)\n(assert (and v1 (not v21)))";
        let renamed = first.replace("v1", "v77").replace("v21", "v3");
        assert_eq!(input_lemma_key(first), input_lemma_key(&renamed));
        for difference in [
            first.replace("(not v21)", "(not v1)"),
            first.replace("and", "or"),
            first.replace("Bool", "(_ BitVec 1)"),
            format!("{first}\n(assert v1)"),
        ] {
            assert_ne!(input_lemma_key(first), input_lemma_key(&difference));
        }
        assert_ne!(input_lemma_key("(_ bv1 64)"), input_lemma_key("(_ bv2 64)"));
        assert_ne!(input_lemma_key("v0_free_1"), input_lemma_key("v0_free_2"));
    }

    #[test]
    #[ignore = "requires Z3"]
    fn abstract_sqrt_only_proves_implications() {
        let mut solver = Solver::spawn().unwrap();
        let mut f = Formula::default();
        let x = f.input(Kind("F64")).unwrap();
        let y = f.input(Kind("F64")).unwrap();
        let root = f.predicate("sqrt", &[x]).unwrap();
        let four = f.bv(64, 0x4010_0000_0000_0000);
        let two = f.bv(64, 0x4000_0000_0000_0000);
        let given = f.equal(x.bits, four);
        let correct = f.equal(root.bits, two);
        let bad = f.not(correct);
        let public = f.predicate("exact", &[y, root]).unwrap().bits;
        let matches_root = f.equal(y.bits, root.bits);
        let differs = f.not(matches_root);
        let mut check = |q: String| solver.check_floating(&q, &[]).unwrap();
        assert!(matches!(check(f.specialize_assertions([given, bad])), Outcome::Unsat(_)));
        // Without the exact semantics the root is arbitrary, so a model
        // here cannot be returned as a counterexample for sqrt(4).
        assert!(matches!(check(f.abstract_sqrt_query(&[given, bad])), Outcome::Sat(_)));
        assert!(matches!(check(f.abstract_sqrt_query(&[given, public, differs])), Outcome::Unsat(_)));
        assert!(matches!(check(f.abstract_sqrt_query(&[given, differs])), Outcome::Sat(_)));
    }

    #[test]
    fn f64_local_unsat_is_exact_and_bounded() {
        let mut memo = LocalUnsat::default();
        memo.remember("context".into(), "first".into());
        memo.remember("context".into(), "first".into());
        assert_eq!(memo.bytes, 12);
        assert!(memo.queries.contains(&("context".into(), "first".into())));
        assert!(!memo.queries.contains(&("context".into(), "other".into())));
        assert!(!memo.queries.contains(&("changed".into(), "first".into())));
        memo.bytes = 32 * 1024 * 1024;
        memo.remember("other".into(), "second".into());
        assert_eq!(memo.queries.len(), 1);
        assert!(LocalUnsat::default().queries.is_empty());
    }

    #[test]
    #[ignore = "requires Z3"]
    fn f64_rounding_quarters_preserve_countermodels() {
        let mut solver = Solver::spawn().unwrap();
        let mut f = Formula::default();
        let x = f.input(Kind("F64")).unwrap();
        let rounded = ["trunc", "floor", "ceil"].map(|op| f.predicate(op, &[x]).unwrap().bits);
        // A deliberately false postcondition. Reconstruct every model through
        // the original input symbol and compare with hand-encoded answers.
        let tautology = f.equal(rounded[0], rounded[0]);
        let original = f.specialize_assertions([tautology]);
        let quarters = f.f64_quarters(x.bits, &[tautology]).unwrap();
        assert!(f.f64_quarters(rounded[0], &[tautology]).is_none());
        let zero = f.bv(64, 0);
        let fixed = f.equal(x.bits, zero);
        assert!(f.f64_quarters(x.bits, &[fixed]).is_none());
        let names = [x.bits, rounded[0], rounded[1], rounded[2]].map(|s| s.to_string());
        let refs = names.each_ref().map(String::as_str);
        let one = 0x3ff0_0000_0000_0000_u64;
        let two = 0x4000_0000_0000_0000_u64;
        let three = 0x4008_0000_0000_0000_u64;
        let inf = 0x7ff0_0000_0000_0000_u64;
        let quiet = inf | (1 << 51) | 0xabc;
        for (magnitude, down, up) in [
            (0, 0, 0), (1, 0, one), ((1 << 52) - 1, 0, one), (1 << 52, 0, one),
            (one, one, one), (one + (1 << 51), one, two), (two - 1, one, two),
            (two, two, two), (two + 1, two, three), (inf - 1, inf - 1, inf - 1),
            (inf, inf, inf), (inf + 1, inf + 1, inf + 1), (quiet, quiet, quiet),
        ] {
            for sign in [0, 1_u64 << 63] {
                let raw = magnitude | sign;
                let (floor, ceil) = if sign == 0 { (down, up) } else { (up, down) };
                let expected = [raw, sign | down, sign | floor, sign | ceil]
                    .map(|v| format!("#x{v:016x}"));
                let mut models = 0;
                for (index, query) in std::iter::once(&original).chain(&quarters).enumerate() {
                    let assertion = format!(
                        "{query}(assert (= {} #x{raw:016x}))\n(assert (not (= {} #x{:016x})))\n",
                        x.bits, rounded[1], (sign | floor) ^ 1,
                    );
                    let result = if index == 0 {
                        solver.check_floating(&assertion, &refs).unwrap()
                    } else {
                        solver.check_bitvectors(&assertion, &refs, true).unwrap()
                    };
                    match result {
                        Outcome::Sat(values) => {
                            assert!(index == 0 || index - 1 == (raw >> 62) as usize);
                            assert_eq!(values, expected);
                            models += 1;
                        }
                        Outcome::Unsat(_) if index > 0 => (),
                        _ => panic!("unexpected outcome for {raw:x} case {index}"),
                    }
                }
                assert_eq!(models, 2);
            }
        }
    }

    #[test]
    fn every_partition_must_succeed_and_countermodels_take_priority() {
        let proved = || Outcome::Unsat(Vec::new());
        let timeout = || Outcome::Unknown("timeout".into());
        let sat = || Outcome::Sat(vec![json!(42)]);
        assert!(matches!(combine_parts(vec![proved(), proved()]), Outcome::Unsat(_)));
        assert!(matches!(combine_parts(vec![proved(), timeout()]), Outcome::Unknown(_)));
        assert!(matches!(combine_parts(vec![timeout(), sat(), proved()]),
            Outcome::Sat(values) if values == vec![json!(42)]));
    }

    #[test]
    #[ignore = "requires Z3"]
    fn retries_only_unproved_parts_and_preserves_the_model() {
        let directory = tempfile::tempdir().unwrap();
        let cache = ReceiptCache {
            directory: directory.path().into(),
            scope: "partial".into(),
            semantics: Value::Null,
        };
        let job = json!({"kind":"body_conformance"});
        let key = cache.key(&job).unwrap();
        let evidence = PremiseEvidence {
            bodies: &VerifiedBodies::new(),
            public_bodies: &VerifiedBodies::new(),
            refinements: &VerifiedRefinements::new(),
            allow_public_contracts: false,
        };
        let body = Body::new(&job, &evidence);
        let mut solver = Solver::spawn().unwrap();
        let workers = Workers::new();
        let mut formula = Formula::default();
        let mut memo = LocalUnsat::default();
        let mut prover = Prover::new(&mut formula, &body, &job, &mut solver, &workers,
            true, Some((&cache, &key)), &mut memo).unwrap();
        let queries = std::array::from_fn(|i| format!(
            "(declare-const x (_ BitVec 8)) (assert (= x (_ bv{i} 8))) (assert (= x #x02))"
        ));
        for expected in [4, 1] {
            let stats = super::super::cache_stats::Scope::start();
            let outcome = prover.check_parts(&queries, &["x"]).unwrap();
            assert!(matches!(outcome, Outcome::Sat(model) if model == vec![json!("#x02")]));
            assert_eq!(stats.report(&Value::Null)["direct_z3_checks_started"], expected);
            assert!(cache.read(&key).is_none());
        }
    }

    #[test]
    #[ignore = "requires Z3"]
    fn extended_root_abstraction_uses_only_a_checked_implication() {
        let mut solver = Solver::spawn().unwrap();
        let mut formula = Formula::default();
        let x = formula.input(Kind("F80")).unwrap();
        let root = formula.predicate("sqrt", &[x]).unwrap();
        let equality = formula.equal(root.bits, x.bits);
        let lemma = formula.normal_root_query().unwrap();
        let query = formula.abstract_sqrt_query(&[equality]);
        assert!(!query.contains("(assert (=> (and (fp.isPositive"));
        assert!(matches!(solver.check_floating(&lemma, &[]).unwrap(), Outcome::Unsat(_)));
        formula.normal_root_proved = true;
        let query = formula.abstract_sqrt_query(&[equality]);
        assert!(query.contains("(assert (=> (and (fp.isPositive"));
        assert!(matches!(solver.check_floating(&query, &[]).unwrap(), Outcome::Sat(_)));
    }

    #[test]
    fn guard_receipts_require_the_exact_query_and_job() {
        let directory = tempfile::tempdir().unwrap();
        let cache = ReceiptCache {
            directory: directory.path().into(),
            scope: "trusted scope".into(),
            semantics: json!(["test-edition", "test-registry"]),
        };
        let job = cache.key(&json!({"kind":"body_conformance"})).unwrap();
        let query = "(declare-const x Bool) (assert x) (assert (not x))";
        let key = cache.guard_key(&job, query, true, false).unwrap();
        cache.save(&key, &json!({"status":"VERIFIED"}));

        assert_eq!(cache.read(&key), Some(json!({"status":"VERIFIED"})));
        assert!(cache.read(&job).is_none());
        for key in [
            cache.guard_key(&job, "(assert false)", true, false),
            cache.guard_key(&job, query, true, true),
            cache.guard_key(&job, query, false, false),
            cache.guard_key("different job", query, true, false),
        ] {
            assert!(cache.read(&key.unwrap()).is_none());
        }
    }
}
