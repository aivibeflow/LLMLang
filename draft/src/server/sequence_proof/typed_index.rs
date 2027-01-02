//! Source-attributed sequence VCs for immutable integer lookups. A query
//! describes possible failures. Generating it never supplies a verdict.
use super::{unsupported, Conditions, Path, Result, MAX_INDEX_TERM_BYTES};
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic as A, Comparison as C, ConversionMode, Expression as E,
    ScalarBody, ScalarCallableForm, ScalarCallableKind, ScalarType as T, Statement as S,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone)]
struct State {
    path: Path,
    locals: BTreeMap<u32, (T, String)>,
    reads: Vec<String>,
    origins: BTreeMap<u32, (Path, String)>,
}

#[derive(Default)]
struct Generator {
    vcs: Conditions,
    sentinel: Option<i128>,
    sites: Vec<Value>,
    observations: std::collections::BTreeSet<String>,
}

fn integer(n: i128) -> String {
    if n < 0 {
        format!("(- 0 {})", n.unsigned_abs())
    } else {
        n.to_string()
    }
}

fn fits(ty: T, term: &str) -> Result<String> {
    let (min, max) = ty.integer_bounds().ok_or_else(unsupported)?;
    Ok(format!(
        "(and (<= {} {term}) (<= {term} {max}))",
        integer(min)
    ))
}

const VALID: &str = "(and (<= 0 request) (< request len))";

/// Trace transparent copies and proof conversions to the point where
/// the final numeric slot was computed. A later guard cannot justify it.
fn origin<'a>(expr: &E, state: &'a State) -> Option<&'a (Path, String)> {
    match expr {
        E::Binding { id } => state.origins.get(id),
        E::IntegerConversion {
            mode: ConversionMode::Proof,
            operand,
            ..
        } => origin(operand, state),
        _ => None,
    }
}

impl Generator {
    fn require(&mut self, state: &State, site: &str, kind: &str, claim: String) {
        self.vcs.require(&state.path, &claim);
        self.sites.push(json!({"path":site,"kind":kind}));
    }

    // The canonical checker has already established operand types, lexical
    // scope and evaluation order. Only exact proof conversions preserve
    // the mathematical value. Never use a later guard to justify a cast.
    fn expr(&mut self, e: &E, state: &mut State, at: &str) -> Result<(T, String)> {
        self.vcs.step()?;
        let term = match e {
            E::Binding { id } => state.locals.get(id).cloned().ok_or_else(unsupported)?,
            E::I64 { value } => (T::I64, integer(i128::from(*value))),
            E::Integer { ty, value } => (*ty, integer(value.parse().map_err(|_| unsupported())?)),
            E::SliceLen { operand } if matches!(**operand, E::Binding { id: 0 }) => {
                (T::Usize, "len".into())
            }
            E::IntegerConversion {
                mode: ConversionMode::Proof,
                target,
                operand,
                ..
            } => {
                let (_, value) = self.expr(operand, state, &format!("{at}/operand"))?;
                self.require(state, at, "conversion", fits(*target, &value)?);
                (*target, value)
            }
            E::CheckedArithmetic {
                operator,
                left,
                right,
            } => {
                let (ty, a) = self.expr(left, state, &format!("{at}/left"))?;
                let (_, b) = self.expr(right, state, &format!("{at}/right"))?;
                let op = match operator {
                    A::Add => "+",
                    A::Subtract => "-",
                    A::Multiply => "*",
                    _ => return Err(unsupported()),
                };
                let v = format!("({op} {a} {b})");
                self.require(state, at, "evaluation", fits(ty, &v)?);
                (ty, v)
            }
            E::Compare {
                operator,
                left,
                right,
            } => {
                let (_, a) = self.expr(left, state, &format!("{at}/left"))?;
                let (_, b) = self.expr(right, state, &format!("{at}/right"))?;
                let op = match operator {
                    C::Equal => "=",
                    C::NotEqual => "distinct",
                    C::Less => "<",
                    C::LessOrEqual => "<=",
                    C::Greater => ">",
                    C::GreaterOrEqual => ">=",
                };
                (T::Bool, format!("({op} {a} {b})"))
            }
            E::LogicalAnd { left, right } | E::LogicalOr { left, right } => {
                let and = matches!(e, E::LogicalAnd { .. });
                let (_, a) = self.expr(left, state, &format!("{at}/left"))?;
                state
                    .path
                    .assumptions
                    .push(if and { a.clone() } else { format!("(not {a})") });
                let (_, b) = self.expr(right, state, &format!("{at}/right"))?;
                state.path.assumptions.pop();
                let op = if and { "and" } else { "or" };
                (T::Bool, format!("({op} {a} {b})"))
            }
            E::Index { base, index } if matches!(**base, E::Binding { id: 0 }) => {
                let (_, k) = self.expr(index, state, &format!("{at}/index"))?;
                if let Some((path, site)) = origin(index, state) {
                    let mut computed = path.clone();
                    if self.sentinel.is_some() {
                        computed.assumptions.push(VALID.into());
                    }
                    self.vcs
                        .require(&computed, &format!("(and (<= 0 {k}) (< {k} len))"));
                    self.sites
                        .push(json!({"path":site,"kind":"pre_redirect","load":at}));
                }
                self.require(
                    state,
                    at,
                    "pre_load",
                    format!("(and (<= 0 {k}) (< {k} len))"),
                );
                self.require(state, at, "selection", format!("(= {k} request)"));
                // Record the actual path of the load, including short circuiting.
                state
                    .reads
                    .push(format!("(and true {})", state.path.assumptions.join(" ")));
                // A total integer function extends the immutable slice. Only
                // observed terms need byte ranges. No range on k is assumed.
                let byte = format!("(at0 {k})");
                self.observations.insert(fits(T::U8, &byte)?);
                (T::U8, byte)
            }
            _ => return Err(unsupported()),
        };
        if term.1.len() > MAX_INDEX_TERM_BYTES {
            return Err(unsupported());
        }
        Ok(term)
    }

