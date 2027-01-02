//! Wire identity, ownership and rejection tests for the mixed control profile.
use super::*;
use crate::canonical_ast::{decode_body, encode_body};

#[test]
fn branch_slots_and_exhaustive_patterns() -> Result<()> {
    let pin = "a".repeat(64);
    let sig = json!({"parameters":[{"name":"p","type":format!("Result<Record_{pin},U8>")}],
        "result":format!("Option<Record_{pin}>")});
    let (named, ast) = project(
        &sig,
        "{ match p { Ok(item) => Some(item), Err(_) => None } }",
        None,
    )?;
    assert!(whole_transfer(&ast)?);
    assert_eq!(named.project(&"b".repeat(64))?, ast);
    assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
    let Some(Node::Match {
        option: false,
        positive,
        ..
    }) = control_tree(&ast)?
    else {
        panic!("expected result switch")
    };
    assert!(matches!(*positive,Node::Some(item) if matches!(*item,Node::Input(1))));
    for s in [
        "{ match p { Err(reason) => None, Ok(p) => Some(p) } }",
        "{ match p { Ok(x) => { return Some(x); }, _ => None } }",
    ] {
        assert_eq!(project(&sig, s, None)?.1, ast)
    }
    for s in [
        "{ match p { Ok(x) => Some(x) } }",
        "{ match p { Ok(x) => Some(x), Ok(_) => None } }",
        "{ match p { Ok(ref x) => Some(x), _ => None } }",
        "{ match p { Ok(x) if true => Some(x), _ => None } }",
        "{ match p { _ => None, Ok(x) => Some(x) } }",
        "{ match p { Some(x) => Some(x), None => None } }",
        "{ match p { Ok(x) => Some(x), Err(_) => Some(x) } }",
        "{ match p { Ok(x) => Some(x), Err(e) => Some(e) } }",
        "{ match p { Ok(x) => Some(x), Err(_) => Some(p?) } }",
        "{ Some(p?) }",
        "{ Some(None?) }",
    ] {
        assert!(project(&sig, s, None).is_err(), "{s}")
    }
    let mut forged = ast;
    forged["body"]["returned"]["match"]["option"] = json!(true);
    assert!(encode_body(&forged).is_err());
    Ok(())
}

#[test]
fn propagation_preserves_error_identity_and_flow() -> Result<()> {
    let pin = "a".repeat(64);
    let ty = format!("Result<U8,Record_{pin}>");
    let mut sig = json!({"parameters":[{"name":"p","type":ty},{"name":"q","type":ty}],"result":ty});
    let source = "{ let x=p?; q?; Ok(x) }";
    let (named, ast) = project(&sig, source, None)?;
    assert!(whole_transfer(&ast)?);
    assert_eq!(named.project(&"b".repeat(64))?, ast);
    assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
    let grouped = "{ let x=p?; ((q?)); Ok(x) }";
    let (printed, same) = project(&sig, grouped, None)?;
    assert_eq!(same, ast);
    assert_eq!(printed.project(&"b".repeat(64))?, ast);
    for s in [
        "{ (q); p }",
        "{ (#[tag] q?); p }",
        "{ let x=p; p }",
        "{ let x=p?; p?; Ok(x) }",
        "{ let x=match p { Ok(v) => v, Err(e) => q? }; q?; Ok(x) }",
        "{ let x=match p { Ok(v) => v, Err(e) => return Err(e) }; Ok(x) }",
        "{ let x=match p { Ok(v) => v, Err(e) => 256u8 }; Ok(x) }",
    ] {
        assert!(project(&sig, s, None).is_err(), "{s}")
    }
    sig["parameters"][1]["type"] = json!(format!("Result<U8,Record_{}>", "b".repeat(64)));
    assert!(project(&sig, source, None).is_err());
    Ok(())
}

#[test]
fn deferred_field_types_are_resolved_even_in_an_inactive_arm() -> Result<()> {
    let pin = "a".repeat(64);
    let sig = json!({"parameters":[{"name":"p","type":{"struct_impl_hash":pin}}],"result":"Bool"});
    let catalog = Catalog::from([(
        pin.clone(),
        BTreeMap::from([("ready".into(), parse_type(&json!("Option<Bool>"))?)]),
    )]);
    let signed = json!({"parameters":sig["parameters"], "result":"I32"});
    let negative = |value| project(&signed,
        &format!("{{ match p.ready {{ Some(_) => {value}, None => 0i32 }} }}"), Some(&catalog));
    assert_eq!(negative("-1i32")?.1, negative("-((1i32))")?.1);
    assert!(negative("-(#[tag] 1i32)").is_err());
    let s = "{ match p.ready { Some(x) => x, None => false } }";
    assert!(!covers(&sig));
    assert!(candidate(&sig, s));
    assert!(!candidate(&sig, "{ /* match ? */ p.ready }"));
    assert!(!candidate(&sig, "{ /* ? */ lib::matches(p) }"));
    assert!(candidate(
        &sig,
        "{ match lib::read(p) { Some(b) => b, None => false } }"
    ));
    assert!(!candidate(
        &sig,
        "{ match foreign(p) { Some(x) => x, None => false } }"
    ));
    let (named, ast) = project(&sig, s, Some(&catalog))?;
    assert!(!whole_transfer(&ast)?);
    assert_eq!(named.project(&"b".repeat(64))?, ast);
    assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
    for s in [
        "{ match p.ready { Ok(x) => x, Err(_) => false } }",
        "{ match p.ready { Some(_) => true, None => p.bogus } }",
    ] {
        assert!(project(&sig, s, Some(&catalog)).is_err())
    }
    let sig = json!({"parameters":[{"name":"p","type":format!("Option<Record_{pin}>")}],"result":"Option<Bool>"});
    let (named, ast) = project(&sig, "{ Some(p?.ready?) }", Some(&catalog))?;
    assert_eq!(named.project(&"b".repeat(64))?, ast);
    Ok(())
}

