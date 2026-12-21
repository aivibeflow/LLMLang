//! Named replay for checked owner transfers and bounded allocation updates.
use super::compound;
use crate::canonical_ast::{
    AuthoredExpression as E, AuthoredPattern as Pat, AuthoredStatement as S,
    BodyType, BorrowRole, CheckedArithmetic, Comparison, OwnerBorrow, OwnerKind,
    ScalarBody, ScalarType,
};
use crate::{invalid, Result};
use syn::{Block, Expr, Ident, Lit, Stmt};

pub(super) fn plain_name(value: &Expr) -> Option<&Ident> {
    match value {
        Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() => path.path.get_ident(),
        Expr::Paren(paren) if paren.attrs.is_empty() => plain_name(&paren.expr),
        _ => None,
    }
}

fn name(id: &Ident) -> E {
    E::Name(id.to_string())
}

fn byte() -> Box<BodyType> {
    Box::new(BodyType::Scalar(ScalarType::U8))
}

pub(super) fn into_values(block: &Block, input: &Ident) -> Result<ScalarBody> {
    let expected: Block = syn::parse_quote!({ allocation::into_values(#input) });
    if compound::render(block)? != compound::render(&expected)? {
        return Err(invalid("expected one consuming allocation-to-vector conversion"));
    }
    let owner = |kind| BodyType::Owner { element: byte(), kind, borrow: OwnerBorrow::Owned };
    ScalarBody::normalize(
        &[(input.to_string(), owner(OwnerKind::Allocation))], owner(OwnerKind::Vector),
        &[S::Return(E::IntoValues { owner: Box::new(name(input)) })],
    )
}

pub(super) fn moved(block: &Block, input: &Ident) -> Result<ScalarBody> {
    let unsupported = || invalid("ByteVec move requires one live owner and a single consuming return");
    let owner = BodyType::Owner {
        element: byte(), kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned,
    };
    let (output, aliases) = block.stmts.split_last().ok_or_else(unsupported)?;
    let mut live = input;
    let mut statements = Vec::new();
    for alias in aliases {
        let Stmt::Local(alias) = alias else { return Err(unsupported()) };
        let pattern = match &alias.pat {
            syn::Pat::Type(typed) if matches!(typed.ty.as_ref(), syn::Type::Path(ty)
                if ty.qself.is_none() && ty.path.is_ident("ByteVec")) => typed.pat.as_ref(),
            pattern => pattern,
        };
        let (syn::Pat::Ident(binding), Some(init)) = (pattern, &alias.init)
            else { return Err(unsupported()) };
        if plain_name(&init.expr) != Some(live) {
            return Err(unsupported());
        }
        statements.push(S::Let { name: binding.ident.to_string(), ty: owner.clone(), initializer: name(live) });
        live = &binding.ident;
    }
    let returned = match output {
        Stmt::Expr(Expr::Return(ret), Some(_)) => ret.expr.as_deref(),
        Stmt::Expr(value, None) => Some(value),
        _ => None,
    };
    if returned.and_then(plain_name) != Some(live) {
        return Err(unsupported());
    }
    statements.push(S::Return(name(live)));
    ScalarBody::normalize(&[(input.to_string(), owner.clone())], owner, &statements)
}

pub(super) fn append(block: &Block, output: &Ident, input: &Ident) -> Result<ScalarBody> {
    let unsupported = || invalid("expected the checked preflight, exclusive append and ordered return");
    let [Stmt::Local(room), _, Stmt::Expr(Expr::ForLoop(iteration), None), tail] = block.stmts.as_slice()
        else { return Err(unsupported()) };
    let (syn::Pat::Ident(room), syn::Pat::Ident(item)) = (&room.pat, iteration.pat.as_ref())
        else { return Err(unsupported()) };
    let (room, item) = (&room.ident, &item.ident);
    let names = [output, input, room, item];
    if names.into_iter().collect::<std::collections::BTreeSet<_>>().len() != names.len() {
        return Err(unsupported());
    }
    let [Stmt::Expr(Expr::If(push), None)] = iteration.body.stmts.as_slice() else { return Err(unsupported()) };
    let Expr::Let(test) = push.cond.as_ref() else { return Err(unsupported()) };
    let Expr::Call(call) = test.expr.as_ref() else { return Err(unsupported()) };
    let value = call.args.iter().nth(1).ok_or_else(unsupported)?;
    let value_ir = match value {
        Expr::Lit(syn::ExprLit { lit: Lit::Int(literal), .. }) if literal.suffix() == "u8" =>
            E::Integer { ty: ScalarType::U8, value: literal.base10_parse::<u8>().map_err(|_| unsupported())?.to_string() },
        Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Deref(_)) && plain_name(&unary.expr) == Some(item) => name(item),
        _ if plain_name(value) == Some(item) => name(item),
        _ => return Err(unsupported()),
    };
    let result: Stmt = match tail {
        Stmt::Expr(Expr::Return(_), Some(_)) => syn::parse_quote!(return true;),
        _ => Stmt::Expr(syn::parse_quote!(true), None),
    };
    let expected = append_block(names, value, result);
    if compound::render(block)? != compound::render(&expected)? {
        return Err(unsupported());
    }
    let reject = || S::Return(E::Bool(false));
    let parameters = [
        (output.to_string(), BodyType::Owner {
            element: byte(), kind: OwnerKind::Allocation, borrow: OwnerBorrow::Exclusive,
        }),
        (input.to_string(), BodyType::Sequence { element: byte(), role: BorrowRole::Shared }),
    ];
    ScalarBody::normalize(&parameters, BodyType::Scalar(ScalarType::Bool), &[
        S::Let {
            name: room.to_string(), ty: BodyType::Scalar(ScalarType::Usize),
            initializer: E::CheckedArithmetic {
                operator: CheckedArithmetic::Subtract,
                left: Box::new(E::Capacity { owner: Box::new(name(output)) }),
                right: Box::new(E::Len { owner: Box::new(name(output)) }),
            },
        },
        S::If {
            condition: E::Compare {
                operator: Comparison::Greater,
                left: Box::new(E::SliceLen { operand: Box::new(name(input)) }),
                right: Box::new(name(room)),
            },
            then_branch: vec![reject()], else_branch: Vec::new(),
        },
        S::For {
            iterator: name(input), pattern: Pat::Binding(item.to_string()),
            body: vec![S::Match {
                scrutinee: E::Push { owner: Box::new(name(output)), value: Box::new(value_ir) },
                arms: vec![
                    crate::canonical_ast::AuthoredMatchArm {
                        pattern: Pat::Err(Box::new(Pat::Wildcard)), guard: None, statements: vec![reject()],
                    },
                    crate::canonical_ast::AuthoredMatchArm {
                        pattern: Pat::Wildcard, guard: None, statements: Vec::new(),
                    },
                ],
            }],
        },
        S::Return(E::Bool(true)),
    ])
}

/// Format the closed append scaffold with the selected byte and tail.
fn append_block([output, input, room, item]: [&Ident; 4], value: &Expr, result: Stmt) -> Block {
    let mut block: Block = syn::parse_quote!({
        let #room = allocation::capacity(#output) - allocation::len(#output);
        if slice::len(#input) > #room { return false; }
        for #item in #input {
            if let Err(_) = allocation::push(#output, #value) { return false; }
        }
    });
    block.stmts.push(result);
    block
}

/// Render the checked append using its authored names and checked byte operand.
pub(super) fn render_checked_append(
    source: &Block, output: &Ident, input: &Ident, constant: Option<u8>,
) -> Result<Option<String>> {
    let [Stmt::Local(room), _, Stmt::Expr(Expr::ForLoop(iteration), None), _] = source.stmts.as_slice()
    else { return Ok(None) };
    let (syn::Pat::Ident(room), syn::Pat::Ident(item)) = (&room.pat, iteration.pat.as_ref())
    else { return Ok(None) };
    let item = &item.ident;
    let value = if let Some(constant) = constant {
        let literal = syn::LitInt::new(&format!("{constant}u8"), proc_macro2::Span::call_site());
        syn::parse_quote!(#literal)
    } else {
        syn::parse_quote!(*#item)
    };
    let tail = Stmt::Expr(syn::parse_quote!(true), None);
    let block = append_block([output, input, &room.ident, item], &value, tail);
    Ok(Some(compound::render(&block)?))
}
