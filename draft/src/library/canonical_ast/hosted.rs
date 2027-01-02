//! Closed Linux hosted operations. The binder environment is lexical. Cold
//! values can only move between locals or into the registered pair runner.
use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{
    invalid,
    named_function_text::{NamedFunctionText, TEXT_VERSION},
    Result,
};
use quote::ToTokens;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::visit_mut::VisitMut;
use syn::{Block, Expr, Pat, Stmt};

pub const KIND: &str = "hosted_execution";
pub fn recognizes(text: &NamedFunctionText) -> bool {
    text.package_references
        .iter()
        .any(|p| registration(&p.qualified_interface).is_some())
}
pub fn operation(interface: &str) -> Option<&str> {
    let (slot, op) = interface.rsplit_once('.')?;
    crate::primitive::authorized_owner(slot).then_some(op)
}

pub fn registration(interface: &str) -> Option<String> {
    let name = format!("builtin__{}", operation(interface)?);
    crate::primitive::hosted_signature(&name).map(|_| name)
}
fn bad() -> crate::Error {
    invalid("invalid hosted operand, capture, effect or ownership transfer")
}
fn binding(name: &str) -> Result<String> {
    super::lexical::binding_ident(name).map(|id| id.to_string()).ok_or_else(bad)
}
fn binder(p: &Pat) -> Result<String> {
    let Pat::Ident(v) = p else { return Err(bad()) };
    if !v.attrs.is_empty() || v.by_ref.is_some() || v.mutability.is_some() || v.subpat.is_some() {
        return Err(bad());
    }
    binding(&v.ident.to_string())
}
fn path(e: &Expr) -> Result<String> {
    let Expr::Path(p) = e else { return Err(bad()) };
    if p.attrs.is_empty() && p.qself.is_none() {
        if let Some(id) = p.path.get_ident() {
            return Ok(id.to_string());
        }
    }
    crate::named_function_text::plain_qualified_call(p).ok_or_else(bad)
}
fn literal<'a>(e: &'a Expr, suffix: &str) -> Result<&'a syn::LitInt> {
    let Expr::Lit(v) = e else { return Err(bad()) };
    let syn::Lit::Int(i) = &v.lit else {
        return Err(bad());
    };
    if !v.attrs.is_empty() || i.suffix() != suffix {
        return Err(bad());
    }
    Ok(i)
}
fn int(e: &Expr, suffix: &str) -> Result<i64> {
    literal(e, suffix)?.base10_parse().map_err(|_| bad())
}
fn variant<'a>(arm: &'a syn::Arm, name: &str) -> Result<&'a Pat> {
    let Pat::TupleStruct(p) = &arm.pat else {
        return Err(bad());
    };
    if !arm.attrs.is_empty()
        || arm.guard.is_some()
        || !p.attrs.is_empty()
        || p.qself.is_some()
        || !p.path.is_ident(name)
        || p.elems.len() != 1
    {
        return Err(bad());
    }
    Ok(&p.elems[0])
}
#[derive(Default)]
struct Parser {
    locals: BTreeMap<String, (usize, String)>,
    consumed: BTreeSet<usize>,
    refs: BTreeSet<String>,
    mode: &'static str,
    owner: Option<Value>,
}
impl Parser {
    fn bind(&mut self, name: String, ty: &str) -> Result<usize> {
        let id = self.locals.len();
        if self.locals.insert(name, (id, ty.into())).is_some() {
            return Err(bad());
        }
        Ok(id)
    }
    fn read(&mut self, e: &Expr, ty: &str) -> Result<Value> {
        let &(id, ref t) = self.locals.get(&path(e)?).ok_or_else(bad)?;
        if ty != t || ty == "ComputationI64" && !self.consumed.insert(id) {
            return Err(bad());
        }
        Ok(json!({"kind":if ty=="ComputationI64"{"move"}else{"binding"},"id":id,"type":ty}))
    }
    fn call(&mut self, e: &Expr, awaited: bool) -> Result<(String, Value)> {
        let Expr::Call(c) = e else { return Err(bad()) };
        if !c.attrs.is_empty() {
            return Err(bad());
        }
        let name = path(&c.func)?;
        let (params, result) = if let Some(raw) = registration(&name) {
            let signature = crate::signature::decode_signature(
                crate::primitive::hosted_signature(&raw).unwrap(),
            )?;
            if (signature["callable_kind"] == "async") != awaited {
                return Err(bad());
            }
            let op = operation(&name).ok_or_else(bad)?;
            let allowed = match self.mode {
                "task" => {
                    op.starts_with("task_completion")
                        || matches!(op, "task_cancel" | "task_yield")
                }
                "driver" => matches!(
                    op,
                    "task_cancel_new" | "task_run_cancellable_pair_i64"
                ),
                "scope" => matches!(
                    op,
                    "atomic_new_i64" | "thread_run_scoped_i64"
                ),
                "entry" => op == "atomic_load_i64",
                "parent" => op == "atomic_store_i64",
                _ => false,
            };
            if !allowed {
                return Err(bad());
            }
            self.refs.insert(name.clone());
            (
                signature["parameters"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p["type"].as_str().unwrap().to_string())
                    .collect::<Vec<_>>(),
                signature["result"].as_str().unwrap().to_owned(),
            )
        } else {
            if self.mode != "driver"
                || awaited
                || !name.contains('.')
                || operation(&name).is_some()
                || c.args.len() > 2
            {
                return Err(bad());
            }
            if let (Some(owner), Some(arg @ Expr::Path(_))) = (self.owner.clone(), c.args.last()) {
                if self.locals.get(&path(arg)?).is_none_or(|(id, _)| *id != 0)
                    || !self.consumed.insert(0)
                {
                    return Err(bad());
                }
                let mut args = vec![];
                if c.args.len() == 2 {
                    let Expr::Reference(r) = &c.args[0] else {
                        return Err(bad());
                    };
                    if !r.attrs.is_empty() || r.mutability.is_some() {
                        return Err(bad());
                    }
                    args.push(json!({"kind":"borrow","value":self.read(&r.expr,"TaskCancel")?}));
                }
                args.push(json!({"kind":"move","type":owner,"id":0}));
                return Ok((
                    "ComputationI64".into(),
                    json!({"kind":"cold","operation":name,
                    "arguments":args,"result":"ComputationI64"}),
                ));
            }
            if c.args.len() > 1 {
                return Err(bad());
            }
            (
                vec!["TaskCancelRef".to_owned(); c.args.len()],
                "ComputationI64".into(),
            )
        };
        if params.len() != c.args.len() {
            return Err(bad());
        }
        let mut args = Vec::new();
        for (p, a) in params.iter().zip(&c.args) {
            args.push(match p.as_str() {
                "TaskCancelRef" if self.mode == "task" => self.read(a, p)?,
                "TaskCompletionRef" | "TaskCancelRef" | "AtomicRef<I64>" => {
                    let Expr::Reference(r) = a else {
                        return Err(bad());
                    };
                    if !r.attrs.is_empty() || r.mutability.is_some() {
                        return Err(bad());
                    }
                    let kind = match p.as_str() {
                        "TaskCompletionRef" => "TaskCompletion",
                        "TaskCancelRef" => "TaskCancel",
                        _ => "Atomic<I64>",
                    };
                    json!({"kind":"borrow","value":self.read(&r.expr,kind)?})
                }
                "ComputationI64" => self.value(a, p)?,
                "U32" => json!({"u32":u32::try_from(int(a,"u32")?).map_err(|_|bad())?}),
                "I64" => signed(a)?,
                "AtomicOrder" => {
                    let order = path(a)?;
                    if !matches!(
                        (self.mode, order.as_str()),
                        (_, "Relaxed" | "SeqCst") | ("entry", "Acquire") | ("parent", "Release")
                    ) {
                        return Err(bad());
                    }
                    json!({"order":order})
                }
                "ScopedThreadEntryI64" | "ScopedThreadParent" => {
                    let Expr::Closure(f) = a else {
                        return Err(bad());
                    };
                    let Expr::Block(b) = &*f.body else {
                        return Err(bad());
                    };
                    if !f.attrs.is_empty()
                        || !f.inputs.is_empty()
                        || f.capture.is_some()
                        || f.asyncness.is_some()
                        || f.movability.is_some()
                        || f.constness.is_some()
                        || f.lifetimes.is_some()
                        || !matches!(f.output, syn::ReturnType::Default)
                        || b.label.is_some()
                        || !b.attrs.is_empty()
                    {
                        return Err(bad());
                    }
                    let entry = p == "ScopedThreadEntryI64";
                    self.mode = if entry { "entry" } else { "parent" };
                    let before = self.locals.clone();
                    let block = self.block(&b.block, if entry { "I64" } else { "Unit" })?;
                    self.locals = before;
                    self.mode = "scope";
                    json!({"kind":"scoped","type":p,"body":block})
                }
                _ => return Err(bad()),
            });
        }
        Ok((
            result.clone(),
            json!({"kind":if awaited{"await"}else if result=="ComputationI64"{"cold"}else{"call"},"operation":name,"arguments":args,"result":result}),
        ))
    }
    fn settled(&self) -> Result<()> {
        if self
            .locals
            .values()
            .any(|(id, t)| t == "ComputationI64" && !self.consumed.contains(id))
        {
            return Err(bad());
        }
        Ok(())
    }
    fn outcome(&mut self, m: &syn::ExprMatch, ty: &str) -> Result<Value> {
        let [yes, no] = m.arms.as_slice() else {
            return Err(bad());
        };
        if !m.attrs.is_empty() || !no.attrs.is_empty() || no.guard.is_some() {
            return Err(bad());
        }
        let (kind, call) = self.call(&m.expr, false)?;
        self.settled()?;
        match (kind.as_str(), ty) {
            ("Option<TaskCompletion>", "TaskCompletion") => {
                let name = binder(variant(yes, "Some")?)?;
                if yes.body.to_token_stream().to_string() != name
                    || no.pat.to_token_stream().to_string() != "None"
                {
                    return Err(bad());
                }
                Ok(
                    json!({"kind":"completion","value":call,"otherwise":self.early(&no.body,"I64")?}),
                )
            }
            ("Result<I64,ScopedThreadError>", "I64") => {
                let name = binder(variant(yes, "Ok")?)?;
                if yes.body.to_token_stream().to_string() != name
                    || !matches!(variant(no, "Err")?, Pat::Wild(_))
                {
                    return Err(bad());
                }
                Ok(
                    json!({"kind":"scoped_result","value":call,"on_start_error":self.value(&no.body,"I64")?}),
                )
            }
            ("Option<TaskPairOutcomeI64>", "Unit" | "ExitStatus" | "I64") => {
                let pair = binder(variant(yes, "Some")?)?;
                let Expr::Match(inner) = &*yes.body else {
                    return Err(bad());
                };
                let [ok, fail] = inner.arms.as_slice() else {
                    return Err(bad());
                };
                let Pat::Tuple(t) = &ok.pat else {
                    return Err(bad());
                };
                if !inner.attrs.is_empty()
                    || inner.expr.to_token_stream().to_string()
                        != format!("({pair} . first , {pair} . second)")
                    || no.pat.to_token_stream().to_string() != "None"
                    || !t.attrs.is_empty()
                    || t.elems.len() != 2
                    || !matches!(fail.pat, Pat::Wild(_))
                    || [ok, fail]
                        .iter()
                        .any(|a| a.guard.is_some() || !a.attrs.is_empty())
                {
                    return Err(bad());
                }
                let mut pattern = Vec::new();
                for p in &t.elems {
                    if p.to_token_stream().to_string() == "None" {
                        pattern.push(Value::Null);
                        continue;
                    }
                    let Pat::TupleStruct(s) = p else {
                        return Err(bad());
                    };
                    if !s.attrs.is_empty()
                        || s.qself.is_some()
                        || !s.path.is_ident("Some")
                        || s.elems.len() != 1
                    {
                        return Err(bad());
                    }
                    let Pat::Lit(n) = &s.elems[0] else {
                        return Err(bad());
                    };
                    pattern.push(json!(int(&Expr::Lit(n.clone()), "")?));
                }
                let fail_value = |e: &Expr| {
                    if ty == "Unit" {
                        self.early(
                            e,
                            if self.owner.is_some() {
                                "I64"
                            } else {
                                "ExitStatus"
                            },
                        )
                    } else {
                        terminal(e, ty)
                    }
                };
                let mismatch = fail_value(&fail.body)?;
                let unavailable = fail_value(&no.body)?;
                // Pair sites are ordered statements. A nested submission on
                // just the success edge has no entry in the ownership ledger.
                let success = terminal(&ok.body, ty)?;
                Ok(
                    json!({"kind":"pair_result","value":call,"pattern":pattern,"mismatch":mismatch,
                    "unavailable":unavailable,"success":success}),
                )
            }
            _ => Err(bad()),
        }
    }
    fn early(&self, e: &Expr, ty: &str) -> Result<Value> {
        self.settled()?;
        let Expr::Return(r) = e else {
            return Err(bad());
        };
        if !r.attrs.is_empty() {
            return Err(bad());
        }
        let value = r.expr.as_deref().ok_or_else(bad)?;
        terminal(value, ty)
    }
    fn value(&mut self, e: &Expr, ty: &str) -> Result<Value> {
        match e {
            Expr::Match(m) => self.outcome(m, ty),
            Expr::Call(_) | Expr::Await(_) => {
                let (t, v) = if let Expr::Await(a) = e {
                    if !a.attrs.is_empty() {
                        return Err(bad());
                    }
                    self.call(&a.base, true)?
                } else {
                    self.call(e, false)?
                };
                if t != ty {
                    return Err(bad());
                }
                Ok(v)
            }
            Expr::Unary(u)
                if ty == "Bool" && u.attrs.is_empty() && matches!(u.op, syn::UnOp::Not(_)) =>
            {
                Ok(json!({"not":self.value(&u.expr,ty)?}))
            }
            Expr::Path(_) if ty == "ComputationI64" || self.mode == "entry" && ty == "I64" => {
                self.read(e, ty)
            }
            Expr::Binary(b) if self.mode == "entry" && ty == "I64" && b.attrs.is_empty() => {
                let op = match b.op {
                    syn::BinOp::Add(_) => "add",
                    syn::BinOp::Mul(_) => "mul",
                    _ => return Err(bad()),
                };
                Ok(
                    json!({"kind":op,"left":self.value(&b.left,ty)?,"right":self.value(&b.right,ty)?}),
                )
            }
            _ => terminal(e, ty),
        }
    }
    fn block(&mut self, block: &Block, result: &str) -> Result<Value> {
        let mut steps = Vec::new();
        for (i, s) in block.stmts.iter().enumerate() {
            let tail = i + 1 == block.stmts.len() && result != "Unit";
            let step = match s {
                Stmt::Expr(e, None) if tail => {
                    json!({"kind":"return","value":self.value(e,result)?})
                }
                _ if tail => return Err(bad()),
                Stmt::Local(l) if l.attrs.is_empty() => {
                    let init = l
                        .init
                        .as_ref()
                        .filter(|v| v.diverge.is_none())
                        .ok_or_else(bad)?;
                    let (ty, value) = match &*init.expr {
                        Expr::Call(_) => self.call(&init.expr, false)?,
                        Expr::Match(m) if self.mode == "task" => {
                            ("TaskCompletion".into(), self.outcome(m, "TaskCompletion")?)
                        }
                        Expr::Path(_) if self.mode == "driver" => (
                            "ComputationI64".into(),
                            self.read(&init.expr, "ComputationI64")?,
                        ),
                        _ => return Err(bad()),
                    };
                    if !matches!(
                        ty.as_str(),
                        "TaskCompletion" | "TaskCancel" | "Atomic<I64>" | "I64" | "ComputationI64"
                    ) {
                        return Err(bad());
                    }
                    let id = self.bind(binder(&l.pat)?, &ty)?;
                    json!({"kind":"let","type":ty,"id":id,"initializer":value})
                }
                Stmt::Expr(Expr::If(f), None)
                    if self.mode == "task" && f.attrs.is_empty() && f.else_branch.is_none() =>
                {
                    let [Stmt::Expr(r, Some(_))] = f.then_branch.stmts.as_slice() else {
                        return Err(bad());
                    };
                    json!({"kind":"if_return","condition":self.value(&f.cond,"Bool")?,"value":self.early(r,result)?})
                }
                Stmt::Expr(e, semi) if semi.is_some() || matches!(e, Expr::Match(_)) => {
                    self.value(e, "Unit")?
                }
                _ => return Err(bad()),
            };
            steps.push(step);
        }
        if steps.is_empty() {
            return Err(bad());
        }
        self.settled()?;
        Ok(Value::Array(steps))
    }
}
fn signed(e: &Expr) -> Result<Value> {
    let n = if let Expr::Unary(u) = e {
        if !u.attrs.is_empty() || !matches!(u.op, syn::UnOp::Neg(_)) {
            return Err(bad());
        }
        // The magnitude of i64::MIN is one greater than i64::MAX.
        let magnitude = literal(&u.expr, "i64")?
            .base10_parse::<u64>()
            .map_err(|_| bad())?;
        i64::try_from(-i128::from(magnitude)).map_err(|_| bad())?
    } else {
        int(e, "i64")?
    };
    Ok(json!({"i64":n}))
}
fn terminal(e: &Expr, ty: &str) -> Result<Value> {
    match (ty, e) {
        ("Unit", Expr::Tuple(t)) if t.elems.is_empty() && t.attrs.is_empty() => {
            Ok(json!({"kind":"unit"}))
        }
        ("I64", _) => signed(e),
        ("ExitStatus", _) => Ok(json!({"exit_status":u8::try_from(int(e,"")?).map_err(|_|bad())?})),
        _ => Err(bad()),
    }
}