    fn block(
        &mut self,
        statements: &[S],
        mut live: Vec<State>,
        prefix: &str,
        expected: &str,
    ) -> Result<Vec<State>> {
        for (i, stmt) in statements.iter().enumerate() {
            let at = format!("{prefix}/{i}");
            let mut next = vec![];
            for mut state in live {
                self.vcs.step()?;
                match stmt {
                    S::Let {
                        id, initializer, ..
                    } => {
                        let local =
                            self.expr(initializer, &mut state, &format!("{at}/initializer"))?;
                        let site = origin(initializer, &state)
                            .cloned()
                            .unwrap_or_else(|| (state.path.clone(), format!("{at}/initializer")));
                        state.origins.insert(*id, site);
                        state.locals.insert(*id, local);
                        next.push(state);
                    }
                    S::If {
                        condition,
                        then_branch,
                        else_branch,
                    } => {
                        let (_, c) =
                            self.expr(condition, &mut state, &format!("{at}/condition"))?;
                        let mut yes = state.clone();
                        yes.path.assumptions.push(c.clone());
                        state.path.assumptions.push(format!("(not {c})"));
                        next.extend(self.block(
                            then_branch,
                            vec![yes],
                            &format!("{at}/then_branch"),
                            expected,
                        )?);
                        next.extend(self.block(
                            else_branch,
                            vec![state],
                            &format!("{at}/else_branch"),
                            expected,
                        )?);
                    }
                    S::Return { value } => {
                        let (_, result) = self.expr(value, &mut state, &format!("{at}/value"))?;
                        if let Some(sentinel) = self.sentinel {
                            // Exactly one read when valid and none on rejected inputs.
                            // Each read carries its own short-circuit execution path.
                            let mut invalid = state.clone();
                            invalid.path.assumptions.push(format!("(not {VALID})"));
                            self.require(
                                &invalid,
                                &at,
                                "rejection",
                                format!("(= {result} {})", integer(sentinel)),
                            );
                            self.require(
                                &invalid,
                                &at,
                                "no_load",
                                format!("(not (or false {}))", state.reads.join(" ")),
                            );
                            state.path.assumptions.push(VALID.into());
                            for (i, read) in state.reads.iter().enumerate().skip(1) {
                                self.vcs.step()?;
                                self.require(
                                    &state,
                                    &at,
                                    "unique_load",
                                    format!(
                                        "(not (and {read} (or {})))",
                                        state.reads[..i].join(" ")
                                    ),
                                );
                            }
                        }
                        self.require(
                            &state,
                            &at,
                            "loaded",
                            format!("(or false {})", state.reads.join(" ")),
                        );
                        self.require(&state, &at, "result", format!("(= {result} {expected})"));
                    }
                    _ => return Err(unsupported()),
                }
            }
            live = next;
        }
        Ok(live)
    }
}

