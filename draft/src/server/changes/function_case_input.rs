//! Validate concrete examples separately from ordinary predicate clauses.
//! A contract has no signature of its own. Resolve types anew at each use.

use super::{invalid, Package, Result, Value};
use crate::scalar_backend;
use llmlang_spg::canonical_ast::BodyType;
use llmlang_spg::named_function_text::parametric_sum::concrete_header;
use serde_json::json;

pub(super) fn case_rules<'a>(package: &'a Package, contract: &str) -> Option<Vec<&'a Value>> {
    let prefix = format!("{contract}:");
    let rows = package.tables["contract_rules"]
        .range(prefix.clone()..)
        .take_while(|(key, _)| key.starts_with(&prefix))
        .map(|(_, row)| row);
    rows.clone()
        .any(|rule| rule["kind"] == "function_case")
        .then(|| rows.collect())
}

pub(super) fn check_set(package: &Package, rules: &[&Value]) -> Result<()> {
    if !package.is_unified_profile()
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(invalid(
            "function_case requires the unified callable effects profile",
        ));
    }
    llmlang_spg::validate_function_cases(rules).map_err(crate::validation)
}

/// A shared prototype declares no ABI. Its concrete uses are checked
/// when stamping each binding and resolving a retained package call.
pub(super) fn check_prototype(
    package: &Package,
    contract: &str,
    signature: impl FnOnce() -> Result<llmlang_spg::FunctionSignature>,
) -> Result<()> {
    if let Some(rules) = case_rules(package, contract) {
        let prototype = signature()?;
        if llmlang_spg::signature_bindings::names(&prototype)
            .map_err(crate::validation)?
            .is_empty()
        {
            return check_literals(package, prototype, &rules);
        }
        let parameters = prototype.typed["parameters"]
            .as_array()
            .ok_or_else(|| invalid("missing function_case parameters"))?;
        for rule in rules.iter().filter(|rule| rule["kind"] == "function_case") {
            arguments(&rule["predicate"], parameters.len())?;
        }
    }
    Ok(())
}

/// The graph has checked the implementation signature against exactly
/// the selected structure bindings for this public interface and target.
pub(crate) fn check_bound_cases(
    package: &Package,
    graph: &llmlang_spg::Graph,
    manifest: &llmlang_spg::selected_manifest::SelectedManifest,
) -> Result<()> {
    for binding in &manifest.bindings {
        let interface = super::row(package, super::Table::Interfaces, &binding.interface_hash)?;
        let prototype = super::string(interface, "function_signature_hash")?;
        if graph.signature_structure_names(prototype).next().is_some() {
            let public = super::string(interface, "public_contract_hash")?;
            check_use(package, public, || {
                let function = super::row(package, super::Table::Functions, &binding.impl_hash)?;
                package.function_signature(function).map_err(crate::validation)
            })?;
        }
    }
    Ok(())
}

pub(crate) fn check_use(
    package: &Package,
    contract: &str,
    signature: impl FnOnce() -> Result<llmlang_spg::FunctionSignature>,
) -> Result<()> {
    if let Some(rules) = case_rules(package, contract) {
        return check_literals(package, signature()?, &rules);
    }
    Ok(())
}

fn check_literals(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    rules: &[&Value],
) -> Result<()> {
    if crate::record_case::covers(&signature.typed) {
        return crate::record_case::validate(package, &signature.typed, rules)
            .map_err(|e| invalid(e.message));
    }
    if concrete_header(&signature.typed).is_some() {
        return validate_sum_cases(rules, &signature.typed);
    }
    let scalar = signature
        .into_unified_scalar()
        .map_err(|e| invalid(format!("function_case requires a scalar signature: {e}")))?;
    validate_function_cases(rules, &scalar.typed)
}

