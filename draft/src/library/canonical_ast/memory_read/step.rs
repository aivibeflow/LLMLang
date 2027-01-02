//! Resolve the operands of the synchronous one-byte transition. The
//! induction relies on the priority of the exits and on the sole store
//! and decrement being dominated by both nonempty tests.
use super::{Counters, Fields};
use syn::{visit_mut::VisitMut, BinOp, Block, Expr, Lit, Member, Stmt};

fn inner(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(p) = expr {
        expr = &p.expr;
    }
    expr
}

fn path(expr: &Expr, name: &str) -> bool {
    matches!(inner(expr), Expr::Path(p) if p.qself.is_none() && p.path.is_ident(name))
}

fn qualified(expr: &Expr, owner: &str, name: &str) -> bool {
    matches!(inner(expr), Expr::Path(p) if p.qself.is_none() && p.path.leading_colon.is_none()
        && p.path.segments.len() == 2 && p.path.segments[0].ident == owner
        && p.path.segments[1].ident == name && p.path.segments.iter().all(|s| s.arguments.is_none()))
}

fn unary(expr: &Expr) -> Option<(&Expr, &Expr)> {
    let Expr::Call(call) = inner(expr) else {
        return None;
    };
    (call.args.len() == 1).then(|| (call.func.as_ref(), &call.args[0]))
}

fn number(expr: &Expr, value: u64, suffix: &str) -> bool {
    matches!(inner(expr), Expr::Lit(l) if matches!(&l.lit, Lit::Int(n)
        if n.suffix() == suffix && n.base10_parse::<u64>().ok() == Some(value)))
}

fn member(expr: &Expr, receiver: &str) -> Option<String> {
    let Expr::Field(field) = inner(expr) else {
        return None;
    };
    let Member::Named(name) = &field.member else {
        return None;
    };
    path(&field.base, receiver).then(|| name.to_string())
}

// Only pure operands accepted by the caller may exchange sides.
fn peer<'a>(test: &'a Expr, matches: impl Fn(&Expr) -> bool) -> Option<&'a Expr> {
    let Expr::Binary(b) = inner(test) else {
        return None;
    };
    if !matches!(b.op, BinOp::Eq(_)) {
        return None;
    }
    if matches(&b.left) {
        Some(&b.right)
    } else if matches(&b.right) {
        Some(&b.left)
    } else {
        None
    }
}

fn exit<'a>(
    stmt: &'a Stmt,
    result: &str,
    owner: &str,
    variant: &str,
) -> Option<(&'a Expr, &'a [Stmt])> {
    let Stmt::Expr(Expr::If(branch), _) = stmt else {
        return None;
    };
    if branch.else_branch.is_some() {
        return None;
    }
    let (last, effects) = branch.then_branch.stmts.split_last()?;
    let Stmt::Expr(Expr::Return(ret), _) = last else {
        return None;
    };
    let (constructor, value) = unary(ret.expr.as_ref()?)?;
    (path(constructor, result) && qualified(value, owner, variant))
        .then_some((&branch.cond, effects))
}

fn assignment(stmt: &Stmt) -> Option<(&Expr, &Expr)> {
    let Stmt::Expr(Expr::Assign(a), Some(_)) = stmt else {
        return None;
    };
    Some((&a.left, &a.right))
}

fn decrement(stmt: &Stmt, counter: impl Fn(&Expr) -> bool) -> bool {
    let Stmt::Expr(expr, Some(_)) = stmt else {
        return false;
    };
    match expr {
        Expr::Binary(b) if matches!(b.op, BinOp::SubAssign(_)) => {
            counter(&b.left) && number(&b.right, 1, "u64")
        }
        Expr::Assign(a) if counter(&a.left) => matches!(inner(&a.right), Expr::Binary(b)
            if matches!(b.op, BinOp::Sub(_)) && counter(&b.left) && number(&b.right, 1, "u64")),
        _ => false,
    }
}