/// A lookup on its valid-request domain. The caller owns the resolved
/// contract, including any length restriction and the typed result expression.
pub(crate) fn generate(body: &ScalarBody, cap: Option<u64>, expected: &E) -> Result<Value> {
    generate_lookup(body, Goal::Conditional { cap, expected })
}

enum Goal<'a> {
    Conditional { cap: Option<u64>, expected: &'a E },
    Guarded { sentinel: i128 },
}

fn derive_lookup(body: &ScalarBody, goal: Goal<'_>) -> Result<Generator> {
    body.validate().map_err(crate::validation)?;
    let [BodyType::Sequence {
        element,
        role: BorrowRole::Shared,
    }, input] = body.parameters.as_slice()
    else {
        return Err(unsupported());
    };
    let ty = input.integer_scalar().ok_or_else(unsupported)?;
    if **element != BodyType::Scalar(T::U8)
        || body.callable_form != ScalarCallableForm::Ordinary
        || body.callable_kind != ScalarCallableKind::Synchronous
        || body.result.integer_scalar().is_none()
    {
        return Err(unsupported());
    }

    let mut state = State {
        path: Path {
            cursor: "request".into(),
            calls: String::new(),
            indices: String::new(),
            assumptions: vec![fits(ty, "request")?, fits(T::Usize, "len")?],
        },
        locals: BTreeMap::from([(1, (ty, "request".into()))]),
        reads: vec![],
        origins: BTreeMap::new(),
    };
    let mut g = Generator::default();
    let expected = match goal {
        Goal::Conditional { cap, expected } => {
            let mut spec = body.clone();
            spec.statements = vec![S::Return {
                value: expected.clone(),
            }];
            spec.validate().map_err(crate::validation)?;
            state.path.assumptions.push(VALID.into());
            if let Some(cap) = cap {
                state.path.assumptions.push(format!("(<= len {cap})"));
            }
            g.expr(expected, &mut state.clone(), "/ensures/result")?.1
        }
        Goal::Guarded { sentinel: invalid } => {
            g.sentinel = Some(invalid);
            let result = body.result.integer_scalar().ok_or_else(unsupported)?;
            if invalid >= 0 || !result.integer_contains(invalid) || !result.integer_contains(255) {
                return Err(unsupported());
            }
            // No entry guard. Even the first conversion must be justified by
            // actual control flow on the full input type domain.
            "(at0 request)".into()
        }
    };
    if !g
        .block(&body.statements, vec![state], "/body/statements", &expected)?
        .is_empty()
    {
        return Err(unsupported());
    }
    Ok(g)
}

/// Finite evaluation needs validated source sites, even when expanding the
/// symbolic terms into a solver wire would exceed its separate byte budget.
pub(crate) fn conditional_sites(body: &ScalarBody, cap: u64, expected: &E) -> Result<Vec<Value>> {
    Ok(derive_lookup(body, Goal::Conditional { cap: Some(cap), expected })?.sites)
}

fn generate_lookup(body: &ScalarBody, goal: Goal<'_>) -> Result<Value> {
    let g = derive_lookup(body, goal)?;
    let query = format!(
        "(declare-const len Int)\n(declare-const request Int)\n(declare-fun at0 (Int) Int)\n(assert (and true {} (or {})))\n",
        g.observations.into_iter().collect::<Vec<_>>().join(" "),
        g.vcs.failed_claims.join("\n"),
    );
    if query.len() > 16_384 {
        return Err(unsupported());
    }
    Ok(
        json!({"admitting":false,"body_hash":body.body_hash().map_err(crate::validation)?,
        "obligations":g.sites, "query":query}),
    )
}

/// Independently certify a total sentinel lookup on an immutable byte
/// slice. The caller supplies the exact empty-contract subject. Nothing
/// here grants public refinement or changes modular assumptions.
pub(crate) fn checked_guarded(body: &ScalarBody, sentinel: i128, subject: &Value) -> Result<Value> {
    use crate::{proof_receipts::digest, sequence_certificates};
    let report = generate_lookup(body, Goal::Guarded { sentinel })?;
    let key =
        digest(json!(["guarded-lookup/v1", subject, sentinel, report])).ok_or_else(unsupported)?;
    let mut evidence = json!({});
    sequence_certificates::record(
        report["query"].as_str().ok_or_else(unsupported)?,
        &key,
        &mut evidence,
        false,
    );
    if evidence.get("checked_certificate").is_none() {
        return Err(unsupported());
    }
    Ok(json!({"sentinel":sentinel,"vc":report,"evidence":evidence}))
}

