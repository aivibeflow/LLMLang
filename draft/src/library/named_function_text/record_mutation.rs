//! Updates of disjoint record arguments and qualified exits. Slots, never local
//! spellings, identify the owner of a place and the source of each read.
use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::{
    invalid,
    structure::{receiver_type, ReceiverMode},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{Expr, Stmt};

pub const KIND: &str = "record_mutation";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    kind: String,
    pub parameters: Vec<Value>,
    pub steps: Vec<Step>,
    pub result: Value,
    pub returned: Read,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    Bind(Read),
    WriteAt { slot: usize, path: Vec<String>, value: Read },
    WritePath { path: Vec<String>, value: Read },
    ReturnIf { condition: usize, value: Read },
    ParentWrite {
        path: Vec<String>,
        value: i64,
    },
    Write {
        slot: usize,
        field: String,
        value: Read,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Read {
    Slot(usize),
    OkOwner(usize),
    Error(i32),
    // Always rooted at the sole concrete record in slot zero.
    Path(Vec<String>),
    // Nonzero argument slots retain the entire physical path.
    At { slot: usize, path: Vec<String> },
    Field { slot: usize, field: String },
    Bool(bool),
    I64(i64),
    Pod(super::parent_record::Pod),
    Variant { constant_hash: String, name: String },
    Payload { constant_hash: String, name: String, values: Vec<Read> },
    Select { path: Vec<String>, arms: Vec<EnumArm> },
    FixedCast { value: Box<Read>, target: String, annotated: bool },
    Binary { op: Arithmetic, left: Box<Read>, right: Box<Read> },
    WordCast { value: Box<Read>, target: String },
    Unit,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Arithmetic { Add, Sub, Mul, Div, Rem }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnumArm {
    pub constant_hash: String,
    pub name: String,
    pub arity: usize,
    // Slot indices here are local to this payload pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<usize>,
    pub result: Read,
}

fn fixed_literal(v: &Read) -> bool {
    matches!(v,Read::I64(_) | Read::Bool(_)) || matches!(v,Read::Pod(n) if !n.is_word())
}

impl Read {
    fn expression(&self) -> bool {
        matches!(self, Self::FixedCast{..} | Self::Select{..} | Self::Payload{..} | Self::Binary {..} | Self::WordCast {..} | Self::Variant {..})
    }
}
pub fn scalar(t: &Value) -> bool {
    matches!(
        t.as_str(),
        Some("Bool" | "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64")
    )
}

// A borrowed receiver may observe a scalar leaf at depth one using
// exactly the same checked path machinery as a nested scalar read.
// Keep owned projections on their distinct by-value frontend.
fn borrowed_leaf(input: &Value, result: &Value) -> bool {
    scalar(result) && matches!(receiver_type(input),
        Some((_, ReceiverMode::Shared | ReceiverMode::Exclusive)))
}

impl Body {
    /// Whole-value slot shape. No field assignments or inferred conversions.
    pub fn whole(ty: &Value) -> Result<Self> {
        let body = Self {
            kind: KIND.into(),
            parameters: vec![ty.clone()],
            steps: Vec::new(),
            result: ty.clone(),
            returned: Read::Slot(0),
        };
        body.validate()?;
        Ok(body)
    }

    pub fn qualified(&self) -> bool {
        self.multi_update()
            || matches!(self.result.as_str(), Some("IWord" | "UWord"))
            || (self.steps.is_empty() && matches!(self.returned, Read::Field { slot: 0, .. })
                && matches!(self.parameters.as_slice(), [input] if borrowed_leaf(input, &self.result)))
            || self.returned.expression()
            || self.steps.iter().any(|step| matches!(step, Step::Write {value,..} | Step::Bind(value) if value.expression()))
            || self.steps.iter().any(|step| matches!(step, Step::Write {value:Read::Pod(n),..} if n.is_word()))
            || matches!(self.returned, Read::Path(_)) || self.steps.iter().any(|s| matches!(s,
            Step::ParentWrite { .. } | Step::WritePath { .. } | Step::ReturnIf { .. }
            | Step::Bind(Read::Path(_)) | Step::Write { value: Read::Path(_), .. }))
    }

    /// Multiple concrete roots and a nested place or explicit exit.
    /// Preserve the existing flat and single-owner encodings.
    pub fn multi_update(&self) -> bool {
        let nested = |v: &Read| matches!(v, Read::At { .. } | Read::Path(_));
        self.parameters.iter().filter_map(receiver_type).count() > 1
            && self
                .steps
                .iter()
                .any(|s| !matches!(s, Step::Bind(_) | Step::ReturnIf { .. }))
            && (nested(&self.returned)
                || self.steps.iter().any(|s| match s {
                    Step::Bind(v) | Step::Write { value: v, .. } => nested(v),
                    _ => true,
                }))
    }

    fn validate_update(&self) -> Result<()> {
        let bad = || invalid("expected disjoint record loans and a complete owner on every exit");
        let mut owner = None;
        let mut guard = None;
        for (i, ty) in self.parameters.iter().enumerate() {
            if ty == "Bool" && i + 1 == self.parameters.len() {
                guard = Some(i);
                continue;
            }
            let (pin, mode) = receiver_type(ty).ok_or_else(bad)?;
            crate::check_hash(pin)?;
            if mode == ReceiverMode::Owned && owner.replace(i).is_some() {
                return Err(bad());
            }
        }
        let root = |i| self.parameters.get(i).and_then(receiver_type);
        let valid = |path: &[String]| {
            path.len() >= 2 && path.iter().all(|s| crate::structure::identifier(s))
        };
        let read = |v: &Read, n| match v {
            Read::Field { slot, field } => {
                root(*slot).is_some() && crate::structure::identifier(field)
            }
            Read::Path(path) => valid(path),
            Read::At { slot, path } => *slot > 0 && root(*slot).is_some() && valid(path),
            Read::Slot(i) => (self.parameters.len()..n).contains(i),
            _ => fixed_literal(v),
        };
        let exit = |v: &Read, n| match owner {
            Some(i) => matches!(v,Read::Slot(j) if *j==i) && self.parameters[i] == self.result,
            None => {
                (scalar(&self.result) && read(v, n))
                    || (self.result == "Unit" && matches!(v, Read::Unit))
            }
        };
        let mut n = self.parameters.len();
        let mut early = false;
        let mut wrote = false;
        for step in &self.steps {
            let slot = match step {
                Step::Bind(v) if read(v, n) => {
                    n += 1;
                    continue;
                }
                Step::ReturnIf { condition, value }
                    if guard == Some(*condition) && !early && wrote && exit(value, n) =>
                {
                    early = true;
                    continue;
                }
                Step::WriteAt { slot, path, value }
                    if *slot > 0 && valid(path) && read(value, n) =>
                {
                    *slot
                }
                Step::ParentWrite { path, .. } if valid(path) => 0,
                Step::WritePath { path, value }
                    if valid(path) && !matches!(value, Read::I64(_)) && read(value, n) =>
                {
                    0
                }
                Step::Write { slot, field, value }
                    if crate::structure::identifier(field) && read(value, n) =>
                {
                    *slot
                }
                _ => return Err(bad()),
            };
            if !matches!(
                root(slot),
                Some((_, ReceiverMode::Exclusive | ReceiverMode::Owned))
            ) {
                return Err(bad());
            }
            wrote = true;
        }
        if self.kind != KIND || !wrote || early != guard.is_some() || !exit(&self.returned, n) {
            return Err(bad());
        }
        Ok(())
    }

    fn validate_qualified(&self, valid: impl Fn(&str) -> bool) -> Result<()> {
        let bad = || invalid("expected one concrete record with qualified scalar places and checked exits");
        let (_, mode) = self.parameters.first().and_then(receiver_type).ok_or_else(bad)?;
        let guard = self.parameters.len() == 2 && self.parameters[1] == "Bool";
        if self.kind != KIND || (!guard && self.parameters.len() != 1) { return Err(bad()); }
        let nested = |path: &[String]| path.len() >= 2 && path.iter().all(|s| valid(s));
        let leaf_result = scalar(&self.result) || matches!(self.result.as_str(), Some("IWord"|"UWord"));
        let scalar = |v: &Read, n: usize| {
            let mut pending = vec![v];
            while let Some(input) = pending.pop() {
                match input {
                    Read::Path(p) if nested(p) => (),
                    Read::Field {slot:0, field} if valid(field) => (),
                    Read::Slot(i) if (self.parameters.len()..n).contains(i) => (),
                    Read::I64(_) | Read::Pod(_) | Read::Bool(_) => (),
                    Read::Variant {constant_hash, name} if crate::check_hash(constant_hash).is_ok() && valid(name) => (),
                    Read::FixedCast {value,target,..} if crate::scalar_integer_kind(target).is_some() => pending.push(value),
                    Read::Payload {constant_hash,name,values} if crate::check_hash(constant_hash).is_ok()
                        && valid(name) && !values.is_empty() && values.iter().all(fixed_literal) => (),
                    Read::Select {path,arms} if !path.is_empty() && path.iter().all(|s|valid(s))
                        && !arms.is_empty() && arms.iter().all(|arm| {
                            crate::check_hash(&arm.constant_hash).is_ok() && valid(&arm.name)
                                && arm.guard.is_none_or(|i| i < arm.arity)
                                && (fixed_literal(&arm.result) || matches!(arm.result,Read::Slot(i) if i < arm.arity))
                        }) => (),
                    Read::Binary {left, right,..} => { pending.push(left); pending.push(right); }
                    Read::WordCast {value, target} if matches!(target.as_str(),"IWord"|"UWord"|"I64"|"U64") => pending.push(value),
                    _ => return false,
                }
            }
            true
        };
        let exit = |v: &Read, n| match &self.result {
            _ if leaf_result => scalar(v,n),
            t if t == "Unit" => matches!(v, Read::Unit),
            t => mode == ReceiverMode::Owned && *t == self.parameters[0] && matches!(v, Read::Slot(0)),
        };
        let fallible = guard && returns_owner(&self.parameters[0], &self.result);
        let mut n = self.parameters.len();
        let mut early = false;
        let mut writes = 0;
        for step in &self.steps {
            match step {
                Step::Bind(v) if scalar(v,n) => { n += 1; continue; }
                Step::ReturnIf {condition:1, value} if guard && !early && writes > 0
                    && (if fallible { matches!(value, Read::Error(_)) } else { exit(value,n) }) => {
                    early = true;
                    continue;
                }
                Step::ParentWrite {path,..} if nested(path) => (),
                Step::WritePath {path,value} if nested(path) && !matches!(value,Read::I64(_)) && scalar(value,n) => (),
                Step::Write {slot:0,field,value} if valid(field) && scalar(value,n) => (),
                _ => return Err(bad()),
            }
            if mode == ReceiverMode::Shared { return Err(bad()); }
            writes += 1;
        }
        let valid_tail = if fallible { matches!(self.returned, Read::OkOwner(0)) } else { exit(&self.returned,n) };
        if guard != early || !valid_tail || (writes == 0 && !leaf_result) {
            return Err(bad());
        }
        Ok(())
    }

    /// A closed, read-only body with either one live owner transferred
    /// on every exit, or borrowed scalar observations. A moved local
    /// replaces its source slot immediately, including on fallthrough.
    pub fn immutable_exits(&self) -> bool {
        if self.kind != KIND || self.parameters.is_empty() {
            return false;
        }
        let mut owner = None;
        let mut flag = None;
        for (i, ty) in self.parameters.iter().enumerate() {
            match receiver_type(ty) {
                Some((pin, mode)) if crate::check_hash(pin).is_ok() => {
                    if mode == ReceiverMode::Owned && owner.replace(i).is_some() {
                        return false;
                    }
                }
                None if ty == "Bool" && i + 1 == self.parameters.len() => flag = Some(i),
                _ => return false,
            }
        }
        if owner.is_some_and(|i| self.parameters[i] != self.result)
            || (owner.is_none() && !scalar(&self.result))
        {
            return false;
        }
        let exit = |read: &Read, live: Option<usize>| {
            if let Some(i) = live {
                return matches!(read,Read::Slot(j) if *j==i);
            }
            let (slot, path) = match read {
                Read::Path(p) if p.len() >= 2 => (0, p.as_slice()),
                Read::At { slot, path } if *slot > 0 && path.len() >= 2 => (*slot, path.as_slice()),
                Read::Field { slot, field } => (*slot, std::slice::from_ref(field)),
                _ => return false,
            };
            self.parameters.get(slot).and_then(receiver_type).is_some()
                && path.iter().all(|s| crate::structure::identifier(s))
        };
        let mut live = owner;
        let mut next = self.parameters.len();
        let mut early = false;
        for step in &self.steps {
            match step {
                Step::Bind(Read::Slot(i)) if live == Some(*i) => {
                    live = Some(next);
                    next += 1;
                }
                Step::ReturnIf { condition, value }
                    if !early && flag == Some(*condition) && exit(value, live) =>
                {
                    early = true
                }
                _ => return false,
            }
        }
        early == flag.is_some() && exit(&self.returned, live)
    }

    fn validate(&self) -> Result<()> {
        if self.multi_update() { return self.validate_update(); }
        if self.immutable_exits() { return Ok(()); }
        let mut owned = None;
        let mut multiple = false;
        for (i, t) in self.parameters.iter().enumerate() {
            if let Some((pin, mode)) = receiver_type(t) {
                crate::check_hash(pin)?;
                if mode == ReceiverMode::Owned && owned.replace(i).is_some() {
                    multiple = true;
                }
            } else if !scalar(t) {
                return Err(invalid("expected scalar or exact record argument"));
            }
        }
        if multiple {
            // Syntax identifies the returned slot. Package admission must
            // prove every declaration copyable before taking this route.
            let Read::Slot(slot) = self.returned else {
                return Err(invalid("multiple record inputs require a whole value result"));
            };
            if self.parameters.get(slot) != Some(&self.result)
                || !self.result["struct_impl_hash"].is_string()
                || self.parameters.iter().any(|p| !p["struct_impl_hash"].is_string() && !scalar(p))
                || self.steps.iter().any(|s| matches!(s, Step::Write {slot:i,..} if *i != slot))
            {
                return Err(invalid("expected a returned copy with disjoint whole inputs"));
            }
            owned = Some(slot);
        }
        let mut count = self.parameters.len();
        let mut wrote = false;
        let valid = |s: &str| {
            syn::parse_str::<syn::Ident>(s)
                .is_ok_and(|id| id.to_string() == s && !s.starts_with("r#"))
        };
        let check = |read: &Read, n: usize| match read {
            Read::Field { slot, field } => {
                valid(field) && self.parameters.get(*slot).and_then(receiver_type).is_some()
            }
            Read::Slot(i) => *i < n && self.parameters.get(*i).is_none_or(scalar),
            Read::Unit | Read::At{..} | Read::Path(_) | Read::OkOwner(_) | Read::Error(_) => false,
            _ => true,
        };
        if self.qualified() {
            return self.validate_qualified(valid);
        }
        for step in &self.steps {
            match step {
                Step::Bind(read) if check(read, count) => count += 1,
                Step::Write { slot, field, value }
                    if valid(field)
                        && check(value, count)
                        && matches!(
                            self.parameters.get(*slot).and_then(receiver_type),
                            Some((_, ReceiverMode::Exclusive | ReceiverMode::Owned))
                        ) =>
                {
                    wrote = true
                }
                _ => {
                    return Err(invalid(
                        "record writes require an owned or exclusive parameter and scalar reads",
                    ))
                }
            }
        }
        let whole = (multiple || (owned == Some(0) && self.parameters.len() == 1)) && self.steps.is_empty();
        if (!wrote && !whole) || self.kind != KIND {
            return Err(invalid("missing record update"));
        }
        match owned {
            Some(i)
                if matches!(self.returned,Read::Slot(j) if j==i)
                    && self.parameters[i] == self.result =>
            {
                Ok(())
            }
            None if self.result == "Unit" && matches!(self.returned, Read::Unit) => Ok(()),
            None if scalar(&self.result) && check(&self.returned, count) => Ok(()),
            _ => Err(invalid(
                "expected a scalar result or exactly one owned record transfer",
            )),
        }
    }
    pub fn ast(&self) -> Result<Value> {
        self.validate()?;
        Ok(json!({"encoding_version":1,"body":self}))
    }
}
pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    serde_json::from_value::<Body>(ast["body"].clone())?.ast()
}

fn read(e: &Expr, names: &[String]) -> Result<Read> {
    let bad = || invalid("expected a direct record field, scalar binding or typed scalar literal");
    match e {
        Expr::Paren(p) if p.attrs.is_empty() => read(&p.expr,names),
        Expr::Binary(b) if b.attrs.is_empty() => {
            let op = match b.op {
                syn::BinOp::Add(_) => Arithmetic::Add,
                syn::BinOp::Sub(_) => Arithmetic::Sub,
                syn::BinOp::Mul(_) => Arithmetic::Mul,
                syn::BinOp::Div(_) => Arithmetic::Div,
                syn::BinOp::Rem(_) => Arithmetic::Rem,
                _ => return Err(bad()),
            };
            Ok(Read::Binary {op, left:Box::new(read(&b.left,names)?), right:Box::new(read(&b.right,names)?)})
        }
        Expr::Match(m) if m.attrs.is_empty() => {
            let path = match read(&m.expr,names)? {
                Read::Path(p) => p,
                Read::Field {slot:0,field} => vec![field],
                _ => return Err(bad()),
            };
            let mut arms = Vec::new();
            for arm in &m.arms {
                if !arm.attrs.is_empty() { return Err(bad()); }
                let mut binders = Vec::new();
                let path = match &arm.pat {
                    syn::Pat::Path(p) if p.attrs.is_empty() && p.qself.is_none() => &p.path,
                    syn::Pat::TupleStruct(p) if p.attrs.is_empty() && p.qself.is_none() && !p.elems.is_empty() => {
                        for pat in &p.elems {
                            let syn::Pat::Ident(id) = pat else { return Err(bad()) };
                            let name = id.ident.to_string();
                            if id.by_ref.is_some() || id.mutability.is_some() || id.subpat.is_some()
                                || !id.attrs.is_empty() || binders.contains(&name)
                                || crate::canonical_ast::lexical::binding_ident(&name).is_none() {
                                return Err(bad());
                            }
                            binders.push(name);
                        }
                        &p.path
                    }
                    _ => return Err(bad()),
                };
                let Read::Variant {constant_hash,name} = read(&syn::Expr::Path(syn::ExprPath {
                    attrs:vec![],qself:None,path:path.clone()
                }),&[])? else { return Err(bad()) };
                let guard = if let Some((_,test)) = &arm.guard {
                    let Read::Slot(slot) = read(test,&binders)? else { return Err(bad()) };
                    Some(slot)
                } else { None };
                let result = read(&arm.body,&binders)?;
                if !fixed_literal(&result) && !matches!(result,Read::Slot(_)) { return Err(bad()); }
                arms.push(EnumArm {constant_hash,name,arity:binders.len(),guard,result});
            }
            Ok(Read::Select {path,arms})
        }
        Expr::Call(call) if call.attrs.is_empty() && !call.args.is_empty()
            && matches!(call.func.as_ref(), Expr::Path(p) if p.path.segments.len()==2) => {
            let Read::Variant {constant_hash,name} = read(&call.func,names)? else { return Err(bad()) };
            let values = call.args.iter().map(|arg|read(arg,names)).collect::<Result<Vec<_>>>()?;
            if !values.iter().all(fixed_literal) { return Err(bad()); }
            Ok(Read::Payload {constant_hash,name,values})
        }
        Expr::Cast(c) if c.attrs.is_empty() => {
            let syn::Type::Path(ty) = c.ty.as_ref() else { return Err(bad()) };
            if ty.qself.is_some() { return Err(bad()); }
            let target = ty.path.get_ident().ok_or_else(bad)?.to_string();
            if matches!(target.as_str(),"IWord"|"UWord") && matches!(*c.expr,Expr::Lit(_) | Expr::Unary(_)) {
                if let Ok(super::parent_record::Initializer::Pod(n)) = super::parent_record::Initializer::parse(e) {
                    return Ok(Read::Pod(n));
                }
            }
            let value = Box::new(read(&c.expr,names)?);
            if matches!(target.as_str(),"IWord"|"UWord"|"I64"|"U64") {
                Ok(Read::WordCast {value,target})
            } else {
                Ok(Read::FixedCast {value,target,annotated:false})
            }
        }
        Expr::Path(p) if p.path.segments.len() == 2 => {
            let super::parent_record::Initializer::Variant {constant_hash,name} =
                super::parent_record::Initializer::parse(e)? else { return Err(bad()) };
            Ok(Read::Variant {constant_hash,name})
        }
        Expr::Path(p) if p.qself.is_none() && p.attrs.is_empty() => {
            let name = p.path.get_ident().ok_or_else(bad)?.to_string();
            Ok(Read::Slot(
                names.iter().position(|x| x == &name).ok_or_else(bad)?,
            ))
        }
        Expr::Field(f) if f.attrs.is_empty() => {
            let syn::Member::Named(id) = &f.member else {
                return Err(bad());
            };
            match read(&f.base, names)? {
                Read::Slot(slot) => Ok(Read::Field {slot, field:id.to_string()}),
                Read::Field {slot:0, field} => Ok(Read::Path(vec![field,id.to_string()])),
                Read::Field {slot,field} => Ok(Read::At {slot,path:vec![field,id.to_string()]}),
                Read::At {slot,mut path}=>{path.push(id.to_string());Ok(Read::At{slot,path})}
                Read::Path(mut path) => { path.push(id.to_string()); Ok(Read::Path(path)) }
                _ => Err(bad()),
            }
        }
        Expr::Call(call) if call.attrs.is_empty() && call.args.len() == 1 => {
            let Expr::Path(p) = call.func.as_ref() else { return Err(bad()) };
            if p.qself.is_some() || !p.attrs.is_empty() { return Err(bad()); }
            let arg = &call.args[0];
            if p.path.is_ident("Ok") {
                let Read::Slot(slot) = read(arg,names)? else { return Err(bad()) };
                Ok(Read::OkOwner(slot))
            } else if p.path.is_ident("Err") {
                let Expr::Lit(syn::ExprLit {attrs,lit:syn::Lit::Int(code),..}) = arg else { return Err(bad()) };
                if !attrs.is_empty() || code.suffix() != "i32" { return Err(bad()); }
                Ok(Read::Error(code.base10_parse().map_err(|_| bad())?))
            } else {
                Err(bad())
            }
        }
        Expr::Lit(_) | Expr::Unary(_) | Expr::Cast(_) => {
            use super::parent_record::Initializer;
            match Initializer::parse(e)? {
                Initializer::Bool(v) => Ok(Read::Bool(v)),
                Initializer::I64(v) => Ok(Read::I64(v)),
                Initializer::Pod(v) => Ok(Read::Pod(v)),
                _ => Err(bad()),
            }
        }
        _ => Err(bad()),
    }
}

fn ordinary_signature(sig: &Value) -> bool {
    sig.get("type_parameters").is_none()
        && sig.get("callable_kind").is_none()
        && sig["safety"] != "unsafe"
}

// A fallible qualified mutation can only transfer the original owner.
// A field assignment alone does not establish this result type.
fn returns_owner(input: &Value, result: &Value) -> bool {
    matches!(receiver_type(input), Some((_, ReceiverMode::Owned)))
        && *result == json!({"result":[input,"I32"]})
}

pub fn candidate(sig: &Value, source: &str) -> bool {
    let Some(args) = sig["parameters"].as_array() else { return false };
    if sig["result"].get("result").is_some()
        && !matches!(args.as_slice(), [root, guard] if guard["type"] == "Bool"
            && returns_owner(&root["type"], &sig["result"]))
    {
        return false;
    }
    args.iter().any(|a| receiver_type(&a["type"]).is_some())
        && compound::parse(source).is_ok_and(|b| {
            // Assignment-only moves and terminal observations share the
            // ordinary reader. Do not capture provider-call initializers.
            let plain = b.stmts.iter().all(|s| match s {
                Stmt::Local(l) => l.init.as_ref().is_some_and(|i| matches!(*i.expr, Expr::Path(_))),
                Stmt::Expr(Expr::If(_) | Expr::Path(_) | Expr::Field(_) | Expr::Return(_), _) => true,
                _ => false,
            });
            // Unsafe aggregate forwarders still require typed callback admission.
            if plain && ordinary_signature(sig) {
                let tail = match b.stmts.last() {
                    Some(Stmt::Expr(Expr::Return(r), _)) => r.expr.as_deref(),
                    Some(Stmt::Expr(e, None)) => Some(e),
                    _ => None,
                };
                let transfer = matches!(tail, Some(Expr::Path(_))) && args.iter().any(|a|
                    a["type"]["struct_impl_hash"].is_string() && a["type"] == sig["result"]);
                let observation = matches!(tail, Some(Expr::Field(_))) && scalar(&sig["result"])
                    && args.iter().all(|a| a["type"] == "Bool" || a["type"]["borrow"].is_string())
                    && (args.len() > 1 || b.stmts.len() == 1);
                if transfer || observation { return true; }
            }
            let word = matches!(sig["result"].as_str(), Some("IWord" | "UWord"));
            // Arithmetic and word casts belong to the qualified receiver
            // profile only. A slice length cast in File.write_all or flags
            // computed in File.open must reach the exact provider adapter.
            let qualified = sig["parameters"].as_array().is_some_and(|args| match args.as_slice() {
                [root] => receiver_type(&root["type"]).is_some(),
                [root, guard] => receiver_type(&root["type"]).is_some() && guard["type"] == "Bool",
                _ => false,
            });
            let nested = |expr: &Expr| matches!(expr, Expr::Field(f) if word || matches!(*f.base, Expr::Field(_)))
                || (qualified && matches!(expr, Expr::Binary(_) | Expr::Cast(_) | Expr::Paren(_) | Expr::Match(_)));
            b.stmts.iter().any(|stmt| match stmt {
                Stmt::Local(l) => (qualified && matches!(l.pat,syn::Pat::Type(_))) || l.init.as_ref().is_some_and(|init| nested(&init.expr)),
                Stmt::Expr(Expr::Return(ret),_) => ret.expr.as_deref().is_some_and(nested),
                Stmt::Expr(e,None) => nested(e),
                _ => false,
            }) || b.stmts.iter().any(
                |s| matches!(s,Stmt::Expr(Expr::Assign(a),_) if matches!(*a.left,Expr::Field(_))),
            )
        })
}

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Body)> {
    let bad = || invalid("expected straight-line record mutation with explicit disjoint arguments");
    if !ordinary_signature(sig) {
        return Err(bad());
    }
    let mut names = Vec::new();
    let mut parameters = Vec::new();
    let push = |names: &mut Vec<String>, name: String| -> Result<()> {
        if names.contains(&name)
            || (crate::canonical_ast::lexical::binding_ident(&name).is_none()
                && !(names.is_empty() && name == "self"))
        {
            return Err(bad());
        }
        names.push(name);
        Ok(())
    };
    for arg in sig["parameters"].as_array().ok_or_else(bad)? {
        push(&mut names, arg["name"].as_str().ok_or_else(bad)?.into())?;
        parameters.push(arg["type"].clone());
    }
    let syntax = compound::parse(source)?;
    let (last, prefix) = syntax.stmts.split_last().ok_or_else(bad)?;
    let prefix = if sig["result"] == "Unit" {
        &syntax.stmts[..]
    } else {
        prefix
    };
    let mut steps = Vec::new();
    for stmt in prefix {
        steps.push(match stmt {
            Stmt::Local(l) if l.attrs.is_empty() => {
                let (pat,annotation) = match &l.pat {
                    syn::Pat::Type(t) if t.attrs.is_empty() => {
                        let syn::Type::Path(ty) = t.ty.as_ref() else { return Err(bad()) };
                        if ty.qself.is_some() { return Err(bad()); }
                        let target = ty.path.get_ident().ok_or_else(bad)?.to_string();
                        if crate::scalar_integer_kind(&target).is_none() { return Err(bad()); }
                        (t.pat.as_ref(),Some(target))
                    }
                    pat => (pat,None),
                };
                let syn::Pat::Ident(id) = pat else {
                    return Err(bad());
                };
                let init = l.init.as_ref().ok_or_else(bad)?;
                if init.diverge.is_some()
                    || !id.attrs.is_empty()
                    || id.by_ref.is_some()
                    || id.mutability.is_some()
                    || id.subpat.is_some()
                {
                    return Err(bad());
                }
                let value = read(&init.expr, &names)?;
                push(&mut names, id.ident.to_string())?;
                Step::Bind(if let Some(target) = annotation {
                    Read::FixedCast {value:Box::new(value),target,annotated:true}
                } else { value })
            }
            Stmt::Expr(Expr::If(branch), None) if branch.attrs.is_empty() && branch.else_branch.is_none() => {
                let Read::Slot(condition) = read(&branch.cond, &names)? else { return Err(bad()) };
                let [Stmt::Expr(Expr::Return(ret),Some(_))] = branch.then_branch.stmts.as_slice() else { return Err(bad()) };
                if !ret.attrs.is_empty() { return Err(bad()); }
                Step::ReturnIf {condition, value:read(ret.expr.as_deref().ok_or_else(bad)?, &names)?}
            }
            Stmt::Expr(Expr::Assign(a), Some(_)) if a.attrs.is_empty() => {
                match read(&a.left, &names)? {
                    Read::Path(path) => {
                        // Preserve the existing encoding, including negative literals.
                        if let Ok(super::parent_record::Initializer::I64(value)) =
                            super::parent_record::Initializer::parse(&a.right) {
                            Step::ParentWrite {path,value}
                        } else {
                            Step::WritePath {path,value:read(&a.right, &names)?}
                        }
                    }
                    Read::At {slot,path} => Step::WriteAt {slot,path,value:read(&a.right,&names)?},
                    Read::Field {slot,field} => Step::Write {slot,field,value:read(&a.right,&names)?},
                    _ => return Err(bad()),
                }
            }
            _ => return Err(bad()),
        });
    }
    let returned = if sig["result"] == "Unit" {
        Read::Unit
    } else {
        let tail = match last {
            Stmt::Expr(Expr::Return(r), _) if r.attrs.is_empty() => {
                r.expr.as_deref().ok_or_else(bad)?
            }
            Stmt::Expr(e, None) => e,
            _ => return Err(bad()),
        };
        read(tail, &names)?
    };
    if matches!(returned, Read::OkOwner(_)) && names.iter().any(|n| matches!(n.as_str(), "Ok" | "Err")) {
        return Err(bad());
    }
    let body = Body {
        kind: KIND.into(),
        parameters,
        steps,
        result: sig["result"].clone(),
        returned,
    };
    body.validate()?;
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text: compound::render(&syntax)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(crate::function_signature_text(sig)?),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        body,
    ))
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(text) = named
        .scalar_signature
        .as_deref()
        .filter(|t| t.contains("struct_impl_hash"))
    else {
        return Ok(None);
    };
    let sig = crate::signature::decode_signature(text)?;
    if !candidate(&sig, &named.text) {
        return Ok(None);
    }
    let (canonical, body) = project(&sig, &named.text)?;
    if &canonical != named {
        return Err(invalid("noncanonical record mutation source or metadata"));
    }
    body.ast().map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        canonical_ast::{decode_body, encode_body},
        semantic_identity::body_hash,
    };

    fn signature() -> Value {
        let pin = json!({"struct_impl_hash":"a".repeat(64)});
        json!({"parameters":[{"name":"a","type":{"borrow":"shared","type":pin}},
                             {"name":"b","type":{"borrow":"exclusive","type":pin}}],"result":"I64"})
    }

    #[test]
    fn updates_bind_the_physical_loan_and_guard() -> Result<()> {
        let ty = json!({"struct_impl_hash":"a".repeat(64)});
        let sig = json!({"parameters":[{"name":"a","type":{"borrow":"shared","type":ty}},
            {"name":"b","type":{"borrow":"exclusive","type":ty}},{"name":"flag","type":"Bool"}],"result":"I64"});
        let source = "{ let old = b.left.id; b.left.id = a.right.id; if flag { return old; } return b.left.id; }";
        let (text, body) = project(&sig, source)?;
        let ast = body.ast()?;
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_eq!(text.project(&"b".repeat(64))?, ast);
        for slot in [0, 2, 3] {
            let mut forged = ast.clone();
            forged["body"]["steps"][1]["write_at"]["slot"] = json!(slot);
            assert!(encode_body(&forged).is_err());
        }
        for mutation in [
            source.replace("b.left.id =", "a.left.id ="),
            source.replace("if flag", "if old"),
            source.replace("return old;", "return b;"),
            source.replace("let old = b.left.id;", "let old = b;"),
        ] {
            assert!(project(&sig, &mutation).is_err());
        }
        Ok(())
    }

    #[test]
    fn immutable_exits_track_live_slots_and_borrow_origins() -> Result<()> {
        let ty = json!({"struct_impl_hash":"a".repeat(64)});
        let mut sig = json!({"parameters":[{"name":"a","type":{"borrow":"shared","type":ty}},
            {"name":"b","type":ty},{"name":"flag","type":"Bool"}],"result":ty});
        let (text, node) = project(
            &sig,
            "{ let next = b; if flag { return next; } let last = next; return last; }",
        )?;
        let ast = node.ast()?;
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_eq!(text.project(&"b".repeat(64))?, ast);
        for bad in [
            "{ let next = b; if flag { return b; } return next; }",
            "{ if flag { return b; } return a; }",
            "{ let next = b; let again = b; if flag { return next; } return again; }",
        ] {
            assert!(project(&sig, bad).is_err());
        }
        sig["parameters"][1]["type"] = sig["parameters"][0]["type"].clone();
        sig["result"] = json!("I64");
        let (text, node) = project(
            &sig,
            "{ if flag { return b.left.base.id; } return a.right.base.id; }",
        )?;
        assert_eq!(text.project(&"b".repeat(64))?, node.ast()?);
        let mut forged = node.ast()?;
        forged["body"]["steps"][0]["return_if"]["value"]["at"]["slot"] = json!(2);
        assert!(encode_body(&forged).is_err());
        Ok(())
    }

    #[test]
    fn direct_scalar_observation_preserves_borrow_and_exact_field() -> Result<()> {
        let pin = json!({"struct_impl_hash":"c".repeat(64)});
        let sig = |mode: &str| json!({"parameters":[{"name":"p",
            "type":{"borrow":mode,"type":pin}}],"result":"I16"});
        let source = "{ return p.revents; }";
        let mut identities = std::collections::BTreeSet::new();
        for mode in ["shared", "exclusive"] {
            let signature = sig(mode);
            assert!(candidate(&signature, source));
            let (named, body) = project(&signature, source)?;
            let ast = body.ast()?;
            assert!(body.qualified() && body.steps.is_empty());
            assert_eq!(named.project(&"a".repeat(64))?, ast);
            assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
            assert_eq!(project(&signature, "{ p.revents }")?.1.ast()?, ast);
            assert!(identities.insert(body_hash(&ast)?));
            assert!(identities.insert(body_hash(&project(&signature, "{ p.events }")?.1.ast()?)?));
            assert!(project(&signature, "{ return other.revents; }").is_err());
            let mut forged = body;
            forged.returned = Read::Field {slot:1,field:"revents".into()};
            assert!(forged.ast().is_err());
        }
        let mut owned = sig("shared");
        owned["parameters"][0]["type"] = pin.clone();
        assert!(!candidate(&owned, source));
        assert!(project(&sig("shared"), "{ p.revents = 1i16; return p.revents; }").is_err());
        Ok(())
    }

    #[test]
    fn immutable_whole_slot_is_exact() -> Result<()> {
        let ty = json!({"struct_impl_hash":"c".repeat(64)});
        let sig = json!({"parameters":[{"name":"value","type":ty}],"result":ty});
        for source in ["{ return value; }", "{ value }"] {
            assert!(candidate(&sig, source));
            let mut callback = sig.clone();
            callback["safety"] = json!("unsafe");
            assert!(!candidate(&callback, source));
            assert!(project(&callback, source).is_err());
        }
        let (named, body) = project(&sig, "{ return value; }")?;
        let ast = body.ast()?;
        assert_eq!(ast, Body::whole(&ty)?.ast()?);
        assert_eq!(named.project(&"d".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        for (key, value) in [("returned", json!({"slot":1})),
            ("result", json!({"struct_impl_hash":"a".repeat(64)})),
            ("parameters", json!([{"borrow":"shared","type":ty}]))] {
            let mut wrong = ast.clone();
            wrong["body"][key] = value;
            assert!(canonical(&wrong).is_err());
        }
        Ok(())
    }

    #[test]
    fn arithmetic_dispatch_respects_the_qualified_receiver_profile() {
        let receiver = signature()["parameters"][1].clone();
        let slice = json!({"name":"src","type":{"slice":"U8"}});
        let write = json!({"parameters":[receiver, slice],"result":"U64"});
        assert!(!candidate(&write, "{ let length = slice::len(src) as U64; return length; }"));
        let open = json!({"parameters":[slice, receiver],"result":"I64"});
        assert!(!candidate(&open, "{ let flags = 1i64 + 2i64; return flags; }"));
        let one = json!({"parameters":[receiver],"result":"I64"});
        assert!(candidate(&one, "{ return b.x + 1i64; }"));
        let guarded = json!({"parameters":[receiver,{"name":"stop","type":"Bool"}],"result":"I64"});
        assert!(candidate(&guarded, "{ return b.x as I64; }"));
    }

    #[test]
    fn guarded_payload_binders_are_local_and_pinned() -> Result<()> {
        let sig = json!({"parameters":[signature()["parameters"][1]],"result":"Bool"});
        let item = format!("Constant_{}::Item","c".repeat(64));
        let source = format!("{{ let next = {item}(true,false); b.value = next; return match b.value {{ {item}(a,b) if a => b, {item}(x,y) => x }}; }}");
        assert!(!super::super::record_call::candidate(&sig,&source));
        let mut owned = sig.clone();
        owned["parameters"][0]["type"] = sig["parameters"][0]["type"]["type"].clone();
        assert!(!super::super::record_sum::candidate(&owned, &source));
        let (text, mutation) = project(&owned, &source)?;
        assert_eq!(text.project(&"d".repeat(64))?, mutation.ast()?);
        let (named,body) = project(&sig,&source)?;
        let ast = body.ast()?;
        assert_eq!(named.project(&"d".repeat(64))?,ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?,ast);
        assert_eq!(project(&sig,&source.replace("a,b","flag,b").replace("if a","if flag"))?.1.ast()?,ast);
        assert_ne!(project(&sig,&source.replace("if a","if b"))?.1.ast()?,ast);
        assert!(project(&sig,&source.replace("if a","if x")).is_err());
        assert!(project(&sig,&source.replace("a,b","None,b").replace("if a","if None")).is_err());
        assert!(project(&sig,&source.replace("next","Ok")).is_err());
        Ok(())
    }

    #[test]
    fn payload_slots_and_checked_operators_survive_replay() -> Result<()> {
        let sig = json!({"parameters":[signature()["parameters"][1]],"result":"I16"});
        let pin = "c".repeat(64);
        let source = format!("{{ let value: I16 = match b.base.sample {{ Constant_{pin}::Pair(a, m) => a, Constant_{pin}::Empty => 0i16 }}; return value / -3i16; }}");
        let (named,body) = project(&sig,&source)?;
        let ast = body.ast()?;
        assert_eq!(named.project(&"d".repeat(64))?,ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?,ast);
        let rename = source.replace("Pair(a,", "Pair(other,").replace("=> a,", "=> other,");
        assert_eq!(project(&sig,&rename)?.1.ast()?,ast);
        for changed in [source.replace("=> a,", "=> m,"), source.replace(" / ", " % "),
            source.replace(&pin,&"b".repeat(64)),source.replace(": I16",": I32")] {
            assert_ne!(body_hash(&project(&sig,&changed)?.1.ast()?)?,body_hash(&ast)?);
        }
        for invalid in [source.replace("Pair(a, m)", "Pair(a, a)"),source.replace("=> a,","=> m2,"),
            source.replace("Pair(a, m)", "Pair(ref a, m)")] {
            assert!(project(&sig,&invalid).is_err());
        }
        Ok(())
    }

    #[test]
    fn nominal_fields_and_arithmetic_keep_operands_and_pins() -> Result<()> {
        let sig = json!({"parameters":[signature()["parameters"][1]],"result":"I64"});
        let pin = "c".repeat(64);
        let source = format!("{{ let old = b.base.x; b.base.mode = Constant_{pin}::Ready; return (old + 1i64) * 2i64; }}");
        let (named, body) = project(&sig,&source)?;
        let ast = body.ast()?;
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_eq!(named.project(&"a".repeat(64))?,ast);
        assert_eq!(project(&sig,&source.replace("old","prior"))?.1.ast()?,ast);
        for changed in [source.replace("Ready","Waiting"),source.replace(&pin,&"d".repeat(64)),
            source.replace("old + 1i64","old - 1i64"),source.replace("(old + 1i64)","old + 1i64")] {
            assert_ne!(body_hash(&project(&sig,&changed)?.1.ast()?)?,body_hash(&ast)?);
        }
        Ok(())
    }

    #[test]
    fn binding_order_and_borrow_mode_survive_replay() -> Result<()> {
        let sig = signature();
        let source = "{ let old = b.low; b.low = a.low; b.high = a.high; return old; }";
        let (mut named, body) = project(&sig, source)?;
        let ast = body.ast()?;
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_eq!(named.project(&"b".repeat(64))?, ast);
        assert_eq!(
            project(&sig, &source.replace("old", "prior"))?.1.ast()?,
            ast
        );
        let swapped = source.replace(
            "b.low = a.low; b.high = a.high;",
            "b.high = a.high; b.low = a.low;",
        );
        assert_ne!(
            body_hash(&ast)?,
            body_hash(&project(&sig, &swapped)?.1.ast()?)?
        );
        let mut exclusive = sig.clone();
        exclusive["parameters"][0]["type"]["borrow"] = json!("exclusive");
        assert_ne!(
            body_hash(&ast)?,
            body_hash(&project(&exclusive, source)?.1.ast()?)?
        );
        assert!(named
            .check_signature(&crate::FunctionSignature { typed: exclusive })
            .is_err());
        named.text = source.into();
        assert!(named.project(&"b".repeat(64)).is_err());
        Ok(())
    }

    #[test]
    fn qualified_exits_pin_path_snapshot_and_owner() -> Result<()> {
        let owner = json!({"struct_impl_hash":"a".repeat(64)});
        let sig = json!({"parameters":[{"name":"p","type":owner},{"name":"stop","type":"Bool"}],
            "result":{"result":[owner,"I32"]}});
        let source = "{ let old = p.left.n; p.left.n = p.right.n; if stop { return Err(7i32); } p.right.n = old; Ok(p) }";
        assert!(candidate(&sig, source));
        let mut incompatible = sig.clone();
        incompatible["result"]["result"][0] = json!("U64");
        assert!(!candidate(&incompatible, source));
        let (text, body) = project(&sig, source)?;
        let ast = body.ast()?;
        assert_eq!(text.project(&"b".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        assert_eq!(project(&sig, &source.replace("old","saved"))?.1.ast()?, ast);
        for changed in [source.replace("7i32","8i32"), source.replace("left","other")] {
            assert_ne!(body_hash(&project(&sig,&changed)?.1.ast()?)?, body_hash(&ast)?);
        }
        for invalid in [source.replace("Ok(p)","Ok(p.left)"),source.replace("Ok(p)","Ok(old)"),
            source.replace("7i32","7i64"),source.replace("if stop","if old"),
            source.replace("let old","let duplicate = p; let old")] {
            assert!(project(&sig,&invalid).is_err(), "{invalid}");
        }
        Ok(())
    }

    #[test]
    fn forged_slots_and_aggregate_aliases_fail_closed() -> Result<()> {
        let sig = signature();
        let ast = project(&sig, "{ b.low = a.low; return b.low; }")?.1.ast()?;
        for (path, replacement) in [
            ("/body/steps/0/write/slot", json!(0)),
            ("/body/steps/0/write/value", json!({"slot":2})),
            ("/body/steps/0/write/value", json!({"slot":0})),
            ("/body/returned", json!({"slot":1})),
            ("/body/parameters/0/type/struct_impl_hash", json!("stale")),
            ("/body/steps/0/write/field", json!("alias.value")),
        ] {
            let mut forged = ast.clone();
            *forged.pointer_mut(path).unwrap() = replacement;
            assert!(encode_body(&forged).is_err(), "{forged}");
        }
        Ok(())
    }
}
