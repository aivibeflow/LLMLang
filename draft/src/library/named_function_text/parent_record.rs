//! Explicit nested parent initializers with ordered, independently pinned subobjects.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{invalid, structure::source_record_pin, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use syn::{Expr, Stmt};

mod assembly;
mod choices;
pub use choices::{Operand, Test};

pub const KIND: &str = "parent_record";
/// Fixed suffixes and the exact literal conversion forms admitted here.
/// Word values retain their source sign and are range checked at selection.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all="snake_case", deny_unknown_fields)]
pub enum Pod {
    I8(i8), U8(u8), I16(i16), U16(u16), I32(i32), U32(u32), U64(u64),
    I64AsIWord(i64), U64AsUWord(u64),
}

impl Pod {
    pub fn typed(&self, abi: &crate::structure_layout::TargetAbiProfile) -> Result<(&'static str, Value)> {
        Ok(match self {
            Self::I8(x) => ("I8", json!(x)), Self::U8(x) => ("U8", json!(x)),
            Self::I16(x) => ("I16", json!(x)), Self::U16(x) => ("U16", json!(x)),
            Self::I32(x) => ("I32", json!(x)), Self::U32(x) => ("U32", json!(x)),
            Self::U64(x) => ("U64", json!(x)),
            Self::I64AsIWord(x) => {
                if crate::target_word::record_scalar(abi,"IWord")? == "I32" && i32::try_from(*x).is_err() {
                    return Err(invalid("signed initializer exceeds selected ABI word"));
                }
                ("IWord",json!(x))
            }
            Self::U64AsUWord(x) => {
                if crate::target_word::record_scalar(abi,"UWord")? == "U32" && u32::try_from(*x).is_err() {
                    return Err(invalid("unsigned initializer exceeds selected ABI word"));
                }
                ("UWord",json!(x))
            }
        })
    }

