//! Exact shared byte guard followed by a non-escaping C-string match.
use super::*;
use syn::{Expr, Lit, Stmt};

pub const RULE: &str = "reject_unless(n0 == 64)";

pub const RANGE: &str = "reject_unless(1 <= n0 <= 64)";

// The scan is unrolled up to the admitted contract bound. The guard
// fixes the only length at which the conversion can return true.
const WIDTHS: std::ops::RangeInclusive<usize> = 1..=64;

pub fn admits(width: usize, predicate: &str) -> bool {
    match predicate {
        RULE => width == 64,
        RANGE => WIDTHS.contains(&width),
        _ => false,
    }
}

/// Extract the typed guard dominating the nonescaping match. The finite
/// contract policy is checked separately from the operand relationships.
pub fn extent(body: &ScalarBody) -> Option<usize> {
    let [Statement::If {
        condition: Expression::Compare { operator: Comparison::NotEqual, left, right },
        then_branch, else_branch,
    }, Statement::Return { value: Expression::SharedCStrMatch { binding } }] =
        body.statements.as_slice() else { return None };
    if body.parameters.len() != 1 || body.result != BodyType::Scalar(ScalarType::Bool)
        || body.entry_byte_length_argument(left)? != *binding
        || !else_branch.is_empty()
        || !matches!(then_branch.as_slice(),
            [Statement::Return { value: Expression::Bool { value: false } }])
    {
        return None;
    }
    let Expression::Integer { ty: ScalarType::Usize, value } = right.as_ref() else {
        return None;
    };
    ScalarType::Usize.validate_integer(value).ok()?;
    let width = value.parse().ok()?;
    WIDTHS.contains(&width).then_some(width)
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
    if matches!(name, "Some" | "None") || name.starts_with("r#") {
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

fn input(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none() && p.path.is_ident(name))
}

/// Resolve both observations to the sole shared parameter. A pure integer
/// literal can appear on either side of the inequality.
fn guarded_extent(block: &syn::Block, name: &str) -> Option<usize> {
    let [Stmt::Expr(Expr::If(branch), _), tail] = block.stmts.as_slice() else { return None };
    if !branch.attrs.is_empty() || branch.else_branch.is_some()
        || !input(c_str_match::operand(tail)?, name)
    {
        return None;
    }
    let [Stmt::Expr(Expr::Return(ret), _)] = branch.then_branch.stmts.as_slice() else {
        return None;
    };
    let Expr::Lit(rejected) = ret.expr.as_deref()? else { return None };
    if !ret.attrs.is_empty() || !rejected.attrs.is_empty()
        || !matches!(&rejected.lit, Lit::Bool(b) if !b.value)
    {
        return None;
    }
    let Expr::Binary(test) = branch.cond.as_ref() else { return None };
    if !test.attrs.is_empty() || !matches!(test.op, syn::BinOp::Ne(_)) {
        return None;
    }
    let (call, literal) = match (&*test.left, &*test.right) {
        (Expr::Call(c), Expr::Lit(n)) | (Expr::Lit(n), Expr::Call(c)) => (c, n),
        _ => return None,
    };
    let Expr::Path(path) = call.func.as_ref() else { return None };
    let Lit::Int(n) = &literal.lit else { return None };
    if !call.attrs.is_empty() || !literal.attrs.is_empty() || !n.suffix().is_empty()
        || compound::plain_qualified_call(path)? != "slice.len"
        || call.args.len() != 1 || !input(call.args.first()?, name)
    {
        return None;
    }
    n.base10_parse().ok().filter(|width| WIDTHS.contains(width))
}

fn guarded_body(source: &str, name: &str) -> Result<ScalarBody> {
    let block = compound::parse_ungrouped(source)?;
    guarded_extent(&block, name).map(shape)
        .ok_or_else(|| invalid("expected finite guard and shared C-string match"))
}

pub fn author(
    signature: &FunctionSignature,
    source: &str,
    contract: &str,
) -> Result<(NamedFunctionText, Value)> {
    let name = signature.typed["parameters"][0]["name"]
        .as_str()
        .ok_or_else(|| invalid("missing shared slice"))?;

    let body = guarded_body(source, name)?;
    let named = render(&body, name)?;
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
    let body = guarded_body(&named.text, name)?;
    if &render(&body, name)? != named {
        return Err(invalid("changed shared C-string guard or binding"));
    }
    let width = extent(&body).ok_or_else(|| invalid("invalid shared guard operands"))?;
    if !crate::canonical_ast::byte_program::refusal::scalar_rule(contract)
        .is_some_and(|rule| admits(width, rule))
    {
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

#[test]
fn extent_requires_a_canonical_word_and_the_same_entry_loan() {
    let mut body = shape(16);
    let Statement::If { condition: Expression::Compare { right, .. }, .. } =
        &mut body.statements[0] else { unreachable!() };
    *right = Box::new(Expression::Integer { ty: ScalarType::Usize, value: "016".into() });
    assert!(body.validate().is_err());
    let mut body = shape(8);
    let BodyType::Sequence { role, .. } = &mut body.parameters[0] else { unreachable!() };
    *role = BorrowRole::Exclusive;
    assert!(body.validate().is_err());
    let mut body = shape(1);
    let Statement::If { then_branch, .. } = &mut body.statements[0] else { unreachable!() };
    then_branch.clear();
    assert!(body.validate().is_err());
}

#[test]
fn guard_and_match_bind_the_same_input() {
    let good = "{ if 7 != slice::len(slice) { return false; } return match slice::as_c_str(slice) { None => false, Some(_) => true }; }";
    assert_eq!(guarded_body(good, "slice").unwrap(), shape(7));
    for (from, to) in [
        ("len(slice)", "len(other)"),
        ("len(slice)", "len(slice, other)"),
        ("slice::len", "other::len"),
        ("7 !=", "7u8 !="),
        ("None => false", "None if check() => false"),
        ("None => false", "Some(_) => true"),
        ("Some(_)", "Some(view)"),
        ("return false;", "return false; side_effect();"),
        ("return match", "consume(slice); return match"),
    ] {
        assert!(guarded_body(&good.replace(from, to), "slice").is_err(), "{to}");
    }
}
