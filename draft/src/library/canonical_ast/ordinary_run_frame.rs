//! Typed projection of the closed, reserving Linux frame entry.

use super::{bootstrap_stdio_forward::Operation as IoOperation, DirectCall, PackageCall, AST_ENCODING_VERSION, empty_length_contract};
use crate::{invalid, Result};
use quote::format_ident;
use serde_json::{json, Value};
use syn::{parse_quote, Block, LitInt};

pub const KIND: &str = "ordinary_run_frame";
pub const SIGNATURE: &str = "() -> U8";
/// Validate a public record leaf without selecting a declaration by name.
/// Only a selected provider may supply the concrete declaration and layout.
pub(super) fn check_record(record: &Value) -> Result<()> {
    if crate::signature_bindings::structure_name(record).is_some() {
        return Ok(());
    }
    let pin = record["struct_impl_hash"].as_str()
        .filter(|_| record.as_object().is_some_and(|o| o.len() == 1))
        .ok_or_else(|| invalid("expected an exact or named structure"))?;
    crate::check_hash(pin)
}

// The launcher and buffer store exact pins as strings, while a deferred
// reference is always a typed object. Preserve the exact-body encoding.
pub(super) fn compact(record: &Value) -> &Value {
    record.get("struct_impl_hash").unwrap_or(record)
}

pub fn expanded(value: &Value) -> Value {
    match value.as_str() {
        Some(pin) => json!({"struct_impl_hash":pin}),
        None => value.clone(),
    }
}