/// Imported rows bypass authoring. Check the actual interface or callee
/// prototype before any verifier-specific projection changes its result type.
pub(super) fn check_stored_uses(package: &Package) -> Result<()> {
    let check = |row: &Value, contract: &str| {
        check_use(package, contract, || {
            package.function_signature(row).map_err(crate::validation)
        })
    };
    for row in package.tables["functions"].values() {
        check(row, super::string(row, "provided_contract_hash")?)?;
    }
    for row in package.tables["interfaces"].values() {
        check_prototype(package, super::string(row, "public_contract_hash")?, || {
            package.function_signature(row).map_err(crate::validation)
        })?;
    }
    for edge in package.tables["verification_obligations"]
        .values()
        .filter(|row| row["kind"] == "call_compatibility")
    {
        let callee = super::string(edge, "callee_impl_hash")?;
        // External package calls have a retained interface above. Their
        // implementation is checked in the linked verification scope.
        if let Some(row) = package.tables["functions"].get(callee) {
            check(row, super::string(edge, "caller_required_contract_hash")?)?;
        }
    }
    Ok(())
}

pub(crate) fn literal(value: &Value, kind: &str, position: &str) -> Result<()> {
    let matches = match kind {
        "bool" => value.is_boolean(),
        _ => scalar_backend::integer_type(kind).is_some_and(|(low, high)| {
            value
                .as_i64()
                .map(i128::from)
                .or_else(|| value.as_u64().map(i128::from))
                .is_some_and(|n| (low..=high).contains(&n))
        }),
    };
    if !matches {
        return Err(invalid(format!(
            "function_case {position} must match a Boolean or fixed-width integer type, got {value} for {kind}"
        )));
    }
    Ok(())
}

fn arguments(case: &Value, arity: usize) -> Result<&[Value]> {
    let args = case["args"]
        .as_array()
        .ok_or_else(|| invalid("missing function_case args"))?;
    if args.len() != arity {
        return Err(invalid(format!(
            "function_case expected {} arguments, got {}",
            arity,
            args.len()
        )));
    }
    Ok(args)
}

pub(crate) fn validate_function_cases(rules: &[&Value], scalar: &Value) -> Result<()> {
    if !rules.iter().any(|rule| rule["kind"] == "function_case") {
        return Ok(());
    }
    llmlang_spg::validate_function_cases(rules).map_err(crate::validation)?;
    let (parameters, result) = scalar_backend::signature(scalar)?;
    for rule in rules.iter().filter(|rule| rule["kind"] == "function_case") {
        let case = &rule["predicate"];
        let args = arguments(case, parameters.len())?;
        for (&(name, kind), value) in parameters.iter().zip(args) {
            literal(value, kind, name)?;
        }
        if let Some(value) = case["expect"].get("ok") {
            literal(value, result, "result")?;
        }
    }
    Ok(())
}

// Follow the concrete sum proof layout. Inactive slots receive a fixed,
// well-typed filler and cannot affect the selected payload comparison.
fn component(ty: &BodyType, value: Option<&Value>) -> Result<Value> {
    let name = ty.unified_annotation().map_err(crate::validation)?;
    let kind = llmlang_spg::named_function_text::nominal::scalar(&Value::String(name))
        .ok_or_else(|| invalid("function_case requires a scalar payload"))?;
    if let Some(v) = value {
        literal(v, kind, "payload")?;
        Ok(v.clone())
    } else if kind == "bool" {
        Ok(Value::Bool(false))
    } else {
        Ok(Value::from(0))
    }
}

// Traverse in the same preorder as proof::parameter. An absent input
// denotes an inactive subtree, distinct from the literal {"none":true}.
fn expand(ty: &BodyType, value: Option<&Value>, args: &mut Vec<Value>) -> Result<()> {
    match ty {
        BodyType::Scalar(_) => args.push(component(ty, value)?),
        BodyType::Option(item) => {
            let some = value.and_then(|v| v.get("some"));
            if value.is_some_and(|v| some.is_none() && v["none"] != true) {
                return Err(invalid("function_case expects some or none"));
            }
            args.push(json!(some.is_some()));
            expand(item, some, args)?;
        }
        BodyType::Result(ok, err) => {
            let positive = value.and_then(|v| v.get("ok"));
            let negative = value.and_then(|v| v.get("err"));
            if value.is_some() && positive.is_some() == negative.is_some() {
                return Err(invalid("function_case expects an ok or err constructor"));
            }
            args.push(json!(positive.is_some()));
            expand(ok, positive, args)?;
            expand(err, negative, args)?;
        }
        _ => return Err(invalid("unsupported function_case input type")),
    }
    Ok(())
}