    pub fn is_word(&self) -> bool {
        matches!(self,Self::I64AsIWord(_) | Self::U64AsUWord(_))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Initializer {
    Assembly { owners: Vec<String>, value: Box<Initializer> },
    Projected { struct_impl_hash: String, guard: bool, value: Box<Initializer> },
    Sources { parameters: Vec<Value>, value: Box<Initializer> },
    SourceField { slot: usize, path: Vec<String> },
    Physical(Vec<String>),
    DirectField(String),
    Arithmetic { op: String, left: Box<Initializer>, right: Box<Initializer> },
    Guarded { condition: Box<Initializer>, yes: Box<Initializer>, no: Box<Initializer> },
    Apply {
        kind: String,
        reference: crate::canonical_ast::DirectCall,
        signature: crate::canonical_ast::ScalarCallSignature,
        arguments: Vec<Initializer>,
    },
    Conditional { parameters: Vec<String>, value: Box<Initializer> },
    Choice { test: Test, yes: Box<Initializer>, no: Box<Initializer> },
    Input(usize),
    Record {
        struct_impl_hash: String,
        members: Vec<(String, Initializer)>,
    },
    I64(i64),
    Pod(Pod),
    Variant { constant_hash: String, name: String },
    Payload { constant_hash: String, name: String, values: Vec<Initializer> },
    Bool(bool),
    Factory {
        kind: String,
        reference: crate::canonical_ast::DirectCall,
        type_hash: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        guard_slot: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moved_argument: Option<Box<Initializer>>,
    },
    Fallible {
        complete: Box<Initializer>,
        initialized: usize,
        error: i32,
    },
}

impl Initializer {
    pub(super) fn parse(expr: &Expr) -> Result<Self> {
        Self::parse_root(expr, None)
    }
    fn parse_root(expr: &Expr, factory: Option<(usize, Self)>) -> Result<Self> {
        Self::parse_members(expr, factory, &[])
    }
    fn parse_members(expr: &Expr, mut factory: Option<(usize, Self)>, owners: &[Value]) -> Result<Self> {
        let bad = || invalid("expected explicit parent record or exact scalar initializer");
        match expr {
            Expr::Call(call) if call.attrs.is_empty() && !call.args.is_empty() => {
                let Self::Variant {constant_hash,name} = Self::parse(&call.func)? else { return Err(bad()) };
                let values = call.args.iter().map(Self::parse).collect::<Result<Vec<_>>>()?;
                Ok(Self::Payload {constant_hash,name,values})
            }
            Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none()
                && p.path.leading_colon.is_none() && p.path.segments.len() == 2
                && p.path.segments.iter().all(|s| s.arguments.is_none()) => {
                let symbol = p.path.segments[0].ident.to_string();
                let pin = crate::constant::source_constant_pin(&symbol).ok_or_else(bad)?;
                let name = p.path.segments[1].ident.to_string();
                if symbol.starts_with("r#") || name.starts_with("r#") { return Err(bad()); }
                Ok(Self::Variant { constant_hash: pin.into(), name })
            }
            Expr::Struct(s)
                if s.attrs.is_empty()
                    && s.qself.is_none()
                    && s.rest.is_none()
                    && s.dot2_token.is_none() =>
            {
                let id = s.path.get_ident().ok_or_else(bad)?.to_string();
                let pin = source_record_pin(&id).ok_or_else(bad)?;
                let mut members = Vec::new();
                for field in &s.fields {
                    let syn::Member::Named(name) = &field.member else {
                        return Err(bad());
                    };
                    if !field.attrs.is_empty() || field.colon_token.is_none() {
                        return Err(bad());
                    }
                    let child = match factory.take_if(|(i, _)| *i == members.len()) {
                        Some((_, call)) if matches!(field.expr, Expr::Call(_) | Expr::Try(_)) => {
                            call
                        }
                        Some(_) => return Err(bad()),
                        None => match assembly::slot(&field.expr, owners) {
                            Some(i) => Self::Input(i),
                            None => Self::parse(&field.expr)?,
                        },
                    };
                    members.push((name.to_string(), child));
                }
                Ok(Self::Record {
                    struct_impl_hash: pin.into(),
                    members,
                })
            }
            _ => {
                let (expr, cast) = match expr {
                    Expr::Cast(c) if c.attrs.is_empty() => {
                        let syn::Type::Path(p) = c.ty.as_ref() else { return Err(bad()) };
                        if p.qself.is_some() { return Err(bad()); }
                        (c.expr.as_ref(), Some(p.path.get_ident().ok_or_else(bad)?.to_string()))
                    }
                    _ => (expr,None),
                };
                let (negative, x) = match expr {
                    Expr::Unary(u) if matches!(u.op, syn::UnOp::Neg(_)) && u.attrs.is_empty() => {
                        (true, crate::canonical_ast::byte_expression_source::unparenthesized(&u.expr))
                    }
                    _ => (false, expr),
                };
                let Expr::Lit(l) = x else { return Err(bad()) };
                if !l.attrs.is_empty() { return Err(bad()); }
                if let syn::Lit::Bool(v) = &l.lit {
                    if negative || cast.is_some() { return Err(bad()); }
                    return Ok(Self::Bool(v.value));
                }
                let syn::Lit::Int(i) = &l.lit else { return Err(bad()) };
                if negative && !i.suffix().starts_with('i') { return Err(bad()); }
                let n = i128::from(i.base10_parse::<u64>().map_err(|_| bad())?);
                let n = if negative { -n } else { n };
                Ok(Self::Pod(match (i.suffix(),cast.as_deref()) {
                    ("i8",None) => Pod::I8(n.try_into().map_err(|_| bad())?),
                    ("u8",None) => Pod::U8(n.try_into().map_err(|_| bad())?),
                    ("i16",None) => Pod::I16(n.try_into().map_err(|_| bad())?),
                    ("u16",None) => Pod::U16(n.try_into().map_err(|_| bad())?),
                    ("i32",None) => Pod::I32(n.try_into().map_err(|_| bad())?),
                    ("u32",None) => Pod::U32(n.try_into().map_err(|_| bad())?),
                    ("i64",None) => return Ok(Self::I64(n.try_into().map_err(|_| bad())?)),
                    ("u64",None) => Pod::U64(n.try_into().map_err(|_| bad())?),
                    ("i64",Some("IWord")) => Pod::I64AsIWord(n.try_into().map_err(|_| bad())?),
                    ("u64",Some("UWord")) => Pod::U64AsUWord(n.try_into().map_err(|_| bad())?),
                    _ => return Err(bad()),
                }))
            }
        }
    }
    fn validate(&self, prefix: usize) -> Result<()> {
        if let Self::Arithmetic { op, left, right } = self {
            if !matches!(op.as_str(), "+" | "-" | "*") { return Err(invalid("invalid closed operator")); }
            for child in [left.as_ref(), right.as_ref()] {
                if !matches!(child, Self::Arithmetic {..} | Self::Pod(_) | Self::I64(_)) {
                    return Err(invalid("expected closed integer operand"));
                }
                child.validate(0)?;
            }
            return Ok(());
        }
        if matches!(self, Self::Sources {..} | Self::SourceField {..} | Self::Assembly {..} | Self::Projected {..} | Self::Arithmetic {..} | Self::Guarded {..} | Self::Apply {..} | Self::Physical(_) | Self::DirectField(_) | Self::Conditional {..} | Self::Choice {..} | Self::Input(_)) {
            return Err(invalid("unscoped conditional initializer"));
        }
        if let Self::Payload {values,..} = self {
            if values.is_empty() || !values.iter().all(|v| matches!(v,Self::Bool(_) | Self::I64(_))
                || matches!(v,Self::Pod(n) if !n.is_word())) {
                return Err(invalid("expected fixed scalar payload literals"));
            }
        }
        if let Self::Variant {constant_hash, name} | Self::Payload {constant_hash,name,..} = self {
            crate::check_hash(constant_hash)?;
            if name.starts_with("r#") || syn::parse_str::<syn::Ident>(name).is_err() {
                return Err(invalid("invalid enum variant"));
            }
        }
        if matches!(self, Self::Factory { .. }) {
            return Err(invalid("unexpected initializer call"));
        }
        if matches!(self, Self::Fallible { .. }) {
            return Err(invalid("nested failure point"));
        }
        if let Self::Record {
            struct_impl_hash,
            members,
        } = self
        {
            crate::check_hash(struct_impl_hash)?;
            let mut seen = BTreeSet::new();
            let mut called = false;
            for (index, (name, node)) in members.iter().enumerate() {
                if !seen.insert(name) || syn::parse_str::<syn::Ident>(name).is_err() {
                    return Err(invalid("invalid or duplicate parent initializer"));
                }
                if let Self::Factory {
                    kind,
                    reference,
                    type_hash,
                    guard_slot,
                    moved_argument,
                } = node
                {
                    if called
                        || index >= prefix
                        || !matches!(
                            (guard_slot, index, moved_argument),
                            (None, 0, None) | (Some(0), _, None) | (None, _, Some(_))
                        )
                        || kind != "interface_call"
                    {
                        return Err(invalid("expected one initial factory call"));
                    }
                    if let Some(argument) = moved_argument {
                        if !matches!(argument.as_ref(), Self::Record { .. }) {
                            return Err(invalid("expected a concrete move argument"));
                        }
                        argument.validate(0)?;
                    }
                    called = true;
                    reference.validate()?;
                    crate::check_hash(type_hash)?;
                } else {
                    node.validate(0)?;
                }
            }
        }
        Ok(())
    }
    pub fn ast(&self, ty: &str) -> Result<Value> {
        crate::check_hash(ty)?;
        if let Self::Assembly { owners, value } = self {
            assembly::validate(owners, value)?;
            return Ok(json!({"encoding_version":1,"body":{"kind":KIND,"type_hash":ty,"initializer":self}}));
        }
        if let Self::Sources { parameters, value } = self {
            choices::validate_sources(parameters, value)?;
            return Ok(json!({"encoding_version":1,"body":{"kind":KIND,"type_hash":ty,"initializer":self}}));
        }
        if let Self::Projected { struct_impl_hash, guard, value } = self {
            choices::validate_projection(struct_impl_hash, *guard, value)?;
            return Ok(json!({"encoding_version":1,"body":{"kind":KIND,"type_hash":ty,"initializer":self}}));
        }
        if let Self::Conditional { parameters, value } = self {
            choices::validate(parameters, value)?;
            return Ok(json!({"encoding_version":1,"body":{"kind":KIND,"type_hash":ty,"initializer":self}}));
        }
        if let Self::Fallible {
            complete,
            initialized,
            error,
        } = self
        {
            let Self::Record { members, .. } = complete.as_ref() else {
                return Err(invalid("expected complete record"));
            };
            if *error < 0
                || *initialized
                    > members
                        .iter()
                        .take_while(|(_, v)| {
                            matches!(v, Self::Record { .. } | Self::Factory { .. }
                                | Self::Payload { .. } | Self::Variant { .. })
                        })
                        .count()
            {
                return Err(invalid("invalid initialized prefix"));
            }
            complete.validate(*initialized)?;
            if !members
                .iter()
                .any(|(_, v)| matches!(v, Self::Record { .. } | Self::Factory { .. }))
            {
                return Err(invalid("missing parent initializer"));
            }
            return Ok(
                json!({"encoding_version":1,"body":{"kind":KIND,"type_hash":ty,"initializer":self}}),
            );
        }
        self.validate(0)?;
        if !matches!(self,Self::Record{members,..} if members.iter().any(|(_,v)|matches!(v, Self::Record{..})))
        {
            return Err(invalid("missing parent initializer"));
        }
        Ok(json!({"encoding_version":1,"body":{"kind":KIND,"type_hash":ty,"initializer":self}}))
    }
}
pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    let node: Initializer = serde_json::from_value(ast["body"]["initializer"].clone())?;
    node.ast(
        ast["body"]["type_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing parent layout type"))?,
    )
}