/// Report a conditional lookup query separately from any admission evidence.
/// Only a direct upper bound on this input may narrow the lookup domain.
/// Other preconditions remain visible in the subject but are not assumed.
pub(crate) fn diagnostic(
    package: &crate::Package,
    hash: &str,
    role: &Value,
    rules: &[&Value],
    catalog: Option<&crate::native::Catalog>,
) -> Option<Value> {
    use crate::{callable_source, native, proof_receipts::digest};
    let function = package.tables["functions"].get(hash)?;
    let version = &package.manifest.language_version;
    if version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || role["kind"] != "body_conformance"
        || role["contract_hash"] != function["provided_contract_hash"]
        || llmlang_spg::is_c_import(function)
        || !native::slice_len_is_intrinsic(version, catalog?)
        || rules
            .iter()
            .any(|r| r["contract_hash"] != role["contract_hash"] || !r["check_boundary"].is_null())
    {
        return None;
    }
    let source = function["canonical_body"].as_str()?;
    let signature = package.function_signature(function).ok()?;
    let [slice, index] = signature.typed["parameters"].as_array()?.as_slice() else {
        return None;
    };
    if source.len() > super::MAX_SOURCE_BYTES
        || slice["type"] != "ByteSlice"
        || !matches!(index["type"].as_str()?, "I32" | "I64")
    {
        return None;
    }
    let mut ensures = rules.iter().filter(|r| r["kind"] == "ensures");
    let rule = ensures.next()?;
    let predicate = rule["predicate"].as_str()?;
    if ensures.next().is_some() || predicate.len() > super::MAX_SOURCE_BYTES {
        return None;
    }
    let cap = rules
        .iter()
        .filter(|r| r["kind"] == "requires")
        .filter_map(|r| {
            let text = r["predicate"].as_str()?;
            if text.len() > super::MAX_SOURCE_BYTES {
                return None;
            }
            crate::bounded_index::domain::length_limit(
                &crate::bounded_index::domain::parse(text)?, slice["name"].as_str()?,
            )
        })
        .min();
    let (body, result) =
        callable_source::project_lookup(package, catalog?, signature, source, predicate).ok()?;
    let mut report = generate(&body, cap, &result).ok()?;
    report["domain"] =
        json!({"valid_request":true, "maximum_length":cap, "requires_requested_load":true});
    report["rule_hash"] = rule["rule_hash"].clone();
    report["subject"] = json!(digest(json!([
        "typed-index-vc/1",
        package.manifest,
        hash,
        function,
        role,
        rules,
        native::SLICE_LEN,
        report
    ]))?);
    // Reuse the sequence checker only on the exact newly derived wire.
    // A certificate establishes this conditional query, never the entire
    // contract, its public refinement or the native lowering.
    let mut evidence = json!({});
    crate::sequence_certificates::record(
        report["query"].as_str()?,
        report["subject"].as_str()?,
        &mut evidence,
        false,
    );
    if evidence.get("checked_certificate").is_some() {
        report["conditional_evidence"] = evidence;
    }
    if let Some(samples) = cap.and_then(|cap| {
        crate::sequence_certificates::lookup::valid_requests(
            report["query"].as_str()?, cap, "len", "request", "at0",
        )
    }) {
        report["conditional_replay"] = json!({
            "checker":"finite-valid-requests/1", "subject":report["subject"],
            "valuations":samples, "admitting":false,
        });
    }
    Some(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::named_function_text::signed_read_body;

    fn expected_byte() -> E {
        let convert = |source, target, operand| E::IntegerConversion {
            source,
            target,
            mode: ConversionMode::Proof,
            operand: Box::new(operand),
        };
        convert(
            T::U8,
            T::I32,
            E::Index {
                base: Box::new(E::Binding { id: 0 }),
                index: Box::new(convert(T::I32, T::Usize, E::Binding { id: 1 })),
            },
        )
    }

    #[test]
    fn total_reader_covers_both_rejections_and_early_computation() {
        let mut body = signed_read_body();
        let proof = checked_guarded(&body, -1, &json!("typed source")).unwrap();
        let sites = proof["vc"]["obligations"].as_array().unwrap();
        assert!(sites.contains(&json!({"kind":"pre_redirect",
            "path":"/body/statements/1/initializer","load":"/body/statements/3/value/operand"})));
        let changed = checked_guarded(&body, -1, &json!("changed subject")).unwrap();
        assert_ne!(proof["evidence"], changed["evidence"]);
        assert!(checked_guarded(&body, -2, &json!("typed source")).is_err());
        // Hoisting the conversion preserves the successful return but
        // leaves the negative request without a dominating sign test.
        body.statements.swap(0, 1);
        body.validate().unwrap();
        assert!(checked_guarded(&body, -1, &json!("typed source")).is_err());
    }

    #[test]
    #[ignore = "requires Z3"]
    fn full_domain_counterexamples() {
        use crate::z3_solver::{Outcome, Solver};
        use std::time::{Duration, Instant};
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |body: &ScalarBody| {
            let vc = generate_lookup(body, Goal::Guarded { sentinel: -1 }).unwrap();
            solver
                .check(
                    vc["query"].as_str().unwrap(),
                    &[],
                    false,
                    Instant::now() + Duration::from_secs(5),
                )
                .unwrap()
        };
        let mut body = signed_read_body();
        assert!(matches!(solve(&body), Outcome::Unsat(_)));
        body.statements.swap(0, 1);
        assert!(matches!(solve(&body), Outcome::Sat(_)));
        body.statements.swap(0, 1);
        let S::If {
            condition: E::Compare { operator, .. },
            ..
        } = &mut body.statements[2]
        else {
            panic!()
        };
        *operator = C::Greater;
        assert!(matches!(solve(&body), Outcome::Sat(_)));
        assert!(checked_guarded(&body, -1, &json!("changed guard")).is_err());
    }

    #[test]
    fn checked_reader_sites_and_modes() {
        let mut body = signed_read_body();
        let report = generate(&body, None, &expected_byte()).unwrap();
        assert_eq!(report["admitting"], false);
        let sites = report["obligations"].as_array().unwrap();
        assert!(
            sites.contains(&json!({"path":"/body/statements/1/initializer","kind":"conversion"}))
        );
        assert!(
            sites.contains(&json!({"path":"/body/statements/3/value/operand","kind":"pre_load"}))
        );
        assert_eq!(sites.iter().filter(|s| s["kind"] == "result").count(), 3);
        let S::Let {
            initializer: E::IntegerConversion { mode, .. },
            ..
        } = &mut body.statements[1]
        else {
            panic!()
        };
        *mode = ConversionMode::Disable;
        assert!(generate(&body, None, &expected_byte()).is_err());
    }

    #[test]
    fn replay_is_bound_to_the_conditional_query() {
        use crate::{
            proof_receipts::digest,
            sequence_certificates::{record, replay, FRAGMENTS},
        };
        let report = generate(&signed_read_body(), None, &expected_byte()).unwrap();
        let wire = report["query"].as_str().unwrap();
        let key = digest(report.clone()).unwrap();
        let mut evidence = json!({});
        record(wire, &key, &mut evidence, false);
        let certificate = serde_json::from_value(evidence["checked_certificate"].clone()).unwrap();
        let fragments = evidence["checked_certificate"]["format"] == FRAGMENTS;
        assert!(replay(wire, &key, &certificate, fragments, &mut json!({})));
        let changed = digest(json!([report, "different context"])).unwrap();
        assert!(!replay(
            wire,
            &changed,
            &certificate,
            fragments,
            &mut json!({})
        ));
        assert!(!replay(
            "(assert true)",
            &key,
            &certificate,
            fragments,
            &mut json!({})
        ));
    }

    #[test]
    #[ignore = "requires Z3"]
    fn compare_maintained_reader_and_changed_load() {
        use crate::z3_solver::{Outcome, Solver};
        use std::time::{Duration, Instant};
        let mut solver = Solver::spawn().unwrap();
        let mut check = |body: &ScalarBody| {
            let report = generate(body, None, &expected_byte()).unwrap();
            solver
                .check(
                    report["query"].as_str().unwrap(),
                    &[],
                    false,
                    Instant::now() + Duration::from_secs(5),
                )
                .unwrap()
        };
        let mut body = signed_read_body();
        assert!(matches!(check(&body), Outcome::Unsat(_)));
        let S::Return {
            value: E::IntegerConversion { operand, .. },
        } = &mut body.statements[3]
        else {
            panic!()
        };
        let E::Index { index, .. } = operand.as_mut() else {
            panic!()
        };
        **index = E::Integer {
            ty: T::Usize,
            value: "0".into(),
        };
        assert!(matches!(check(&body), Outcome::Sat(_)));
    }
}
