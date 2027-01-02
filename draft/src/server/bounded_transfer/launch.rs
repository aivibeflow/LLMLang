//! Lexical obligations for synchronous calls in a matched transfer region.
//! The enclosing source checks establish branches, ranges and call forms.
//! Replay initialized storage before tracking the scope of its loans.
//! No descriptor acquisition, native stack allocation or progress is implied.
use super::*;
use std::collections::BTreeMap;
use syn::{visit_mut::{self, VisitMut}, ExprCall, Pat};

fn name(expr: &Expr) -> Option<String> {
    let Expr::Path(path) = expr else { return None };
    if path.qself.is_some() || !path.attrs.is_empty() { return None }
    Some(path.path.get_ident()?.to_string().trim_start_matches("r#").into())
}

fn number(expr: &Expr) -> Option<usize> {
    let Expr::Lit(lit) = expr else { return None };
    let syn::Lit::Int(i) = &lit.lit else { return None };
    i.base10_parse().ok()
}

#[derive(Default)]
struct Locals {
    formatter: String,
    read: String,
    write: String,
    live: BTreeMap<String, usize>,
    calls: Vec<Value>,
    edges: Vec<Value>,
    loops: Vec<(Option<String>, BTreeMap<String, usize>)>,
    invalid: bool,
}

impl Locals {
    // Only direct, synchronous references are eligible. A reference stored
    // in a local, moved out or passed via an unknown call rejects the walk.
    fn call(&mut self, call: &ExprCall) -> Option<()> {
        let args = &call.args;
        let arity = args.len();
        let callee = crate::sequence_proof::direct_callee(call, arity).ok()?;
        if callee == native::SLICE_LEN {
            if arity != 1 { return None }
            return self.live.contains_key(&name(args.first()?)?).then_some(());
        }
        let role = callee.replace("::", ".");
        let (exclusive, fd) = match arity {
            3 if role == self.read || role == self.write => (role == self.read, Some(number(args.first()?)?)),
            2 if role == self.formatter => (true, None),
            _ => return None,
        };
        let Expr::Reference(reference) = args.get(1)? else { return None };
        if reference.mutability.is_some() != exclusive { return None }
        let storage = match reference.expr.as_ref() {
            Expr::Index(slice) if !exclusive => name(&slice.expr)?,
            value if exclusive => name(value)?,
            _ => return None,
        };
        let capacity = self.live.get(&storage)?;
        self.calls.push(json!({
            "role":role, "descriptor":fd, "storage":storage, "capacity":capacity,
            "loan":if exclusive {"exclusive"} else {"shared"},
            "loan_end":"call_return", "loop_depth":self.loops.len(),
            "operand":reference.expr.to_token_stream().to_string(),
        }));
        Some(())
    }
}

impl VisitMut for Locals {
    fn visit_block_mut(&mut self, block: &mut Block) {
        let outer = self.live.clone();
        for statement in &mut block.stmts {
            if let Stmt::Local(local) = statement {
                let Pat::Ident(binding) = &local.pat else { self.invalid = true; return };
                let id = binding.ident.to_string().trim_start_matches("r#").to_owned();
                if self.live.contains_key(&id) { self.invalid = true; return }
                if let Some(init) = &local.init {
                    if let Expr::Repeat(array) = init.expr.as_ref() {
                        let Ok(size) = zeroed_capacity(array) else { self.invalid = true; return };
                        if binding.mutability.is_none() || init.diverge.is_some() { self.invalid = true; return }
                        self.live.insert(id, size);
                        continue;
                    }
                }
            }
            self.visit_stmt_mut(statement);
        }
        self.live = outer;
    }

    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Call(call) => {
                if self.call(call).is_none() { self.invalid = true }
                return;
            }
            Expr::Reference(_) => self.invalid = true,
            Expr::Path(_) if name(expr).is_some_and(|id| self.live.contains_key(&id)) =>
                self.invalid = true,
            Expr::Loop(_) | Expr::While(_) => {
                let label = match &*expr {
                    Expr::Loop(item) => &item.label,
                    Expr::While(item) => &item.label,
                    _ => unreachable!(),
                };
                self.loops.push((label.as_ref().map(|l| l.name.to_string()), self.live.clone()));
                visit_mut::visit_expr_mut(self, expr);
                let (_, entry) = self.loops.pop().unwrap();
                if self.live != entry { self.invalid = true }
                return;
            }
            Expr::Continue(_) | Expr::Break(_) | Expr::Return(_) => {
                let empty = BTreeMap::new();
                let after = if let Expr::Return(_) = &*expr {
                    &empty
                } else {
                    let label = match &*expr {
                        Expr::Continue(item) => &item.label,
                        Expr::Break(item) => &item.label,
                        _ => unreachable!(),
                    };
                    let target = self.loops.iter().rev().find(|(name, _)|
                        label.as_ref().is_none_or(|l| Some(l.to_string()) == *name));
                    let Some((_, entry)) = target else { self.invalid = true; return };
                    if entry.iter().any(|(id, size)| self.live.get(id) != Some(size)) {
                        self.invalid = true;
                    }
                    entry
                };
                self.edges.push(json!({"control":expr.to_token_stream().to_string(),
                    "loop_depth":self.loops.len(),"live_before":self.live,"live_after":after}));
            }
            _ => {}
        }
        visit_mut::visit_expr_mut(self, expr);
    }
}

