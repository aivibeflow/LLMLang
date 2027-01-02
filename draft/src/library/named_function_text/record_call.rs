//! A single tail call with disjoint whole places or parent projections. The argument order maps
//! callee slots to caller slots, including the unique returned owner.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{
        byte_expression_source::unparenthesized, project_record_ir, AstEnvelope, BodyType,
        DirectCall, ExactMethodCall, PackageCall,
        RecordCallSignature, RecordMethodCatalog, AST_ENCODING_VERSION,
    },
    invalid,
    structure::{receiver_type, ReceiverMode},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{Expr, Stmt};

/// Exactly one value parameter and one or more immutable whole-record
/// loans. The slot, not the logical type, identifies the sole value.
pub fn mixed_owner<'a>(parameters: impl IntoIterator<Item = &'a Value>) -> Option<usize> {
    let mut owner = None;
    let mut shared = false;
    for (i, ty) in parameters.into_iter().enumerate() {
        match receiver_type(ty)?.1 {
            ReceiverMode::Owned if owner.is_none() => owner = Some(i),
            ReceiverMode::Shared => shared = true,
            _ => return None,
        }
    }
    owner.filter(|_| shared)
}

pub const KIND: &str = "record_forward";
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Reference {
    Direct(DirectCall),
    Package(PackageCall),
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    kind: String,
    pub reference: Reference,
    pub signature: RecordCallSignature,
    pub arguments: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projections: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<usize>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    pub guard_slot: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<usize>,
    pub arguments: Vec<usize>,
    pub projections: Vec<Vec<String>>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    kind: String,
    pub parameters: Vec<Value>,
    pub result: Value,
    pub call: Call,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_true: Option<Branch>,
}