pub fn project(
    signature: &str,
    source: &str,
    mut resolve: impl FnMut(&str) -> Result<PackageCall>,
) -> Result<(NamedFunctionText, Value)> {
    let sig = crate::signature::decode_signature(signature)?;
    let mut parser = Parser::default();
    let params = sig["parameters"].as_array().ok_or_else(bad)?;
    let result = sig["result"].as_str().ok_or_else(bad)?;
    let parameter = |p: &Value| binding(p["name"].as_str().ok_or_else(bad)?);
    parser.mode = match (sig["callable_kind"].as_str(), result, params.as_slice()) {
        (Some("async"), "I64", [control, p])
            if control["type"] == "TaskCancelRef" && p["type"]["struct_impl_hash"].is_string() =>
        {
            parser.bind(parameter(control)?, "TaskCancelRef")?;
            parser.bind(parameter(p)?, "owned record")?;
            parser.owner = Some(p["type"].clone());
            "task"
        }
        (kind @ (Some("async") | None), "I64", [p])
            if p["type"]["struct_impl_hash"].is_string() =>
        {
            parser.bind(parameter(p)?, "owned record")?;
            parser.owner = Some(p["type"].clone());
            if kind.is_some() {
                "task"
            } else {
                "driver"
            }
        }
        (Some("async"), "I64", [p]) if p["type"] == "TaskCancelRef" => {
            parser.bind(parameter(p)?, "TaskCancelRef")?;
            "task"
        }
        (Some("async"), "I64", []) => "task",
        (None, "ExitStatus", []) => "driver",
        (None, "I64", []) => "scope",
        _ => return Err(bad()),
    };
    if sig.get("safety").is_some() || sig.get("type_parameters").is_some() {
        return Err(bad());
    }
    let mut syntax: syn::Block = syn::parse_str(source).map_err(|_| bad())?;
    super::lexical::Ungroup.visit_block_mut(&mut syntax);
    // The same synchronous pair runner may return a signed status from
    // a library function. Select it by the tail operation, never by a name.
    if parser.mode == "scope" {
        if let Some(Stmt::Expr(Expr::Match(m), None)) = syntax.stmts.last() {
            if let Expr::Call(c) = &*m.expr {
                if operation(&path(&c.func)?) == Some("task_run_cancellable_pair_i64") {
                    parser.mode = "driver";
                    if syntax.stmts[..syntax.stmts.len() - 1]
                        .iter()
                        .any(|s| !matches!(s, Stmt::Local(_)))
                    {
                        return Err(bad());
                    }
                }
            }
        }
    }
    let statements = parser.block(&syntax, result)?;
    if parser.owner.is_some() {
        // Only a single by-value capture and no accesses through the
        // transferred place. A worker holds the parameter for its scope.
        if parser.mode == "driver" && !parser.consumed.contains(&0)
            || parser.mode == "task"
                && parser.refs.iter().any(|name| {
                    !matches!(operation(name), Some("task_yield" | "task_cancel"))
                })
        {
            return Err(bad());
        }
    }
    if parser.refs.is_empty()
        || parser.mode == "scope"
            && statements.as_array().unwrap().last().unwrap()["value"]["kind"] != "scoped_result"
    {
        return Err(bad());
    }
    let references = parser
        .refs
        .iter()
        .map(|name| {
            let r = resolve(name)?;
            r.validate()?;
            if !crate::primitive::authorized_owner(&r.package_slot) || r.qualified_interface != *name {
                return Err(bad());
            }
            Ok(r)
        })
        .collect::<Result<Vec<_>>>()?;
    let calls = references
        .iter()
        .map(|r| json!({"kind":"package_call","reference":r}))
        .collect::<Vec<_>>();
    let body = json!({"encoding_version":AST_ENCODING_VERSION,"body":{"kind":KIND,"mode":parser.mode,
        "parameters":params.iter().map(|p|&p["type"]).collect::<Vec<_>>(),"result":result,"statements":statements,"providers":calls}});
    let text = NamedFunctionText {
        version: TEXT_VERSION,
        text: syntax.to_token_stream().to_string().replace(" :: ", "::"),
        scalar_signature: Some(signature.to_owned()),
        package_references: references,
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        scalar_references: vec![],
        record_field_type: None,
        record_constructor_type_hash: None,
    };
    Ok((text, body))
}
pub fn replay(text: &NamedFunctionText) -> Result<Value> {
    let mut refs = text.package_references.iter();
    let (expected, body) = project(
        text.scalar_signature.as_deref().ok_or_else(bad)?,
        &text.text,
        |_| refs.next().cloned().ok_or_else(bad),
    )?;
    if expected != *text {
        return Err(bad());
    }
    Ok(body)
}