/// A named wire row retains the call key. Resolve its result from the
/// importing package's own signature table. Logical rows already carry
/// the result and must reproduce the same prototype key independently.
#[derive(Clone, Copy)]
pub enum Acquisition<'a> {
    Signatures(&'a crate::Rows),
    Body(&'a Value),
    Unresolved,
}

/// Detached bodies lack the declaration table. Preserve the minimum information
/// needed to reconstruct the exact public signature without changing old rows.
pub(crate) struct ScopedInputs {
    pub owner: Value,
    opening: [String; 2],
    reading: [String; 2],
}

impl ScopedInputs {
    const OPEN: [&'static str; 2] = ["path", "options"];
    const READ: [&'static str; 2] = ["file", "dst"];

    pub(crate) fn retain(&self, mut ast: Value) -> Value {
        if self.opening != Self::OPEN {
            ast["body"]["open_formals"] = json!(self.opening);
        }
        retain_reader(&mut ast, &self.reading);
        ast
    }
}

pub(super) fn retain_reader(ast: &mut Value, names: &[String; 2]) {
    if *names != ScopedInputs::READ {
        ast["body"]["read_formals"] = json!(names);
    }
}

impl Acquisition<'_> {
    fn signature(rows: &crate::Rows, call: &PackageCall) -> Result<crate::FunctionSignature> {
        let hash = &call.function_signature_hash;
        let text = rows
            .get(hash)
            .and_then(|row| row["function_signature_content"].as_str())
            .ok_or_else(|| invalid("missing I/O function signature"))?;
        crate::resolve_function_signature(&super::file_acquisition::manifest(), hash, text)
    }

    /// The write_all error is part of the transfer signature, not the
    /// acquisition Result or the logical body. Check every retained prototype
    /// on input. Linking checks it again with the selected writer's body.
    pub(crate) fn check_writer(self, call: &PackageCall, owner: &Value) -> Result<()> {
        if let Self::Signatures(rows) = self {
            let signature = Self::signature(rows, call)?;
            let (receiver, transfer_error) = super::file_write_all::interface_prototype(&signature.typed)
                .filter(|(record, _)| *record == owner)
                .ok_or_else(|| invalid("write_all requires the acquired receiver and a shared slice"))?;
            crate::check_hash(transfer_error)?;
            let expected = super::bootstrap_stdio_forward::Operation::WriteAll
                .borrowed_prototype(&signature.typed, receiver, Some(transfer_error), None, None)?;
            check_key(call, &expected)?;
        }
        Ok(())
    }

    pub(crate) fn acquisition_error(self, call: &PackageCall) -> Result<String> {
        let missing = || invalid("missing scoped acquisition error");
        let error = match self {
            Self::Signatures(rows) => Self::signature(rows, call)?.typed["result"]["result"][1]
                ["constant_hash"]
                .as_str()
                .ok_or_else(missing)?
                .to_owned(),
            Self::Body(ast) => ast["body"]["error"]
                .as_str()
                .ok_or_else(missing)?
                .to_owned(),
            _ => return Err(missing()),
        };
        crate::check_hash(&error)?;
        Ok(error)
    }

    pub(crate) fn read_types(self, call: &PackageCall) -> Result<(String, String)> {
        let missing = || invalid("missing frame read result types");
        let pins = |outcome: &Value, error: &Value| -> Result<(String, String)> {
            Ok((
                outcome.as_str().ok_or_else(missing)?.to_owned(),
                error.as_str().ok_or_else(missing)?.to_owned(),
            ))
        };
        match self {
            Self::Signatures(rows) => {
                let signature = Self::signature(rows, call)?;
                let value = &signature.typed["result"]["result"];
                pins(&value[0]["constant_hash"], &value[1]["constant_hash"])
            }
            Self::Body(ast) if ast["body"]["kind"] == super::file_buffer::KIND => {
                let body = &ast["body"];
                pins(&body["action"]["outcome"], &body["error"])
            }
            Self::Body(ast) if ast["body"]["kind"] == KIND => {
                let receive = &ast["body"]["receive"];
                pins(&receive["read_outcome"], &receive["error"])
            }
            _ => Err(missing()),
        }
    }
    fn receiver(self, call: &PackageCall) -> Result<Value> {
        let missing = || invalid("unresolved acquisition signature");
        let owner = match self {
            Self::Signatures(rows) => {
                Self::signature(rows, call)?.typed["result"]["result"][0].clone()
            }
            Self::Body(ast) => {
                let body = &ast["body"];
                match body["kind"].as_str() {
                    Some(KIND) => body["file"].clone(),
                    Some(super::ordinary_launcher::KIND) => expanded(&body["receive"]["owner"]),
                    Some(super::file_buffer::KIND) => expanded(&body["file"]),
                    Some(crate::named_function_text::scoped_read::HELPER) => body["owner"].clone(),
                    _ => return Err(missing()),
                }
            }
            Self::Unresolved => return Err(missing()),
        };
        check_record(&owner)?;
        Ok(owner)
    }

    /// A standard stream is acquired without arguments.
    pub(crate) fn result(self, call: &PackageCall, error: &str) -> Result<Value> {
        let owner = self.receiver(call)?;
        check_owner(call, &owner, error)?;
        Ok(owner)
    }

    fn formals(
        self,
        call: &PackageCall,
        field: &str,
        legacy: [&str; 2],
    ) -> Result<[String; 2]> {
        let missing = || invalid("expected two distinct File parameters");
        let names = match self {
            Self::Signatures(rows) => {
                let typed = Self::signature(rows, call)?.typed;
                let name = |index: usize| typed["parameters"][index]["name"]
                    .as_str().map(str::to_owned).ok_or_else(missing);
                [name(0)?, name(1)?]
            }
            Self::Body(ast) => match ast["body"].get(field) {
                Some(value) => serde_json::from_value(value.clone())?,
                None => legacy.map(str::to_owned),
            },
            Self::Unresolved => return Err(missing()),
        };
        if names[0] == names[1] || names.iter().any(|name| super::binding_ident(name).is_none()) {
            return Err(missing());
        }
        Ok(names)
    }

    pub(super) fn reader(self, call: &PackageCall) -> Result<[String; 2]> {
        self.formals(call, "read_formals", ScopedInputs::READ)
    }

    fn open_result(
        self,
        call: &PackageCall,
        options: &str,
        error: &str,
    ) -> Result<(Value, [String; 2])> {
        let owner = self.receiver(call)?;
        let names = self.formals(call, "open_formals", ScopedInputs::OPEN)?;
        let prototype = super::file_open_active::open_prototype(
            &owner, &names[0], &names[1], options, error,
        );
        check_key(call, &prototype)?;
        Ok((owner, names))
    }

    /// Reconstruct both public signatures with one owner and error type.
    /// The reader's second formal determines the exact postcondition.
    pub(crate) fn scoped_inputs(
        self,
        acquire: &PackageCall,
        read: &PackageCall,
        options: &str,
        outcome: &str,
        error: &str,
    ) -> Result<ScopedInputs> {
        let (owner, opening) = self.open_result(acquire, options, error)?;
        let reading = self.reader(read)?;
        super::file_buffer::check_transfer(read, &owner, outcome, error, reading.each_ref().map(String::as_str))?;
        Ok(ScopedInputs { owner, opening, reading })
    }
}

pub(super) fn check_key(call: &PackageCall, prototype: &str) -> Result<()> {
    crate::resolve_function_signature(
        &super::file_acquisition::manifest(),
        &call.function_signature_hash,
        prototype,
    )?;
    Ok(())
}

pub(super) fn check_owner(call: &PackageCall, owner: &Value, error: &str) -> Result<()> {
    let prototype = super::bootstrap_stdio_forward::Operation::Stdin
        .prototype(owner, None, None, Some(error))?;
    check_key(call, &prototype)
}

pub const CAPACITY: usize = 1285;
const OPERATIONS: [IoOperation; 4] = [
    IoOperation::Stdin, IoOperation::Read, IoOperation::Stdout, IoOperation::WriteAll,
];


pub fn slot_path(slot: &str) -> Result<syn::Path> {
    crate::unified_imports::qualified_segments(slot)?;
    syn::parse_str(&slot.replace('.', "::")).map_err(|_| invalid("invalid I/O package path"))
}

/// Identify a candidate receive entry by its first match scrutinee only.
/// Projection and link selection must still replay the full ordered calls.
pub fn input_candidate(expr: &syn::Expr) -> bool {
    let syn::Expr::Match(matched) = expr else { return false };
    let syn::Expr::Call(call) = matched.expr.as_ref() else { return false };
    let syn::Expr::Path(path) = call.func.as_ref() else { return false };
    call.args.is_empty() && super::package_call::qualified_path(path).is_some()
}

/// The caller selects a version. Every linked operation must come from the
/// same verified provider publication, including its transitive import pins.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Catalog {
    version: String,
    inputs: Option<String>,
}

impl Catalog {
    pub fn selected(imports: &crate::Rows, slot: &str) -> Result<Self> {
        use crate::unified_imports::{from_rows, selected_package_version};
        let imports = from_rows(imports, false)?;
        let version = selected_package_version(&imports, slot)?.to_owned();
        Ok(Self {
            version,
            inputs: None,
        })
    }

    pub fn require(&mut self, version: &str, inputs: Option<&str>) -> Result<()> {
        let digest = inputs.ok_or_else(|| invalid("missing frame provider inputs"))?;
        crate::check_hash(digest)?;
        if version != self.version || self.inputs.as_deref().is_some_and(|prior| prior != digest) {
            return Err(invalid("inconsistent frame provider selection"));
        }
        self.inputs.get_or_insert_with(|| digest.to_owned());
        Ok(())
    }
}

/// Read the guard and reservation operands from their first uses. These
/// are candidates only. Replay of the entire lexical block checks every
/// repeated use before the package can bind the pair to typed providers.
pub fn dispatch_paths(block: &Block) -> Result<[String; 2]> {
    use syn::visit_mut::{self, VisitMut};
    #[derive(Default)]
    struct Sites {
        guard: Option<String>,
        render: Option<String>,
    }
    impl VisitMut for Sites {
        fn visit_expr_unary_mut(&mut self, unary: &mut syn::ExprUnary) {
            if self.guard.is_none() && matches!(unary.op, syn::UnOp::Not(_)) {
                self.guard = qualified_call(&unary.expr, 2);
            }
            visit_mut::visit_expr_unary_mut(self, unary)
        }
        fn visit_expr_match_mut(&mut self, branch: &mut syn::ExprMatch) {
            if self.render.is_none() {
                self.render = qualified_call(&branch.expr, 4);
            }
            visit_mut::visit_expr_match_mut(self, branch)
        }
    }
    let mut sites = Sites::default();
    sites.visit_block_mut(&mut block.clone());
    let (Some(guard), Some(render)) = (sites.guard, sites.render) else {
        return Err(invalid("missing frame dispatch operands"));
    };
    let owner = source_owner(block)?;
    if guard == render || [&guard, &render].iter().any(|path|
        path.rsplit_once('.').map(|(scope, _)| scope) != Some(owner.as_str()))
    {
        return Err(invalid("expected distinct local frame dispatch operands"));
    }
    Ok([guard, render])
}

fn qualified_call(expr: &syn::Expr, arity: usize) -> Option<String> {
    let syn::Expr::Call(call) = expr else { return None };
    if call.args.len() != arity { return None }
    let syn::Expr::Path(path) = call.func.as_ref() else { return None };
    super::package_call::qualified_path(path)
}

/// Recover a candidate namespace from the result consumers in the closed
/// frame and launcher grammars. The complete source check must still tie
/// every local call to that namespace, followed by package resolution.
/// In particular an imported File operation may share any local leaf name.
pub fn source_owner(block: &Block) -> Result<String> {
    use syn::{visit_mut::{self, VisitMut}, Expr};
    #[derive(Default)]
    struct Collect(std::collections::BTreeSet<String>);
    impl Collect {
        fn record(&mut self, expr: &Expr, arity: usize) {
            if let Some(name) = qualified_call(expr, arity) {
                if let Some((slot, _)) = name.rsplit_once('.') {
                    self.0.insert(slot.to_owned());
                }
            }
        }
    }
    impl VisitMut for Collect {
        fn visit_expr_match_mut(&mut self, branch: &mut syn::ExprMatch) {
            // The reservation consumer returns the destination or a status.
            self.record(&branch.expr, 4);
            visit_mut::visit_expr_match_mut(self, branch)
        }
        fn visit_expr_return_mut(&mut self, ret: &mut syn::ExprReturn) {
            if let Some(Expr::Cast(cast)) = ret.expr.as_deref() {
                if matches!(&*cast.ty, syn::Type::Path(ty) if ty.path.is_ident("I32")) {
                    self.record(&cast.expr, 0);
                }
            }
            visit_mut::visit_expr_return_mut(self, ret)
        }
    }
    let mut slots = Collect::default();
    slots.visit_block_mut(&mut block.clone());
    if slots.0.len() != 1 {
        return Err(invalid("expected one local dispatch namespace"));
    }
    Ok(slots.0.pop_first().unwrap())
}

pub fn dispatch(ast: &Value) -> Result<[DirectCall; 2]> {
    let body = &ast["body"];
    let sites = if body["kind"] == KIND { &body["dispatch"] } else { body };
    let calls: [DirectCall; 2] = [
        serde_json::from_value(sites["validator"]["reference"].clone())?,
        serde_json::from_value(sites["renderer"]["reference"].clone())?,
    ];
    for call in &calls {
        call.validate()?;
        if call.required_contract_hash != empty_length_contract() {
            return Err(invalid("incorrect frame dispatch contract"));
        }
    }
    if calls[0].impl_hash == calls[1].impl_hash {
        return Err(invalid("ambiguous frame dispatch providers"));
    }
    Ok(calls)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Frame {
    pub(super) reading: [String; 2],
    pub io: [PackageCall; 4],
    pub owner: Value,
    pub outcome: String,
    pub error: String,
}

impl Frame {
    pub fn resolve(io: [PackageCall; 4], acquisition: Acquisition<'_>) -> Result<Self> {
        let (outcome, error) = acquisition.read_types(&io[1])?;
        crate::check_hash(&outcome)?;
        crate::check_hash(&error)?;
        let owner = acquisition.result(&io[0], &error)?;
        acquisition.check_writer(&io[3], &owner)?;
        let reading = acquisition.reader(&io[1])?;
        let frame = Self { owner, io, outcome, error, reading };
        frame.check_io()?;
        Ok(frame)
    }

    pub fn check_provider(&self, package: &crate::Package, call: &PackageCall, provider: &Value) -> Result<()> {
        self.check_io()?;
        let index = self.io.iter().position(|operand| operand == call)
            .ok_or_else(|| invalid("I/O requirement does not belong to this frame"))?;
        super::file_buffer::check_implementation(
            package, call, provider, Some(&self.outcome), &self.error,
            Some(&self.owner), Some(OPERATIONS[index]),
        )
    }

    /// Replay the same exact requirements at projection, selection and
    /// ownership checks. Selection still checks the concrete implementations.
    pub fn check_calls(io: &[PackageCall; 4], signatures: &crate::Rows) -> Result<()> {
        Self::resolve(io.clone(), Acquisition::Signatures(signatures)).map(|_| ())
    }

    pub(super) fn check_ordered(io: &[PackageCall; 4], reading: &[String; 2]) -> Result<()> {
        Self::check_prefix(io, &reading[1])?;
        if io[0].function_signature_hash != io[2].function_signature_hash {
            return Err(invalid("different stdin and stdout acquisition signatures"));
        }
        Ok(())
    }

    /// Compare the exact ordered call keys to independent authored sites.
    /// A shared acquisition prototype cannot distinguish the descriptors.
    /// The provider check must establish each descriptor before use.
    pub(super) fn check_sites(&self, sites: &[String; 4]) -> Result<()> {
        self.check_io()?;
        if !self.io.iter().zip(sites).all(|(call, site)| call.qualified_interface == *site) {
            return Err(invalid("frame operands differ from the ordered call requirements"));
        }
        Ok(())
    }

    /// A receive-only diagnostic binds the first two operations.
    pub fn check_receive(io: &[PackageCall; 2], signatures: &crate::Rows) -> Result<()> {
        let acquisition = Acquisition::Signatures(signatures);
        let names = acquisition.reader(&io[1])?;
        Self::check_prefix(io, &names[1])?;
        let (outcome, error) = acquisition.read_types(&io[1])?;
        let owner = acquisition.result(&io[0], &error)?;
        super::file_buffer::check_transfer(
            &io[1], &owner, &outcome, &error, names.each_ref().map(String::as_str),
        )
    }

    fn check_prefix<const N: usize>(io: &[PackageCall; N], destination: &str) -> Result<()> {
        check_paths(&io[0].package_slot, io.each_ref().map(|call| call.qualified_interface.as_str()))?;
        for (call, operation) in io.iter().zip(OPERATIONS) {
            if operation == IoOperation::Read {
                super::file_buffer::check_read_contract(call, destination)?;
            } else {
                super::file_buffer::check_contract(call, operation.required())?;
            }
            if call.package_slot != io[0].package_slot {
                return Err(invalid("different ordinary frame I/O providers"));
            }
        }
        Ok(())
    }

    pub(super) fn check_io(&self) -> Result<()> {
        Self::check_ordered(&self.io, &self.reading)?;
        let [stdin, read, stdout, _] = &self.io;
        check_owner(stdin, &self.owner, &self.error)?;
        check_owner(stdout, &self.owner, &self.error)?;
        super::file_buffer::check_transfer(read, &self.owner, &self.outcome, &self.error, self.reading.each_ref().map(String::as_str))?;
        Ok(())
    }

    pub fn canonical_body(&self, dispatch: &[DirectCall; 2]) -> Result<Value> {
        self.check_io()?;
        let [stdin, read, stdout, write] = &self.io;
        let [validator, renderer] = dispatch;
        let single = super::byte_renderer_source::reserved::MAX_ADDITIONAL;
        let package_call =
            |requirement: &PackageCall| json!({"kind": "package_call", "reference": requirement});
        let mut ast = json!({"encoding_version": AST_ENCODING_VERSION, "body": {
            "kind": KIND, "parameters": [], "result": "U8",
            "file": self.owner,
            "receive": {
                "acquire": package_call(stdin), "receiver": "exclusive",
                "read": package_call(read),
                "buffer": {"element": "U8", "capacity": CAPACITY}, "cursor": "USize",
                "read_outcome": self.outcome, "error": self.error,
                "returns": {"acquire_error": 2, "full": 1, "read_error": 2},
                "eof": "shared_initialized_prefix", "interrupted": "retry",
            },
            "dispatch": {
                "validator": {"kind": "direct_call", "reference": validator},
                "renderer": {"kind": "direct_call", "reference": renderer},
                "pair_prefix": [76, 83, 67], "header": 5, "min_frame": 9,
                "wide_tag": [2, 87], "arity_index": 3, "fallback_arity": 255,
                "reserve_single": single, "reserve_pair": single * 2,
                "reservation_error": 2, "renderer_error": "forward",
                "result": "consume_allocation_into_bytes",
            },
            "send": {"acquire": package_call(stdout),
                "write": package_call(write), "receiver": "exclusive",
                "returns": {"empty": 1, "acquire_error": 2, "write_error": 2, "ok": 0}},
            "file_sinks": ["output", "input"]
        }});
        retain_reader(&mut ast, &self.reading);
        Ok(ast)
    }

    pub fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let frame = Self::resolve(
            [
                serde_json::from_value(body["receive"]["acquire"]["reference"].clone())?,
                serde_json::from_value(body["receive"]["read"]["reference"].clone())?,
                serde_json::from_value(body["send"]["acquire"]["reference"].clone())?,
                serde_json::from_value(body["send"]["write"]["reference"].clone())?,
            ],
            Acquisition::Body(ast),
        )?;
        if frame.canonical_body(&dispatch(ast)?)? != *ast {
            return Err(invalid("noncanonical typed ordinary frame"));
        }
        Ok(frame)
    }
}

/// Check every statement, including both lexical File declarations and all
/// early returns, before reconstructing the body from named text.
pub(crate) fn project(source: &str, frame: &Frame, calls: &[DirectCall; 2]) -> Result<(String, Value)> {
    let ast = frame.canonical_body(calls)?;
    let authored: Block = syn::parse_str(source).map_err(|error| invalid(error.to_string()))?;
    let sites = source_io(&authored).ok_or_else(|| invalid("missing frame operands"))?;
    frame.check_sites(&sites)?;
    let (named, _) = checked_block(
        &authored,
        frame.io.each_ref().map(|call| call.qualified_interface.as_str()),
        &frame.outcome,
        &frame.error,
    )
    .ok_or_else(|| {
        invalid("ordinary frame source differs from the exact checked receive, dispatch and send")
    })?;
    Ok((named, ast))
}

// Acquisition signatures alone cannot distinguish the two descriptors.
// Transfer roles are checked by prototype, contract and selected implementation.
pub(super) fn check_paths<const N: usize>(slot: &str, paths: [&str; N]) -> Result<()> {
    let mut seen = std::collections::BTreeSet::new();
    for path in paths {
        if !crate::unified_imports::slot_prefixes_interface(slot, path)?
            || !seen.insert(path)
        {
            return Err(invalid("invalid ordered ordinary frame I/O reference"));
        }
    }
    Ok(())
}

/// Extract the two scoped acquisition and transfer pairs from the receive
/// prefix and send tail. The local dispatch in between has its own checks.
pub fn source_io(block: &Block) -> Option<[String; 4]> {
    io_operands(&block.stmts)
}

pub(super) fn io_operands(stmts: &[syn::Stmt]) -> Option<[String; 4]> {
    let (receive, rest) = stmts.split_at_checked(6)?;
    let tail = rest.get(rest.len().checked_sub(2)?..)?;
    let [stdin, read] = crate::named_function_text::scoped_operands(receive)?;
    let [stdout, send] = crate::named_function_text::scoped_operands(tail)?;
    let paths = [stdin, read, stdout, send];
    // Only a common root can be checked before import resolution. The
    // retained references must agree on the complete (possibly nested) slot.
    let (slot, _) = paths[0].split_once('.')?;
    check_paths(slot, paths.each_ref().map(String::as_str)).ok()?;
    Some(paths)
}

/// Preserve the author's names for the record. The source obligations and
/// inverse Rust check use the same block after matching every lexical use.
pub fn checked_source(authored: &Block) -> Option<(String, Block)> {
    let io = source_io(authored)?;
    let (outcome, error) = source_results(authored)?;
    checked_block(authored, io.each_ref().map(String::as_str), &outcome, &error)
}

pub fn source_results(block: &Block) -> Option<(String, String)> {
    use syn::visit_mut::{self, VisitMut};
    #[derive(Default)]
    struct Results {
        outcome: Option<String>,
        error: Option<String>,
    }
    impl VisitMut for Results {
        fn visit_path_mut(&mut self, path: &mut syn::Path) {
            if path.segments.len() == 2 {
                let first = path.segments[0].ident.to_string();
                if let Some(pin) = first
                    .strip_prefix("Constant_")
                    .filter(|pin| crate::check_hash(pin).is_ok())
                {
                    match path.segments[1].ident.to_string().as_str() {
                        "Bytes" => self.outcome = Some(pin.into()),
                        "Interrupted" => self.error = Some(pin.into()),
                        _ => {}
                    }
                }
            }
            visit_mut::visit_path_mut(self, path);
        }
    }
    let mut results = Results::default();
    results.visit_block_mut(&mut block.clone());
    Some((results.outcome?, results.error?))
}

fn checked_block(
    authored: &Block,
    paths: [&str; 4],
    outcome: &str,
    error: &str,
) -> Option<(String, Block)> {
    let [stdin, read, stdout, send] = paths.map(slot_path);
    let (stdin, read, stdout, send) = (stdin.ok()?, read.ok()?, stdout.ok()?, send.ok()?);
    let [guard, render] = dispatch_paths(authored).ok()?.each_ref().map(|name| slot_path(name));
    let (guard, render) = (guard.ok()?, render.ok()?);
    let outcome = format_ident!("Constant_{}", outcome);
    let error = format_ident!("Constant_{}", error);
    let capacity = LitInt::new(&CAPACITY.to_string(), proc_macro2::Span::call_site());
    let amount = super::byte_renderer_source::reserved::MAX_ADDITIONAL;
    let size = |n: u64| LitInt::new(&n.to_string(), proc_macro2::Span::call_site());
    let [single, paired] = [size(amount), size(amount * 2)];
    let expected: Block = parse_quote!({
        let mut input = match #stdin() { Ok(file) => file, Err(_) => return 2, };
        let mut buffer = [0_u8; #capacity];
        let limit: USize = #capacity;
        let mut used: USize = 0;
        loop {
            match #read(&mut input, &mut buffer[used..limit]) {
                Ok(#outcome::Bytes(count)) => { used += count as USize; if used == limit { return 1; } }
                Ok(#outcome::Eof) => break,
                Err(#error::Interrupted) => continue,
                _ => return 2,
            }
        }
        let bytes = &buffer[..used];
        let no_callee = 255_u8;
        let output = if used >= 3 && bytes[0] == b'L' && bytes[1] == b'S' && bytes[2] == b'C' {
            if used < 5 { return 1; }
            let split = 5 + (bytes[3] as USize) * 256 + (bytes[4] as USize);
            if split < 14 || split > used || used - split < 9 { return 1; }
            let helper_body = &bytes[5..split];
            let caller_body = &bytes[split..];
            if helper_body[2] != b'W' || caller_body[2] != b'W' { return 1; }
            let callee_arity = helper_body[3];
            if !#guard(helper_body, no_callee)
                || !#guard(caller_body, callee_arity) { return 1; }
            let reservation: Option<Allocation<U8>> = allocation::try_values(#paired);
            let destination = match reservation { Some(owner) => owner, None => return 2 };
            let destination = match #render(helper_body, true, no_callee, destination) {
                Ok(owner) => owner, Err(error) => return error,
            };
            let destination = match #render(caller_body, false, callee_arity, destination) {
                Ok(owner) => owner, Err(error) => return error,
            };
            allocation::into_values(destination)
        } else {
            if !#guard(bytes, no_callee) { return 1; }
            let reservation: Option<Allocation<U8>> = allocation::try_values(#single);
            let destination = match reservation { Some(owner) => owner, None => return 2 };
            let destination = match #render(bytes, false, no_callee, destination) {
                Ok(owner) => owner, Err(error) => return error,
            };
            allocation::into_values(destination)
        };
        if slice::len(&output[..]) == 0 { return 1; }
        let mut stdout = match #stdout() { Ok(file) => file, Err(_) => return 2, };
        match #send(&mut stdout, &output[..]) { Ok(()) => 0, Err(_) => 2, }
    });
    let named = super::lexical::matched_text(authored, &expected)?;
    Some((named, expected))
}

#[cfg(test)]
pub(crate) fn test_requirement(
    signatures: &mut crate::Rows,
    slot: &str,
    interface: &str,
    contract: &str,
    text: String,
) -> Result<PackageCall> {
    let name = format!("{slot}.{interface}");
    let hash = crate::signature::digest(&super::file_acquisition::manifest(), &text);
    signatures.insert(
        hash.clone(),
        json!({"function_signature_hash":hash,"function_signature_content":text}),
    );
    Ok(PackageCall {
        package_slot: slot.into(),
        required_interface_hash: crate::semantic_identity::interface_hash(&name, contract, &hash)?,
        qualified_interface: name,
        function_signature_hash: hash,
        required_contract_hash: contract.into(),
    })
}

#[cfg(test)]
pub(crate) fn test_operation(
    signatures: &mut crate::Rows,
    slot: &str,
    operation: super::bootstrap_stdio_forward::Operation,
    owner: &Value,
    outcome: Option<&str>,
    error: &str,
) -> Result<PackageCall> {
    use super::bootstrap_stdio_forward::{read_prefix, Operation, stdio_contract};
    let contract = if operation == Operation::Read {
        read_prefix()
    } else {
        stdio_contract()
    };
    let text = if operation == Operation::WriteAll {
        operation.prototype(owner, Some(error), None, None)?
    } else {
        operation.prototype(owner, None, outcome, Some(error))?
    };
    test_requirement(signatures, slot, operation.fixture_interface(), contract, text)
}

#[test]
fn ordinary_run_frame_resolves_acquisition_from_local_prototype() -> Result<()> {
    let file = "ba".repeat(32);
    let error = "dc".repeat(32);
    let text = crate::function_signature_text(&json!({
        "safety":"safe", "parameters":[],
        "result":{"result":[{"struct_impl_hash":file},{"constant_hash":error}]}
    }))?;
    let mut rows = crate::Rows::new();
    let call = test_requirement(
        &mut rows,
        "stdlib",
        "io.stdin",
        super::file_open_active::stdio_contract(),
        text,
    )?;
    let hash = &call.function_signature_hash;
    assert!(Acquisition::Signatures(&crate::Rows::new())
        .result(&call, &error)
        .is_err());
    assert_eq!(
        Acquisition::Signatures(&rows).result(&call, &error)?,
        json!({"struct_impl_hash":file})
    );
    rows.get_mut(hash).unwrap()["function_signature_content"] = json!("() -> Unit");
    assert!(Acquisition::Signatures(&rows)
        .result(&call, &error)
        .is_err());
    Ok(())
}

#[test]
fn acquisition_prototypes_follow_the_operands_even_with_misleading_names() -> Result<()> {
    let file = "ba".repeat(32);
    let error = "dc".repeat(32);
    let options = "ab".repeat(32);
    let mut rows = crate::Rows::new();
    let open = test_requirement(
        &mut rows, "vendor", "io.stdin", super::file_open_active::stdio_contract(),
        super::file_open_active::signature(&file, "path", "options", &options, &error),
    )?;
    let owner = json!({"struct_impl_hash":file});
    let stream = test_requirement(
        &mut rows, "vendor", "io.open", super::file_open_active::stdio_contract(),
        super::bootstrap_stdio_forward::Operation::Stdout.prototype(&owner, None, None, Some(&error))?,
    )?;
    let selected = Acquisition::Signatures(&rows);
    assert_eq!(selected.open_result(&open, &options, &error)?.0, owner);
    assert_eq!(selected.result(&stream, &error)?, owner);
    assert!(selected.result(&open, &error).is_err());
    assert!(selected.open_result(&stream, &options, &error).is_err());
    assert!(selected.open_result(&open, &"01".repeat(32), &error).is_err());
    assert!(selected.result(&stream, &"02".repeat(32)).is_err());
    Ok(())
}

#[test]
fn ordinary_run_frame_binds_the_selected_import_and_consistent_receipts() -> Result<()> {
    use crate::unified_imports::{dependent_provider_inputs, to_rows, Import, ImportType};
    let version = "ba".repeat(32);
    let other = "ab".repeat(32);
    let imports = |v| {
        to_rows(
            &[Import {
                library: "stdlib".into(),
                kind: ImportType::NativePackage,
                version: v,
            }],
            false,
        )
    };
    assert!(Catalog::selected(&imports(None)?, "stdlib").is_err());
    let mut catalog = Catalog::selected(&imports(Some(version.clone()))?, "stdlib")?;
    let receipt = dependent_provider_inputs(&version, &json!({"syscalls:native_package":other}))?;
    let repinned =
        dependent_provider_inputs(&version, &json!({"syscalls:native_package":version}))?;
    assert!(catalog.require(&version, None).is_err());
    assert!(catalog.require(&other, Some(&receipt)).is_err());
    catalog.require(&version, Some(&receipt))?;
    assert!(catalog.require(&version, Some(&repinned)).is_err());
    catalog.require(&version, Some(&receipt))
}

#[test]
fn frame_checks_nominal_results_and_package_across_all_four_calls() -> Result<()> {
    for file in [
        json!({"struct_impl_hash":"11".repeat(32)}),
        json!({"structure_name":"devices.fabric.Stream"}),
    ] {
        replay_frame(&file)?;
    }
    Ok(())
}

#[cfg(test)]
fn replay_frame(file: &Value) -> Result<()> {
    use super::bootstrap_stdio_forward::Operation;
    let mut signatures = crate::Rows::new();
    let error = "22".repeat(32);
    let outcome = "33".repeat(32);
    let transfer = "bb".repeat(32);
    let slot = "devices.fabric";
    let mut calls = Vec::new();
    for operation in [
        Operation::Stdin,
        Operation::Read,
        Operation::Stdout,
        Operation::WriteAll,
    ] {
        let result = if operation == Operation::WriteAll {
            &transfer
        } else {
            &error
        };
        calls.push(test_operation(
            &mut signatures,
            slot,
            operation,
            file,
            Some(&outcome),
            result,
        )?);
    }
    let frame = Frame::resolve(
        calls.try_into().unwrap(),
        Acquisition::Signatures(&signatures),
    )?;
    let providers = ["11", "22"].map(|byte| DirectCall {
        impl_hash: byte.repeat(32),
        required_contract_hash: empty_length_contract().into(),
    });
    // The two acquisitions have identical signatures. Their order must
    // remain bound across projection, link selection and ownership replay.
    let mut reversed = frame.clone();
    reversed.io.swap(0, 2);
    let sites = frame.io.each_ref().map(|call| call.qualified_interface.clone());
    assert!(reversed.check_sites(&sites).is_err());
    let mut stale = frame.io.clone();
    stale[3].required_interface_hash = stale[0].required_interface_hash.clone();
    assert!(Frame::check_calls(&stale, &signatures).is_err());
    let mut weakened = frame.io.clone();
    let read = &mut weakened[1];
    read.required_contract_hash = super::file_open_active::stdio_contract().into();
    read.required_interface_hash = crate::semantic_identity::interface_hash(
        &read.qualified_interface, &read.required_contract_hash, &read.function_signature_hash,
    )?;
    assert!(Frame::check_calls(&weakened, &signatures).is_err());
    let mut ast = frame.canonical_body(&providers)?;
    assert_eq!(Frame::from_body(&ast)?, frame);
    assert_eq!(ast["body"]["file"], *file);
    assert!(ast["body"].get("read_formals").is_none());
    let mut renamed = frame.io.clone();
    let text = Operation::Read.bound_prototype(
        file, None, Some(&outcome), Some(&error), ["stream", "payload"],
    )?;
    let reader = |rows: &mut crate::Rows, rule: &str| test_requirement(
        rows, slot, "port.fill", &crate::semantic_identity::ensures_contract(rule), text.clone(),
    );
    renamed[1] = reader(&mut signatures, "read_writes_prefix(payload)")?;
    let receive = |io: &[PackageCall; 4]| [io[0].clone(), io[1].clone()];
    Frame::check_receive(&receive(&renamed), &signatures)?;
    Frame::check_calls(&renamed, &signatures)?;
    let selected = Frame::resolve(renamed.clone(), Acquisition::Signatures(&signatures))?;
    let mut detached = selected.canonical_body(&providers)?;
    assert_eq!(detached["body"]["read_formals"], json!(["stream", "payload"]));
    assert_eq!(Frame::from_body(&detached)?, selected);
    for names in [json!(["other", "payload"]), json!(["stream", "dst"]), json!(["payload", "payload"])] {
        detached["body"]["read_formals"] = names;
        assert!(Frame::from_body(&detached).is_err());
    }
    detached["body"].as_object_mut().unwrap().remove("read_formals");
    assert!(Frame::from_body(&detached).is_err());
    for stale in ["read_writes_prefix(dst)", "read_writes_prefix(stream)"] {
        renamed[1] = reader(&mut signatures, stale)?;
        assert!(Frame::check_receive(&receive(&renamed), &signatures).is_err());
        assert!(Frame::check_calls(&renamed, &signatures).is_err());
    }
    let mut stale = ast.clone();
    stale["body"]["file"] = json!({"structure_name":"devices.fabric.Other"});
    assert!(Frame::from_body(&stale).is_err());
    ast["body"]["receive"]["read_outcome"] = json!("44".repeat(32));
    assert!(Frame::from_body(&ast).is_err());
    // Individually valid prototypes still have to agree on the receiver.
    let mut changed = frame.io.clone();
    let wrong = json!({"structure_name":"devices.fabric.Other"});
    changed[1] = test_operation(
        &mut signatures,
        slot,
        Operation::Read,
        &wrong,
        Some(&outcome),
        &error,
    )?;
    assert!(Frame::resolve(changed, Acquisition::Signatures(&signatures)).is_err());
    let mut mixed = frame;
    mixed.io[1].package_slot = "other".into();
    assert!(mixed.canonical_body(&providers).is_err());
    Ok(())
}

#[test]
fn ordinary_run_frame_binds_authored_transfer_paths_to_their_exact_keys() -> Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bootstrap_rust_compiller");
    let package = crate::load(&root, crate::SUPPORTED_LANGUAGE_VERSIONS, Default::default())?;
    let row = package.tables["functions"].values()
        .find(|row| row["canonical_body"]["body"]["kind"] == KIND).unwrap();
    let ast = &row["canonical_body"];
    let direct = dispatch(ast)?;
    let original = Frame::from_body(ast)?;
    let mut frame = original.clone();
    let mut source = row["named_text"]["text"].as_str().unwrap().replace(" :: ", "::");
    for (index, member) in [(0, "validator"), (1, "input.next"), (2, "ports.run_frame"), (3, "send")] {
        let call = &mut frame.io[index];
        let name = format!("{}.{member}", call.package_slot);
        source = source.replace(&call.qualified_interface.replace('.', "::"), &name.replace('.', "::"));
        call.qualified_interface = name;
        call.required_interface_hash = crate::semantic_identity::interface_hash(
            &call.qualified_interface, &call.required_contract_hash, &call.function_signature_hash,
        )?;
    }
    let block = syn::parse_str::<Block>(&source).unwrap();
    assert_eq!(source_io(&block).unwrap(), frame.io.clone().map(|call| call.qualified_interface));
    assert!(checked_source(&block).is_some());
    let (_, projected) = project(&source, &frame, &direct)?;
    assert_eq!(Frame::from_body(&projected)?, frame);
    let mut changed = frame.clone();
    changed.reading = ["channel".into(), "block".into()];
    let mut rows = package.tables["function_signatures"].clone();
    changed.io[1] = test_requirement(
        &mut rows, &frame.io[1].package_slot, "input.next",
        &crate::semantic_identity::ensures_contract("read_writes_prefix(block)"),
        IoOperation::Read.bound_prototype(
            &frame.owner, None, Some(&frame.outcome), Some(&frame.error), ["channel", "block"],
        )?,
    )?;
    let (named, body) = crate::named_function_text::NamedFunctionText::from_ordinary_run_frame(
        &source, &package.function_signature(row)?, &changed, &direct,
    )?;
    let hash = crate::semantic_identity::body_hash(&body)?;
    for context in [Acquisition::Signatures(&rows), Acquisition::Body(&body)] {
        assert_eq!(named.project_resolved(empty_length_contract(), &hash, context)?, body);
    }
    let [guard, render] = dispatch_paths(&block)?.map(|name| name.replace('.', "::"));
    let owner = source_owner(&block)?.replace('.', "::");
    let renamed = source.replace(&guard, &format!("{owner}::admit"))
        .replace(&render, &format!("{owner}::emit_into"));
    assert_ne!(renamed, source);
    let (_, alias_body) = project(&renamed, &frame, &direct)?;
    assert_eq!(alias_body, projected);
    assert!(project(&renamed.replacen("::admit", "::different", 1), &frame, &direct).is_err());
    assert!(project(&renamed.replace("::emit_into", "::admit"), &frame, &direct).is_err());
    let mixed = source.replacen(&format!("{}::validator", source_owner(&block)?.replace('.', "::")), "foreign::validator", 1);
    assert_ne!(source, mixed);
    assert!(project(&mixed, &frame, &direct).is_err());
    assert!(project(&source, &original, &direct).is_err());
    let mut reversed = frame.clone();
    reversed.io.swap(0, 2);
    assert!(project(&source, &reversed, &direct).is_err());
    let provider = crate::load(&root.with_file_name("stdlib"), crate::SUPPORTED_LANGUAGE_VERSIONS, Default::default())?;
    for (index, other) in [(0, 2), (2, 0)] {
        let binding = provider.tables["bindings"].values().find(|binding|
            binding["interface_hash"] == original.io[index].required_interface_hash
                && binding["arch"] == "x86_64" && binding["os"] == "linux"
        ).unwrap();
        let selected = &provider.tables["functions"][binding["impl_hash"].as_str().unwrap()];
        frame.check_provider(&provider, &frame.io[index], selected)?;
        assert!(frame.check_provider(&provider, &frame.io[other], selected).is_err());
    }
    for wrong in ["other::next", "stdlib::send", "stdlib::ports::run_frame"] {
        let changed = source.replace("stdlib::input::next", wrong);
        assert_ne!(changed, source);
        assert!(checked_source(&syn::parse_str(&changed).unwrap()).is_none());
    }
    let shared = source.replacen("& mut input", "& input", 1);
    assert_ne!(shared, source);
    assert!(project(&shared, &frame, &direct).is_err());
    let mut duplicate = frame.clone();
    duplicate.io[3] = frame.io[2].clone();
    assert!(duplicate.check_io().is_err());
    let mut stale = frame;
    stale.io[1].required_interface_hash = original.io[1].required_interface_hash.clone();
    assert!(project(&source, &stale, &direct).is_err());
    Ok(())
}

#[test]
fn input_candidate_only_uses_the_acquisition_operand() {
    assert!(input_candidate(&parse_quote!(match fabric::ports::acquire() {
        Ok(file) => file, Err(_) => other::io::open(),
    })));
    assert!(!input_candidate(&parse_quote!(match fabric::io::open(path, options) {
        Ok(file) => file, Err(_) => other::io::stdin(),
    })));
    assert!(!input_candidate(&parse_quote!(match ::fabric::io::stdin() {})));
    assert!(!input_candidate(&parse_quote!(match fabric::io::stdin::<U8>() {})));
}
