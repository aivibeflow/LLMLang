//! ADR-091 structural input only. Enumerate explicit source exit constructors,
//! without inferring feasibility, effect guards or the absence of other exits.
use super::{AstEnvelope, BodyType, Expression, ScalarError, Statement};
use crate::named_function_text::NamedFunctionText;
use crate::{invalid, FunctionSignature, Manifest, Result};
use serde_json::Value;

#[derive(Debug, PartialEq)]
enum Exit<'a> {
    Value(Constructor<'a>),
    // Only a fail statement names a language error here. Its declaration and
    // guard still have to be resolved independently by the contract frontend.
    Fail(ScalarError),
}

#[derive(Debug, PartialEq)]
enum Constructor<'a> {
    ScalarBinding(&'a BodyType),
    Present(&'a BodyType),
    Absent(&'a BodyType),
    Ok(&'a BodyType),
    Err(&'a BodyType),
}

fn explicit_exits(ast: &AstEnvelope) -> Result<Vec<Exit<'_>>> {
    // In particular the Ok/Err node alone does not determine its payload.
    ast.validate()?;
    fn walk<'a>(rows: &[Statement], ty: &'a BodyType, out: &mut Vec<Exit<'a>>) -> Result<()> {
        use Statement::*;
        for row in rows {
            match row {
                Return { value } => out.push(Exit::Value(match (ty, value) {
                    (BodyType::Option(t), Expression::SomeInteger { .. } | Expression::Some { .. }) =>
                        Constructor::Present(t),
                    (BodyType::Option(t), Expression::OptionNone { .. } | Expression::None { .. }) =>
                        Constructor::Absent(t),
                    (BodyType::Result(t, _), Expression::Ok { .. }) => Constructor::Ok(t),
                    (BodyType::Result(_, t), Expression::Err { .. }) => Constructor::Err(t),
                    (BodyType::Scalar(_), Expression::Binding { .. }) => Constructor::ScalarBinding(ty),
                    _ => return Err(invalid("unsupported return expression")),
                })),
                Fail { error } => out.push(Exit::Fail(*error)),
                If { then_branch, else_branch, .. } => {
                    walk(then_branch, ty, out)?;
                    walk(else_branch, ty, out)?;
                }
                While { body, .. } | Block { statements: body } => walk(body, ty, out)?,
                Match { arms, .. } => {
                    for arm in arms {
                        walk(&arm.statements, ty, out)?;
                    }
                }
                Let { .. } | Assign { .. } => {}
                _ => return Err(invalid("unsupported statement in explicit exit scan")),
            }
        }
        Ok(())
    }
    let mut exits = Vec::new();
    walk(&ast.body.statements, &ast.body.result, &mut exits)?;
    if exits.is_empty() {
        return Err(invalid("no explicit exit"));
    }
    Ok(exits)
}

#[test]
fn first_byte_has_two_value_constructors_and_no_scalar_result_projection() -> Result<()> {
    let sig = fixture_signature("(bytes: ByteSlice, needle: U8) -> Option<USize>")?;
    let mut ast = AstEnvelope {
        encoding_version: super::AST_ENCODING_VERSION,
        body: crate::named_function_text::byte_search_body(),
    };
    let word = BodyType::Scalar(super::ScalarType::Usize);
    assert_eq!(explicit_exits(&ast)?, [
        Exit::Value(Constructor::Present(&word)), Exit::Value(Constructor::Absent(&word)),
    ]);
    assert!(sig.unified_scalar_contract_types().is_err());
    ast.body.result = BodyType::Option(Box::new(BodyType::Scalar(super::ScalarType::U8)));
    assert!(explicit_exits(&ast).is_err());
    Ok(())
}

#[test]
fn forwarded_result_err_is_a_value_and_wrong_constructor_is_rejected() -> Result<()> {
    let fixture = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../server/tests/unified_utf8_transfer_e2e.py"));
    let text = fixture.split_once("SIGNATURE = '").unwrap().1.split_once("'").unwrap().0;
    let source = fixture.split_once("FORWARD = \"\"\"").unwrap().1.split_once("\"\"\"").unwrap().0;
    let sig = fixture_signature(text)?;
    let (_, ast) = NamedFunctionText::from_utf8_transfer(source, &sig)?;
    let BodyType::Result(ok, err) = &ast.body.result else { panic!() };
    let exits = explicit_exits(&ast)?;
    assert_eq!(exits.len(), 2);
    assert!(exits.contains(&Exit::Value(Constructor::Ok(ok))));
    assert!(exits.contains(&Exit::Value(Constructor::Err(err))));
    check_declared(&exits, &[])?;
    assert!(sig.unified_scalar_contract_types().is_err());
    for changed in ["Ok(recovered)", "Unknown(recovered)"] {
        let wrong = source.replace("=> Err(recovered)", &format!("=> {changed}"));
        assert!(NamedFunctionText::from_utf8_transfer(&wrong, &sig).is_err());
    }
    Ok(())
}

fn fixture_signature(text: &str) -> Result<FunctionSignature> {
    let manifest = Manifest {
        language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    crate::parse_function_signature(&manifest, text)
}

// Structural membership only. The guard and its applicability are separate.
fn check_declared(exits: &[Exit<'_>], declared: &[ScalarError]) -> Result<()> {
    for exit in exits {
        if let Exit::Fail(error) = exit {
            if !declared.contains(error) {
                return Err(invalid("undeclared explicit error"));
            }
        }
    }
    Ok(())
}

#[test]
fn explicit_fail_matches_only_its_declared_language_error() -> Result<()> {
    use crate::named_function_text::project_scalar_fixture;
    let fixture = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../server/tests/unified_fail_e2e.py"));
    let declaration = fixture.split_once("def declaration(").unwrap().1.split_once("def exercise(").unwrap().0;
    assert!(declaration.contains(r#"dict(kind="error_declaration", error_label=label)"#));
    let signature = declaration.split_once(r#"public_function("builtin", "reject", ""#)
        .unwrap().1.split_once('"').unwrap().0;
    let sig = fixture_signature(signature)?;
    let template = declaration.split_once("source = f'").unwrap().1.split_once("'").unwrap().0
        .replace("{{", "{").replace("}}", "}");
    let labels = fixture.split_once("LABELS = (").unwrap().1.split_once(')').unwrap().0;
    let labels: Vec<String> = serde_json::from_str(&format!("[{labels}]"))?;
    assert_eq!(labels.len(), 3);
    for (i, label) in labels.iter().enumerate() {
        let declared = ScalarError::from_ir(&Value::String(label.clone()))?;
        let other = ScalarError::from_ir(&Value::String(labels[(i + 1) % labels.len()].clone()))?;
        let source = template.replace("{label}", label);
        let ast = project_scalar_fixture(&sig, &source)?;
        let exits = explicit_exits(&ast)?;
        assert_eq!(exits, [
            Exit::Fail(declared),
            Exit::Value(Constructor::ScalarBinding(&BodyType::Scalar(super::ScalarType::I32))),
        ]);
        check_declared(&exits, &[declared])?;
        assert!(check_declared(&exits, &[other]).is_err());
        assert!(check_declared(&exits, &[]).is_err());
        let wrong = source.replace("return value;", "return false;");
        assert!(project_scalar_fixture(&sig, &wrong).is_err());
    }
    assert!(project_scalar_fixture(&sig, &template.replace("{label}", "Other")).is_err());
    Ok(())
}

#[test]
fn checked_arithmetic_rejects_only_the_option_result_in_scalar_projection() -> Result<()> {
    let ordinary = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../server/tests/unified_ordinary_scalar_e2e.py"));
    let checked = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../server/tests/mcp_e2e.py"));
    let plain = "(left: I64, right: I64) -> I64";
    let optional = "(left: I64, right: I64) -> Option<I64>";
    assert!(ordinary.contains(plain));
    assert!(checked.split_once("def check_checked_arithmetic_option(").unwrap().1
        .lines().nth(1).unwrap().contains(optional));
    let scalar = fixture_signature(plain)?;
    let sum = fixture_signature(optional)?;
    let mut expected = scalar.typed.clone();
    expected["result"] = Value::String("Option<I64>".into());
    assert_eq!(sum.typed, expected);
    scalar.unified_scalar_contract_types()?;
    let error = sum.unified_scalar_contract_types().unwrap_err();
    assert!(error.to_string().contains("unsupported scalar signature type"), "{error}");
    Ok(())
}
