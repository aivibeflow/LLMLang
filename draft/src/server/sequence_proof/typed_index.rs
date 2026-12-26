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
}

#[derive(Default)]
struct Generator {
    vcs: Conditions,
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

    // Validate the postcondition in the entry environment, never in the
    // implementation's local scope.
    let mut spec = body.clone();
    spec.statements = vec![S::Return {
        value: expected.clone(),
    }];
    spec.validate().map_err(crate::validation)?;
    let mut state = State {
        path: Path {
            cursor: "request".into(),
            calls: String::new(),
            indices: String::new(),
            assumptions: vec![
                fits(ty, "request")?,
                fits(T::Usize, "len")?,
                "(and (<= 0 request) (< request len))".into(),
            ],
        },
        locals: BTreeMap::from([(1, (ty, "request".into()))]),
        reads: vec![],
    };
    if let Some(cap) = cap {
        state.path.assumptions.push(format!("(<= len {cap})"));
    }
    let mut g = Generator::default();
    let (_, expected) = g.expr(expected, &mut state.clone(), "/ensures/result")?;
    if !g
        .block(&body.statements, vec![state], "/body/statements", &expected)?
        .is_empty()
    {
        return Err(unsupported());
    }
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
            let syn::Expr::Binary(b) = syn::parse_str(text).ok()? else {
                return None;
            };
            if !b.attrs.is_empty() || !matches!(b.op, syn::BinOp::Le(_)) {
                return None;
            }
            super::slice_length_operation(&b.left, slice["name"].as_str()?).ok()?;
            let syn::Expr::Lit(l) = *b.right else {
                return None;
            };
            let syn::Lit::Int(n) = l.lit else { return None };
            if !l.attrs.is_empty() || n.suffix() != "usize" {
                return None;
            }
            n.base10_parse::<u64>().ok()
        })
        .min();
    let body =
        callable_source::project_integer_verification(package, signature.clone(), source).ok()?;
    let result = callable_source::project_result_equality(package, signature, predicate).ok()?;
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