pub struct Site {
    pub name: String,
    pub index: usize,
    pub guard: Option<String>,
    pub moved_argument: Option<Box<Initializer>>,
}

// Enum construction in the completed prefix has no provider call.
// The exact field and tuple types are checked against the selected layout.
fn enum_initializer(expr: &Expr) -> bool {
    matches!(Initializer::parse(expr), Ok(Initializer::Variant {..} | Initializer::Payload {..}))
}

pub fn factory_site(source: &str) -> Result<Option<Site>> {
    let syntax = compound::parse(source)?;
    let bad = || invalid("expected one qualified parent initializer");
    let mut site = None;
    for (index, stmt) in syntax.stmts.iter().enumerate() {
        let Stmt::Local(local) = stmt else { break };
        let init = local.init.as_ref().ok_or_else(bad)?;
        let (call, guard) = match &*init.expr {
            Expr::Struct(_) => continue,
            Expr::Path(p) if p.path.get_ident().is_some() => continue,
            e if enum_initializer(e) => continue,
            Expr::Call(c) if (index == 0 && c.args.is_empty()) || c.args.len() == 1 => (c, None),
            Expr::Try(t) if t.attrs.is_empty() => {
                let Expr::Call(c) = &*t.expr else {
                    return Err(bad());
                };
                let Some(Expr::Path(arg)) = c.args.first() else {
                    return Err(bad());
                };
                if c.args.len() != 1 || !arg.attrs.is_empty() || arg.qself.is_some() {
                    return Err(bad());
                }
                (c, Some(arg.path.get_ident().ok_or_else(bad)?.to_string()))
            }
            _ => return Err(bad()),
        };
        if site.is_some() {
            return Err(bad());
        }
        let Expr::Path(p) = &*call.func else {
            return Err(bad());
        };
        if !call.attrs.is_empty()
            || !p.attrs.is_empty()
            || p.qself.is_some()
        {
            return Err(bad());
        }
        let (name, arguments) = compound::qualified_call(&p.path).ok_or_else(bad)?;
        let moved_argument = match arguments {
            syn::PathArguments::None if call.args.is_empty() || guard.is_some() => None,
            syn::PathArguments::AngleBracketed(args)
                if args.colon2_token.is_some()
                    && args.args.len() == 1
                    && call.args.len() == 1
                    && guard.is_none() =>
            {
                let Some(syn::GenericArgument::Type(syn::Type::Path(ty))) = args.args.first()
                else {
                    return Err(bad());
                };
                if ty.qself.is_some() {
                    return Err(bad());
                }
                let id = ty.path.get_ident().ok_or_else(bad)?.to_string();
                let pin = source_record_pin(&id).ok_or_else(bad)?;
                let argument = Initializer::parse(&call.args[0])?;
                if !matches!(&argument,Initializer::Record{struct_impl_hash,..} if struct_impl_hash==pin)
                {
                    return Err(invalid(
                        "explicit move argument differs from record literal",
                    ));
                }
                Some(Box::new(argument))
            }
            _ => {
                return Err(invalid(
                    "expected exactly one explicit concrete record type for a move",
                ))
            }
        };
        site = Some(Site {
            moved_argument,
            index,
            guard,
            name,
        });
    }
    Ok(site)
}

