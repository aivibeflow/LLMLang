//! Validate the bounds, loan and progress of a shared slice traversal.
use super::super::lexical::{binding_ident, lexical_form, local_binding};
use super::{pull_body, single_binding, unary, Operation};
use crate::named_function_text::iterator_chain::reads;
use syn::{parse_quote, visit_mut::VisitMut, BinOp, Block, Expr, Ident, Pat, Stmt};

fn number(expr: &Expr, n: u64) -> bool {
    matches!(expr, Expr::Lit(x) if x.attrs.is_empty()
        && matches!(&x.lit, syn::Lit::Int(i) if i.suffix().is_empty() && i.base10_parse::<u64>().ok() == Some(n)))
}

fn assigned<'a>(stmt: &'a Stmt, index: &Ident) -> Option<&'a Expr> {
    let Stmt::Expr(Expr::Assign(step), Some(_)) = stmt else {
        return None;
    };
    (step.attrs.is_empty() && reads(&step.left, index)).then_some(step.right.as_ref())
}

fn increment(expr: &Expr, index: &Ident) -> Option<()> {
    let Expr::Binary(sum) = expr else {
        return None;
    };
    (sum.attrs.is_empty()
        && matches!(sum.op, BinOp::Add(_))
        && ((reads(&sum.left, index) && number(&sum.right, 1))
            || (number(&sum.left, 1) && reads(&sum.right, index))))
    .then_some(())
}

fn shared_index<'a>(expr: &'a Expr, input: &Ident) -> Option<&'a Expr> {
    let Expr::Reference(reference) = expr else {
        return None;
    };
    let Expr::Index(at) = reference.expr.as_ref() else {
        return None;
    };
    (reference.attrs.is_empty()
        && reference.mutability.is_none()
        && at.attrs.is_empty()
        && reads(&at.expr, input))
    .then_some(at.index.as_ref())
}

fn loan(expr: &Expr, input: &Ident, index: &Ident) -> Option<()> {
    reads(shared_index(expr, input)?, index).then_some(())
}

fn guarded_return(branch: &syn::ExprIf) -> Option<&Expr> {
    let [Stmt::Expr(Expr::Return(exit), Some(_))] = branch.then_branch.stmts.as_slice() else {
        return None;
    };
    if !branch.attrs.is_empty() || branch.else_branch.is_some() || !exit.attrs.is_empty() {
        return None;
    }
    exit.expr.as_deref()
}

fn local(stmt: &Stmt) -> Option<(&Ident, &Expr)> {
    let Stmt::Local(local) = stmt else {
        return None;
    };
    let init = local.init.as_ref()?;
    if !local.attrs.is_empty() || init.diverge.is_some() {
        return None;
    }
    Some((single_binding(&local.pat)?, &init.expr))
}

/// Accept a comparison in either orientation, preserving its strictness.
fn limit(expr: &Expr, index: &Ident, length: &Ident, exhausted: bool) -> Option<()> {
    let Expr::Binary(test) = expr else {
        return None;
    };
    let forward = reads(&test.left, index) && reads(&test.right, length);
    let reverse = reads(&test.right, index) && reads(&test.left, length);
    (test.attrs.is_empty()
        && if exhausted {
            matches!(test.op, BinOp::Eq(_)) && (forward || reverse)
        } else {
            matches!(test.op, BinOp::Lt(_)) && forward || matches!(test.op, BinOp::Gt(_)) && reverse
        })
    .then_some(())
}

/// Only simple local bindings and unqualified slot uses change names.
/// Replay the binding graph before returning a role projection.
fn project(block: &mut Block, slots: Vec<Ident>, roles: &[&str]) -> Option<()> {
    struct Rename(Vec<Ident>, Vec<Ident>);
    impl Rename {
        fn rename(&self, id: &mut Ident) {
            if let Some(i) = self.0.iter().position(|name| name == id) {
                *id = self.1[i].clone();
            }
        }
    }
    impl VisitMut for Rename {
        fn visit_expr_path_mut(&mut self, path: &mut syn::ExprPath) {
            if path.qself.is_none() && path.path.get_ident().is_some() {
                self.rename(&mut path.path.segments[0].ident);
            }
        }
        fn visit_pat_ident_mut(&mut self, pat: &mut syn::PatIdent) {
            self.rename(&mut pat.ident);
        }
    }
    let before = lexical_form(block.clone(), slots[..roles.len()].to_vec())?;
    let mut targets = roles
        .iter()
        .map(|name| binding_ident(name))
        .collect::<Option<Vec<_>>>()?;
    let parameters = targets.clone();
    let mut serial = roles.len();
    while targets.len() < slots.len() {
        let candidate = quote::format_ident!("local{}", serial);
        serial += 1;
        if !parameters.contains(&candidate) {
            targets.push(candidate);
        }
    }
    Rename(slots, targets).visit_block_mut(block);
    (lexical_form(block.clone(), parameters)? == before).then_some(())
}

