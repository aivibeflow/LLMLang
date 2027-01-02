//! Check a single advancing cursor over an exclusive suffix. A transition
//! may only observe the result of the one pinned call in this iteration.
use super::{FileReadExactCandidate, TransferFields};
use crate::canonical_ast::binding_ident;
use serde_json::Value;
use syn::{
    parse_quote, visit_mut::VisitMut, BinOp, Block, Expr, Ident, Lit, Member, Pat, Path, Stmt, Type,
};

fn simple(path: &Path, parts: &[&str]) -> bool {
    path.leading_colon.is_none()
        && path.segments.len() == parts.len()
        && path
            .segments
            .iter()
            .zip(parts)
            .all(|(s, name)| s.arguments.is_none() && s.ident == *name)
}

fn operand(e: &Expr, id: &Ident) -> bool {
    matches!(e, Expr::Path(p) if p.qself.is_none() && p.path.is_ident(id))
}

fn cast<'a>(e: &'a Expr, name: &str) -> Option<&'a Expr> {
    let Expr::Cast(c) = e else { return None };
    let Type::Path(t) = c.ty.as_ref() else {
        return None;
    };
    (t.qself.is_none() && t.path.is_ident(name)).then_some(&c.expr)
}

fn binding(pat: &Pat, mutable: bool) -> Option<&Ident> {
    let Pat::Ident(id) = pat else { return None };
    if id.by_ref.is_some() || id.subpat.is_some() || id.mutability.is_some() != mutable {
        return None;
    }
    binding_ident(&id.ident.to_string())?;
    Some(&id.ident)
}

fn local(stmt: &Stmt, mutable: bool) -> Option<(&Ident, &Expr)> {
    let Stmt::Local(l) = stmt else { return None };
    let init = l.init.as_ref()?;
    init.diverge
        .is_none()
        .then_some((binding(&l.pat, mutable)?, init.expr.as_ref()))
}

/// Consume a straight-line chain of immutable moves backwards from its
/// only use. The remaining prefix must independently feed the producer.
/// No skipped statement or earlier use of a moved value is permitted.
fn producer<'a>(mut expr: &'a Expr, mut prefix: &'a [Stmt]) -> Option<(&'a Expr, usize)> {
    while let Some((stmt, rest)) = prefix.split_last() {
        let (name, init) = local(stmt, false)?;
        if !operand(expr, name) {
            break;
        }
        expr = init;
        prefix = rest;
    }
    Some((expr, prefix.len()))
}

pub(super) fn matched_value(body: &Block) -> Option<(&Expr, usize)> {
    let (Stmt::Expr(Expr::Match(branches), _), prep) = body.stmts.split_last()? else {
        return None;
    };
    producer(&branches.expr, prep)
}

fn suffix(expr: &Expr, buffer: &Ident, cursor: &Ident) -> Option<()> {
    let Expr::Reference(r) = expr else {
        return None;
    };
    r.mutability?;
    let Expr::Index(index) = r.expr.as_ref() else {
        return None;
    };
    let Expr::Range(range) = index.index.as_ref() else {
        return None;
    };
    (operand(&index.expr, buffer)
        && range.end.is_none()
        && matches!(range.limits, syn::RangeLimits::HalfOpen(_))
        && operand(cast(range.start.as_deref()?, "USize")?, cursor))
    .then_some(())
}

fn payload<'a>(pat: &'a Pat, parts: &[&str]) -> Option<&'a Pat> {
    let Pat::TupleStruct(p) = pat else {
        return None;
    };
    (p.qself.is_none() && simple(&p.path, parts) && p.elems.len() == 1).then(|| &p.elems[0])
}

fn variant(pat: &Pat, ty: &str, name: &str) -> bool {
    matches!(pat, Pat::Path(p) if p.qself.is_none() && simple(&p.path, &[ty,name]))
}

fn advance(e: &Expr, cursor: &Ident, count: &Ident) -> bool {
    match e {
        Expr::Binary(b) if matches!(b.op, BinOp::AddAssign(_)) => {
            operand(&b.left, cursor) && operand(&b.right, count)
        }
        Expr::Assign(a) if operand(&a.left, cursor) => matches!(a.right.as_ref(), Expr::Binary(b)
            if matches!(b.op,BinOp::Add(_)) && operand(&b.left,cursor) && operand(&b.right,count)),
        _ => false,
    }
}