#[test]
fn nested_mixed_calls_bind_each_target_and_round_trip_the_named_wire() -> Result<()> {
    use crate::{canonical_ast::DirectCall, record, semantic_identity::SemanticFunction};
    let pin = "a".repeat(64);
    let sum = format!("Option<Result<Record_{pin},U8>>");
    let sig = json!({"parameters":[{"name":"p","type":sum}],"result":sum});
    let t = parse_type(&sig["result"])?;
    let provider = |name: &str| {
        Some((
            Reference::Direct(DirectCall {
                impl_hash: match name {
                    "lib.outer" => "1".repeat(64),
                    "lib.inner" => "2".repeat(64),
                    _ => return None,
                },
                required_contract_hash: "b".repeat(64),
            }),
            RecordCallSignature {
                parameters: vec![t.clone()],
                result: t.clone(),
            },
        ))
    };
    let source = "{ lib::outer(lib::inner(p)) }";
    let (named, ast) = project_calls(&sig, source, None, provider)?;
    assert_eq!(named.project(&"c".repeat(64))?, ast);
    assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
    let call = &ast["body"]["returned"]["call"];
    assert_eq!(call["reference"]["impl_hash"], "1".repeat(64));
    assert_eq!(
        call["arguments"][0]["call"]["reference"]["impl_hash"],
        "2".repeat(64)
    );
    let function = SemanticFunction::from_projection(
        &"d".repeat(64),
        ast.clone(),
        &"c".repeat(64),
        "x86_64",
        "linux",
        Some(named.clone()),
    )?;
    let row = function.to_row()?;
    let bytes = record::encode_unified_function_row(&function.impl_hash, &row)?;
    assert_eq!(
        record::decode_unified_function_row(&bytes)?,
        (function.impl_hash, row)
    );
    let mut changed = named;
    changed.scalar_references.pop();
    assert!(changed.project(&"c".repeat(64)).is_err());
    for bad in [
        "{ lib::inner(p,p) }",
        "{ lib::inner() }",
        "{ lib::inner(true) }",
        "{ let v=lib::inner(p); p }",
        "{ lib::unknown(p) }",
    ] {
        assert!(project_calls(&sig, bad, None, provider).is_err(), "{bad}");
    }
    let mut forged = ast;
    forged["body"]["returned"]["call"]["kind"] = json!("package_call");
    assert!(encode_body(&forged).is_err());
    Ok(())
}

#[test]
fn package_call_must_match_the_qualified_name_and_declaration() -> Result<()> {
    use crate::{canonical_ast::PackageCall, record, semantic_identity::SemanticFunction};
    let pin = "1".repeat(64);
    let sig = json!({"parameters":[{"name":"p","type":{"struct_impl_hash":pin}}],"result":format!("Option<Record_{pin}>")});
    let provider = |_: &str| {
        Some((
            Reference::Package(PackageCall {
                package_slot: "lib".into(),
                qualified_interface: "lib.wrap".into(),
                required_contract_hash: "3".repeat(64),
                required_interface_hash: "4".repeat(64),
                function_signature_hash: "5".repeat(64),
            }),
            RecordCallSignature {
                parameters: vec![Ty::Record(pin.clone())],
                result: Ty::Option(Box::new(Ty::Record(pin.clone()))),
            },
        ))
    };
    let source = "{ lib::wrap(p) }";
    let (named, ast) = project_calls(&sig, source, None, provider)?;
    assert_eq!(named.project(&"b".repeat(64))?, ast);
    // Reopening the published wire must preserve the imported public
    // interface. It must not resolve the site to a local implementation.
    let site = &ast["body"]["returned"]["call"];
    assert_eq!(site["kind"], "package_call");
    assert_eq!(site["reference"]["required_interface_hash"], "4".repeat(64));
    assert!(site["reference"].get("impl_hash").is_none());
    let function = SemanticFunction::from_projection(
        &"d".repeat(64),
        ast,
        &"b".repeat(64),
        "x86_64",
        "linux",
        Some(named),
    )?;
    let row = function.to_row()?;
    let bytes = record::encode_unified_function_row(&function.impl_hash, &row)?;
    assert_eq!(
        record::decode_unified_function_row(&bytes)?,
        (function.impl_hash, row)
    );
    assert!(project_calls(&sig, "{ lib::other(p) }", None, provider).is_err());
    let mut changed = sig;
    changed["parameters"][0]["type"]["struct_impl_hash"] = json!("2".repeat(64));
    assert!(project_calls(&changed, source, None, provider).is_err());
    Ok(())
}