// The decoder renders only typed nodes. Parsing the result rechecks operand
// roles, lexical slots, ownership and the complete retained requirement set.
fn render_node(v: &Value, parameter: Option<&str>) -> Result<String> {
    let render = |v: &Value| render_node(v, parameter);
    let list = |a: &Value, sep: &str| -> Result<String> {
        Ok(a.as_array()
            .ok_or_else(bad)?
            .iter()
            .map(render)
            .collect::<Result<Vec<_>>>()?
            .join(sep))
    };
    let id = || {
        v["id"]
            .as_u64()
            .map(|i| match (parameter, i) {
                (Some(name), 0) => name.into(),
                (Some(name), _) => format!("{name}_slot{i}"),
                (None, _) => format!("slot{i}"),
            })
            .ok_or_else(bad)
    };
    for (key, suffix) in [("i64", "i64"), ("u32", "u32"), ("exit_status", "")] {
        if let Some(n) = v[key].as_i64() {
            return Ok(format!("{n}{suffix}"));
        }
    }
    if let Some(order) = v["order"].as_str() {
        return Ok(order.into());
    }
    if let Some(e) = v.get("not") {
        return Ok(format!("!{}", render(e)?));
    }
    let value = || render(&v["value"]);
    Ok(match v["kind"].as_str().ok_or_else(bad)? {
        "let" => format!("let {} = {};", id()?, render(&v["initializer"])?),
        "binding" | "move" => id()?,
        "borrow" => format!("&{}", value()?),
        "unit" => "()".into(),
        "return" => value()?,
        "if_return" => format!("if {} {{ return {}; }}", render(&v["condition"])?, value()?),
        "add" | "mul" => {
            // Preserve the exact tree, including right association, when
            // rendering back to source for checking and native lowering.
            let operand = |side: &str| -> Result<String> {
                let child = &v[side];
                let text = render(child)?;
                let lower = v["kind"] == "mul" && child["kind"] == "add";
                let right = side == "right" && child["kind"] == v["kind"];
                Ok(if lower || right { format!("({text})") } else { text })
            };
            let op = if v["kind"] == "add" { "+" } else { "*" };
            format!("{} {op} {}", operand("left")?, operand("right")?)
        }
        "scoped" => format!("|| {{ {} }}", block_text(&v["body"], parameter)?),
        "cold" | "await" | "call" => format!(
            "{}({}){}",
            v["operation"].as_str().ok_or_else(bad)?.replace('.', "::"),
            list(&v["arguments"], ", ")?,
            if v["kind"] == "await" { ".await" } else { "" }
        ),
        "completion" => format!(
            "match {} {{ Some(view) => view, None => return {}, }}",
            value()?,
            render(&v["otherwise"])?
        ),
        "scoped_result" => format!(
            "match {} {{ Ok(result) => result, Err(_) => {}, }}",
            value()?,
            render(&v["on_start_error"])?
        ),
        "pair_result" => {
            let pat = |i: usize| -> Result<String> {
                let p = &v["pattern"][i];
                Ok(if p.is_null() {
                    "None".into()
                } else {
                    format!("Some({})", p.as_i64().ok_or_else(bad)?)
                })
            };
            let ret = if v["success"]["kind"] == "unit" {
                "return "
            } else {
                ""
            };
            format!("match {} {{ Some(pair) => match (pair.first, pair.second) {{ ({}, {}) => {}, _ => {ret}{}, }}, None => {ret}{}, }}",
                value()?,pat(0)?,pat(1)?,render(&v["success"])?,render(&v["mismatch"])?,render(&v["unavailable"])?)
        }
        _ => return Err(bad()),
    })
}
fn block_text(a: &Value, parameter: Option<&str>) -> Result<String> {
    Ok(a.as_array()
        .ok_or_else(bad)?
        .iter()
        .map(|v| {
            let mut text = render_node(v, parameter)?;
            if matches!(v["kind"].as_str(), Some("call" | "await" | "unit")) {
                text.push(';')
            }
            Ok(text)
        })
        .collect::<Result<Vec<_>>>()?
        .join(" "))
}
pub fn check(ast: &Value) -> Result<()> {
    lowering(ast, None).map(|_| ())
}