pub(super) fn resolve(
    block: &mut Block,
    receiver: &str,
    destination: &str,
    outcome: &str,
    error: &str,
) -> Option<Fields> {
    // Conditional attributes could remove any checked action in native Rust.
    struct Attributes(bool);
    impl VisitMut for Attributes {
        fn visit_attribute_mut(&mut self, _: &mut syn::Attribute) {
            self.0 = true;
        }
    }
    let mut attrs = Attributes(false);
    attrs.visit_block_mut(block);
    if attrs.0 {
        return None;
    }
    let [empty, eof, retry, failure, store, advance, success] = block.stmts.as_slice() else {
        return None;
    };
    let outcome = format!("Constant_{outcome}");
    let error = format!("Constant_{error}");
    let (empty, []) = exit(empty, "Ok", &outcome, "EmptyRequest")? else {
        return None;
    };
    let (len, buffer) = unary(peer(empty, |e| number(e, 0, ""))?)?;
    if !matches!(len, Expr::Path(_))
        || !qualified(len, "slice", "len")
        || !path(buffer, destination)
    {
        return None;
    }

    let (eof, []) = exit(eof, "Ok", &outcome, "Eof")? else {
        return None;
    };
    let available = member(peer(eof, |e| number(e, 0, "u64"))?, receiver)?;
    let cursor = |e: &Expr| member(e, receiver).as_ref() == Some(&available);
    let (interrupted, [clear]) = exit(retry, "Err", &error, "Interrupted")? else {
        return None;
    };
    let retry = member(peer(interrupted, cursor)?, receiver)?;
    let (target, value) = assignment(clear)?;
    if member(target, receiver)? != retry || !number(value, 0, "u64") {
        return None;
    }
    let (failed, []) = exit(failure, "Err", &error, "InvalidAccess")? else {
        return None;
    };
    let failure = member(peer(failed, cursor)?, receiver)?;

    let (target, value) = assignment(store)?;
    let Expr::Index(index) = inner(target) else {
        return None;
    };
    if !path(&index.expr, destination)
        || !number(&index.index, 0, "")
        || !decrement(advance, cursor)
    {
        return None;
    }
    let byte = member(value, receiver)?;
    let Stmt::Expr(result, None) = success else {
        return None;
    };
    let (ok, payload) = unary(result)?;
    let (bytes, count) = unary(payload)?;
    if !path(ok, "Ok") || !qualified(bytes, &outcome, "Bytes") || !number(count, 1, "u64") {
        return None;
    }
    Some(Fields {
        counters: Counters {
            available,
            retry,
            failure,
        },
        byte,
    })
}

#[test]
fn resolve_roles_from_effects_and_replay_without_counter_aliases() {
    use super::{parameters, project, replay};
    use serde_json::json;
    let o = "ae".repeat(32);
    let e = "dc".repeat(32);
    let sig = crate::FunctionSignature {
        typed: json!({"safety":"safe","parameters":parameters(&"ac".repeat(32)),
        "result":{"result":[{"constant_hash":o},{"constant_hash":e}]}}),
    };
    let source = format!(
        "{{
        if 0 == slice::len(dst) {{ return Ok(Constant_{o}::EmptyRequest); }}
        if 0x0u64 == (file.left) {{ return Ok(Constant_{o}::Eof); }}
        if file.pause == file.left {{ file.pause = 0u64; return Err(Constant_{e}::Interrupted); }}
        if file.left == file.limit {{ return Err(Constant_{e}::InvalidAccess); }}
        dst[0] = file.tone;
        file.left = file.left - 0x1u64;
        Ok(Constant_{o}::Bytes(1u64))
    }}"
    );
    let parse = |s: &str| project(&sig, s, None, false);
    let (named, ast) = parse(&source).unwrap();
    assert_eq!(replay(&named).unwrap(), Some(ast.clone()));
    assert_eq!(
        ast["body"]["counter_fields"],
        json!({"available":"left","retry":"pause","failure":"limit"})
    );
    assert_eq!(
        parse(&source.replace("= file.left - 0x1u64", "-= 1u64"))
            .unwrap()
            .1,
        ast
    );
    let mut changed = sig.clone();
    changed.typed["parameters"][0]["name"] = json!("source");
    changed.typed["parameters"][1]["name"] = json!("output");
    let renamed = source.replace("file.", "source.").replace("dst", "output");
    let (text, body) = project(&changed, &renamed, None, false).unwrap();
    assert_eq!(replay(&text).unwrap(), Some(body));
    assert!(project(&changed, &source, None, false).is_err());
    assert!(parse(&renamed).is_err());
    assert_eq!(
        super::reader_contract(&sig.typed).unwrap(),
        super::read_prefix()
    );
    assert_ne!(
        super::reader_contract(&changed.typed).unwrap(),
        super::read_prefix()
    );
    changed.typed["parameters"][0]["name"] = json!("output");
    assert!(!super::reader_signature(&changed.typed));
    for (old, new) in [
        ("file.limit", "file.pause"),
        ("file.pause = 0", "file.limit = 0"),
        ("dst[0]", "dst[1]"),
        ("dst[0]", "#[cfg(any())] dst[0]"),
        ("file.left -", "file.limit -"),
        ("Bytes(1", "Bytes(2"),
        ("if 0 ==", "dst[0] = file.tone; if 0 =="),
        ("slice::len", "(slice::len)"),
    ] {
        assert!(
            source.contains(old) && parse(&source.replace(old, new)).is_err(),
            "{old} -> {new}"
        );
    }
    for bad in [json!("tone"), json!("pause"), json!(null)] {
        let mut stale = ast.clone();
        stale["body"]["counter_fields"]["failure"] = bad;
        assert!(super::canonical(&stale).is_err());
    }
}