// A guarded early return between complete parent initializations. Locals
// are linear and can only occur once, in prefix order in the success literal.
fn guarded(
    sig: &Value,
    syntax: &syn::Block,
    factory: Option<(Site, Initializer)>,
    owners: &[Value],
) -> Result<Initializer> {
    let bad = || {
        invalid("expected a linear initialized parent prefix, Bool guard and Result constructor")
    };
    let guard = factory.as_ref().and_then(|(site, _)| site.guard.as_deref());
    let param = match (
        &sig["parameters"].as_array().ok_or_else(bad)?[owners.len()..],
        guard,
    ) {
        ([p], None) => p,
        ([first, p], Some(n))
            if first["type"] == "Bool"
                && first["name"] == n
                && p["name"] != n
                && !matches!(n, "Ok" | "Err" | "self") =>
        {
            p
        }
        _ => return Err(bad()),
    };
    let flag = param["name"].as_str().ok_or_else(bad)?;
    if param["type"] != "Bool" || matches!(flag, "Ok" | "Err" | "self") {
        return Err(bad());
    }
    let [locals @ .., Stmt::Expr(Expr::If(branch), None), Stmt::Expr(Expr::Call(ok), None)] =
        syntax.stmts.as_slice()
    else {
        return Err(bad());
    };
    let named = |e: &Expr, n: &str| matches!(e,Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none() && p.path.is_ident(n));
    let [Stmt::Expr(Expr::Return(ret), Some(_))] = branch.then_branch.stmts.as_slice() else {
        return Err(bad());
    };
    let Some(Expr::Call(err)) = ret.expr.as_deref() else {
        return Err(bad());
    };
    if !branch.attrs.is_empty()
        || branch.else_branch.is_some()
        || !named(&branch.cond, flag)
        || !ret.attrs.is_empty()
        || !ok.attrs.is_empty()
        || !err.attrs.is_empty()
        || !named(&ok.func, "Ok")
        || !named(&err.func, "Err")
        || ok.args.len() != 1
        || err.args.len() != 1
    {
        return Err(bad());
    }
    let Expr::Lit(lit) = &err.args[0] else {
        return Err(bad());
    };
    let syn::Lit::Int(code) = &lit.lit else {
        return Err(bad());
    };
    if !lit.attrs.is_empty() || code.suffix() != "i32" {
        return Err(bad());
    }
    let mut root = ok.args[0].clone();
    let Expr::Struct(record) = &mut root else {
        return Err(bad());
    };
    if locals.len() > record.fields.len() {
        return Err(bad());
    }
    let mut names = BTreeSet::from([flag.to_string(), "Ok".into(), "Err".into()]);
    for owner in owners {
        if !names.insert(owner["name"].as_str().ok_or_else(bad)?.to_string()) { return Err(bad()); }
    }
    if let Some(n) = guard {
        names.insert(n.to_string());
    }
    for (index, (stmt, field)) in locals.iter().zip(&mut record.fields).enumerate() {
        let Stmt::Local(l) = stmt else {
            return Err(bad());
        };
        let syn::Pat::Ident(id) = &l.pat else {
            return Err(bad());
        };
        let init = l.init.as_ref().ok_or_else(bad)?;
        let name = id.ident.to_string();
        if !l.attrs.is_empty()
            || !id.attrs.is_empty()
            || id.mutability.is_some()
            || id.by_ref.is_some()
            || id.subpat.is_some()
            || init.diverge.is_some()
            || !(matches!(*init.expr, Expr::Struct(_)) || enum_initializer(&init.expr)
                || assembly::slot(&init.expr, owners).is_some()
                || (factory
                    .as_ref()
                    .is_some_and(|(site, _)| site.index == index)
                    && matches!(*init.expr, Expr::Call(_) | Expr::Try(_))))
            || !names.insert(name.clone())
            || !named(&field.expr, &name)
        {
            return Err(bad());
        }
        field.expr = (*init.expr).clone();
    }
    let complete = Initializer::parse_members(&root, factory.map(|(site, node)| (site.index, node)), owners)?;
    let Initializer::Record {
        struct_impl_hash, ..
    } = &complete
    else {
        return Err(bad());
    };
    if sig["result"] != json!({"result":[{"struct_impl_hash":struct_impl_hash},"I32"]}) {
        return Err(bad());
    }
    Ok(Initializer::Fallible {
        complete: Box::new(complete),
        initialized: locals.len(),
        error: code.base10_parse().map_err(|_| bad())?,
    })
}

