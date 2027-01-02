//! Validate the data flow of a refused call. These checks never supply a
//! provenance premise or authorize emission.
use super::{
    local::{binding, named, number, qualified},
    Role,
};
use syn::{BinOp, Block, Expr, Stmt, Type, UnOp};

fn cast<'a>(expr: &'a Expr, destination: &str) -> Option<&'a Expr> {
    let Expr::Cast(c) = expr else { return None };
    let Type::Path(t) = c.ty.as_ref() else {
        return None;
    };
    (c.attrs.is_empty() && t.qself.is_none() && t.path.is_ident(destination)).then_some(&c.expr)
}

fn negative(expr: &Expr) -> Option<&Expr> {
    let Expr::Unary(n) = expr else { return None };
    (n.attrs.is_empty() && matches!(n.op, UnOp::Neg(_))).then_some(&n.expr)
}

fn interval(expr: &Expr, value: &str) -> bool {
    let Expr::Binary(and) = expr else {
        return false;
    };
    if !and.attrs.is_empty() || !matches!(and.op, BinOp::And(_)) {
        return false;
    }
    let lower = |e: &Expr| {
        matches!(e, Expr::Binary(b) if b.attrs.is_empty() && matches!(b.op, BinOp::Ge(_))
        && named(&b.left, value) && negative(&b.right).and_then(|n| number(n, "i64").ok()) == Some(4095))
    };
    let upper = |e: &Expr| {
        matches!(e, Expr::Binary(b) if b.attrs.is_empty() && matches!(b.op, BinOp::Lt(_))
        && named(&b.left, value) && number(&b.right, "i64").ok() == Some(0))
    };
    // Both comparisons are pure and total on the signed return word.
    (lower(&and.left) && upper(&and.right)) || (upper(&and.left) && lower(&and.right))
}

fn arguments(call: &syn::ExprCall, names: &[&str], role: Role) -> bool {
    let converted = |e: &Expr, ty, name| cast(e, ty).is_some_and(|p| named(p, name));
    match (call.args.iter().collect::<Vec<_>>().as_slice(), names, role) {
        ([fd, Expr::Call(loan), count], [handle, buf, len], Role::Read | Role::Write) => {
            let access = if matches!(role, Role::Read) {
                "loan.exclusive"
            } else {
                "loan.shared"
            };
            converted(fd, "U32", handle)
                && converted(count, "USize", len)
                && loan.attrs.is_empty()
                && qualified(&loan.func, access)
                && loan.args.len() == 2
                && named(&loan.args[0], buf)
                && named(&loan.args[1], len)
        }
        ([dir, Expr::Call(loan), flags, mode], [base, path, opts, permissions], Role::Openat) => {
            named(dir, base)
                && named(flags, opts)
                && converted(mode, "U16", permissions)
                && loan.attrs.is_empty()
                && qualified(&loan.func, "loan.padded_c_string")
                && loan.args.len() == 1
                && named(&loan.args[0], path)
        }
        _ => false,
    }
}

/// Return only the setter operand after checking the complete success and
/// error continuations. Its binding and contract are resolved by the caller.
pub(super) fn setter<'a>(
    body: &'a Block,
    provider: &str,
    role: Role,
    names: &[&str],
    result: &str,
) -> Option<&'a Expr> {
    let [Stmt::Expr(Expr::Unsafe(scope), None)] = body.stmts.as_slice() else {
        return None;
    };
    let [local, Stmt::Expr(Expr::If(branch), None)] = scope.block.stmts.as_slice() else {
        return None;
    };
    let (value, false, Expr::Call(call)) = binding(local)? else {
        return None;
    };
    let value = value.to_string();
    if !scope.attrs.is_empty()
        || !call.attrs.is_empty()
        || !branch.attrs.is_empty()
        || names.contains(&value.as_str())
        || !qualified(&call.func, provider)
        || !arguments(call, names, role)
        || !interval(&branch.cond, &value)
    {
        return None;
    }
    let [Stmt::Expr(Expr::Call(store), Some(_)), Stmt::Expr(failure, None)] =
        branch.then_branch.stmts.as_slice()
    else {
        return None;
    };
    let Expr::Block(success) = branch.else_branch.as_ref()?.1.as_ref() else {
        return None;
    };
    let [Stmt::Expr(returned, None)] = success.block.stmts.as_slice() else {
        return None;
    };
    if !success.attrs.is_empty()
        || success.label.is_some()
        || !store.attrs.is_empty()
        || store.args.len() != 1
    {
        return None;
    }
    let Expr::Paren(errno) = cast(&store.args[0], "I32")? else {
        return None;
    };
    if !errno.attrs.is_empty() || !named(negative(&errno.expr)?, &value) {
        return None;
    }
    let (suffix, operand) = match result {
        "I32" => ("i32", cast(returned, result)?),
        "I64" => ("i64", returned),
        _ => return None,
    };
    (number(negative(failure)?, suffix).ok()? == 1 && named(operand, &value)).then_some(&store.func)
}