fn measured<'a>(bound: &'a Stmt, input: &Ident) -> Option<&'a Ident> {
    let (length, size) = local(bound)?;
    let Expr::Call(call) = size else {
        return None;
    };
    if !super::super::byte_expression_source::slice_len_call(call)
        || call.args.len() != 1
        || !reads(&call.args[0], input)
    {
        return None;
    }
    Some(length)
}

pub(super) fn traversal(
    block: &mut Block,
    op: Operation,
    names: &[&str],
    roles: Option<&[&str]>,
) -> Option<()> {
    let mut slots = names
        .iter()
        .map(|name| binding_ident(name))
        .collect::<Option<Vec<_>>>()?;
    let input = slots.first()?;
    let [Stmt::Local(init), bound, tail @ ..] = block.stmts.as_mut_slice() else {
        return None;
    };
    let Pat::Type(typed) = &mut init.pat else {
        return None;
    };
    let Pat::Ident(cursor) = typed.pat.as_ref() else {
        return None;
    };
    let index = &cursor.ident;
    let zero = init.init.as_ref()?;
    if !init.attrs.is_empty()
        || !typed.attrs.is_empty()
        || !cursor.attrs.is_empty()
        || cursor.by_ref.is_some()
        || cursor.subpat.is_some()
        || cursor.mutability.is_none()
        || !local_binding(index)
        || zero.diverge.is_some()
        || !number(&zero.expr, 0)
        || !matches!(typed.ty.as_ref(), syn::Type::Path(t)
            if t.qself.is_none() && t.path.is_ident("USize"))
    {
        return None;
    }
    typed.ty = Box::new(parse_quote!(Usize));
    let length = measured(bound, input)?;
    let none: Ident = parse_quote!(None);
    let mut locals = vec![index.clone(), length.clone()];
    match (op, tail) {
        (Operation::SharedCursor, [Stmt::Expr(factory, None)]) => {
            let body = pull_body(factory)?;
            let [Stmt::Expr(Expr::If(stop), None), borrow, step, Stmt::Expr(result, None)] =
                body.stmts.as_slice()
            else {
                return None;
            };
            limit(&stop.cond, index, length, true)?;
            let (item, reference) = local(borrow)?;
            loan(reference, input, index)?;
            increment(assigned(step, index)?, index)?;
            if !reads(guarded_return(stop)?, &none) || !reads(unary(result, "Some")?, item) {
                return None;
            }
            locals.push(item.clone());
        }
        (
            Operation::SlicePosition,
            [Stmt::Expr(Expr::While(scan), None), Stmt::Expr(empty, None)],
        ) => {
            let [Stmt::Expr(Expr::If(found), None), step] = scan.body.stmts.as_slice() else {
                return None;
            };
            let Expr::Call(test) = found.cond.as_ref() else {
                return None;
            };
            if !scan.attrs.is_empty()
                || scan.label.is_some()
                || !reads(empty, &none)
                || !test.attrs.is_empty()
                || !reads(&test.func, slots.get(1)?)
                || test.args.len() != 1
                || !reads(unary(guarded_return(found)?, "Some")?, index)
            {
                return None;
            }
            limit(&scan.cond, index, length, false)?;
            loan(&test.args[0], input, index)?;
            increment(assigned(step, index)?, index)?;
        }
        _ => return None,
    }
    slots.extend(locals);
    if slots
        .iter()
        .enumerate()
        .any(|(i, id)| slots[..i].contains(id))
    {
        return None;
    }
    if let Some(roles) = roles {
        project(block, slots, roles)?;
    }
    Some(())
}