impl Body {
    pub fn ast(&self) -> Result<Value> {
        if let Some(branch) = &self.on_true {
            let mut arm = self.clone();
            arm.on_true = None;
            if arm.parameters.pop() != Some(json!("Bool"))
                || branch.guard_slot != arm.parameters.len()
            {
                return Err(invalid("expected final Bool guard slot"));
            }
            arm.ast()?;
            arm.call.arguments.clone_from(&branch.arguments);
            arm.call.shared.clone_from(&branch.shared);
            arm.call.projections.clone_from(&branch.projections);
            arm.ast()?;
            // A single provider fixes every formal's passing mode. Whole
            // arguments also carry their exact declarations in caller slots.
            // The server resolves projected declarations from each path.
            if branch.shared != self.call.shared
                || branch.projections.is_empty() != self.call.projections.is_empty()
                || (branch.projections.is_empty()
                    && branch.arguments.iter().zip(&self.call.arguments)
                        .any(|(&a, &b)| arm.parameters[a] != arm.parameters[b]))
            {
                return Err(invalid("record branches disagree on argument type or loan mode"));
            }
            return Ok(json!({"encoding_version":1,"body":self}));
        }
        match &self.call.reference {
            Reference::Direct(r) if self.call.kind == "interface_call" => r.validate()?,
            Reference::Package(r) if self.call.kind == "package_call" => r.validate()?,
            _ => return Err(invalid("wrong record reference kind")),
        }
        let mut slots = std::collections::BTreeSet::new();
        let mut owner = None;
        let copies = self.parameters.iter().filter(|p| p["struct_impl_hash"].is_string()).count() > 1;
        let shared_sources = (self.parameters.iter().all(|p| p["borrow"]=="shared")
            || mixed_owner(&self.parameters).is_some())
            && self.result["struct_impl_hash"].is_string();
        let mut layouts = std::collections::BTreeMap::new();
        let mut declarations = std::collections::BTreeMap::new();
        let projected = !self.call.projections.is_empty();
        let shared = &self.call.shared;
        if !shared.is_empty()
            && (!projected
                || shared.len() >= self.call.arguments.len()
                || shared.windows(2).any(|w| w[0] >= w[1])
                || shared.iter().any(|i| *i >= self.call.arguments.len()))
        {
            return Err(invalid("invalid shared projection positions"));
        }
        if projected {
            if self.parameters.len() != 1
                || self.result != "Unit"
                || self.call.projections.len() != self.call.arguments.len()
                || !matches!(
                    receiver_type(&self.parameters[0]),
                    Some((_, ReceiverMode::Exclusive))
                )
            {
                return Err(invalid(
                    "expected exclusive parent projections returning Unit",
                ));
            }
            for (i, path) in self.call.projections.iter().enumerate() {
                if path.is_empty()
                    || path
                        .iter()
                        .any(|s| syn::parse_str::<syn::Ident>(s).is_err())
                    || self.call.projections[..i].iter().enumerate().any(|(j, p)| {
                        (!shared.contains(&i) || !shared.contains(&j))
                            && (p.starts_with(path) || path.starts_with(p))
                    })
                {
                    return Err(invalid("overlapping or invalid parent projections"));
                }
            }
        }
        if self.kind != KIND
            || self.parameters.is_empty()
            || (!projected && self.parameters.len() != self.call.arguments.len())
            || self.call.arguments.len() != self.call.signature.parameters.len()
        {
            return Err(invalid("record call requires every argument exactly once"));
        }
        for (&slot, ty) in self
            .call
            .arguments
            .iter()
            .zip(&self.call.signature.parameters)
        {
            if !projected && self.parameters.get(slot).is_some_and(fixed_integer) {
                if !slots.insert(slot) || !self.result["struct_impl_hash"].is_string()
                    || self.parameters.iter().any(|p| !fixed_integer(p) && !p["struct_impl_hash"].is_string())
                    || !self.parameters.contains(&self.result)
                    || crate::canonical_ast::parse_body_type_annotation(self.parameters[slot].as_str().unwrap())? != *ty
                {
                    return Err(invalid("wrong record result scalar slot or width"));
                }
                continue;
            }
            let (pin, mode) = self
                .parameters
                .get(slot)
                .and_then(receiver_type)
                .ok_or_else(|| invalid("invalid record argument slot"))?;
            crate::check_hash(pin)?;
            if !projected && !slots.insert(slot) {
                return Err(invalid("overlapping record loan or repeated move"));
            }
            let BodyType::Record(layout) = ty else {
                return Err(invalid("missing exact record argument type"));
            };
            crate::check_hash(layout)?;
            if copies || shared_sources {
                if projected || (copies && mode != ReceiverMode::Owned)
                    || layouts.insert(pin, layout).is_some_and(|prior| prior != layout)
                    || declarations.insert(layout, pin).is_some_and(|prior| prior != pin)
                {
                    return Err(invalid("expected consistent whole record value arguments"));
                }
                if self.parameters[slot] == self.result {
                    owner = Some((slot, ty));
                }
            } else if mode == ReceiverMode::Owned {
                owner = Some((slot, ty));
            }
        }
        // A fresh result can differ from every input. Reconcile all
        // occurrences with the same logical-to-physical mapping.
        if owner.is_none()
            && !projected
            && (shared_sources
                || copies
                    && self
                        .parameters
                        .iter()
                        .all(|p| p["struct_impl_hash"].is_string()))
        {
            let Some((pin, ReceiverMode::Owned)) = receiver_type(&self.result) else {
                return Err(invalid("missing constructed result"));
            };
            let BodyType::Record(out) = &self.call.signature.result else {
                return Err(invalid("missing constructed result layout"));
            };
            crate::check_hash(pin)?;
            crate::check_hash(out)?;
            if layouts.get(pin).is_some_and(|prior| *prior != out)
                || declarations.get(out).is_some_and(|prior| *prior != pin)
            {
                return Err(invalid("inconsistent constructed result layout"));
            }
            return Ok(json!({"encoding_version":1,"body":self}));
        }
        if copies && owner.is_none() {
            return Err(invalid("missing exact whole value result type"));
        }
        match owner {
            Some((i, ty))
                if self.result == self.parameters[i] && ty == &self.call.signature.result => {}
            Some((0, _)) if self.parameters.len() == 1 && !projected
                && self.parameters[0]["struct_impl_hash"].is_string()
                && self.result != self.parameters[0] && self.result["struct_impl_hash"].is_string() => {
                    crate::check_hash(self.result["struct_impl_hash"].as_str().unwrap())?;
                    let BodyType::Record(pin) = &self.call.signature.result else {return Err(invalid("expected exact constructed result"))};
                    crate::check_hash(pin)?;
                }
            None if self.result == "Unit" && self.call.signature.result == BodyType::Unit => {}
            None if super::record_mutation::scalar(&self.result)
                && crate::canonical_ast::parse_body_type_annotation(
                    self.result.as_str().unwrap(),
                )? == self.call.signature.result => {}
            _ => {
                return Err(invalid(
                    "record call must transfer its owner exactly once or return a scalar",
                ))
            }
        }
        Ok(json!({"encoding_version":1,"body":self}))
    }
}

pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    serde_json::from_value::<Body>(ast["body"].clone())?.ast()
}

// Normalize only whole calls and arguments before both projection and rendering.
fn call_syntax(source: &str) -> Result<syn::Block> {
    let mut block = compound::parse(source)?;
    let tail = match block.stmts.as_mut_slice() {
        [Stmt::Expr(Expr::Return(ret), _)] => ret.expr.as_deref_mut(),
        [Stmt::Expr(expr, None)] => Some(expr),
        _ => None,
    };
    let Some(value) = tail else { return Ok(block) };
    if matches!(value, Expr::Paren(_)) {
        let call @ (Expr::Call(_) | Expr::MethodCall(_)) = unparenthesized(value) else { return Ok(block) };
        *value = call.clone();
    }
    let args = match value {
        Expr::Call(call) => &mut call.args,
        Expr::MethodCall(call) => &mut call.args,
        _ => return Ok(block),
    };
    for argument in args {
        if matches!(argument, Expr::Paren(_)) {
            *argument = unparenthesized(argument).clone();
        }
    }
    Ok(block)
}

