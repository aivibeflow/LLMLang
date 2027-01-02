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

fn binding(pattern: &syn::Pat) -> Option<&Ident> {
    let syn::Pat::Ident(id) = pattern else { return None };
    (id.by_ref.is_none() && id.mutability.is_none() && id.subpat.is_none()).then_some(&id.ident)
}

fn arguments<'a, const N: usize>(expr: &'a Expr, operation: &str) -> Option<[&'a Expr; N]> {
    let Expr::Call(call) = expr else { return None };
    let Expr::Path(path) = call.func.as_ref() else { return None };
    if compound::plain_qualified_call(path)?.as_str() != operation || call.args.len() != N {
        return None;
    }
    Some(std::array::from_fn(|i| &call.args[i]))
}

fn boolean(expr: &Expr, expected: bool) -> bool {
    matches!(expr, Expr::Lit(syn::ExprLit { lit: Lit::Bool(value), .. }) if value.value == expected)
}

fn rejects(branch: &syn::ExprIf) -> bool {
    branch.else_branch.is_none() && matches!(branch.then_branch.stmts.as_slice(),
        [Stmt::Expr(Expr::Return(ret), Some(_))] if ret.expr.as_deref().is_some_and(|e| boolean(e, false)))
}

pub(super) fn append(block: &Block, output: &Ident, input: &Ident) -> Result<ScalarBody> {
    let unsupported = || invalid("expected the checked preflight, exclusive append and ordered return");
    // Reject attributes, labels and unsupported punctuation before reading operands.
    compound::render(block)?;
    let [Stmt::Local(local), Stmt::Expr(Expr::If(guard), None),
        Stmt::Expr(Expr::ForLoop(iteration), None), tail] = block.stmts.as_slice()
        else { return Err(unsupported()) };
    let room = binding(&local.pat).ok_or_else(unsupported)?;
    let item = binding(&iteration.pat).ok_or_else(unsupported)?;
    let init = local.init.as_ref().filter(|init| init.diverge.is_none()).ok_or_else(unsupported)?;
    let Expr::Binary(space) = init.expr.as_ref() else { return Err(unsupported()) };
    let [capacity] = arguments(&space.left, "allocation.capacity").ok_or_else(unsupported)?;
    let [used] = arguments(&space.right, "allocation.len").ok_or_else(unsupported)?;
    if !matches!(space.op, syn::BinOp::Sub(_)) || plain_name(capacity) != Some(output)
        || plain_name(used) != Some(output) || plain_name(&iteration.expr) != Some(input)
        || !rejects(guard)
    {
        return Err(unsupported());
    }
    let Expr::Binary(test) = guard.cond.as_ref() else { return Err(unsupported()) };
    let (needed, available, reversed) = match test.op {
        syn::BinOp::Gt(_) => (&test.left, &test.right, false),
        syn::BinOp::Lt(_) => (&test.right, &test.left, true),
        _ => return Err(unsupported()),
    };
    let [observed] = arguments(needed, "slice.len").ok_or_else(unsupported)?;
    if plain_name(observed) != Some(input) || plain_name(available) != Some(room) {
        return Err(unsupported());
    }
    let names = [output, input, room, item];
    if names.into_iter().collect::<std::collections::BTreeSet<_>>().len() != names.len() {
        return Err(unsupported());
    }
    let [Stmt::Expr(Expr::If(push), None)] = iteration.body.stmts.as_slice() else { return Err(unsupported()) };
    let Expr::Let(test) = push.cond.as_ref() else { return Err(unsupported()) };
    let syn::Pat::TupleStruct(error) = test.pat.as_ref() else { return Err(unsupported()) };
    let [owner, value] = arguments(&test.expr, "allocation.push").ok_or_else(unsupported)?;
    if !rejects(push) || error.qself.is_some() || !error.path.is_ident("Err")
        || error.elems.len() != 1 || !matches!(error.elems[0], syn::Pat::Wild(_))
        || plain_name(owner) != Some(output)
    {
        return Err(unsupported());
    }
    let value_ir = match value {
        Expr::Lit(syn::ExprLit { lit: Lit::Int(literal), .. }) if literal.suffix() == "u8" =>
            E::Integer { ty: ScalarType::U8, value: literal.base10_parse::<u8>().map_err(|_| unsupported())?.to_string() },
        Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Deref(_)) && plain_name(&unary.expr) == Some(item) => name(item),
        _ if plain_name(value) == Some(item) => name(item),
        _ => return Err(unsupported()),
    };
    match tail {
        Stmt::Expr(Expr::Return(ret), Some(_)) if ret.expr.as_deref().is_some_and(|e| boolean(e, true)) => {}
        Stmt::Expr(value, None) if boolean(value, true) => {}
        _ => return Err(unsupported()),
    }
    let reject = || S::Return(E::Bool(false));
    let length = E::SliceLen { operand: Box::new(name(input)) };
    let (operator, left, right) = if reversed {
        (Comparison::Less, name(room), length)
    } else {
        (Comparison::Greater, length, name(room))
    };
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
                operator, left: Box::new(left), right: Box::new(right),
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