fn result_value<'a>(e: &'a Expr, kind: &str) -> Option<&'a Expr> {
    let Expr::Call(call) = e else { return None };
    let Expr::Path(p) = call.func.as_ref() else {
        return None;
    };
    (p.qself.is_none() && p.path.is_ident(kind) && call.args.len() == 1).then(|| &call.args[0])
}

fn failure(
    e: &Expr,
    op: &FileReadExactCandidate,
    cursor: &Ident,
    cause: Option<&Ident>,
) -> Option<TransferFields> {
    let Expr::Return(ret) = e else { return None };
    let Expr::Struct(record) = result_value(ret.expr.as_deref()?, "Err")? else {
        return None;
    };
    if record.qself.is_some()
        || record.rest.is_some()
        || record.dot2_token.is_some()
        || !record
            .path
            .is_ident(&format!("Record_{}", op.transfer_error)[..])
    {
        return None;
    }
    let (mut error, mut progress) = (None, None);
    for f in &record.fields {
        let Member::Named(name) = &f.member else {
            return None;
        };
        if operand(&f.expr, cursor) {
            if progress.replace(name.to_string()).is_some() {
                return None;
            }
        } else {
            let expected = match cause {
                Some(id) => operand(&f.expr, id),
                None => matches!(&f.expr, Expr::Path(p) if p.qself.is_none()
                    && simple(&p.path, &[&format!("Constant_{}",op.cause),"UnexpectedEof"])),
            };
            if !expected || error.replace(name.to_string()).is_some() {
                return None;
            }
        }
    }
    let fields = TransferFields {
        error: error?,
        progress: progress?,
    };
    fields.validate().ok()?;
    Some(fields)
}

// Success cases are disjoint. The general error arm must follow interruption.
fn exits(arms: &[syn::Arm], op: &FileReadExactCandidate, cursor: &Ident) -> Option<TransferFields> {
    let outcome = format!("Constant_{}", op.outcome);
    let error = format!("Constant_{}", op.cause);
    let (mut progress, mut eof, mut retry, mut propagate) = (false, None, false, None);
    for arm in arms {
        if arm.guard.is_some() {
            return None;
        }
        if let Some(ok) = payload(&arm.pat, &["Ok"]) {
            if let Some(value) = payload(ok, &[&outcome, "Bytes"]) {
                let count = binding(value, false)?;
                if progress || count == cursor || !advance(&arm.body, cursor, count) {
                    return None;
                }
                progress = true;
            } else {
                let Pat::Or(p) = ok else { return None };
                if eof.is_some()
                    || p.cases.len() != 2
                    || !["Eof", "EmptyRequest"]
                        .iter()
                        .all(|name| p.cases.iter().any(|v| variant(v, &outcome, name)))
                {
                    return None;
                }
                eof = Some(failure(&arm.body, op, cursor, None)?);
            }
        } else {
            let err = payload(&arm.pat, &["Err"])?;
            if variant(err, &error, "Interrupted") {
                if retry || !matches!(arm.body.as_ref(), Expr::Continue(c) if c.label.is_none()) {
                    return None;
                }
                retry = true;
            } else {
                let cause = binding(err, false)?;
                if !retry || propagate.is_some() || cause == cursor {
                    return None;
                }
                propagate = Some(failure(&arm.body, op, cursor, Some(cause))?);
            }
        }
    }
    let fields = eof?;
    (progress && retry && fields == propagate?).then_some(fields)
}

