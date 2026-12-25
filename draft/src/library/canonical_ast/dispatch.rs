//! Checked hosted command programs. Positions identify lexical bindings.
//! The wire form uses postorder subtrees so deeply nested control flow
//! does not increase the storage format's JSON nesting limit. Admission
//! and lowering both replay the typed projection from the named tree.
use super::{
    file_buffer, file_open_active as open, ordinary_run_frame as frame, DirectCall, PackageCall,
    PackageCallSignature, RecordCallSignature, AST_ENCODING_VERSION,
};
use crate::{invalid, named_function_text::ScalarReference, Result};
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote, ToTokens};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{Block, Expr, Ident, Lit, Pat, Stmt};

pub mod assurance;
mod calls;
mod control;
mod expr;
mod wire;

pub const KIND: &str = "checked_stream_dispatch";
const BUDGET: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
enum Ty {
    Byte,
    Small,
    Wide,
    Size,
    Status,
    Flag,
    Bytes,
    Buffer,
    Vector,
    Strings,
    Arguments,
    Options,
    File,
    Acquisition,
    Read,
    Write,
    Unit,
    Never,
}
use Ty::*;

impl Ty {
    fn number(self) -> bool {
        matches!(self, Byte | Small | Wide | Size | Status)
    }
    fn sequence(self) -> bool {
        matches!(self, Bytes | Buffer | Vector)
    }
    fn native(self) -> Result<Ident> {
        Ok(format_ident!(
            "{}",
            match self {
                Byte => "u8",
                Small => "u32",
                Wide | Size => "u64",
                Status => "i32",
                Flag => "bool",
                _ => return Err(bad()),
            }
        ))
    }
    fn parse(t: &str) -> Result<Self> {
        Ok(match t {
            "U8" => Byte,
            "U32" => Small,
            "U64" => Wide,
            "USize" => Size,
            "Bool" => Flag,
            "I32" => Status,
            "ByteSlice" => Bytes,
            "\"&mut [U8]\"" => Buffer,
            "ByteVec" | "Vec < u8 >" => Vector,
            _ => return Err(bad()),
        })
    }
    fn tag(self) -> Result<super::BodyType> {
        Ok(serde_json::from_value(json!(match self {
            Byte => "u8",
            Small => "u32",
            Wide => "u64",
            Size => "usize",
            Status => "i32",
            Flag => "bool",
            Bytes => "Sequence<U8>",
            Buffer => "MutSequence<U8>",
            Vector => "Vector<U8>",
            _ => return Err(bad()),
        }))?)
    }
    fn of(t: &super::BodyType) -> Result<Self> {
        for ty in [Byte, Small, Wide, Size, Status, Flag, Bytes, Buffer, Vector] {
            if &ty.tag()? == t {
                return Ok(ty);
            }
        }
        Err(bad())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum Op {
    Block,
    Local(usize, bool),
    Slot(usize),
    Number(u64),
    Literal(Vec<u8>),
    List(usize),
    Zeroes(usize),
    Length,
    At,
    Window(bool, bool, bool),
    Unary,
    Cast,
    Binary(String),
    Assign(usize, bool),
    Store(usize),
    Branch,
    Match,
    Arm(String),
    While,
    Loop,
    Break,
    Continue,
    Return,
    Options,
    Direct(String),
    Import(String),
    FileLoan(usize),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Step(usize, Ty, Op);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Program {
    kind: String,
    launch: bool,
    steps: Vec<Step>,
    direct: Vec<ScalarReference>,
    imports: Vec<Value>,
}
fn bad() -> crate::Error {
    invalid("invalid checked stream dispatch operation")
}
fn slot(i: usize) -> Ident {
    format_ident!("dispatch_slot_{i}")
}
fn ident(expr: &Expr) -> Result<&Ident> {
    if let Expr::Path(p) = expr {
        if p.qself.is_none() && p.attrs.is_empty() {
            return p.path.get_ident().ok_or_else(bad);
        }
    }
    Err(bad())
}

pub fn signature(text: &str) -> Result<RecordCallSignature> {
    let (params, result) = text
        .strip_prefix('(')
        .and_then(|s| s.split_once(") -> "))
        .ok_or_else(bad)?;
    let parameters = params
        .split(", ")
        .map(|s| Ty::parse(s.split_once(": ").ok_or_else(bad)?.1)?.tag())
        .collect::<Result<Vec<_>>>()?;
    Ok(RecordCallSignature {
        parameters,
        result: Ty::parse(result)?.tag()?,
    })
}
fn prototype(text: &str) -> Result<(bool, Vec<(Ident, Ty)>)> {
    let (params, result) = text
        .strip_prefix('(')
        .and_then(|s| s.split_once(") -> "))
        .ok_or_else(bad)?;
    let launch = result == "ExitStatus";
    let mut args = Vec::new();
    for p in params.split(", ") {
        let (name, t) = p.split_once(": ").ok_or_else(bad)?;
        let name = syn::parse_str::<Ident>(name).map_err(|_| bad())?;
        if args.iter().any(|(n, _)| n == &name) {
            return Err(bad());
        }
        let ty = if launch {
            Arguments
        } else if args.is_empty() {
            Size
        } else {
            Bytes
        };
        if t != match ty {
            Arguments => "LaunchArgs",
            Size => "USize",
            _ => "ByteSlice",
        } {
            return Err(bad());
        }
        args.push((name, ty));
    }
    if !(launch && args.len() == 1 || result == "I32" && args.len() == 8) {
        return Err(bad());
    }
    Ok((launch, args))
}
pub fn candidate(text: &str) -> bool {
    prototype(text).is_ok()
}
pub fn launch(ast: &Value) -> bool {
    ast["body"]["launch"] == true
}

#[derive(Clone)]
struct Local {
    name: Ident,
    ty: Ty,
    mutable: bool,
    id: usize,
    moved: bool,
    origin: Option<usize>,
}
struct Checked {
    ty: Ty,
    tokens: Tokens,
    origin: Option<usize>,
}
impl Checked {
    fn new(ty: Ty, tokens: Tokens) -> Self {
        Self {
            ty,
            tokens,
            origin: None,
        }
    }
    fn expect(self, ty: Ty) -> Result<Tokens> {
        if self.ty != ty && self.ty != Never {
            return Err(invalid(format!("expected {ty:?}, got {:?}", self.ty)));
        }
        Ok(self.tokens)
    }
}
pub type Lookup<'a> = dyn Fn(&DirectCall) -> Result<RecordCallSignature> + 'a;
pub type Provider<'a> = dyn Fn(&str) -> Result<(PackageCall, Ident)> + 'a;
struct Checker<'a> {
    launch: bool,
    lookup: &'a Lookup<'a>,
    provider: &'a Provider<'a>,
    locals: Vec<Local>,
    next: usize,
    steps: Vec<Step>,
    direct: BTreeMap<String, ScalarReference>,
    imports: BTreeMap<String, PackageCall>,
    bytes: usize,
    loops: Vec<bool>,
}
impl Checker<'_> {
    fn bind(&mut self, name: Ident, ty: Ty, mutable: bool, origin: Option<usize>) -> usize {
        let id = self.next;
        self.next += 1;
        self.locals.push(Local {
            name,
            ty,
            mutable,
            id,
            moved: false,
            origin,
        });
        id
    }
    // Shared locals keep their source alive for the enclosing lexical
    // scope. A write, move or exclusive reborrow must wait until it ends.
    fn exclusive(&self, id: usize) -> Result<()> {
        if self.locals.iter().any(|local| local.origin == Some(id)) {
            return Err(invalid("stream owner has an outstanding shared borrow"));
        }
        Ok(())
    }
    fn local(&self, e: &Expr) -> Result<Local> {
        let name = ident(e)?;
        self.locals
            .iter()
            .rev()
            .find(|l| &l.name == name)
            .filter(|l| !l.moved)
            .cloned()
            .ok_or_else(|| invalid(format!("unbound or moved dispatcher operand {name}")))
    }
    fn step(&mut self, start: usize, ty: Ty, op: Op, tokens: Tokens) -> Checked {
        self.steps.push(Step(start, ty, op));
        Checked::new(ty, tokens)
    }
    fn leaf(&mut self, ty: Ty, op: Op, code: Tokens) -> Checked {
        self.step(self.steps.len(), ty, op, code)
    }
}

fn import(call: &PackageCall) -> Result<Value> {
    call.validate()?;
    if call.package_slot != "stdlib"
        || call.required_interface_hash
            != crate::semantic_identity::interface_hash(
                &call.qualified_interface,
                &call.required_contract_hash,
                &call.function_signature_hash,
            )?
    {
        return Err(bad());
    }
    if let Some(pin) = file_buffer::provider(&call.qualified_interface) {
        let interface = match call.qualified_interface.as_str() {
            "stdlib.io.open" => "324849d1dc817b68187642b0280f3dfbc169dba43be15d95c5e1599996804410",
            "stdlib.io.stdin" => "e8bfb47b0494d2c58c54ae90de625193d03f17fd1f3d29c79f35ab186a17d6ee",
            "stdlib.io.read" => "6b0c837ec4153365f82379cde86c322649c3dfe09f0961c212a25e64cdace5c8",
            "stdlib.io.stdout" => {
                "ea116a2333f25d735a6ad66630855490f9d9b548c77e8f1df3b4f91c5093fb5f"
            }
            "stdlib.io.write_all" => {
                "4a2b6245b65d3e47af6882ceadd52f9a1b540a1e4c3e5713ade058dbf5783ccd"
            }
            _ => return Err(bad()),
        };
        if call.required_interface_hash != interface {
            return Err(bad());
        }
        return Ok(json!({"kind":"package_call","reference":call,"implementation":pin}));
    }
    Ok(
        json!({"kind":"package_call","reference":call,"signature":PackageCallSignature::byte_vector(call)?}),
    )
}
pub fn decode(ast: &Value) -> Result<(Vec<ScalarReference>, Vec<PackageCall>)> {
    let p: Program = serde_json::from_value(ast["body"].clone())?;
    if p.kind != KIND
        || ast != &json!({"encoding_version":AST_ENCODING_VERSION,"body":p})
        || !matches!(p.steps.last(), Some(Step(0, Status | Never, Op::Block)))
        || p.steps.len() > 16384
    {
        return Err(bad());
    }
    let mut direct = BTreeSet::new();
    let mut imports = BTreeSet::new();
    let mut budget = 0;
    for (i, Step(start, _, op)) in p.steps.iter().enumerate() {
        if *start > i {
            return Err(bad());
        }
        match op {
            Op::Direct(pin) => {
                direct.insert(pin.clone());
            }
            Op::Import(name) => {
                imports.insert(name.clone());
            }
            Op::Zeroes(n) => {
                if *n == 0 || *n > BUDGET - budget {
                    return Err(bad());
                }
                budget += *n;
            }
            _ => {}
        }
    }
    let mut names = direct.into_iter();
    for r in &p.direct {
        let ScalarReference::RecordDirect { reference, .. } = r else {
            return Err(bad());
        };
        reference.validate()?;
        if names.next().as_ref() != Some(&reference.impl_hash)
            || !crate::canonical_ast::byte_program::refusal::direct(&reference.required_contract_hash)
        {
            return Err(bad());
        }
    }
    if names.next().is_some() || p.imports.len() != imports.len() {
        return Err(bad());
    }
    let mut calls = Vec::new();
    for (node, name) in p.imports.iter().zip(imports) {
        let call: PackageCall = serde_json::from_value(node["reference"].clone())?;
        if import(&call)? != *node || name != call.qualified_interface {
            return Err(bad());
        }
        calls.push(call)
    }
    wire::check(&p)?;
    Ok((p.direct, calls))
}

pub struct Projection {
    pub ast: Value,
    pub code: Block,
    pub direct: Vec<ScalarReference>,
    pub imports: Vec<PackageCall>,
}
pub fn project(
    text: &str,
    block: &Block,
    lookup: &Lookup<'_>,
    provider: &Provider<'_>,
) -> Result<Projection> {
    let (launch, params) = prototype(text)?;
    let mut checker = Checker {
        launch,
        lookup,
        provider,
        locals: vec![],
        next: 0,
        steps: vec![],
        direct: BTreeMap::new(),
        imports: BTreeMap::new(),
        bytes: 0,
        loops: vec![],
    };
    let mut ids = vec![];
    let mut names = vec![];
    for (name, ty) in params {
        let id = slot(checker.bind(name.clone(), ty, false, None));
        ids.push(id);
        names.push(name);
    }
    let result = checker.block(block, Some(Status))?;
    let ty = result.ty;
    let code = result.expect(Status)?;
    let has_command = checker.direct.values().any(|reference| {
        matches!(reference, ScalarReference::RecordDirect {signature, ..} if signature.parameters.len() == 8)
    });
    if launch && !has_command {
        return Err(invalid(
            "argument dispatch requires a checked command callee",
        ));
    }
    if !launch && !checker.imports.contains_key("stdlib.io.read") {
        return Err(invalid("stream command requires an input transfer"));
    }
    let output = if ty == Never { code } else { quote!(Ok(#code)) };
    let output = if launch {
        quote!({let (#(#ids,)*)=(#(#names,)*); (|| -> Result<i32,LlmlangError> {#output})().unwrap_or(1)})
    } else {
        quote!({let (#(#ids,)*)=(#(#names,)*); #output})
    };
    let code = syn::parse2(output).map_err(|e| invalid(format!("stream lowering: {e}")))?;
    let direct: Vec<_> = checker.direct.into_values().collect();
    let imports: Vec<_> = checker.imports.into_values().collect();
    let p = Program {
        kind: KIND.into(),
        launch,
        steps: checker.steps,
        direct: direct.clone(),
        imports: imports.iter().map(import).collect::<Result<_>>()?,
    };
    let ast = json!({"encoding_version":AST_ENCODING_VERSION,"body":p});
    decode(&ast)?;
    Ok(Projection {
        ast,
        code,
        direct,
        imports,
    })
}