fn terminal(stmts: &[Stmt]) -> Option<&Expr> {
    match stmts {
        [Stmt::Expr(Expr::Return(ret), _)] if ret.attrs.is_empty() => ret.expr.as_deref(),
        [Stmt::Expr(expr, None)] => Some(expr),
        _ => None,
    }
}

fn tail(syntax: &syn::Block) -> Result<(&syn::ExprCall, String)> {
    let bad = || invalid("expected one qualified record tail call without later use of moved values");
    let Some(Expr::Call(call)) = terminal(&syntax.stmts) else {
        return Err(bad());
    };
    let Expr::Path(p) = &*call.func else {
        return Err(bad());
    };
    if !call.attrs.is_empty() { return Err(bad()); }
    let name = compound::plain_qualified_call(p).ok_or_else(bad)?;
    Ok((call, name))
}

/// The method name is resolved relative to the selected receiver revision.
/// Keep the receiver distinct from explicit arguments through named replay.
pub enum Target {
    Qualified(String),
    Method(String),
}

pub fn method_tail(ast: &Value) -> bool {
    matches!(ast["body"]["statements"].as_array().map(Vec::as_slice),
        Some([s]) if s["kind"] == "return" && s["value"]["kind"] == "method_call")
}

// Both branches terminate at the same interface. Neither may retain
// a loan or use a moved value in a continuation.
pub struct Arms {
    pub guard: syn::Ident,
    pub signature: crate::FunctionSignature,
    pub yes: String,
    pub no: String,
}
// Split a single, definitely initialized loan at its join. Substitution
// is safe only for a pure field borrow used as a whole argument exactly
// once. No branch can leave an outstanding loan past the terminal call.
fn joined(sig: &Value, syntax: &syn::Block) -> Result<Option<Arms>> {
    let [Stmt::Local(local), rest @ ..] = syntax.stmts.as_slice() else {
        return Ok(None);
    };
    let Some(Expr::Call(call)) = terminal(rest) else {
        return Ok(None);
    };
    let Some(init) = &local.init else {
        return Ok(None);
    };
    let Expr::If(branch) = &*init.expr else {
        return Ok(None);
    };
    let bad = || invalid("expected one initialized projected loan on both paths");
    let syn::Pat::Ident(id) = &local.pat else {
        return Err(bad());
    };
    let Some((_, other)) = &branch.else_branch else {
        return Err(bad());
    };
    let Expr::Block(other) = &**other else {
        return Err(bad());
    };
    if !local.attrs.is_empty()
        || init.diverge.is_some()
        || !id.attrs.is_empty()
        || id.mutability.is_some()
        || id.by_ref.is_some()
        || id.subpat.is_some()
        || !branch.attrs.is_empty()
        || other.label.is_some()
        || !other.attrs.is_empty()
        || sig["parameters"]
            .as_array()
            .ok_or_else(bad)?
            .iter()
            .any(|p| p["name"] == id.ident.to_string())
    {
        return Err(bad());
    }
    let replace = |block: &syn::Block| -> Result<syn::ExprCall> {
        let [Stmt::Expr(Expr::Reference(r), None)] = block.stmts.as_slice() else {
            return Err(bad());
        };
        if !matches!(*r.expr, Expr::Field(_)) {
            return Err(bad());
        }
        let mut call = call.clone();
        let mut uses = 0;
        for arg in &mut call.args {
            if matches!(arg,Expr::Path(p) if p.qself.is_none() && p.attrs.is_empty() && p.path.is_ident(&id.ident))
            {
                uses += 1;
                *arg = Expr::Reference(r.clone());
            }
        }
        if uses != 1 {
            return Err(bad());
        }
        Ok(call)
    };
    let yes = replace(&branch.then_branch)?;
    let no = replace(&other.block)?;
    let guard = &branch.cond;
    let split = syn::parse_quote!({if #guard { return #yes; } #no});
    split_arms(sig, &split)
}

pub fn arms(sig: &Value, source: &str) -> Result<Option<Arms>> {
    let syntax = compound::parse(source)?;
    if matches!(syntax.stmts.first(), Some(Stmt::Local(_))) {
        return joined(sig, &syntax);
    }
    split_arms(sig, &syntax)
}

fn split_arms(sig: &Value, syntax: &syn::Block) -> Result<Option<Arms>> {
    let [Stmt::Expr(Expr::If(branch), None), last] = syntax.stmts.as_slice() else {
        return Ok(None);
    };
    let bad = || invalid("expected Bool guard with two terminal record calls");
    let Expr::Path(cond) = &*branch.cond else {
        return Err(bad());
    };
    let guard = cond.path.get_ident().ok_or_else(bad)?.clone();
    let mut typed = sig.clone();
    let params = typed["parameters"].as_array_mut().ok_or_else(bad)?;
    let flag = params.pop().ok_or_else(bad)?;
    if !branch.attrs.is_empty()
        || branch.else_branch.is_some()
        || cond.qself.is_some()
        || !cond.attrs.is_empty()
        || flag["name"] != guard.to_string()
        || flag["type"] != "Bool"
        || params.iter().any(|p| p["name"] == flag["name"])
        || !matches!(
            branch.then_branch.stmts.as_slice(),
            [Stmt::Expr(Expr::Return(_), _)]
        )
    {
        return Err(bad());
    }
    let mut other = syntax.clone();
    other.stmts = vec![last.clone()];
    if tail(&branch.then_branch)?.1 != tail(&other)?.1 {
        return Err(invalid("record branches require one exact interface"));
    }
    Ok(Some(Arms {
        guard,
        signature: crate::FunctionSignature { typed },
        yes: compound::render(&branch.then_branch)?,
        no: compound::render(&other)?,
    }))
}

fn fixed_integer(ty: &Value) -> bool {
    matches!(ty.as_str(), Some("U8" | "U16" | "U32" | "U64" | "I8" | "I16" | "I32" | "I64"))
}

pub fn candidate(sig: &Value, source: &str) -> bool {
    sig["parameters"].as_array().is_some_and(|args| {
        (sig["result"]["struct_impl_hash"].is_string()
            && args.iter().any(|a| a["type"] == sig["result"])
            && args.iter().all(|a| a["type"]["struct_impl_hash"].is_string() || fixed_integer(&a["type"])))
        || !args.is_empty() && receiver_type(&args[0]["type"]).is_some() &&
            args.iter().enumerate().all(|(i,a)|receiver_type(&a["type"]).is_some() || (i+1==args.len() && a["type"]=="Bool"))
    }) && call_syntax(source).is_ok_and(|block| {
        matches!(terminal(&block.stmts), Some(Expr::MethodCall(_))) || block.stmts.iter().any(|stmt| {
            let expr = match stmt {
                Stmt::Local(local) => local.init.as_ref().map(|init| &*init.expr),
                Stmt::Expr(expr, _) => Some(expr),
                _ => None,
            };
            let expr=match expr {Some(Expr::Return(ret))=>ret.expr.as_deref(),other=>other};
            matches!(expr, Some(Expr::Call(call)) if matches!(&*call.func,Expr::Path(p)
                if compound::plain_qualified_call(p).is_some()))
        })
    })
}

pub fn arguments(
    sig: &Value,
    source: &str,
) -> Result<(String, Vec<usize>, Vec<Vec<String>>, Vec<usize>)> {
    let (target, slots, paths, shared) = operands(sig, source)?;
    let Target::Qualified(name) = target else {
        return Err(invalid("record branch requires a qualified call"));
    };
    Ok((name, slots, paths, shared))
}

pub fn operands(
    sig: &Value,
    source: &str,
) -> Result<(Target, Vec<usize>, Vec<Vec<String>>, Vec<usize>)> {
    if sig.get("type_parameters").is_some()
        || sig.get("callable_kind").is_some()
        || sig["safety"] == "unsafe"
    {
        return Err(invalid("expected safe synchronous record call"));
    }
    let syntax = call_syntax(source)?;
    let (target, receiver, args) = if let Some(Expr::MethodCall(call)) = terminal(&syntax.stmts) {
        let name = call.method.to_string();
        if !call.attrs.is_empty() || call.turbofish.is_some() || !crate::structure::identifier(&name) {
            return Err(invalid("expected a concrete record method"));
        }
        let receiver = unparenthesized(&call.receiver);
        if !matches!(receiver, Expr::Path(_)) {
            return Err(invalid("expected a whole record receiver"));
        }
        (Target::Method(name), Some(receiver), &call.args)
    } else {
        let (call, name) = tail(&syntax)?;
        (Target::Qualified(name), None, &call.args)
    };
    let params = sig["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing caller parameters"))?;
    let mut slots = Vec::new();
    let mut paths = Vec::new();
    let mut shared = Vec::new();
    for arg in receiver.into_iter().chain(args) {
        let bad = || invalid("expected a whole owner, shared reborrow or exclusive reborrow");
        let mut path = Vec::new();
        let (place, mode) = match arg {
            Expr::Reference(r) if r.attrs.is_empty() && matches!(*r.expr, Expr::Field(_)) => {
                let mut base = &*r.expr;
                while let Expr::Field(f) = base {
                    let syn::Member::Named(member) = &f.member else {
                        return Err(bad());
                    };
                    if !f.attrs.is_empty() {
                        return Err(bad());
                    }
                    path.push(member.to_string());
                    base = &f.base;
                }
                path.reverse();
                (
                    base,
                    if r.mutability.is_some() {
                        ReceiverMode::Exclusive
                    } else {
                        ReceiverMode::Shared
                    },
                )
            }
            Expr::Reference(r) if r.attrs.is_empty() => {
                let Expr::Unary(d) = &*r.expr else {
                    return Err(bad());
                };
                if !d.attrs.is_empty() || !matches!(d.op, syn::UnOp::Deref(_)) {
                    return Err(bad());
                }
                (
                    &*d.expr,
                    if r.mutability.is_some() {
                        ReceiverMode::Exclusive
                    } else {
                        ReceiverMode::Shared
                    },
                )
            }
            _ => (arg, ReceiverMode::Owned),
        };
        let Expr::Path(p) = place else {
            return Err(bad());
        };
        if p.qself.is_some() || !p.attrs.is_empty() {
            return Err(bad());
        }
        let id = p.path.get_ident().ok_or_else(bad)?.to_string();
        let i = params
            .iter()
            .position(|a| a["name"] == id)
            .ok_or_else(bad)?;
        let read_only = !path.is_empty() && mode == ReceiverMode::Shared;
        if slots.iter().zip(&paths).enumerate().any(
            |(j, (slot, p)): (usize, (&usize, &Vec<String>))| {
                *slot == i
                    && !(read_only && shared.contains(&j))
                    && (path.starts_with(p) || p.starts_with(&path))
            },
        ) {
            return Err(invalid("overlapping record loans or use after move"));
        }
        if read_only {
            shared.push(slots.len())
        }
        let required = if receiver.is_some() {
            if slots.is_empty() {
                receiver_type(&params[i]["type"]).ok_or_else(bad)?.1
            } else {
                if mode != ReceiverMode::Owned || !path.is_empty() {
                    return Err(invalid("only the receiver may be borrowed in a record method"));
                }
                ReceiverMode::Owned
            }
        } else if !path.is_empty() {
            ReceiverMode::Exclusive
        } else {
            mode
        };
        if receiver_type(&params[i]["type"]).map(|(_, m)| m) != Some(required)
            && !(fixed_integer(&params[i]["type"]) && required == ReceiverMode::Owned) {
            return Err(invalid("record argument passing mode mismatch"));
        }
        paths.push(path);
        slots.push(i);
    }
    if paths.iter().all(Vec::is_empty) {
        paths.clear()
    }
    Ok((target, slots, paths, shared))
}

// Reconstruct only the typed call shape from the named replay data. Graph
// admission independently reselects the declaration, provider and contract.
// No record members need resolving here since every operand is a binding.
fn method_ast(sig: &Value, body: &Body) -> Result<Value> {
    let Reference::Direct(reference) = &body.call.reference else {
        return Err(invalid("a record method requires an exact local implementation"));
    };
    let [slot, args @ ..] = body.call.arguments.as_slice() else {
        return Err(invalid("missing record receiver"));
    };
    let [BodyType::Record(layout), explicit @ ..] = body.call.signature.parameters.as_slice() else {
        return Err(invalid("missing receiver layout"));
    };
    let (_, mode) = receiver_type(&body.parameters[*slot])
        .ok_or_else(|| invalid("missing receiver type"))?;
    let signature = RecordCallSignature {
        parameters: explicit.to_vec(),
        result: body.call.signature.result.clone(),
    };
    let methods = RecordMethodCatalog::from([(
        (reference.impl_hash.clone(), reference.required_contract_hash.clone()),
        ExactMethodCall { receiver_type_hash: layout.clone(), receiver_mode: mode, signature },
    )]);
    let name = |i: usize| sig["parameters"][i]["name"].as_str()
        .ok_or_else(|| invalid("expected a named method argument"));
    let mut parameters = vec![None; body.parameters.len()];
    for (&i, ty) in body.call.arguments.iter().zip(&body.call.signature.parameters) {
        parameters[i] = Some((name(i)?.to_owned(), ty.clone()));
    }
    let parameters = parameters.into_iter().collect::<Option<Vec<_>>>()
        .ok_or_else(|| invalid("missing whole record argument"))?;
    let arguments = args.iter().map(|&i| json!(["var", parameters[i].0])).collect::<Vec<_>>();
    let ir = json!([["return", {"method_call": {
        "receiver": ["var", parameters[*slot].0], "receiver_mode": mode,
        "reference": reference, "arguments": arguments,
    }}]]);
    let body = project_record_ir(
        &parameters, body.call.signature.result.clone(), &ir, &Default::default(), &methods,
    )?;
    Ok(serde_json::to_value(AstEnvelope { encoding_version: AST_ENCODING_VERSION, body })?)
}

pub fn project(
    sig: &Value,
    source: &str,
    reference: Reference,
    signature: RecordCallSignature,
) -> Result<(NamedFunctionText, Value)> {
    let (target, arguments, projections, shared, on_true) = if let Some(arms) = arms(sig, source)? {
        let (_, a, p, read) = arguments(&arms.signature.typed, &arms.yes)?;
        let (name, b, q, shared) = arguments(&arms.signature.typed, &arms.no)?;
        (
            Target::Qualified(name),
            b,
            q,
            shared,
            Some(Branch {
                shared: read,
                guard_slot: arms.signature.typed["parameters"].as_array().unwrap().len(),
                arguments: a,
                projections: p,
            }),
        )
    } else {
        let (target, a, p, shared) = operands(sig, source)?;
        (target, a, p, shared, None)
    };
    if matches!((&reference, &target), (Reference::Package(r), Target::Qualified(name))
        if !crate::unified_imports::same_qualified_path(name, &r.qualified_interface)?)
    {
        return Err(invalid(
            "named record call differs from package requirement",
        ));
    }
    let body = Body {
        on_true,
        kind: KIND.into(),
        parameters: sig["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["type"].clone())
            .collect(),
        result: sig["result"].clone(),
        call: Call {
            kind: match &reference {
                Reference::Direct(_) => "interface_call",
                Reference::Package(_) => "package_call",
            }
            .into(),
            reference: reference.clone(),
            signature: signature.clone(),
            arguments,
            shared,
            projections,
        },
    };
    let named = NamedFunctionText {
        version: TEXT_VERSION,
        text: compound::render(&call_syntax(source)?)?,
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        package_references: Vec::new(),
        scalar_signature: Some(crate::function_signature_text(sig)?),
        scalar_references: vec![match reference {
            Reference::Direct(reference) => ScalarReference::RecordDirect {
                reference,
                signature,
            },
            Reference::Package(reference) => ScalarReference::RecordPackage {
                reference,
                signature,
            },
        }],
        record_field_type: None,
        record_constructor_type_hash: None,
    };
    let ast = body.ast()?;
    Ok((named, match target {
        Target::Qualified(_) => ast,
        Target::Method(_) => method_ast(sig, &body)?,
    }))
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let (reference, signature) = match named.scalar_references.as_slice() {
        [ScalarReference::RecordDirect {
            reference,
            signature,
        }] => (Reference::Direct(reference.clone()), signature),
        [ScalarReference::RecordPackage {
            reference,
            signature,
        }] => (Reference::Package(reference.clone()), signature),
        _ => return Ok(None),
    };
    let Some(text) = named
        .scalar_signature
        .as_deref()
        .filter(|t| t.contains("struct_impl_hash"))
    else {
        return Ok(None);
    };
    let sig = crate::signature::decode_signature(text)?;
    if super::record_sum::candidate(&sig, &named.text) || !candidate(&sig, &named.text) {
        return Ok(None);
    }
    let (expected, ast) = project(&sig, &named.text, reference, signature.clone())?;
    if &expected != named {
        return Err(invalid("record mutation call projection mismatch"));
    }
    Ok(Some(ast))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};

    #[test]
    fn value_slots_preserve_multiplicity_and_exact_layouts() -> Result<()> {
        let pin = json!({"struct_impl_hash":"a".repeat(64)});
        let other = json!({"struct_impl_hash":"c".repeat(64)});
        let sig = json!({"parameters":[{"name":"x","type":pin},{"name":"q","type":other},
            {"name":"y","type":pin}],"result":pin});
        let a = BodyType::Record("b".repeat(64));
        let b = BodyType::Record("d".repeat(64));
        let signature = RecordCallSignature {
            parameters: vec![a.clone(), a.clone(), b.clone()], result: a,
        };
        let reference = Reference::Direct(DirectCall {
            impl_hash: "e".repeat(64), required_contract_hash: "f".repeat(64),
        });
        let read = |source| project(&sig, source, reference.clone(), signature.clone());
        let (named, ast) = read("{ return records::pick(y,x,q); }")?;
        assert_eq!(named.project(&"f".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_ne!(ast, read("{ return records::pick(x,y,q); }")?.1);
        assert!(read("{ return records::pick(x,x,q); }").is_err());
        for (path, value) in [
            ("/body/call/arguments", json!([0,1,2])),
            ("/body/call/arguments", json!([2,2,1])),
            ("/body/call/signature/parameters/0", json!(b)),
            ("/body/call/signature/result", json!(b)),
            ("/body/parameters/0", json!({"borrow":"shared","type":pin})),
        ] {
            let mut forged = ast.clone();
            *forged.pointer_mut(path).unwrap() = value;
            assert!(encode_body(&forged).is_err(), "{path}");
        }
        Ok(())
    }

    #[test]
    fn mixed_record_call_preserves_modes_and_occurrences() -> Result<()> {
        let value = json!({"struct_impl_hash":"a".repeat(64)});
        let shared = json!({"borrow":"shared","type":value});
        let sig = json!({"parameters":[{"name":"a","type":shared},{"name":"b","type":value},
            {"name":"c","type":shared}], "result":value});
        let ty = BodyType::Record("b".repeat(64));
        let signature = RecordCallSignature {
            parameters: vec![ty.clone(); 3],
            result: ty,
        };
        let reference = Reference::Direct(DirectCall {
            impl_hash: "c".repeat(64),
            required_contract_hash: "d".repeat(64),
        });
        let read = |s| project(&sig, s, reference.clone(), signature.clone());
        let (named, ast) = read("{ return pkg::pass(&*c, &*a, b); }")?;
        assert_eq!(named.project(&"d".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_eq!(ast["body"]["call"]["arguments"], json!([2, 0, 1]));
        assert!(read("{ return pkg::pass(&*a, &*a, b); }").is_err());
        assert!(read("{ return pkg::pass(&*a, b, b); }").is_err());
        assert!(read("{ return pkg::pass(&*a, &*b, c); }").is_err());
        let mut guarded = sig.clone();
        guarded["parameters"].as_array_mut().unwrap().push(json!({"name":"flip","type":"Bool"}));
        let source = "{ if flip { return pkg::pass(&*a, &*c, b); } pkg::pass(&*c, &*a, b) }";
        let (_, mut conditional) = project(&guarded, source, reference, signature)?;
        conditional["body"]["on_true"]["arguments"] = json!([0, 1, 2]);
        assert!(encode_body(&conditional).is_err());
        for path in [
            "/body/call/signature/parameters/1",
            "/body/call/signature/result",
        ] {
            let mut stale = ast.clone();
            *stale.pointer_mut(path).unwrap() = json!(BodyType::Record("e".repeat(64)));
            assert!(encode_body(&stale).is_err());
        }
        Ok(())
    }

    #[test]
    fn record_result_preserves_exact_scalar_slots() -> Result<()> {
        let pin = json!({"struct_impl_hash":"a".repeat(64)});
        let ty = BodyType::Record("b".repeat(64));
        let sig = json!({"parameters":[{"name":"x","type":"U64"},{"name":"p","type":pin},
            {"name":"t","type":"U8"}],"result":pin});
        let signature = RecordCallSignature {
            parameters: vec![ty.clone(), crate::canonical_ast::parse_body_type_annotation("U8")?,
                crate::canonical_ast::parse_body_type_annotation("U64")?],
            result: ty,
        };
        let reference = Reference::Direct(DirectCall {
            impl_hash: "c".repeat(64),
            required_contract_hash: "d".repeat(64),
        });
        let call = |text| project(&sig, text, reference.clone(), signature.clone());
        let grouped = "{ (p.update((t), ((x)))) }";
        assert!(candidate(&sig, grouped));
        assert_eq!(call("{ p.update(t,x) }")?, call(grouped)?);
        assert!(call("{ p.update((t), (t)) }").is_err());
        let (named, ast) = call("{ return records::update(p,t,x); }")?;
        assert_eq!(call("{ return (records::update((p), t, (x))); }")?, (named.clone(), ast.clone()));
        assert_eq!(named.project(&"d".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        for slots in [json!([1,0,2]), json!([1,2,2]), json!([1,2,3])] {
            let mut forged = ast.clone();
            forged["body"]["call"]["arguments"] = slots;
            assert!(encode_body(&forged).is_err());
        }
        Ok(())
    }

    #[test]
    fn exact_call_slots_and_contract_survive_wire_replay() -> Result<()> {
        let pin = json!({"struct_impl_hash":"a".repeat(64)});
        let ty = BodyType::Record("b".repeat(64));
        let sig = json!({"parameters":[{"name":"dst","type":{"borrow":"exclusive","type":pin}},
            {"name":"source","type":pin}],"result":pin});
        let reference = DirectCall {
            impl_hash: "c".repeat(64),
            required_contract_hash: "d".repeat(64),
        };
        let signature = RecordCallSignature {
            parameters: vec![ty.clone(), ty.clone()],
            result: ty,
        };
        let (named, ast) = project(
            &sig,
            "{ records::move_to(source, &mut *dst) }",
            Reference::Direct(reference),
            signature,
        )?;
        assert_eq!(named.project(&"d".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        for (path, value) in [
            ("/body/call/arguments", json!([0, 0])),
            ("/body/call/arguments", json!([2, 0])),
            ("/body/call/signature/result", json!("I64")),
            (
                "/body/call/reference/required_contract_hash",
                json!("stale"),
            ),
            ("/body/parameters/1", json!({"borrow":"shared","type":pin})),
        ] {
            let mut forged = ast.clone();
            *forged.pointer_mut(path).unwrap() = value;
            assert!(encode_body(&forged).is_err());
        }
        Ok(())
    }

    #[test]
    fn package_projection_rejects_changed_qualified_name() -> Result<()> {
        let ty = json!({"borrow":"exclusive","type":{"struct_impl_hash":"a".repeat(64)}});
        let sig = json!({"parameters":[{"name":"p","type":ty}],"result":"Unit"});
        let call = PackageCall {
            package_slot: "pkg.core".into(),
            qualified_interface: "pkg.core.update".into(),
            required_contract_hash: "b".repeat(64),
            required_interface_hash: "c".repeat(64),
            function_signature_hash: "d".repeat(64),
        };
        let signature = RecordCallSignature {
            parameters: vec![BodyType::Record("e".repeat(64))],
            result: BodyType::Unit,
        };
        let (mut named, ast) = project(
            &sig,
            "{pkg::core::update(&mut *p)}",
            Reference::Package(call),
            signature,
        )?;
        assert_eq!(named.project(&"b".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        let original = named.text.clone();
        for changed in ["pkg::update", "pkg::core::other", "pkg::<>::core::update"] {
            named.text = original.replace("pkg::core::update", changed);
            assert!(named.project(&"b".repeat(64)).is_err());
        }
        Ok(())
    }

    #[test]
    fn guarded_projected_loans_bind_both_branches() -> Result<()> {
        let parent = json!({"borrow":"exclusive","type":{"struct_impl_hash":"a".repeat(64)}});
        let sig = json!({"parameters":[{"name":"p","type":parent},{"name":"flip","type":"Bool"}],"result":"Unit"});
        let ty = BodyType::Record("d".repeat(64));
        let source =
            "{ if flip { return pkg::set(&mut p.b, &mut p.a); } pkg::set(&mut p.a, &mut p.b) }";
        let (text, ast) = project(
            &sig,
            source,
            Reference::Direct(DirectCall {
                impl_hash: "b".repeat(64),
                required_contract_hash: "c".repeat(64),
            }),
            RecordCallSignature {
                parameters: vec![ty.clone(), ty],
                result: BodyType::Unit,
            },
        )?;
        assert_eq!(text.project(&"c".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        for (path, value) in [
            ("/body/on_true/guard_slot", json!(0)),
            ("/body/on_true/projections/0", json!(["a", "nested"])),
            ("/body/call/projections/1", json!(["a"])),
            ("/body/call/arguments/1", json!(1)),
            ("/body/parameters/1", json!("I64")),
        ] {
            let mut changed = ast.clone();
            *changed.pointer_mut(path).unwrap() = value;
            assert!(encode_body(&changed).is_err());
        }
        Ok(())
    }

    #[test]
    fn joined_loan_checks_each_origin_and_preserves_roles() -> Result<()> {
        let owner = json!({"borrow":"exclusive","type":{"struct_impl_hash":"a".repeat(64)}});
        let sig = json!({"parameters":[{"name":"p","type":owner},{"name":"flag","type":"Bool"}],"result":"Unit"});
        let source="{ let src = if flag { &p.group.left } else { &p.group.right }; pkg::copy(src,&mut p.dest) }";
        let ty = BodyType::Record("b".repeat(64));
        let make = |text: &str| {
            project(
                &sig,
                text,
                Reference::Direct(DirectCall {
                    impl_hash: "c".repeat(64),
                    required_contract_hash: "d".repeat(64),
                }),
                RecordCallSignature {
                    parameters: vec![ty.clone(), ty.clone()],
                    result: BodyType::Unit,
                },
            )
        };
        let (named, ast) = make(source)?;
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_eq!(named.project(&"d".repeat(64))?, ast);
        assert_eq!(make(&source.replace("src", "from"))?.1, ast);
        let explicit = source.replace("pkg::copy", "return pkg::copy").replace(") }", "); }");
        let (returned, body) = make(&explicit)?;
        assert_eq!(body, ast);
        assert_eq!(returned.project(&"d".repeat(64))?, ast);
        assert_eq!(ast["body"]["call"]["shared"], json!([0]));
        assert_eq!(ast["body"]["on_true"]["shared"], json!([0]));
        for change in ["&p.group.left", "&p.group.right"] {
            assert!(make(&source.replace(change, "&p.dest")).is_err());
        }
        assert!(make(&source.replace("src,&mut p.dest", "src,src")).is_err());
        assert!(make(&source.replace("&p.group.right", "p.group.right")).is_err());
        assert!(make(&source.replace("&p.group.left", "&mut p.group.left")).is_err());
        for (path, bad) in [
            ("/body/on_true/shared", json!([0, 1])),
            ("/body/on_true/shared", json!([1])),
            ("/body/call/shared", json!([2])),
            ("/body/call/projections/1", json!(["group"])),
        ] {
            let mut forged = ast.clone();
            *forged.pointer_mut(path).unwrap() = bad;
            assert!(encode_body(&forged).is_err())
        }
        Ok(())
    }
}
