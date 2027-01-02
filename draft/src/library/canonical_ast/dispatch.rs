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
pub use expr::check_open_options;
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
/// The selected provider must agree with every nominal result pattern in
/// the checked dispatcher. Write-only callers have no read patterns.
pub fn check_provider(package: &crate::Package, row: &Value, call: &PackageCall, provider: &Value) -> Result<()> {
    let body = &provider["canonical_body"];
    let (_, calls, roles) = decode_roles(&row["canonical_body"])?;
    if !calls.contains(call) { return Err(bad()); }
    let source = row["named_text"]["text"].as_str().ok_or_else(bad)?;
    let block = syn::parse_str::<Block>(source).map_err(|_| bad())?;
    let role = *roles.get(&call.qualified_interface).ok_or_else(bad)?;
    let operation = match role {
        Role::Io(operation) => Some(operation),
        Role::Open => None,
        Role::Vector(_) | Role::StreamAcquisition => return Err(bad()),
    };
    if role == Role::Open {
        check_open_options(source, body)?;
    }
    if let Some((outcome, error)) = frame::source_results(&block) {
        return file_buffer::check_implementation(package, call, provider, Some(&outcome), &error, None, operation);
    }
    let error = match role {
        Role::Io(IoOp::Stdin | IoOp::Stdout) =>
            super::file_acquisition::FileAcquisition::from_body(body)?.error_constant_hash,
        Role::Io(IoOp::WriteAll) => super::file_write_all::FileWriteAll::from_body(body)?.cause,
        Role::Open => open::Inputs::from_body(body)?.error,
        _ => return Err(bad()),
    };
    file_buffer::check_implementation(package, call, provider, None, &error, None, operation)
}

struct Checker<'a> {
    read_results: Option<(String, String)>,
    launch: bool,
    lookup: &'a Lookup<'a>,
    provider: &'a Provider<'a>,
    locals: Vec<Local>,
    next: usize,
    steps: Vec<Step>,
    direct: BTreeMap<String, ScalarReference>,
    imports: BTreeMap<String, PackageCall>,
    options: Option<[String; 3]>,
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

use super::{ByteVectorOperation as VectorOp, bootstrap_stdio_forward::Operation as IoOp};

#[derive(Clone, Copy, Eq, PartialEq)]
enum Role {
    Vector(VectorOp),
    Io(IoOp),
    StreamAcquisition,
    Open,
}

/// The source checker supplies the arity and the presence of a mutable
/// receiver. Replay obtains the same two facts from the typed postorder
/// steps. The wire checker validates the complete argument and result types.
fn classify(call: &PackageCall, no_args: bool, receiver: bool, mutable_buffer: bool) -> Result<Role> {
    if let Ok(op) = VectorOp::resolve(call) {
        return Ok(Role::Vector(op));
    }
    if no_args {
        // The prototype does not distinguish input from output. Resolve
        // the required access from the checked receiver flow before linking.
        file_buffer::check_contract(call, open::open_contract())?;
        return Ok(Role::StreamAcquisition);
    }
    if receiver && mutable_buffer {
        // The import codec authenticates the precise prefix rule once per
        // edge. Neither a nonempty contract nor a name selects the role.
        if call.required_contract_hash == open::open_contract() {
            return Err(bad());
        }
        return Ok(Role::Io(IoOp::Read));
    }
    file_buffer::check_contract(call, open::open_contract())?;
    Ok(if receiver { Role::Io(IoOp::WriteAll) } else { Role::Open })
}

/// Recover a public prototype from the caller or the detached import.
/// Legacy records omit the signature when the original prefix pin suffices.
fn reader_text<'a>(call: &PackageCall, input: frame::Acquisition<'a>) -> Result<Option<&'a str>> {
    match input {
        frame::Acquisition::Signatures(rows) => rows.get(&call.function_signature_hash)
            .and_then(|row| row["function_signature_content"].as_str())
            .map(Some).ok_or_else(bad),
        frame::Acquisition::Body(ast) => {
            let node = ast["body"]["imports"].as_array().ok_or_else(bad)?.iter()
                .find(|n| n["reference"]["qualified_interface"] == call.qualified_interface)
                .ok_or_else(bad)?;
            node.get("read_signature").map(|v| v.as_str().ok_or_else(bad)).transpose()
        }
        frame::Acquisition::Unresolved => Ok(None),
    }
}

/// Route an import after projection. Linking still checks the selected body.
pub fn uses_file(call: &PackageCall, ast: &Value) -> Result<bool> {
    Ok(import(call, frame::Acquisition::Body(ast))?.get("signature").is_none())
}

