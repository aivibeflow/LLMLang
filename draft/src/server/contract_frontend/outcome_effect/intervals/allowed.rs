use super::*;
use crate::{contract_frontend, scalar_backend};

// Input is the complete set of ordinary value rules of a declaration.
// Specialized postconditions cannot be silently discarded as opaque facts.
#[derive(Debug, PartialEq)]
struct Queries {
    entry: String,     // SAT
    missing: String,   // UNSAT: P and no allowed outcome
    violation: String, // UNSAT: P and some allowed outcome violates effects
}

fn obligations(signature: &FunctionSignature, rules: &[&Value], blocks: &[Block]) -> Check<Queries> {
    let (scope, mut domain) = inputs(signature)?;
    if rules.iter().any(|r| {
        !matches!(
            r["kind"].as_str(),
            Some("requires" | "ensures" | "error_guard" | "error_declaration")
        )
    }) {
        return Err(Unsupported);
    }
    // Only scalar names can occur in ordinary scalar clauses. Keep all
    // slice bindings in the effect scope, never reinterpret one as an Int.
    let mut scalar = signature.clone();
    scalar.typed["parameters"]
        .as_array_mut()
        .ok_or(Invalid)?
        .retain(|p| p["name"].as_str().is_some_and(|n| scope.entries.scalar(n).is_some()));
    let scalar = scalar.unified_scalar_contract_types().map_err(|_| Unsupported)?;
    let (params, result) = scalar_backend::signature(&scalar).map_err(|_| Unsupported)?;
    let raw = scalar_backend::clauses(rules, &params, result).map_err(|_| Invalid)?;
    // Use the compiler's typed terms before JSON serialization. Entry and
    // error predicates never receive a result symbol.
    let entry_declarations = domain.declarations.clone();
    let (sort, range) = domain.declare(
        "result",
        signature.typed["result"].as_str().ok_or(Unsupported)?,
        &scope,
    )?;
    let result = domain.values.get("result").ok_or(Unsupported)?;
    let conjunction = |data: &Value, symbols: &Bindings, kind: &str| -> Check<String> {
        let terms = contract_frontend::clauses(data, symbols, kind).map_err(|_| Unsupported)?;
        let smt = terms.iter().map(|t| domain.term(t)).collect::<Check<Vec<_>>>()?;
        Ok(format!("(and true {})", smt.join(" ")))
    };
    let pre = conjunction(&raw["requires"], &scope.entries, "requires")?;
    let mut value_symbols = scope.entries.clone();
    value_symbols.bind_result(scope.result.ok_or(Unsupported)?);
    let post = conjunction(&raw["ensures"], &value_symbols, "ensures")?;
    let mut allowed = BTreeMap::from([(None, post.clone())]);
    // This quantifier is only for existence. Effect checks below use a
    // free typed result and therefore range over *every* allowed result.
    let mut possible = vec![format!("(exists (({result} {sort})) (and {range} {post}))")];
    for (label, guards) in raw["errors"].as_object().ok_or(Invalid)? {
        if !valid_identifier(label) {
            return Err(Invalid);
        }
        let guard = conjunction(guards, &scope.entries, "error")?;
        possible.push(guard.clone());
        allowed.insert(Some(label.as_str()), guard);
    }
    let mut groups = BTreeMap::new();
    for Block(outcome, guard, effects) in blocks {
        let label = match outcome {
            Success => None,
            Error(name) => Some(*name),
        };
        if !allowed.contains_key(&label) {
            return Err(Invalid);
        }
        groups
            .entry(label)
            .or_insert_with(Vec::new)
            .push(Block(*outcome, guard, effects));
    }
    let mut violations = Vec::new();
    for (label, relation) in allowed {
        let cases = groups.get(&label).ok_or(Invalid)?;
        let violation = failures(&scope, &domain, label.is_none(), cases)?;
        violations.push(format!("(and {relation} {violation})"));
    }
    Ok(Queries {
        entry: format!("{entry_declarations}(assert {pre})"),
        missing: format!(
            "{entry_declarations}(assert (and {pre} (not (or {}))))",
            possible.join(" ")
        ),
        violation: format!(
            "{}(declare-const witness Int)\n(assert (and {pre} (or {})))",
            domain.declarations,
            violations.join(" ")
        ),
    })
}

fn sat(solver: &mut Solver, q: &str) -> bool {
    match solver
        .check_record_result(q, &[], Instant::now() + Duration::from_secs(5))
        .unwrap()
    {
        Answer::Sat(_) => true,
        Answer::Unsat(_) => false,
        Answer::Unknown(reason) => panic!("unresolved contract query: {reason}"),
    }
}

fn violates(solver: &mut Solver, q: Queries) -> bool {
    assert!(sat(solver, &q.entry));
    assert!(!sat(solver, &q.missing));
    sat(solver, &q.violation)
}