pub(super) fn check(
    block: &mut Block,
    signature: &Value,
    op: &FileReadExactCandidate,
    selected: Option<&Path>,
) -> Option<TransferFields> {
    // Never admit conditional removal of a checked use or effect.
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
    let formal = |i: usize| binding_ident(signature["parameters"][i]["name"].as_str()?);
    let (source, buffer) = (formal(0)?, formal(1)?);
    let [start, extent, Stmt::Expr(Expr::While(repeat), _), Stmt::Expr(done, None)] =
        block.stmts.as_mut_slice()
    else {
        return None;
    };
    if repeat.label.is_some()
        || !matches!(result_value(done,"Ok")?,Expr::Tuple(t) if t.elems.is_empty())
    {
        return None;
    }
    let (cursor, initial) = local(start, true)?;
    if !matches!(initial,Expr::Lit(l) if matches!(&l.lit,Lit::Int(i) if i.suffix()=="u64" && i.base10_parse::<u64>().ok()==Some(0)))
    {
        return None;
    }
    let (length, size) = local(extent, false)?;
    let Expr::Call(len) = cast(size, "U64")? else {
        return None;
    };
    if !matches!(len.func.as_ref(), Expr::Path(p) if p.qself.is_none() && simple(&p.path,&["slice","len"]))
        || len.args.len() != 1
        || !operand(&len.args[0], &buffer)
    {
        return None;
    }
    let Expr::Binary(guard) = repeat.cond.as_ref() else {
        return None;
    };
    match guard.op {
        BinOp::Lt(_) if operand(&guard.left, cursor) && operand(&guard.right, length) => (),
        BinOp::Gt(_) if operand(&guard.left, length) && operand(&guard.right, cursor) => (),
        _ => return None,
    }

    let (value, slot_index) = matched_value(&repeat.body)?;
    let (Stmt::Expr(Expr::Match(branches), _), prep) = repeat.body.stmts.split_last()? else {
        return None;
    };
    let mut scope = std::collections::BTreeSet::new();
    let symbol = format!("llmlang_source_{}", op.reader.impl_hash);
    let locals = prep.iter().map(|stmt| local(stmt, false).map(|(id, _)| id));
    for id in [&source, &buffer, cursor, length]
        .into_iter()
        .map(Some)
        .chain(locals)
    {
        let id = id?;
        if !scope.insert(id)
            || id == "call"
            || id == "slice"
            || id == symbol.as_str()
            || selected
                .and_then(|p| p.segments.first())
                .is_some_and(|s| s.ident == *id)
        {
            return None;
        }
    }
    let fields = exits(&branches.arms, op, cursor)?;
    let Expr::Call(call) = value else {
        return None;
    };
    use super::ReaderTarget;
    let implementation = &op.reader.impl_hash;
    let contract = &op.reader.required_contract_hash;
    let slot = match ReaderTarget::from_call(call, 2).ok()? {
        ReaderTarget::Pinned(pin) if pin == op.reader => 2,
        ReaderTarget::Interface(name)
            if name == crate::canonical_ast::package_call::qualified_name(selected?)? => 0,
        _ => return None,
    };
    let receiver = &call.args[slot];
    let argument = &call.args[slot + 1];
    if !operand(receiver, &source) {
        return None;
    }
    let (borrow, unused) = producer(argument, &prep[..slot_index])?;
    if unused != 0 {
        return None;
    }
    suffix(borrow, &buffer, cursor)?;
    // Rewrite only the producer. Keep the checked moves and their scopes.
    let pinned_call = parse_quote!(call(#implementation,#contract,#receiver,#argument));
    match repeat.body.stmts.get_mut(slot_index)? {
        Stmt::Local(local) => *local.init.as_mut()?.expr = pinned_call,
        Stmt::Expr(Expr::Match(branches), _) => *branches.expr = pinned_call,
        _ => return None,
    }
    Some(fields)
}

#[test]
fn renamed_suffix_tracks_progress_and_disjoint_exits() {
    use crate::canonical_ast::{memory_read, DirectCall};
    let mut sig = memory_read::exact_signature(&"ab".repeat(32), &"cd".repeat(32));
    sig["parameters"][0]["name"] = serde_json::json!("stream");
    sig["parameters"][1]["name"] = serde_json::json!("out");
    let (o, e, t) = ("aa".repeat(32), "bb".repeat(32), "cd".repeat(32));
    let provider = DirectCall {
        impl_hash: "ef".repeat(32),
        required_contract_hash: memory_read::read_prefix().into(),
    };
    let src = format!(
        "{{
        let mut pos = 0u64;
        let end = slice::len(out) as U64;
        while end > pos {{
            let tail = &mut out[pos as USize..];
            match input::next(stream,tail) {{
                Err(Constant_{e}::Interrupted) => continue,
                Ok(Constant_{o}::Bytes(n)) => pos = pos + n,
                Err(problem) => return Err(Record_{t} {{ transferred:pos,cause:problem }}),
                Ok(Constant_{o}::EmptyRequest | Constant_{o}::Eof) =>
                    return Err(Record_{t} {{cause:Constant_{e}::UnexpectedEof,transferred:pos}}),
            }}
        }}
        Ok(())
    }}"
    );
    let project = |text: &str| {
        super::project_source(&sig, text, Some((provider.clone(), "input.next".into())))
    };
    let (named, op) = project(&src).unwrap();
    use super::{reader_target, ReaderTarget};
    assert_eq!(
        reader_target(&src).unwrap(),
        ReaderTarget::Interface("input.next".into())
    );
    assert_eq!(
        reader_target(&named).unwrap(),
        ReaderTarget::Pinned(provider.clone())
    );
    assert!(reader_target(&named.replace("call (", "other (")).is_err());
    assert!(reader_target(&src.replace("input::next", "input::next::<u64>")).is_err());
    assert!(super::project_source(&sig, &src, None).is_err());
    assert!(op.pinned_body().unwrap()["body"]
        .get("transfer_fields")
        .is_none());
    let variant = src
        .replace("transferred:", "total:")
        .replace("cause:", "reason:");
    assert!(project(&variant).is_err());
    let stream =
        |text: &str| super::project_loop(&sig, text, Some((provider.clone(), "input.next".into())));
    let (_, renamed) = stream(&variant).unwrap();
    let mut ast = renamed.pinned_body().unwrap();
    assert_eq!(
        ast["body"]["transfer_fields"],
        serde_json::json!({"error":"reason","progress":"total"})
    );
    assert_eq!(
        FileReadExactCandidate::from_pinned_body(&ast).unwrap(),
        renamed
    );
    assert!(FileReadExactCandidate::from_body(&ast).is_err());
    for bad in [
        variant.replacen("reason:", "other:", 1),
        variant.replace("total:", "reason:"),
    ] {
        assert!(stream(&bad).is_err());
    }
    ast["body"]["transfer_fields"]["error"] = serde_json::json!("total");
    assert!(FileReadExactCandidate::from_pinned_body(&ast).is_err());
    assert_eq!(
        super::project_source(&sig, &named, None).unwrap(),
        (named.clone(), op.clone())
    );
    assert_eq!(
        project(
            &src.replace("pos = pos + n", "pos += n")
                .replace("end > pos", "pos < end")
        )
        .unwrap()
        .1,
        op
    );
    let moved = src.replace(
        "match input::next(stream,tail)",
        "let part = tail; let result = input::next(stream,part); let step = result; match step",
    );
    let (text, projected) = project(&moved).unwrap();
    assert_eq!(projected, op);
    assert_eq!(
        reader_target(&text).unwrap(),
        ReaderTarget::Pinned(provider.clone())
    );
    assert_eq!(
        super::project_source(&sig, &text, None).unwrap(),
        (text, op)
    );
    for (from, to) in [
        ("stream,part", "stream,tail"),
        ("match step", "match result"),
        ("let part", "let mut part"),
        (
            "let step",
            "let hidden = input::next(stream,part); let step",
        ),
        ("result", "pos"),
        ("let step = result", "let step = other(result)"),
    ] {
        assert!(moved.contains(from) && project(&moved.replace(from, to)).is_err());
    }
    assert!(project(&named.replace(&provider.impl_hash, &"ff".repeat(32))).is_err());
    for (a, b) in [
        ("pos as", "end as"),
        ("tail", "input"),
        ("tail", "out"),
        ("end >", "end >="),
        ("pos + n", "end + n"),
        ("Bytes(n)", "Bytes(pos)"),
        ("transferred:pos", "transferred:end"),
        ("cause:problem", "cause:pos"),
        ("continue", "break"),
        ("let tail", "#[cfg(any())] let tail"),
        ("stream,tail", "stream,out"),
        ("while end", "let saved = stream; while end"),
        ("Err(problem)", "Err(problem) if true"),
    ] {
        assert!(
            src.contains(a) && project(&src.replace(a, b)).is_err(),
            "{a} -> {b}"
        );
    }
    let catch =
        format!("Err(problem) => return Err(Record_{t} {{ transferred:pos,cause:problem }}),");
    let reordered = src.replace(&catch, "").replace(
        "match input::next(stream,tail) {",
        &format!("match input::next(stream,tail) {{ {catch}"),
    );
    assert!(project(&reordered).is_err());
}