/// The scan, match and exhaustion paths carry separate index expressions.
/// Keep the original operands for verification, including incorrect progress.
pub struct SplitStep<'a> {
    pub start: Ident,
    pub end: Ident,
    pub length: Ident,
    pub callback_index: &'a Expr,
    pub segment: (&'a Expr, &'a Expr),
    pub resume: &'a Expr,
    pub next: &'a Expr,
    pub tail: (&'a Expr, &'a Expr),
    pub emitted: bool,
    pub finished: bool,
    slots: Vec<Ident>,
}

fn mutable(stmt: &mut Stmt, size: bool, named: bool) -> Option<(&Ident, &Expr)> {
    let Stmt::Local(local) = stmt else {
        return None;
    };
    let init = local.init.as_ref()?;
    let pattern = match &mut local.pat {
        Pat::Type(t) => {
            if !size || !t.attrs.is_empty() {
                return None;
            }
            let expected = if named { "USize" } else { "Usize" };
            if !matches!(t.ty.as_ref(), syn::Type::Path(p) if p.qself.is_none() && p.path.is_ident(expected))
            {
                return None;
            }
            if named {
                t.ty = Box::new(parse_quote!(Usize));
            }
            t.pat.as_ref()
        }
        p if !size || !named => p,
        _ => return None,
    };
    let Pat::Ident(id) = pattern else {
        return None;
    };
    if !local.attrs.is_empty()
        || !id.attrs.is_empty()
        || id.subpat.is_some()
        || id.by_ref.is_some()
        || id.mutability.is_none()
        || init.diverge.is_some()
    {
        return None;
    }
    Some((&id.ident, &init.expr))
}

fn boolean(expr: &Expr) -> Option<bool> {
    let Expr::Lit(literal) = expr else {
        return None;
    };
    let syn::Lit::Bool(flag) = &literal.lit else {
        return None;
    };
    literal.attrs.is_empty().then_some(flag.value)
}

fn range<'a>(expr: &'a Expr, input: &Ident) -> Option<(&'a Expr, &'a Expr)> {
    let Expr::Range(interval) = shared_index(expr, input)? else {
        return None;
    };
    if !interval.attrs.is_empty() || !matches!(interval.limits, syn::RangeLimits::HalfOpen(_)) {
        return None;
    }
    Some((interval.start.as_deref()?, interval.end.as_deref()?))
}

fn inspect_split<'a>(block: &'a mut Block, names: [&str; 2], named: bool) -> Option<SplitStep<'a>> {
    let input = binding_ident(names[0])?;
    let callback = binding_ident(names[1])?;
    let [measure, origin, flag, Stmt::Expr(factory, None)] = block.stmts.as_mut_slice() else {
        return None;
    };
    let length = measured(measure, &input)?;
    let (start, initial) = mutable(origin, true, named)?;
    let (done, empty) = mutable(flag, false, named)?;
    if !number(initial, 0) || boolean(empty)? {
        return None;
    }
    let body = pull_body(factory)?;
    let [Stmt::Expr(Expr::If(stop), None), cursor, Stmt::Expr(Expr::While(scan), None), finish, Stmt::Expr(tail, None)] =
        body.stmts.as_mut_slice()
    else {
        return None;
    };
    let none: Ident = parse_quote!(None);
    let (end, position) = mutable(cursor, true, named)?;
    if !reads(&stop.cond, done)
        || !reads(guarded_return(stop)?, &none)
        || !reads(position, start)
        || !scan.attrs.is_empty()
        || scan.label.is_some()
    {
        return None;
    }
    limit(&scan.cond, end, length, false)?;
    let [Stmt::Expr(Expr::If(found), None), progress] = scan.body.stmts.as_slice() else {
        return None;
    };
    let Expr::Call(test) = found.cond.as_ref() else {
        return None;
    };
    if !found.attrs.is_empty()
        || found.else_branch.is_some()
        || !test.attrs.is_empty()
        || test.args.len() != 1
        || !reads(&test.func, &callback)
    {
        return None;
    }
    let [borrow, consume, Stmt::Expr(Expr::Return(exit), Some(_))] =
        found.then_branch.stmts.as_slice()
    else {
        return None;
    };
    let (part, interval) = local(borrow)?;
    let slots = vec![
        input.clone(),
        callback,
        length.clone(),
        start.clone(),
        done.clone(),
        end.clone(),
        part.clone(),
    ];
    for (i, id) in slots.iter().enumerate() {
        let name = id.to_string();
        if slots[..i].contains(id)
            || binding_ident(&name).is_none()
            || name.starts_with("llmlang_source_")
        {
            return None;
        }
    }
    if !exit.attrs.is_empty() {
        return None;
    }
    let result = exit.expr.as_deref()?;
    let emitted = if reads(result, &none) {
        false
    } else {
        reads(unary(result, "Some")?, part).then_some(true)?
    };
    Some(SplitStep {
        start: start.clone(),
        end: end.clone(),
        length: length.clone(),
        callback_index: shared_index(&test.args[0], &input)?,
        segment: range(interval, &input)?,
        resume: assigned(consume, start)?,
        next: assigned(progress, end)?,
        tail: range(unary(tail, "Some")?, &input)?,
        emitted,
        finished: boolean(assigned(finish, done)?)?,
        slots,
    })
}