/// Emit only validated typed operations. The task parameter is the sole
/// external lexical name. All locals are generated from their binding ID.
pub fn lowering(ast: &Value, prototype: Option<&str>) -> Result<String> {
    let b = &ast["body"];
    let owned;
    let sig = match b["mode"].as_str() {
        Some("task") if b["parameters"][1]["struct_impl_hash"].is_string() => {
            owned = format!(
                "async (slot0: TaskCancelRef, slot1: {}) -> I64",
                b["parameters"][1]
            );
            &owned
        }
        Some(mode @ ("driver" | "task")) if b["parameters"][0]["struct_impl_hash"].is_string() => {
            owned = format!(
                "{}(slot0: {}) -> I64",
                if mode == "task" { "async " } else { "" },
                b["parameters"][0]
            );
            &owned
        }
        Some("scope") => "() -> I64",
        Some("driver") if b["result"] == "I64" => "() -> I64",
        Some("driver") => "() -> ExitStatus",
        Some("task") if b["parameters"] == json!([]) => "async () -> I64",
        Some("task") => "async (slot0: TaskCancelRef) -> I64",
        _ => return Err(bad()),
    };
    let mut refs = b["providers"].as_array().ok_or_else(bad)?.iter();
    let sig = prototype.unwrap_or(sig);
    let typed = crate::signature::decode_signature(sig)?;
    let source = format!(
        "{{ {} }}",
        block_text(&b["statements"], typed["parameters"][0]["name"].as_str())?
    );
    let (_, expected) = project(sig, &source, |_| {
        Ok(serde_json::from_value(
            refs.next().ok_or_else(bad)?["reference"].clone(),
        )?)
    })?;
    if expected != *ast {
        return Err(bad());
    }
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The graph separately resolves these references against real interfaces.
    fn reference(name: &str) -> Result<PackageCall> {
        Ok(PackageCall {
            package_slot: "builtin".into(),
            qualified_interface: name.into(),
            required_interface_hash: "1".repeat(64),
            required_contract_hash: "2".repeat(64),
            function_signature_hash: "3".repeat(64),
        })
    }

    #[test]
    fn alpha_renaming_preserves_the_borrow_and_ordered_guards() -> Result<()> {
        let sig = "async (peer: TaskCancelRef) -> I64";
        let source = "{
            let view = match builtin::task_completion(peer) {
                Some(observed) => observed, None => return -1i64,
            };
            if builtin::task_completion_wait_for(&view, 3u32).await { return -2i64; }
            builtin::task_completion_wait(&view).await;
            19i64
        }";
        let (named, ast) = project(sig, source, reference)?;
        assert_eq!(replay(&named)?, ast);
        let grouped = source
            .replace("Some(observed)", "Some((observed))")
            .replace("task_completion(peer)", "task_completion((peer))")
            .replace("builtin::task_completion_wait_for(&view, 3u32)", "(builtin::task_completion_wait_for((&view), (3u32)))");
        assert_eq!(project(sig, &grouped, reference)?, (named.clone(), ast.clone()));
        assert!(project(sig, &grouped.replace("(3u32)", "(3i32)"), reference).is_err());
        for name in ["None", "Some", "Ok", "Err", "r#observed"] {
            assert!(project(sig, &source.replace("observed", name), reference).is_err());
        }
        assert!(project(sig, &source.replace("Some(observed)", "#[attr] Some(observed)"), reference).is_err());
        assert!(project(&sig.replace("peer", "None"), &source.replace("peer", "None"), reference).is_err());
        let (other, renamed) = project(sig, &source.replace("view", "token"), reference)?;
        assert_ne!(named, other);
        assert_eq!(renamed, ast);
        assert_eq!(ast, project(sig, &lowering(&ast, Some(sig))?, reference)?.1);
        let mut stale = ast.clone();
        stale["body"]["statements"][1]["condition"]["arguments"][0]["value"]["id"] = json!(0);
        assert!(check(&stale).is_err());
        let mut wrong = ast;
        wrong["body"]["statements"][2]["kind"] = json!("call");
        assert!(check(&wrong).is_err());
        Ok(())
    }

    #[test]
    fn frame_place_and_control_keep_distinct_roles() -> Result<()> {
        let record = json!({"struct_impl_hash": "4".repeat(64)});
        let sig = format!("(owner: {record}) -> I64");
        let source = "{
            let a = builtin::task_cancel_new();
            let b = builtin::task_cancel_new();
            let work = jobs::tasks::worker(&a, owner);
            match builtin::task_run_cancellable_pair_i64(&a, work, &b, jobs::tasks::other()) {
                Some(done) => match (done.first, done.second) {
                    (None, Some(1)) => 0i64, _ => 1i64,
                },
                None => 2i64,
            }
        }";
        let (named, ast) = project(&sig, source, reference)?;
        check(&ast)?;
        assert_eq!(replay(&named)?, ast);
        let renamed = project(&sig.replace("owner", "x"), &source.replace("owner", "x"), reference)?;
        assert_ne!(renamed.0, named);
        assert_eq!(renamed.1, ast);
        let other = sig.replace(&"4".repeat(64), &"5".repeat(64));
        assert_ne!(project(&other, source, reference)?.1, ast);
        for (key, value) in [("kind", json!("borrow")), ("id", json!(1)), ("type", json!("TaskCancelRef"))] {
            let mut stale = ast.clone();
            stale["body"]["statements"][2]["initializer"]["arguments"][1][key] = value;
            assert!(check(&stale).is_err());
        }
        assert!(project(&sig, &source.replace("tasks::other()", "tasks::worker(&b, owner)"), reference).is_err());
        Ok(())
    }

    #[test]
    fn consuming_a_task_twice_or_crossing_an_exit_fails() -> Result<()> {
        let sig = "() -> ExitStatus";
        let source = "{
            let a = builtin::task_cancel_new();
            let b = builtin::task_cancel_new();
            let work = tasks::worker();
            let held = work;
            match builtin::task_run_cancellable_pair_i64(&a, held, &b, tasks::worker()) {
                Some(done) => match (done.first, done.second) {
                    (Some(1), None) => 0, _ => 1,
                },
                None => 2,
            }
        }";
        check(&project(sig, source, reference)?.1)?;
        let nested = "match builtin::task_run_cancellable_pair_i64(&a, tasks::worker(), &b, tasks::worker()) {
            Some(p) => match (p.first, p.second) { (None, None) => 0, _ => 1, },
            None => 2,
        }";
        for stale in [
            source.replace("=> 0,", &format!("=> {nested},")),
            source.replace("tasks::worker()", "tasks::<>::worker()"),
            source.replace("tasks::worker()", "tasks::worker::<>()"),
            source.replace("done", "None"),
            source.replace("held", "Ok"),
            source.replace("&a, held", "&a, work"),
            source.replace("&a, held", "&a, tasks::worker()"),
            source.replace("&b, tasks::worker()", "&b, held"),
        ] {
            assert!(project(sig, &stale, reference).is_err());
        }
        Ok(())
    }

    #[test]
    fn scoped_atomic_literals_preserve_signed_bounds() -> Result<()> {
        let sig = "() -> I64";
        let source = "{
            let cell = builtin::atomic_new_i64(-9223372036854775808i64);
            match builtin::thread_run_scoped_i64(|| {
                let observed = builtin::atomic_load_i64(&cell, Acquire);
                observed
            }, || {
                builtin::atomic_store_i64(&cell, -2i64, Release);
            }) {
                Ok(value) => value, Err(_) => 9223372036854775807i64,
            }
        }";
        let (named, ast) = project(sig, source, reference)?;
        let steps = &ast["body"]["statements"];
        assert_eq!(steps[0]["initializer"]["arguments"][0]["i64"], i64::MIN);
        assert_eq!(steps[1]["value"]["on_start_error"]["i64"], i64::MAX);
        assert_eq!(replay(&named)?, ast);
        check(&ast)?;
        let entry = |value| project(sig, &source.replace("observed\n", &format!("{value}\n")), reference);
        assert_eq!(entry("((observed))")?, (named, ast.clone()));
        let grouped = source
            .replace("atomic_load_i64(&cell, Acquire)", "atomic_load_i64((&cell), (Acquire))")
            .replace("-2i64", "-(2i64)");
        assert_eq!(project(sig, &grouped, reference)?.1, ast);
        assert!(project(sig, &grouped.replace("(Acquire)", "(Release)"), reference).is_err());
        let (_, left) = entry("observed * 2i64 + 1i64")?;
        for value in ["observed * (2i64 + 1i64)", "(observed + 2i64) * 1i64", "observed + (2i64 + 1i64)"] {
            let (named, grouped) = entry(value)?;
            assert_ne!(left, grouped);
            assert_eq!(replay(&named)?, grouped);
            check(&grouped)?;
        }
        for value in ["-9223372036854775809i64", "9223372036854775808i64", "-2u64"] {
            assert!(project(sig, &source.replace("-2i64", value), reference).is_err());
        }
        Ok(())
    }

    #[test]
    fn registration_rejects_operand_and_reference_substitution() -> Result<()> {
        let contract = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
        let mut ast = crate::primitive::wrapper_body("builtin__atomic_store_i64", contract)?;
        crate::primitive::check_typed_wrapper(&ast)?;
        let mut stale = ast.clone();
        stale["body"]["statements"][0]["value"]["arguments"][1]["id"] = json!(0);
        assert!(crate::primitive::check_typed_wrapper(&stale).is_err());
        ast["body"]["statements"][0]["value"]["reference"] = json!(crate::primitive::reference(
            "builtin__atomic_load_i64",
            contract
        )?);
        assert!(crate::primitive::check_typed_wrapper(&ast).is_err());
        Ok(())
    }
}
