//! Exact shared byte guard followed by a non-escaping C-string match.
use super::*;
use quote::ToTokens;

pub const RULE: &str = "reject_unless(n0 == 64)";

pub const RANGE: &str = "reject_unless(1 <= n0 <= 64)";
const EXTENTS: [usize; 4] = [1, 8, 16, 64];

pub fn rule(extent: usize) -> Option<&'static str> {
    match extent {
        64 => Some(RULE),
        1 | 8 | 16 => Some(RANGE),
        _ => None,
    }
}

pub fn extent(body: &ScalarBody) -> Option<usize> {
    if !matches!(
        body.statements.last(),
        Some(Statement::Return {
            value: Expression::SharedCStrMatch { binding: 0 }
        })
    ) {
        return None;
    }
    EXTENTS.into_iter().find(|&n| body == &shape(n))
}

pub fn shape(width: usize) -> ScalarBody {
    ScalarBody {
        callable_kind: ScalarCallableKind::Synchronous,
        callable_form: ScalarCallableForm::Ordinary,
        parameters: vec![BodyType::Sequence {
            element: Box::new(BodyType::Scalar(ScalarType::U8)),
            role: BorrowRole::Shared,
        }],
        result: BodyType::Scalar(ScalarType::Bool),
        statements: vec![
            Statement::If {
                condition: Expression::Compare {
                    operator: Comparison::NotEqual,
                    left: Box::new(Expression::SliceLen {
                        operand: Box::new(Expression::Binding { id: 0 }),
                    }),
                    right: Box::new(Expression::Integer {
                        ty: ScalarType::Usize,
                        value: width.to_string(),
                    }),
                },
                then_branch: vec![Statement::Return {
                    value: Expression::Bool { value: false },
                }],
                else_branch: vec![],
            },
            Statement::Return {
                value: Expression::SharedCStrMatch { binding: 0 },
            },
        ],
    }
}

fn render(body: &ScalarBody, name: &str) -> Result<NamedFunctionText> {
    let width = extent(body).ok_or_else(|| invalid("unsupported shared C-string guard"))?;
    if name == "slice" || name.starts_with("r#") {
        return Err(invalid("invalid shared parameter"));
    }
    let _: Ident = syn::parse_str(name).map_err(|_| invalid("invalid shared slice parameter"))?;
    let text=format!("{{ if slice::len({name}) != {width} {{ return false; }} match slice::as_c_str({name}) {{ Some(_) => true, None => false, }} }}");
    Ok(NamedFunctionText {
        version: TEXT_VERSION,
        text,
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        package_references: vec![],
        scalar_signature: Some(format!("({name}: ByteSlice) -> Bool")),
        scalar_references: vec![],
        record_field_type: None,
        record_constructor_type_hash: None,
    })
}

pub fn author(
    signature: &FunctionSignature,
    source: &str,
    contract: &str,
) -> Result<(NamedFunctionText, Value)> {
    let name = signature.typed["parameters"][0]["name"]
        .as_str()
        .ok_or_else(|| invalid("missing shared slice"))?;

    let block = |s: &str| {
        syn::parse_str::<syn::Block>(s)
            .map(|b| b.to_token_stream().to_string())
            .map_err(|_| invalid("invalid C-string match"))
    };
    let actual = block(source)?;
    let mut selected = None;
    for width in EXTENTS {
        let candidate = render(&shape(width), name)?;
        if block(&candidate.text)? == actual {
            selected = Some(candidate);
            break;
        }
    }
    let named =
        selected.ok_or_else(|| invalid("expected exact finite guard and shared C-string match"))?;
    if named.scalar_signature.as_deref() != Some(&crate::function_signature_text(&signature.typed)?)
    {
        return Err(invalid(
            "expected a supported length guard and nonescaping match on the same shared ByteSlice",
        ));
    }
    let body = replay(&named, contract)?.ok_or_else(|| invalid("missing shared match"))?;
    Ok((named, body))
}

pub(super) fn recognizes(named: &NamedFunctionText) -> bool {
    named.text.starts_with("{ if slice::len(") && named.text.contains("} match slice::as_c_str(")
}

pub(super) fn replay(named: &NamedFunctionText, contract: &str) -> Result<Option<Value>> {
    if !recognizes(named) {
        return Ok(None);
    }
    let name = named
        .scalar_signature
        .as_deref()
        .and_then(|s| s.strip_prefix('('))
        .and_then(|s| s.strip_suffix(": ByteSlice) -> Bool"))
        .ok_or_else(|| invalid("wrong shared signature"))?;
    let width = EXTENTS
        .into_iter()
        .find(|&n| render(&shape(n), name).as_ref().ok() == Some(named))
        .ok_or_else(|| invalid("changed shared C-string guard or binding"))?;
    let body = shape(width);
    if crate::canonical_ast::byte_program::refusal::scalar_rule(contract) != rule(width) {
        return Err(invalid(
            "shared C-string test requires exact guarded length contract and source",
        ));
    }
    body.validate()?;
    Ok(Some(serde_json::to_value(AstEnvelope {
        encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
        body,
    })?))
}
