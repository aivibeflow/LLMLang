use super::*;
use llmlang_spg::canonical_ast::{Expression, ScalarType};
use serde_json::json;

fn compile(body: impl FnOnce(&str) -> String) -> Result<(Package, String, String)> {
    let (mut package, interface, pin) = crate::tests::calculator_add();
    let signature = package.function_signature(&package.tables["interfaces"][&interface]).unwrap();
    let row = &package.tables["functions"][&pin];
    let contract = row["provided_contract_hash"].as_str().unwrap().to_owned();
    let scope = llmlang_spg::target_scope(row).unwrap();
    let (arch, os) = (scope.0.to_owned(), scope.1.to_owned());
    let source = row["named_text"]["text"].clone();
    let stage = |package: &mut Package, source: &_| {
        changes::put_unified_function(
            "0003-calculator",
            package,
            &signature,
            source,
            None,
            &contract,
            (&arch, &os),
        )
    };
    let add = stage(&mut package, &source)?;
    assert_eq!(add, pin);
    let call = format!(r#"call("{add}", "{contract}", "#);
    let caller = stage(&mut package, &json!(body(&call)))?;
    Ok((package, caller, add))
}

#[test]
fn repeated_sites_keep_arguments_and_share_the_existing_edge() -> Result<()> {
    let (package, caller, add) = compile(|call| {
        format!("{{ if left < right {{ return {call}left, right); }} return {call}right, left); }}")
    })?;
    let sites = project(&package, &caller)?;
    let [first, second] = sites.as_slice() else {
        panic!("expected two sites")
    };
    assert_eq!(
        first.occurrence.source,
        "/body/statements/0/then_branch/0/value"
    );
    assert_eq!(second.occurrence.source, "/body/statements/1/value");
    assert_eq!(
        first.occurrence.arguments,
        [Expression::Binding { id: 0 }, Expression::Binding { id: 1 }]
    );
    assert_eq!(
        second.occurrence.arguments,
        [Expression::Binding { id: 1 }, Expression::Binding { id: 0 }]
    );
    let (calls, _) = crate::obligations::from_ir(&package)?;
    assert_eq!(calls[&caller].len(), 1);
    let expected = crate::obligations::rows(&package, &calls)?;
    assert_eq!(first.obligation_hash, second.obligation_hash);
    assert!(expected.contains_key(&first.obligation_hash));
    let callee = &package.tables["functions"][&add];
    for site in sites {
        assert_eq!(site.caller_impl_hash, caller);
        assert_eq!(site.occurrence.reference.impl_hash, add);
        assert_eq!(site.occurrence.signature.parameters, [ScalarType::I64; 2]);
        assert_eq!(site.occurrence.signature.result, ScalarType::I64);
        assert_eq!(
            callee["function_signature_hash"],
            site.function_signature_hash
        );
        assert_eq!(
            callee["provided_contract_hash"],
            site.provided_contract_hash
        );
        assert_eq!(
            site.occurrence.reference.required_contract_hash,
            site.provided_contract_hash
        );
        let node = package.tables["functions"][&caller]["canonical_body"]
            .pointer(&site.occurrence.source)
            .unwrap();
        assert_eq!(node["arguments"], json!(site.occurrence.arguments));
    }
    Ok(())
}

#[test]
fn nested_site_precedes_parent_and_stale_selection_fails_closed() -> Result<()> {
    let (package, caller, add) =
        compile(|call| format!("{{ return {call}left, {call}left, right)); }}"))?;
    let sites = project(&package, &caller)?;
    let [inner, outer] = sites.as_slice() else {
        panic!("expected nested sites")
    };
    assert_eq!(
        inner.occurrence.source,
        format!("{}/arguments/1", outer.occurrence.source)
    );
    assert!(matches!(
        outer.occurrence.arguments[1],
        Expression::DirectCall { .. }
    ));
    for (table, key) in [
        ("functions", &add),
        ("function_signatures", &inner.function_signature_hash),
        ("contracts", &inner.provided_contract_hash),
    ] {
        let mut stale = package.clone();
        stale.tables.get_mut(table).unwrap().remove(key);
        assert!(project(&stale, &caller).is_err());
    }
    let mut stale = package;
    stale
        .tables
        .get_mut("functions")
        .unwrap()
        .get_mut(&caller)
        .unwrap()["named_text"]["text"] = json!("{ return left; }");
    assert!(project(&stale, &caller).is_err());
    assert!(compile(|call| format!("{{ return {call}left, true); }}")).is_err());
    Ok(())
}

#[test]
fn shared_callee_body_is_visited_once_and_requires_its_own_callee() -> Result<()> {
    let (mut package, middle, add) = compile(|call| format!("{{ return {call}left, right); }}"))?;
    let row = &package.tables["functions"][&middle];
    let signature = package.function_signature(row).unwrap();
    let contract = row["provided_contract_hash"].as_str().unwrap().to_owned();
    let call = format!(r#"call("{middle}", "{contract}", left, right)"#);
    let again = call.replace("left, right", "saved, right");
    let source = json!(format!("{{ let saved = {call}; return {again}; }}"));
    let root = changes::put_unified_function(
        "0003-calculator",
        &mut package,
        &signature,
        &source,
        None,
        &contract,
        ("x86_64", "linux"),
    )?;
    let sites = project(&package, &root)?;
    assert_eq!(sites.len(), 3);
    assert_eq!(
        sites
            .iter()
            .filter(|s| s.caller_impl_hash == middle)
            .count(),
        1
    );
    assert_eq!(sites[0].occurrence.source, "/body/statements/0/initializer");
    assert_eq!(sites[1].occurrence.source, "/body/statements/1/value");
    package.tables.get_mut("functions").unwrap().remove(&add);
    assert!(project(&package, &root).is_err());
    Ok(())
}

#[test]
fn missing_signature_table_is_a_typed_projection_error() -> Result<()> {
    let (mut package, caller, _) = compile(|call| format!("{{ return {call}left, right); }}"))?;
    package.tables.remove("function_signatures").unwrap();
    assert!(matches!(
        scalar_calls::project(&package, &caller),
        Err(llmlang_spg::Error::Invalid(message)) if message == "missing function_signatures table"
    ));
    Ok(())
}

// Rebuild the fixture through named replay and identity construction. A stale
// caller hash would mask the specific projection error under test.
fn named_fixture(
    package: &mut Package,
    original: &str,
    ir: serde_json::Value,
    direct: llmlang_spg::canonical_ast::ScalarCallCatalog,
    imports: llmlang_spg::canonical_ast::ScalarPackageCallCatalog,
) -> String {
    use llmlang_spg::{
        canonical_ast as ast, named_function_text::NamedFunctionText,
        semantic_identity::SemanticFunction,
    };
    let row = &package.tables["functions"][original];
    let signature = package.function_signature(row).unwrap();
    let function = SemanticFunction::from_row(original, row).unwrap();
    let body = ast::project_scalar_ir_with_references(
        &[
            ("left".into(), ScalarType::I64),
            ("right".into(), ScalarType::I64),
        ],
        ScalarType::I64,
        &ir,
        &direct,
        &imports,
        &Default::default(),
    )
    .unwrap();
    let ast = json!(ast::AstEnvelope {
        encoding_version: ast::AST_ENCODING_VERSION,
        body
    });
    let text = NamedFunctionText::from_ordinary_scalar(&ir, &signature, &ast)
        .unwrap()
        .unwrap();
    let rebuilt = SemanticFunction::from_projection(
        &function.function_signature_hash,
        ast,
        &function.provided_contract_hash,
        &function.arch,
        &function.os,
        Some(text),
    )
    .unwrap();
    package
        .tables
        .get_mut("functions")
        .unwrap()
        .insert(rebuilt.impl_hash.clone(), rebuilt.to_row().unwrap());
    rebuilt.impl_hash
}

#[test]
fn embedded_prototype_must_match_the_selected_callee() -> Result<()> {
    let (mut package, caller, add) = compile(|call| format!("{{ return {call}left, right); }}"))?;
    let mut occurrence = scalar_calls::project(&package, &caller).unwrap().remove(0);
    let contract = occurrence.reference.required_contract_hash;
    occurrence.signature.parameters[1] = ScalarType::Bool;
    let ir = json!([["return", {
        "callee_impl_hash": add, "required_contract_hash": contract,
        "arguments": [["var", "left"], ["bool", true]]
    }]]);
    let changed = named_fixture(
        &mut package,
        &caller,
        ir,
        [((add, contract), occurrence.signature)].into(),
        Default::default(),
    );
    let sites = scalar_calls::project(&package, &changed).unwrap();
    assert_eq!(
        sites[0].signature.parameters,
        [ScalarType::I64, ScalarType::Bool]
    );
    assert_eq!(
        project(&package, &changed).unwrap_err().message,
        "scalar call prototype differs from selected implementation"
    );
    Ok(())
}

#[test]
fn unsupported_call_in_false_branch_is_not_skipped() -> Result<()> {
    let (mut package, caller, _) = compile(|call| format!("{{ return {call}left, right); }}"))?;
    let site = scalar_calls::project(&package, &caller).unwrap().remove(0);
    // Use an identifier for the synthetic import. The calculator directory
    // contains hyphens and cannot be written as a named scalar path.
    let signature = package.tables["functions"][&caller]["function_signature_hash"]
        .as_str().unwrap().to_owned();
    let contract = site.reference.required_contract_hash;
    let reference = llmlang_spg::canonical_ast::PackageCall {
        package_slot: "arithmetic".into(),
        qualified_interface: "arithmetic.add".into(),
        required_interface_hash: llmlang_spg::semantic_identity::interface_hash(
            "arithmetic.add", &contract, &signature,
        ).unwrap(),
        required_contract_hash: contract,
        function_signature_hash: signature,
    };
    let ir = json!([
        ["if", ["bool", false], [["return", {
            "package_call": reference, "arguments": [["var", "left"], ["var", "right"]]
        }]], []],
        ["return", ["var", "left"]]
    ]);
    let changed = named_fixture(
        &mut package,
        &caller,
        ir,
        Default::default(),
        [(reference, site.signature)].into(),
    );
    assert_eq!(
        project(&package, &changed).unwrap_err().message,
        "unsupported expression in scalar call projection"
    );
    Ok(())
}