pub(super) fn collect(body: &Block, formatter: &str, transfer: &Transfer) -> Value {
    let mut state = Locals { read: transfer.input.clone(), write: transfer.output.clone(), formatter: formatter.to_owned(), ..Locals::default() };
    state.visit_block_mut(&mut body.clone());
    if state.invalid || !state.live.is_empty() { return Value::Null }
    json!({"calls":state.calls, "edges":state.edges})
}

pub(super) fn replay(transfer: &Value, diagnostic: &Value, locals: Value) -> Result<Value> {
    let providers = &transfer["providers"];
    let bad = || validation("unresolved array lifetime or selected transfer provider");
    if diagnostic["status"] != "CHECKED_CONDITIONAL"
        || providers["status"] != "CHECKED_CONDITIONAL"
        || diagnostic["transfer_query"] != providers["query_hash"]
    { return Err(bad()) }
    let formatter = diagnostic["requirement"]["qualified_interface"]
        .as_str().ok_or_else(bad)?.replace("::", ".");
    let mut seen_formatter = false;
    let mut missing = Vec::new();
    for site in locals["calls"].as_array().ok_or_else(bad)? {
        let role = site["role"].as_str().ok_or_else(bad)?;
        if role == formatter {
            if seen_formatter || site["capacity"] != diagnostic["capacity"]
                || site["loan"] != "exclusive" || !site["descriptor"].is_null() {
                return Err(bad());
            }
            seen_formatter = true;
            continue;
        }
        let selected = &providers["calls"][role];
        let fd = site["descriptor"].as_u64().ok_or_else(bad)?;
        let access = if selected["correspondence"]["conditional_transfer"]["requires_writable_buffer"]
            .as_bool().ok_or_else(bad)? { "read" } else { "write" };
        if (access == "read") != (site["loan"] == "exclusive") { return Err(bad()) }
        missing.push(json!({"descriptor":fd,"access":access,"role":role,
            "implementation":selected["implementation"],"storage":site["storage"],
            "reason":"no selected inherited slot identity, access and stability evidence"}));
    }
    if !seen_formatter || missing.is_empty() { return Err(bad()) }
    let mut result = json!({"status":"BLOCKED","application_admitted":false,
        "transfer_query":providers["query_hash"],"diagnostic_query":diagnostic["query_hash"],
        "target":diagnostic["target"],"source_hash":transfer["source_hash"],
        "locals":locals,"missing_launch_loans":missing,
        "requires":["synchronous non-retaining calls","native frame allocation and lifetime"]});
    result["query_hash"] = json!(hash(&("llmlang-transfer-launch/v1",&result))?);
    Ok(result)
}

#[test]
fn loan_walk_requires_direct_calls_with_exact_operands() {
    let mut locals = Locals {
        read: "ports.take".into(),
        write: "ports.send".into(),
        formatter: "render.reason".into(),
        ..Locals::default()
    };
    locals.live.insert("packet".into(), 17);
    for call in [
        parse_quote!(slice::len(packet)),
        parse_quote!(ports::take(0, &mut packet, room)),
        parse_quote!(ports::send(1, &packet[..n], n)),
        parse_quote!(render::reason(code, &mut packet)),
    ] {
        assert!(locals.call(&call).is_some());
    }
    assert_eq!(locals.calls.len(), 3);
    for call in [
        parse_quote!(slice::len(other)),
        parse_quote!(slice::len(packet, &mut packet)),
        parse_quote!(slice::len::<u8>(packet)),
        parse_quote!(::slice::len(packet)),
        parse_quote!(ports::take(0, &mut packet)),
        parse_quote!(ports::take(0, &packet, room)),
        parse_quote!(ports::send(1, &packet[..n], n, &mut packet)),
        parse_quote!(render::reason(code, &mut packet, packet)),
    ] {
        assert!(locals.call(&call).is_none());
    }
    assert_eq!(locals.calls.len(), 3);
}