pub(crate) fn sum_case(sig: &Value, case: &Value) -> Result<(Value, Vec<Value>)> {
    let header =
        concrete_header(sig).ok_or_else(|| invalid("expected concrete scalar sum signature"))?;
    let inputs = case["args"]
        .as_array()
        .filter(|args| args.len() == header.parameters.len())
        .ok_or_else(|| invalid("function_case source argument count mismatch"))?;
    let mut args = Vec::new();
    for (ty, arg) in header.parameters.iter().zip(inputs) {
        expand(ty, Some(arg), &mut args)?;
    }
    let expected = case["expect"]
        .get("ok")
        .ok_or_else(|| invalid("sum values use expect.ok, including a returned Err"))?;
    let mut extra = Vec::new();
    let value = if matches!(header.result, BodyType::Scalar(_)) {
        component(&header.result, Some(expected))?
    } else {
        expand(&header.result, Some(expected), &mut extra)?;
        // The private equality projection returns a Boolean.
        Value::Bool(true)
    };
    Ok((json!({"args":args,"expect":{"ok":value}}), extra))
}

pub(crate) fn validate_sum_cases(rules: &[&Value], sig: &Value) -> Result<()> {
    llmlang_spg::validate_function_cases(rules).map_err(crate::validation)?;
    for rule in rules.iter().filter(|r| r["kind"] == "function_case") {
        sum_case(sig, &rule["predicate"])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_function_case_expands_both_branches_in_declaration_order() {
        let ty = "Result<Option<U8>,Result<Bool,I32>>";
        let sig = json!({"parameters":[{"name":"item","type":ty}],"result":ty});
        let predicate = json!({"args":[{"ok":{"none":true}}],"expect":{"ok":{"err":{"err":-7}}}});
        let (input, expected) = sum_case(&sig, &predicate).unwrap();
        assert_eq!(input["args"], json!([true,false,0,false,false,0]));
        assert_eq!(Value::Array(expected), json!([false,false,0,false,false,-7]));
        for wrong in [
            json!({"ok":{"some":256}}),
            json!({"err":{"ok":1}}),
            json!({"err":{"err":2147483648_u64}}),
            json!({"err":{"some":false}}),
            json!({"ok":true}),
        ] {
            let mut bad = predicate.clone();
            bad["args"][0] = wrong.clone();
            assert!(sum_case(&sig, &bad).is_err());
            let mut bad = predicate.clone();
            bad["expect"]["ok"] = wrong;
            assert!(sum_case(&sig, &bad).is_err());
        }
    }

    #[test]
    fn function_case_literals_are_exact_and_scoped_to_each_signature() {
        let scalar = json!({"params":[["x","i64"],["enabled","bool"]],"result":"u64"});
        let case = json!({"kind":"function_case","predicate":{
            "args":[i64::MIN,true],"expect":{"ok":u64::MAX}
        }});
        validate_function_cases(&[&case], &scalar).unwrap();
        for args in [
            json!([]),
            json!([0]),
            json!([u64::MAX, false]),
            json!([1.0, true]),
            json!([0, 1]),
        ] {
            let mut invalid = case.clone();
            invalid["predicate"]["args"] = args;
            assert!(validate_function_cases(&[&invalid], &scalar).is_err());
        }
        let mut changed = scalar.clone();
        changed["result"] = json!("usize");
        validate_function_cases(&[&case], &changed).unwrap();
        for result in ["uword", "bool", "i64", "u32"] {
            changed["result"] = json!(result);
            assert!(validate_function_cases(&[&case], &changed).is_err());
        }
        let fail = json!({"kind":"function_case","predicate":{"args":[],"expect":{"error":"E"}}});
        let declaration = json!({"kind":"error_declaration","error_label":"E"});
        validate_function_cases(
            &[&fail, &declaration],
            &json!({"params":[],"result":"bool"}),
        )
        .unwrap();
    }
}