/// A projected ancestor can itself have no parents. Dispatch only when a
/// record parameter supplies a field read within an explicit literal.
pub fn projection_candidate(sig: &Value, source: &str) -> bool {
    crate::structure::receiver_type(&sig["parameters"][0]["type"]).is_some()
        && compound::parse(source).is_ok_and(|b| choices::projection(&b).is_some())
}

/// Dispatch complete conditional constructors containing embedded records.
pub fn conditional_candidate(source: &str) -> bool {
    compound::parse(source).is_ok_and(|block| choices::candidate(&block).is_some())
}

pub fn project(sig: &Value, source: &str, ty: &str) -> Result<(NamedFunctionText, Initializer)> {
    project_with_factory(sig, source, ty, &[])
}

pub fn project_with_factory(
    sig: &Value,
    source: &str,
    ty: &str,
    refs: &[ScalarReference],
) -> Result<(NamedFunctionText, Initializer)> {
    use crate::canonical_ast::{BodyType, ScalarType};
    let syntax = compound::parse(source)?;
    let factory = match (factory_site(source)?, refs) {
        (None, []) => None,
        (None, _) if choices::projection(&syntax).is_some() && crate::structure::receiver_type(&sig["parameters"][0]["type"]).is_some()
            && refs.iter().all(|r| matches!(r,ScalarReference::Direct{..})) => None,
        (
            Some(mut site),
            [ScalarReference::RecordDirect {
                reference,
                signature,
            }],
        ) => {
            let type_hash = match (
                &site.guard,
                signature.parameters.as_slice(),
                &signature.result,
            ) {
                (None, [], BodyType::Record(pin)) if site.moved_argument.is_none() => pin,
                (None, [BodyType::Record(arg)], BodyType::Record(pin))
                    if site.moved_argument.is_some() && arg == pin =>
                {
                    pin
                }
                (Some(_), [BodyType::Scalar(ScalarType::Bool)], BodyType::Result(ok, err))
                    if **err == BodyType::Scalar(ScalarType::I32) =>
                {
                    let BodyType::Record(pin) = ok.as_ref() else {
                        return Err(invalid("missing factory success type"));
                    };
                    pin
                }
                _ => return Err(invalid("wrong factory signature")),
            };
            let moved_argument = site.moved_argument.take();
            let guard_slot = site.guard.as_ref().map(|_| 0);
            Some((
                site,
                Initializer::Factory {
                    kind: "interface_call".into(),
                    reference: reference.clone(),
                    type_hash: type_hash.clone(),
                    guard_slot,
                    moved_argument,
                },
            ))
        }
        _ => return Err(invalid("missing or unexpected initializer reference")),
    };
    let node = if let Some(node) = assembly::project(sig, &syntax)? {
        if factory.is_some() || !refs.is_empty() { return Err(invalid("unexpected owner factory")); }
        node
    } else if sig["result"]["result"].is_array() {
        guarded(sig, &syntax, factory, &[])?
    } else if let Some(e) = choices::projection(&syntax).filter(|_| crate::structure::receiver_type(&sig["parameters"][0]["type"]).is_some()) {
        if factory.is_some() { return Err(invalid("projected construction cannot call a factory")); }
        choices::project_fields(sig, e, refs)?
    } else if let Some(e) = choices::candidate(&syntax) {
        if factory.is_some() { return Err(invalid("conditional construction cannot call a factory")); }
        choices::project(sig, e)?
    } else {
        let [Stmt::Expr(e, None)] = syntax.stmts.as_slice() else {
            return Err(invalid("expected one complete parent record initializer"));
        };
        let node = Initializer::parse(e).or_else(|_| choices::parse(e, &[], &[]))?;
        let Initializer::Record {
            struct_impl_hash, ..
        } = &node
        else {
            return Err(invalid("missing parent record result"));
        };
        if sig["parameters"] != json!([])
            || sig["result"] != json!({"struct_impl_hash":struct_impl_hash})
        {
            return Err(invalid("wrong parent record constructor prototype"));
        }
        node
    };
    if sig.get("callable_kind").is_some()
        || sig.get("type_parameters").is_some()
        || sig["safety"] == "unsafe"
    {
        return Err(invalid("wrong parent record constructor prototype"));
    }
    let named = NamedFunctionText {
        version: TEXT_VERSION,
        text: compound::render(&syntax)?,
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        package_references: Vec::new(),
        scalar_signature: Some(crate::function_signature_text(sig)?),
        scalar_references: if matches!(node, Initializer::Projected {..}) {
            super::ordinary_scalar::references(&node.ast(ty)?)?
        } else { refs.to_vec() },
        record_field_type: None,
        record_constructor_type_hash: Some(ty.into()),
    };
    Ok((named, node))
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(ty) = named.record_constructor_type_hash.as_deref() else {
        return Ok(None);
    };
    let syntax = compound::parse(&named.text)?;
    if !assembly::candidate(named, &syntax)
        && choices::candidate(&syntax).is_none()
        && choices::projection(&syntax).is_none()
        && !matches!(syntax.stmts.last(),Some(Stmt::Expr(Expr::Call(c),None)) if matches!(&*c.func,Expr::Path(p) if p.path.is_ident("Ok")))
        && !matches!(syntax.stmts.as_slice(), [Stmt::Expr(Expr::Struct(root),None)] if root.fields.iter().any(|field|matches!(field.expr,Expr::Struct(_))))
    {
        return Ok(None);
    }
    let sig = crate::signature::decode_signature(
        named
            .scalar_signature
            .as_deref()
            .ok_or_else(|| invalid("missing parent signature"))?,
    )?;
    let (expected, node) = project_with_factory(&sig, &named.text, ty, &named.scalar_references)?;
    if &expected != named {
        return Err(invalid("parent initializer replay mismatch"));
    }
    node.ast(ty).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};

    #[test]
    fn typed_record_literals_preserve_source_and_check_word_limits() -> Result<()> {
        use crate::structure_layout::TargetAbiProfile;
        let small = TargetAbiProfile::for_word_target(("i686","linux"))?;
        let large = TargetAbiProfile::for_word_target(("x86_64","linux"))?;
        let unknown = TargetAbiProfile { version: 7, ..large.clone() };
        for (expr, fits) in [("-2147483648i64 as IWord",true),("4294967295u64 as UWord",true),
            ("-2147483649i64 as IWord",false),("4294967296u64 as UWord",false)] {
            let Initializer::Pod(n) = Initializer::parse(&syn::parse_str(expr).unwrap())? else { panic!() };
            assert_eq!(n.typed(&small).is_ok(),fits);
            assert!(n.typed(&large).is_ok());
            assert!(n.typed(&unknown).is_err());
        }
        for expr in ["256u8","-129i8","32768i16","-0u32","1i64 as UWord","1u64 as IWord","1usize"] {
            assert!(Initializer::parse(&syn::parse_str(expr).unwrap()).is_err(),"{expr}");
        }
        Ok(())
    }

    #[test]
    fn parent_occurrences_preserve_names_order_and_revisions() -> Result<()> {
        let root = "a".repeat(64);
        let child = "b".repeat(64);
        let ty = "c".repeat(64);
        let sig = json!({"parameters":[],"result":{"struct_impl_hash":root}});
        let source=format!("{{ Record_{root} {{ left: Record_{child} {{ x: -1i64 }}, right: Record_{child} {{ x: 0i64 }} }} }}");
        let (named, node) = project(&sig, &source, &ty)?;
        let ast = node.ast(&ty)?;
        let (_, grouped) = project(&sig, &source.replace("-1i64", "-((1i64))"), &ty)?;
        assert_eq!(grouped.ast(&ty)?, ast);
        assert_eq!(named.project(&"d".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        let mut swapped = ast.clone();
        let members = &mut swapped["body"]["initializer"]["record"]["members"];
        members.as_array_mut().unwrap().swap(0, 1);
        assert_ne!(encode_body(&swapped)?, encode_body(&ast)?);
        for (path, value) in [
            ("/body/initializer/record/members/1/0", json!("left")),
            (
                "/body/initializer/record/members/1/1/record/struct_impl_hash",
                json!("stale"),
            ),
            ("/body/type_hash", json!("stale")),
        ] {
            let mut forged = ast.clone();
            *forged.pointer_mut(path).unwrap() = value;
            assert!(encode_body(&forged).is_err());
        }
        Ok(())
    }

    #[test]
    fn guarded_initializer_tracks_prefix_and_linear_moves() -> Result<()> {
        let root = "a".repeat(64);
        let child = "b".repeat(64);
        let ty = "c".repeat(64);
        let sig = json!({"parameters":[{"name":"fail","type":"Bool"}],"result":{"result":[{"struct_impl_hash":root},"I32"]}});
        let source=format!("{{ let old = Record_{child} {{ x: 3i64 }}; if fail {{ return Err(2i32); }} Ok(Record_{root} {{ first: old, second: Record_{child} {{ x: 9i64 }} }}) }}");
        let (text, node) = project(&sig, &source, &ty)?;
        let ast = node.ast(&ty)?;
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_eq!(text.project(&"d".repeat(64))?, ast);
        let renamed = source.replace("old", "tmp");
        assert_eq!(project(&sig, &renamed, &ty)?.1.ast(&ty)?, ast);
        let mut changed = ast.clone();
        changed["body"]["initializer"]["fallible"]["initialized"] = json!(3);
        assert!(encode_body(&changed).is_err());
        let reused = source.replace(&format!("Record_{child} {{ x: 9i64 }}"), "old");
        assert!(project(&sig, &reused, &ty).is_err());
        Ok(())
    }

    #[test]
    fn initial_factory_requires_a_pinned_linear_result() -> Result<()> {
        use crate::canonical_ast::{BodyType, DirectCall, RecordCallSignature};
        let root = "b".repeat(64);
        let ty = "c".repeat(64);
        let sig = json!({"parameters":[{"name":"fail","type":"Bool"}],"result":{"result":[{"struct_impl_hash":root},"I32"]}});
        let source=format!("{{ let x = owner::base(); if fail {{return Err(1i32);}} Ok(Record_{root} {{ first:x, total:7i64 }}) }}");
        let refs = [ScalarReference::RecordDirect {
            reference: DirectCall {
                impl_hash: "d".repeat(64),
                required_contract_hash: "e".repeat(64),
            },
            signature: RecordCallSignature {
                parameters: vec![],
                result: BodyType::Record("a".repeat(64)),
            },
        }];
        assert!(project(&sig, &source, &ty).is_err());
        let (text, node) = project_with_factory(&sig, &source, &ty, &refs)?;
        let ast = node.ast(&ty)?;
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_eq!(text.project(&"e".repeat(64))?, ast);
        for (path,bad) in [
            ("/body/initializer/fallible/initialized",json!(0)),
            ("/body/initializer/fallible/complete/record/members/0/1/factory/reference/impl_hash",json!("missing")),
            ("/body/initializer/fallible/complete/record/members/0/1/factory/kind",json!("package_call")),
        ]{
            let mut forged=ast.clone();
            *forged.pointer_mut(path).unwrap()=bad;
            assert!(encode_body(&forged).is_err());
        }
        Ok(())
    }

    #[test]
    fn explicit_move_and_try_have_distinct_linear_inputs() -> Result<()> {
        use crate::canonical_ast::{BodyType, DirectCall, RecordCallSignature, ScalarType};
        let root = "a".repeat(64);
        let part = "b".repeat(64);
        let ty = "c".repeat(64);
        let reference = DirectCall {
            impl_hash: "d".repeat(64),
            required_contract_hash: "e".repeat(64),
        };
        let item = BodyType::Record("f".repeat(64));
        let sig = json!({"parameters":[{"name":"fail","type":"Bool"}],"result":{"result":[{"struct_impl_hash":root},"I32"]}});
        let source=format!("{{ let x = owner::inner::pass::<Record_{part}>(Record_{part} {{ x: 3i64 }}); if fail {{return Err(1i32);}} Ok(Record_{root} {{ first:x, total:7i64 }}) }}");
        assert_eq!(factory_site(&source)?.unwrap().name, "owner.inner.pass");
        assert!(factory_site(&source.replace("inner::", "inner::<>::")).is_err());
        let refs = [ScalarReference::RecordDirect {
            reference: reference.clone(),
            signature: RecordCallSignature {
                parameters: vec![item.clone()],
                result: item.clone(),
            },
        }];
        let (named, node) = project_with_factory(&sig, &source, &ty, &refs)?;
        let ast = node.ast(&ty)?;
        assert_eq!(named.project(&"e".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        let mut invalid = ast.clone();
        invalid["body"]["initializer"]["fallible"]["complete"]["record"]["members"][0][1]
            ["factory"]["guard_slot"] = json!(0);
        assert!(encode_body(&invalid).is_err());
        let mut other = ast.clone();
        other["body"]["initializer"]["fallible"]["complete"]["record"]["members"][0][1]
            ["factory"]["type_hash"] = json!("7".repeat(64));
        assert_ne!(encode_body(&ast)?, encode_body(&other)?);
        let mut nested = sig.clone();
        nested["parameters"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"name":"early","type":"Bool"}));
        let source=format!("{{ let x = owner::make(early)?; if fail {{return Err(1i32);}} Ok(Record_{root} {{ first:x, total:7i64 }}) }}");
        assert!(project_with_factory(&nested, &source, &ty, &refs).is_err());
        let refs = [ScalarReference::RecordDirect {
            reference,
            signature: RecordCallSignature {
                parameters: vec![BodyType::Scalar(ScalarType::Bool)],
                result: BodyType::Result(
                    Box::new(item),
                    Box::new(BodyType::Scalar(ScalarType::I32)),
                ),
            },
        }];
        let (named, node) = project_with_factory(&nested, &source, &ty, &refs)?;
        let mut ast = node.ast(&ty)?;
        assert_eq!(named.project(&"e".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        ast["body"]["initializer"]["fallible"]["complete"]["record"]["members"][0][1]["factory"]
            ["guard_slot"] = json!(1);
        assert!(encode_body(&ast).is_err());
        Ok(())
    }
}