/// Derive verification inputs from a lowered block without applying the
/// stricter named-source progress checks that would hide countermodels.
pub fn split_step<'a>(block: &'a mut Block, names: [&str; 2]) -> Option<SplitStep<'a>> {
    super::super::lexical::Ungroup.visit_block_mut(block);
    inspect_split(block, names, false)
}

pub(super) fn split(block: &mut Block, names: &[&str], roles: Option<&[&str]>) -> Option<()> {
    let s = inspect_split(block, names.try_into().ok()?, true)?;
    if !s.emitted
        || !s.finished
        || !reads(s.callback_index, &s.end)
        || !reads(s.segment.0, &s.start)
        || !reads(s.segment.1, &s.end)
        || !reads(s.tail.0, &s.start)
        || !reads(s.tail.1, &s.length)
    {
        return None;
    }
    increment(s.resume, &s.end)?;
    increment(s.next, &s.end)?;
    let slots = s.slots;
    if let Some(roles) = roles {
        project(block, slots, roles)?;
    }
    Some(())
}

/// A for-loop pulls its receiver before binding each payload. The item may
/// shadow that receiver but cannot hide the counter or the invoked callback.
pub(super) fn iterator_position(block: &mut Block, names: &[&str], roles: &[&str]) -> Option<()> {
    let [receiver, callback] = names else {
        return None;
    };
    let receiver = binding_ident(receiver)?;
    let callback = binding_ident(callback)?;
    let [init, Stmt::Expr(Expr::ForLoop(scan), None), Stmt::Expr(empty, None)] =
        block.stmts.as_mut_slice()
    else {
        return None;
    };
    let (counter, start) = mutable(init, true, true)?;
    let item = single_binding(&scan.pat)?.clone();
    if !number(start, 0)
        || receiver == callback
        || counter == &receiver
        || counter == &callback
        || item == callback
        || &item == counter
        || !reads(empty, &parse_quote!(None))
        || !scan.attrs.is_empty()
        || scan.label.is_some()
        || !reads(&scan.expr, &receiver)
    {
        return None;
    }
    let [Stmt::Expr(Expr::If(hit), None), progress] = scan.body.stmts.as_mut_slice() else {
        return None;
    };
    if !reads(unary(guarded_return(hit)?, "Some")?, counter) {
        return None;
    }
    let Expr::Call(test) = hit.cond.as_mut() else {
        return None;
    };
    if !test.attrs.is_empty()
        || !reads(&test.func, &callback)
        || test.args.len() != 1
        || !reads(&test.args[0], &item)
    {
        return None;
    }
    increment(assigned(progress, counter)?, counter)?;
    let mut slots = vec![receiver, callback, counter.clone()];
    if item == slots[0] {
        let fresh = (0..=slots.len())
            .map(|i| quote::format_ident!("payload{}", i))
            .find(|id| !slots.contains(id))?;
        let Pat::Ident(binding) = scan.pat.as_mut() else {
            return None;
        };
        binding.ident = fresh.clone();
        test.args[0] = parse_quote!(#fresh);
        slots.push(fresh);
    } else {
        slots.push(item);
    }
    project(block, slots, roles)
}