#[test]
fn loaded_scalar_interfaces_restrict_values_and_independent_errors() {
    let mut solver = Solver::spawn().unwrap();
    let (p, key, implementation) = crate::tests::calculator_add();
    let api = &p.tables["interfaces"][&key];
    let sig = p.function_signature(api).unwrap();
    let rules_for = |contract: &Value| {
        p.tables["contract_rules"]
            .values()
            .filter(|rule| rule["contract_hash"] == *contract)
            .collect::<Vec<_>>()
    };
    let public = rules_for(&api["public_contract_hash"]);
    let rules = rules_for(&p.tables["functions"][&implementation]["provided_contract_hash"]);
    let ok = "result == left + right";
    let gap = "result == left + right and result != 0";
    let mut cases = [
        Block(Success, ok, &[]),
        Block(
            Error("ArithmeticOverflow"),
            "left + right < -9223372036854775808 or left + right > 9223372036854775807",
            &[],
        ),
    ];
    // Recheck the loaded public pin and its membership with the unchanged inspector.
    assert!(matches!(
        inspect(&p, &key, &cases),
        Ok(Inspection::Unsupported { .. })
    ));
    // A function case is a separate obligation. Do not silently discard it
    // when a scalar-only projection is requested for the public contract.
    assert!(public.iter().any(|rule| rule["kind"] == "function_case"));
    assert_eq!(obligations(&sig, &public, &cases), Err(Unsupported));
    assert!(counterexample(&mut solver, &sig, &cases[..1]));
    assert!(!violates(&mut solver, obligations(&sig, &rules, &cases).unwrap()));
    cases[0].1 = gap;
    assert!(violates(&mut solver, obligations(&sig, &rules, &cases).unwrap()));
    cases[0].1 = ok;
    cases[1].1 = "left + right > 9223372036854775807";
    assert!(violates(&mut solver, obligations(&sig, &rules, &cases).unwrap()));
    cases[1].1 = "result == 0";
    assert_eq!(obligations(&sig, &rules, &cases), Err(Invalid));
}

#[test]
fn scalar_projection_is_not_the_specialized_append_contract() {
    let (typed, append) = append_declaration();
    let sig = FunctionSignature { typed };
    let mut solver = Solver::spawn().unwrap();
    let writes = [Region(Writes, "dst", "0", "result")];
    let effects = [
        Block(Success, "prefix < len(dst)", &writes),
        Block(Success, "prefix >= len(dst)", &[]),
    ];
    assert_eq!(obligations(&sig, &[&append], &effects), Err(Unsupported));
    // A separate proposed scalar contract on that declaration. No change
    // to the existing predicate or assertion about the package body.
    let pre = json!({"kind":"requires","predicate":"prefix > 0"});
    let post = json!({"kind":"ensures","predicate":"result <= prefix + 1"});
    let rules = [&pre, &post];
    assert!(counterexample(&mut solver, &sig, &effects));
    assert!(!violates(
        &mut solver,
        obligations(&sig, &rules, &effects).unwrap()
    ));
    let narrower = [
        Block(Success, "0 < prefix and prefix < len(dst)", &writes),
        Block(Success, "prefix >= len(dst)", &[]),
    ];
    assert!(!violates(
        &mut solver,
        obligations(&sig, &rules, &narrower).unwrap()
    ));
    assert!(violates(
        &mut solver,
        obligations(&sig, &[&post], &narrower).unwrap()
    ));
    let bad = [Region(Writes, "dst", "0", "result+1")];
    let overrun = [
        Block(Success, "prefix < len(dst)", &bad),
        Block(Success, "prefix >= len(dst)", &[]),
    ];
    assert!(violates(
        &mut solver,
        obligations(&sig, &rules, &overrun).unwrap()
    ));
    let impossible = json!({"kind":"ensures","predicate":"result < 0"});
    let missing = obligations(&sig, &[&pre, &impossible], &effects).unwrap();
    assert!(sat(&mut solver, &missing.entry));
    assert!(sat(&mut solver, &missing.missing));
    let empty = json!({"kind":"requires","predicate":"prefix < 0"});
    assert!(!sat(
        &mut solver,
        &obligations(&sig, &[&empty], &effects).unwrap().entry
    ));
    let circular = json!({"kind":"requires","predicate":"result == 0"});
    assert_eq!(obligations(&sig, &[&circular], &effects), Err(Unsupported));
}

#[test]
fn unguarded_error_does_not_mask_a_permitted_value() {
    let (typed, _) = append_declaration();
    let sig = FunctionSignature { typed };
    let declared = json!({"kind":"error_declaration","error_label":"Failure"});
    let guard1 = json!({"kind":"error_guard","error_label":"Failure","predicate":"prefix > 0"});
    let guard2 = json!({"kind":"error_guard","error_label":"Failure","predicate":"byte == 0"});
    let mut solver = Solver::spawn().unwrap();
    let mut blocks = [
        Block(Success, "result != 0", &[]),
        Block(Error("Failure"), "True", &[]),
    ];
    assert!(violates(
        &mut solver,
        obligations(&sig, &[&declared], &blocks).unwrap()
    ));
    blocks[0].1 = "True";
    blocks[1].1 = "prefix > 0 and byte == 0";
    assert!(violates(
        &mut solver,
        obligations(&sig, &[&declared], &blocks).unwrap()
    ));
    let guarded = [&declared, &guard1, &guard2];
    assert!(!violates(
        &mut solver,
        obligations(&sig, &guarded, &blocks).unwrap()
    ));
    blocks[1].1 = "prefix > 1 and byte == 0";
    assert!(violates(
        &mut solver,
        obligations(&sig, &guarded, &blocks).unwrap()
    ));
    assert_eq!(obligations(&sig, &guarded, &blocks[..1]), Err(Invalid));
}