#[test]
fn dispatch_vector_under_io_namespace_keeps_its_typed_role() -> Result<()> {
    let mut call = PackageCall {
        package_slot: "transport".into(),
        qualified_interface: "transport.io.open".into(),
        required_contract_hash: open::open_contract().into(),
        function_signature_hash: crate::signature::digest(
            &super::file_acquisition::manifest(), "<T>(value: CloneSequence<T>) -> Vector<T>",
        ),
        required_interface_hash: String::new(),
    };
    call.required_interface_hash = crate::semantic_identity::interface_hash(
        &call.qualified_interface, &call.required_contract_hash, &call.function_signature_hash,
    )?;
    assert!(!uses_file(&call, &Value::Null)?);
    assert!(import(&call, frame::Acquisition::Unresolved)?.get("signature").is_some());
    call.qualified_interface = "transport.io.read".into();
    assert!(uses_file(&call, &Value::Null).is_err());
    Ok(())
}

type Roles = BTreeMap<String, Role>;

fn roles(steps: &[Step], calls: &[PackageCall]) -> Result<Roles> {
    let requirements: BTreeMap<_, _> = calls.iter()
        .map(|call| (call.qualified_interface.as_str(), call)).collect();
    let mut roles = Roles::new();
    for (index, Step(start, result, op)) in steps.iter().enumerate() {
        let Op::Import(name) = op else { continue };
        let call = requirements.get(name.as_str()).ok_or_else(bad)?;
        let role = classify(call, *start == index, matches!(result, Read | Write), *result == Read)?;
        if roles.insert(name.clone(), role).is_some_and(|prior| prior != role) {
            return Err(invalid("conflicting stream operation roles"));
        }
    }
    Ok(roles)
}

fn import(call: &PackageCall, input: frame::Acquisition<'_>) -> Result<Value> {
    if VectorOp::resolve(call).is_ok() {
        return Ok(json!({"kind":"package_call","reference":call,
            "signature":PackageCallSignature::byte_vector(call)?}));
    }
    let mut node = json!({"kind":"package_call","reference":call});
    if call.required_contract_hash == open::open_contract() {
        file_buffer::check_contract(call, open::open_contract())?;
    } else if let Some(text) = reader_text(call, input)? {
        let typed = crate::resolve_function_signature(
            &super::file_acquisition::manifest(), &call.function_signature_hash, text,
        )?.typed;
        let result = &typed["result"]["result"];
        let expected = IoOp::Read.borrowed_prototype(
            &typed, &typed["parameters"][0]["type"]["type"], None,
            result[0]["constant_hash"].as_str(), result[1]["constant_hash"].as_str(),
        )?;
        frame::check_key(call, &expected)?;
        file_buffer::check_read_contract(call, typed["parameters"][1]["name"].as_str().ok_or_else(bad)?)?;
        if call.required_contract_hash != super::file_transfer::read_prefix() {
            node["read_signature"] = json!(text);
        }
    } else {
        file_buffer::check_contract(call, super::file_transfer::read_prefix())?;
    }
    Ok(node)
}
pub fn decode(ast: &Value) -> Result<(Vec<ScalarReference>, Vec<PackageCall>)> {
    let (direct, calls, _) = decode_roles(ast)?;
    Ok((direct, calls))
}

fn decode_roles(ast: &Value) -> Result<(Vec<ScalarReference>, Vec<PackageCall>, Roles)> {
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
            || !crate::canonical_ast::byte_program::refusal::direct(
                &reference.required_contract_hash,
            )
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
        if import(&call, frame::Acquisition::Body(ast))? != *node || name != call.qualified_interface {
            return Err(bad());
        }
        calls.push(call)
    }
    let mut roles = roles(&p.steps, &calls)?;
    wire::check(&p, &mut roles)?;
    Ok((p.direct, calls, roles))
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
    input: frame::Acquisition<'_>,
) -> Result<Projection> {
    let (launch, params) = prototype(text)?;
    let mut checker = Checker {
        read_results: frame::source_results(block),
        launch,
        lookup,
        provider,
        locals: vec![],
        next: 0,
        steps: vec![],
        direct: BTreeMap::new(),
        imports: BTreeMap::new(),
        options: None,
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
    let imports: Vec<_> = checker.imports.into_values().collect();
    let roles = roles(&checker.steps, &imports)?;
    if !launch && !roles.values().any(|r| *r == Role::Io(IoOp::Read)) {
        return Err(invalid("stream command requires an input transfer"));
    }
    if checker.options.is_some() != roles.values().any(|r| *r == Role::Open) {
        return Err(invalid("dispatch requires matching open and options"));
    }
    let output = if ty == Never { code } else { quote!(Ok(#code)) };
    let output = if launch {
        quote!({let (#(#ids,)*)=(#(#names,)*); (|| -> Result<i32,LlmlangError> {#output})().unwrap_or(1)})
    } else {
        quote!({let (#(#ids,)*)=(#(#names,)*); #output})
    };
    let code = syn::parse2(output).map_err(|e| invalid(format!("stream lowering: {e}")))?;
    let direct: Vec<_> = checker.direct.into_values().collect();
    let p = Program {
        kind: KIND.into(),
        launch,
        steps: checker.steps,
        direct: direct.clone(),
        imports: imports.iter().map(|call| import(call, input)).collect::<Result<_>>()?,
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
