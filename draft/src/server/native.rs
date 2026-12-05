//! Lower a package to a temporary Rust translation unit for Linux x86-64.

use super::{
    atomic, c_abi, host_thread, invalid, libc_io,
    native_methods, native_record,
    obligations::{CallsByCaller, ResolvedCall},
    validation, Package, Path, Result, ServerError, BUILTIN,
};
use proc_macro2::{TokenStream, TokenTree};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    path::PathBuf,
    process::Command,
};
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Expr, Item, Type,
};

pub(super) fn referenced_builtin(source: &str) -> Result<Option<String>> {
    find_builtin(source, |name| name.starts_with("builtin__"))
}

pub(super) fn uses_source_primitive(source: &str) -> bool {
    primitive_references(source).is_ok_and(|names| {
        names.iter().any(|name| {
            name.starts_with(atomic::PREFIX) || host_thread::raw_name(name) || name.starts_with(libc_io::PREFIX) || name.strip_prefix("builtin__")
                .and_then(source_operation)
                .is_some()
        })
    })
}

pub(super) fn primitive_references(source: &str) -> Result<BTreeSet<String>> {
    fn collect(tokens: TokenStream, names: &mut BTreeSet<String>) {
        for token in tokens {
            match token {
                TokenTree::Ident(identifier) => {
                    let spelling = identifier.to_string();
                    let name = spelling.strip_prefix("r#").unwrap_or(&spelling);
                    if name.starts_with("builtin__") {
                        names.insert(name.to_owned());
                    }
                }
                TokenTree::Group(group) => collect(group.stream(), names),
                _ => {}
            }
        }
    }
    let mut names = BTreeSet::new();
    collect(source.parse().map_err(validation)?, &mut names);
    Ok(names)
}

fn find_builtin(source: &str, matches: impl Fn(&str) -> bool) -> Result<Option<String>> {
    Ok(primitive_references(source)?
        .into_iter()
        .find(|name| matches(name)))
}

#[derive(Clone)]
struct Syscall {
    name: String,
    owner: String,
    implementation: String,
    number: u16,
    types: Vec<String>,
}

impl Syscall {
    fn symbol(&self) -> syn::Ident {
        format_ident!(
            "llmlang_syscall_{}__{}",
            self.name,
            self.implementation
        )
    }
}

#[derive(Clone)]
enum Call {
    Atomic(atomic::Primitive),
    HostThread(host_thread::Primitive),
    LibcIo(libc_io::Primitive),
    Syscall(Syscall),
    Operation(SourceOperation),
    Source {
        implementation: String,
        arity: usize,
        raw_abi: bool,
        slice_arguments: BTreeSet<usize>,
        suspending: bool,
    },
}

pub(super) fn source_symbol(implementation: &str) -> syn::Ident {
    format_ident!(
        "llmlang_source_{}",
        implementation
    )
}

fn native_call(name: &str, package: &Package, row: &Value) -> Result<Syscall> {
    let body = row["canonical_body"]
        .as_str()
        .ok_or_else(|| invalid("expected native syscall source"))?;
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if !identifier(name) || signature["result"] != "AbiResult" {
        return Err(invalid("unsupported native syscall signature"));
    }
    let mut names = Vec::new();
    let mut types = Vec::new();
    let params = signature["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing native parameters"))?;
    if params.len() > 6 {
        return Err(invalid("unsupported syscall arity"));
    }
    for parameter in params {
        let param = parameter["name"]
            .as_str()
            .filter(|param| identifier(param))
            .ok_or_else(|| invalid("invalid native parameter name"))?;
        let kind = parameter["type"]
            .as_str()
            .ok_or_else(|| invalid("missing native parameter type"))?;
        if names.contains(&param) {
            return Err(invalid("duplicate native parameter"));
        }
        names.push(param);
        types.push(kind.to_owned());
    }
    let args = body
        .trim()
        .strip_prefix('{')
        .and_then(|body| body.strip_suffix('}'))
        .and_then(|body| body.trim().strip_prefix("builtin::syscall("))
        .and_then(|body| body.strip_suffix(')'))
        .ok_or_else(|| invalid("expected builtin::syscall in a body-only block"))?;
    let mut args = args.split(',').map(str::trim);
    let number = args
        .next()
        .and_then(|number| number.parse().ok())
        .ok_or_else(|| invalid("invalid syscall number"))?;
    if matches!(number, 15 | 58 | 335) {
        return Err(invalid(
            "syscall requires its dedicated continuation profile",
        ));
    }
    if args.ne(names) {
        return Err(invalid(format!(
            "{name}: syscall operands disagree with signature"
        )));
    }
    Ok(Syscall {
        name: name.into(),
        // Call sites override this with the owning package of the wrapper.
        owner: String::new(),
        implementation: row["impl_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing syscall identity"))?
            .into(),
        number,
        types,
    })
}

pub(super) fn is_syscall_wrapper(package_name: &str, row: &Value) -> bool {
    // "syscalls" is the merged syscall package name; "linux.syscalls" remains
    // recognized for archived snapshots and libc test fixtures.
    matches!(package_name, "syscalls" | "linux.syscalls")
        && row["canonical_body"].as_str().is_some_and(|body| {
            body.trim()
                .strip_prefix('{')
                .is_some_and(|body| body.trim_start().starts_with("builtin::syscall("))
        })
}

pub(super) fn matches_syscall(
    package: &Package, row: &Value, name: &str, number: u16,
) -> Result<bool> {
    Ok(native_call(name, package, row)?.number == number)
}

pub(super) fn requires_platform(owner: &str, row: &Value) -> Result<bool> {
    Ok(row.get("c_import").is_some() || is_syscall_wrapper(owner, row)
        || (owner == BUILTIN
            && find_builtin(row["canonical_body"].as_str().unwrap_or_default(), |name| {
                name == "builtin__syscall" || name.starts_with(atomic::PREFIX) || host_thread::raw_name(name) || name.starts_with(libc_io::PREFIX)
            })?
            .is_some()))
}

pub(super) fn associated_structure<'a>(version: &str, owner: &str, name: &'a str) -> Option<&'a str> {
    if version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return None;
    }
    let local = name.strip_prefix(owner)?.strip_prefix('.')?;
    if owner == "stdlib" && local.starts_with("io.") {
        return None;
    }
    let (structure, operation) = local.split_once('.')?;
    if identifier(structure) && identifier(operation) {
        name.rsplit_once('.').map(|(structure, _)| structure)
    } else {
        None
    }
}

fn identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    !name.starts_with("builtin__")
        && bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub(super) type Target<'a> = (&'a str, &'a str);
pub(super) const LINUX_X86_64: Target<'static> = ("x86_64", "linux");

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub(super) struct InterfacePin {
    pub name: String,
    pub version_hash: String,
    pub interface_hash: String,
    pub required_contract_hash: String,
}

#[derive(Clone)]
pub(super) struct InterfaceBinding {
    pub associated: bool,
    pub pin: InterfacePin,
    pub version: String,
    pub implementations: BTreeMap<String, BTreeMap<String, String>>,
}

impl InterfaceBinding {
    pub fn select(
        &self, target @ (arch, os): Target<'_>, functions: &llmlang_spg::Rows,
    ) -> Result<(Target<'_>, &str)> {
        let lookup = |arch: &str, os: &str| -> Result<_> {
            let Some((arch, rows)) = self.implementations.get_key_value(arch) else { return Ok(None) };
            let Some((os, implementation)) = rows.get_key_value(os) else { return Ok(None) };
            let function = functions.get(implementation)
                .ok_or_else(|| validation("unresolved native implementation"))?;
            let scope = llmlang_spg::target_scope(function).map_err(validation)?;
            Ok(llmlang_spg::target_matches(scope, target)
                .then_some(((arch.as_str(), os.as_str()), implementation.as_str())))
        };

        if let Some(exact) = lookup(arch, os)? {
            return Ok(exact);
        }
        match (lookup(arch, "")?, lookup("", os)?) {
            (Some(_), Some(_)) => Err(ServerError::new(
                "AmbiguousBinding",
                format!(
                    "{} at version {} matches both ({arch:?}, \"\") and (\"\", {os:?})",
                    self.pin.name, self.version,
                ),
            )),
            (Some(binding), None) | (None, Some(binding)) => Ok(binding),
            (None, None) => lookup("", "")?.ok_or_else(|| {
                ServerError::new(
                    "MissingImplementation",
                    format!(
                        "{} at version {} has no binding for ({arch}, {os})",
                        self.pin.name, self.version,
                    ),
                )
            }),
        }
    }
}

fn require_function_target(row: &Value, target: Target<'_>) -> Result<()> {
    let scope = llmlang_spg::target_scope(row).map_err(validation)?;
    if !llmlang_spg::target_matches(scope, target) {
        return Err(ServerError::new("IncompatibleFunctionTarget", format!(
            "function {} declares ({:?}, {:?}) and cannot build for ({}, {})",
            row["impl_hash"].as_str().unwrap_or_default(), scope.0, scope.1, target.0, target.1,
        )));
    }
    Ok(())
}

pub(super) fn check_direct_target(callee: &Value) -> Result<()> {
    let scope = llmlang_spg::target_scope(callee).map_err(validation)?;
    // A direct callee carries no package name, so recognize syscall wrapper
    // bodies under both the current ("syscalls") and historical names.
    if scope != ("", "")
        || is_syscall_wrapper("syscalls", callee)
        || is_syscall_wrapper("linux.syscalls", callee)
        || requires_platform(super::BUILTIN, callee)?
    {
        return Err(validation("platform-dependent calls require a binding"));
    }
    Ok(())
}

pub(super) type Catalog = BTreeMap<String, InterfaceBinding>;
pub(super) type CallBindings = BTreeMap<String, std::sync::Arc<Catalog>>;

pub(super) fn call_spelling(path: &syn::Path) -> String {
    path.segments
        .iter()
        .map(|part| part.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

#[derive(Default)]
struct SourceCalls<'a> {
    names: BTreeSet<String>,
    arities: BTreeMap<String, BTreeSet<usize>>,
    resource_boundaries: BTreeMap<String, super::native_resource::Operation>,
    callable_parameters: BTreeSet<String>,
    atomic_arguments: BTreeMap<String, Vec<Vec<Option<String>>>>,
    thread_arguments: BTreeMap<String, Vec<Vec<host_thread::ArgumentShape>>>,
    direct: BTreeSet<ResolvedCall>,
    awaited_names: BTreeSet<String>,
    awaited_direct: BTreeSet<ResolvedCall>,
    closure_names: BTreeSet<String>,
    closure_direct: BTreeSet<ResolvedCall>,
    offload_names: BTreeSet<String>,
    offload_direct: BTreeSet<ResolvedCall>,
    closure_depth: usize,
    fiber_entry: bool,
    movable_fiber_entry: bool,
    fiber_entry_names: BTreeSet<String>,
    fiber_entry_direct: BTreeSet<ResolvedCall>,
    movable_fiber_entries: BTreeSet<String>,
    movable_fiber_direct_entries: BTreeSet<ResolvedCall>,
    ordinary_names: BTreeSet<String>,
    ordinary_direct: BTreeSet<ResolvedCall>,
    unsafe_depth: usize,
    safe_names: BTreeSet<String>,
    safe_direct: BTreeSet<ResolvedCall>,
    callable_kind: llmlang_spg::CallableKind,
    error: Option<ServerError>,
    language_version: &'a str,
    package: Option<&'a Package>,
    constant_package: Option<&'a Package>,
}

#[derive(Clone, Copy, Debug)]
enum Receiver {
    Value,
    Shared,
    Mutable,
    Slice,
    MutableSlice,
}

#[derive(Clone, Debug)]
pub(super) struct SourceOperation {
    target: String,
    receiver: Receiver,
    arity: usize,
    needs_std: bool,
    needs_io: bool,
    pub floating: bool,
}

fn io_source_operation(name: &str) -> Option<SourceOperation> {
    let (operation, arity) = match name {
        "file_open" => ("open", 2),
        "file_read" => ("read", 2),
        "file_write" => ("write", 2),
        "file_seek" => ("seek", 2),
        "file_close" => ("close", 1),
        _ => return None,
    };
    Some(SourceOperation {
        target: format!("llmlang_io::{operation}"),
        receiver: Receiver::Value,
        arity,
        needs_std: true,
        needs_io: true,
        floating: false,
    })
}

pub(super) fn source_operation(name: &str) -> Option<SourceOperation> {
    use Receiver::{Mutable, MutableSlice, Shared, Slice, Value};
    if let Some(operation) = io_source_operation(name) {
        return Some(operation);
    }
    let (target, receiver, arity, needs_std) = match name {
        "len" => ("<[_]>::len", Slice, 0, false),
        "is_empty" => ("<[_]>::is_empty", Slice, 0, false),
        "iter" => ("<[_]>::iter", Slice, 0, false),
        "iter_mut" => ("<[_]>::iter_mut", MutableSlice, 0, false),
        "to_vec" => ("<[_]>::to_vec", Slice, 0, true),
        "split" => ("<[u8]>::split", Slice, 1, false),
        "zip" => ("core::iter::Iterator::zip", Value, 1, false),
        "filter" => ("core::iter::Iterator::filter", Value, 1, false),
        "position" => ("core::iter::Iterator::position", Mutable, 1, false),
        "next" => ("core::iter::Iterator::next", Mutable, 0, false),
        "join" => ("llmlang_join_args", Shared, 1, true),
        "extend_from_slice" => ("Vec::extend_from_slice", Mutable, 1, true),
        "push" => ("LlmlangPush::push", Mutable, 1, true),
        "push_str" => ("String::push_str", Mutable, 1, true),
        "to_owned" => ("llmlang_owned_text", Shared, 0, true),
        "to_string" => ("llmlang_decimal", Value, 0, true),
        "is_ascii_digit" => ("u8::is_ascii_digit", Shared, 0, false),
        "unsigned_abs" => ("i64::unsigned_abs", Value, 0, false),
        "checked_add" => ("LlmlangChecked::checked_add", Shared, 1, false),
        "checked_sub" => ("LlmlangChecked::checked_sub", Shared, 1, false),
        "checked_mul" => ("LlmlangChecked::checked_mul", Shared, 1, false),
        "and_then" => ("Option::and_then", Value, 1, false),
        "ok" => ("Result::ok", Value, 0, false),
        _ => return floating_source_operation(name),
    };
    Some(SourceOperation {
        target: target.into(),
        receiver,
        arity: arity + 1,
        needs_std,
        needs_io: false,
        floating: false,
    })
}

fn f80_integer_direction(name: &str) -> Option<&str> {
    let (direction, kind) = name.strip_suffix("_f80")?.rsplit_once('_')?;
    if matches!(direction, "from" | "to" | "try_to")
        && super::scalar_source::rust_integer(kind).is_some()
    {
        Some(direction)
    } else {
        None
    }
}

pub(super) fn uses_unsafe_source(source: &str) -> bool {
    fn scan(tokens: TokenStream) -> bool {
        tokens.into_iter().any(|token| match token {
            TokenTree::Group(group) => scan(group.stream()),
            TokenTree::Ident(name) => name == "unsafe",
            _ => false,
        })
    }
    source.parse().is_ok_and(scan)
}

pub(super) fn requires_unsafe_call(version: &str, typed: &Value, row: &Value) -> bool {
    match typed["safety"].as_str() {
        Some("safe") => false,
        Some("unsafe") => true,
        _ => version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            && (typed["result"] == "AbiResult"
                || llmlang_spg::c_pointer_signature(version, typed)
                || row["canonical_body"].as_str().is_some_and(uses_unsafe_source)),
    }
}

fn c_pointer_intrinsic(name: &str) -> Option<usize> {
    match name {
        "c_null" | "c_null_mut" => Some(0),
        "c_is_null" => Some(1),
        "c_offset" => Some(2),
        _ => None,
    }
}

fn c_pointer_rust_type(version: &str, spelling: &str) -> Option<Type> {
    let (name, mutable) = llmlang_spg::c_pointer_type(version, spelling)?;
    let pointee = if name == "Void" {
        parse_quote!(core::ffi::c_void)
    } else {
        library_type(version, &json!(name), true).ok()?
    };
    Some(if mutable { parse_quote!(*mut #pointee) } else { parse_quote!(*const #pointee) })
}

fn c_function_rust_type(version: &str, spelling: &str) -> Result<Option<Type>> {
    let Some((parameters, result)) = llmlang_spg::c_function_type(version, spelling) else {
        return Ok(None);
    };
    let parameters = parameters.into_iter().map(|name| library_type(version, &json!(name), true))
        .collect::<Result<Vec<_>>>()?;
    let result = library_type(version, &json!(result), false)?;
    Ok(Some(parse_quote!(Option<unsafe extern "C" fn(#(#parameters),*) -> #result>)))
}

fn uses_method_syntax(source: &str) -> bool {
    fn scan(tokens: TokenStream) -> bool {
        let nodes: Vec<_> = tokens.into_iter().collect();
        nodes.iter().any(|token| matches!(token, TokenTree::Group(group) if scan(group.stream())))
            || nodes.windows(2).any(|pair| matches!(pair, [TokenTree::Ident(name), TokenTree::Group(arguments)]
                if (name == "bind_method" || name == "call_bound")
                    && arguments.delimiter() == proc_macro2::Delimiter::Parenthesis))
            || nodes.windows(3).enumerate().any(|(index, path)| {
                let follows_dot = index.checked_sub(1).is_some_and(|previous| {
                    matches!(&nodes[previous], TokenTree::Punct(dot) if dot.as_char() == '.')
                });
                !follows_dot && matches!(path, [TokenTree::Punct(dot), TokenTree::Ident(_), after]
                    if dot.as_char() == '.'
                        && (matches!(after, TokenTree::Group(group)
                            if group.delimiter() == proc_macro2::Delimiter::Parenthesis)
                            || matches!(after, TokenTree::Punct(colon) if colon.as_char() == ':')))
            })
    }
    source.parse().is_ok_and(scan)
}

fn prepared_body(package: &Package, row: &Value, catalog: &Catalog) -> Result<syn::Block> {
    let source = row["canonical_body"].as_str().ok_or_else(|| invalid("native implementation requires plain source"))?;
    let mut body = syn::parse_str(source).map_err(validation)?;
    if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        && uses_method_syntax(source)
    {
        let signature = package.function_signature(row).map_err(validation)?;
        let scope = llmlang_spg::target_scope(row).map_err(validation)?;
        native_methods::lower(package, catalog, scope, &signature.typed, &mut body)?;
    }
    Ok(body)
}

const REGISTER_ASM_F16C: &str = "asm_xmm_f16c";
const REGISTER_ASM_U32: &str = "asm_reg_u32";
const REGISTER_ASM_U64: &str = "asm_xmm_u64";
const REGISTER_ASM_V128: &str = "asm_xmm_v128";

fn register_asm_name(name: &str) -> bool {
    matches!(name, REGISTER_ASM_F16C | REGISTER_ASM_U32 | REGISTER_ASM_U64 | REGISTER_ASM_V128)
}

fn register_asm_vector_type(template: &str) -> Option<Type> {
    Some(match template {
        "paddb {dst}, {src}" | "paddusb {dst}, {src}" | "pshufb {dst}, {src}" => parse_quote!(Vector<u8, 16>),
        "paddw {dst}, {src}" | "paddsw {dst}, {src}" => parse_quote!(Vector<i16, 8>),
        "paddd {dst}, {src}" | "pmulld {dst}, {src}"
        | "unpcklpd {dst}, {src}" | "unpckhpd {dst}, {src}"
        | "haddpd {dst}, {src}" | "addpd {dst}, {src}" => parse_quote!(Vector<i32, 4>),
        _ => return None,
    })
}

fn uses_named_call(source: &str, spelling: fn(&str) -> bool) -> bool {
    fn scan(tokens: TokenStream, spelling: fn(&str) -> bool) -> bool {
        let tokens: Vec<_> = tokens.into_iter().collect();
        tokens.iter().any(|token| matches!(token, TokenTree::Group(group) if scan(group.stream(), spelling)))
            || tokens.windows(2).any(|pair| matches!(pair, [TokenTree::Ident(name), TokenTree::Group(args)]
                if spelling(&name.to_string()) && args.delimiter() == proc_macro2::Delimiter::Parenthesis))
    }
    source.parse().is_ok_and(|tokens| scan(tokens, spelling))
}

pub(super) fn uses_register_asm(source: &str) -> bool {
    (source.contains("asm_xmm_") || source.contains(REGISTER_ASM_U32)) && uses_named_call(source, register_asm_name)
}

pub(super) fn uses_cpu_supports(source: &str) -> bool {
    source.contains("cpu_supports") && uses_named_call(source, |name| name == "cpu_supports")
}

fn vector_conversion(name: &str) -> Option<syn::Ident> {
    let method = match name {
        "vector_from_array" => "from_array",
        "vector_to_array" => "to_array",
        _ => return None,
    };
    Some(format_ident!("{method}"))
}

fn uses_vector_conversion(source: &str) -> bool {
    source.contains("vector_") && uses_named_call(source, |name| vector_conversion(name).is_some())
}

fn cpu_feature(call: &syn::ExprCall, version: &str) -> Result<Option<syn::Ident>> {
    if !llmlang_spg::supports_simd(version) || call.args.len() != 1 {
        return Err(invalid("cpu_supports requires a SIMD edition and one feature name"));
    }
    let Some(Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(feature), .. })) = call.args.first() else {
        return Err(invalid("cpu_supports requires a literal feature name"));
    };
    let flag = match feature.value().as_str() {
        "sse2" => return Ok(None),
        "sse3" => "SSE3",
        "ssse3" => "SSSE3",
        "sse4.1" => "SSE41",
        "sse4.2" => "SSE42",
        "sse4a" => "SSE4A",
        "f16c" => "F16C",
        _ => return Err(invalid(format!("unknown CPU feature {:?}", feature.value()))),
    };
    Ok(Some(syn::Ident::new(flag, feature.span())))
}

fn register_asm_template(call: &syn::ExprCall, name: &str, version: &str) -> Result<syn::LitStr> {
    let arity = if name == REGISTER_ASM_F16C { 2 } else { 3 };
    if !llmlang_spg::supports_simd(version) || call.args.len() != arity {
        return Err(invalid(format!("{name} requires a SIMD edition, a template and {} operand(s)", arity - 1)));
    }
    let Some(Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(template), .. })) = call.args.first() else {
        return Err(invalid(format!("{name} requires a literal template")));
    };
    let template_text = template.value();
    let supported = if name == REGISTER_ASM_V128 {
        register_asm_vector_type(&template_text).is_some()
    } else if name == REGISTER_ASM_F16C {
        matches!(template_text.as_str(), "vcvtph2ps" | "vcvtps2ph" | "vcvtph2ps; sqrtss; vcvtps2ph")
    } else if name == REGISTER_ASM_U32 {
        template_text == "crc32 {dst:e}, {src:e}"
    } else {
        matches!(template_text.as_str(), "extrq {dst}, {src}" | "pxor {dst}, {src}")
    };
    if !supported {
        return Err(invalid(format!("unsupported {name} template")));
    }
    Ok(template.clone())
}

pub(super) fn uses_native_operation(source: &str, language_version: &str) -> bool {
    fn scan(tokens: TokenStream, native_interfaces: bool) -> bool {
        let nodes: Vec<_> = tokens.into_iter().collect();
        nodes.iter().any(|token| {
            matches!(token, TokenTree::Group(group) if scan(group.stream(), native_interfaces))
                || matches!(token, TokenTree::Literal(value) if value.to_string().ends_with("f80"))
                || native_interfaces && matches!(token, TokenTree::Ident(name)
                    if name == "c_invoke" || name == "CFunction" || c_pointer_intrinsic(&name.to_string()).is_some()
                        || super::native_region::intrinsic(&name.to_string())
                        || llmlang_spg::c_pointer_constructor(&name.to_string()))
        }) || nodes.windows(4).any(|path| {
            matches!(path, [TokenTree::Ident(owner), TokenTree::Punct(first),
                TokenTree::Punct(second), TokenTree::Ident(name)]
                if first.as_char() == ':' && second.as_char() == ':'
                    && ((owner == BUILTIN && (f80_integer_direction(&name.to_string()).is_some()
                            || name.to_string().starts_with("atomic_")))
                        || (owner == "libm" && name.to_string().starts_with("simd_"))))
        }) || native_interfaces && nodes.windows(5).any(|path| {
            matches!(path, [TokenTree::Ident(_), TokenTree::Punct(first),
                TokenTree::Punct(second), TokenTree::Ident(_), TokenTree::Group(arguments)]
                if first.as_char() == ':' && second.as_char() == ':'
                    && arguments.delimiter() == proc_macro2::Delimiter::Parenthesis)
        })
    }
    if llmlang_spg::supports_simd(language_version)
        && (uses_register_asm(source) || uses_cpu_supports(source) || uses_vector_conversion(source))
    {
        return true;
    }
    let native_interfaces = language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
    llmlang_spg::constant::supports(language_version)
        && llmlang_spg::constant::body_constant_pins(source).is_ok_and(|pins| !pins.is_empty())
        || native_interfaces && (uses_unsafe_source(source) || uses_method_syntax(source))
        || source.parse::<TokenStream>().is_ok_and(|tokens| scan(tokens, native_interfaces))
        || llmlang_spg::supports_simd(language_version) && uses_short_circuit(source)
}

// The checked scalar fragment does not have short-circuit operators.
fn uses_short_circuit(source: &str) -> bool {
    if !source.contains("&&") && !source.contains("||") {
        return false;
    }

    #[derive(Default)]
    struct ShortCircuit(bool);
    impl VisitMut for ShortCircuit {
        fn visit_expr_binary_mut(&mut self, expr: &mut syn::ExprBinary) {
            self.0 |= matches!(expr.op, syn::BinOp::And(_) | syn::BinOp::Or(_));
            if !self.0 {
                visit_mut::visit_expr_binary_mut(self, expr);
            }
        }
    }

    let Ok(mut body) = syn::parse_str(source) else {
        return false;
    };
    let mut visitor = ShortCircuit::default();
    visitor.visit_block_mut(&mut body);
    visitor.0
}

pub(super) fn proof_only_float_conversion(row: &Value) -> Result<bool> {
    let Some(source) = row["canonical_body"].as_str() else {
        return Ok(false);
    };
    Ok(primitive_references(source)?.iter().any(|name| {
        name.strip_prefix("builtin__")
            .and_then(f80_integer_direction) == Some("to")
    }))
}

fn floating_source_operation(name: &str) -> Option<SourceOperation> {
    let (method, suffix) = name.rsplit_once('_')?;
    if suffix == "f80" {
        if let Some(direction) = f80_integer_direction(name) {
            return Some(SourceOperation {
                target: format!("F80::{method}"),
                receiver: Receiver::Value,
                arity: 1,
                needs_std: false,
                needs_io: false,
                floating: direction != "try_to",
            });
        }
        let arity = match method {
            "copysign" => 2,
            "trunc" | "floor" | "ceil" | "round_ties_even"
            | "from_f32" | "from_f64" | "from_f16" | "from_e4m3fn" | "from_e5m2"
            | "to_f32" | "to_f64" | "to_f16" | "to_e4m3fn" | "to_e5m2" => 1,
            _ => return None,
        };
        return Some(SourceOperation {
            target: format!("F80::{method}"),
            receiver: Receiver::Value,
            arity,
            needs_std: false,
            needs_io: false,
            floating: true,
        });
    }
    let (kind, small) = match suffix {
        "f32" => ("f32", false),
        "f64" => ("f64", false),
        "f16" => ("F16", true),
        "e4m3fn" => ("F8E4M3FN", true),
        "e5m2" => ("F8E5M2", true),
        _ => return None,
    };
    match (small, method) {
        (_, "from_bits" | "to_bits" | "abs")
        | (false, "is_finite" | "is_nan")
        | (true, "from_f64" | "to_f64") => {}
        _ => return None,
    }
    Some(SourceOperation {
        target: format!("{kind}::{method}"),
        receiver: Receiver::Value,
        arity: 1,
        needs_std: false,
        needs_io: false,
        floating: true,
    })
}

fn explicit_f80_truncation(expr: &Expr) -> bool {
    match expr {
        Expr::Paren(group) => explicit_f80_truncation(&group.expr),
        Expr::Call(call) => match call.func.as_ref() {
            Expr::Path(path) => matches!(call_spelling(&path.path).as_str(), "libm::trunc_f80" | "libm::truncl"),
            _ => false,
        },
        _ => false,
    }
}

pub(super) fn direct_pin(call: &syn::ExprCall) -> Result<ResolvedCall> {
    use syn::spanned::Spanned;
    let mut args = call.args.iter();
    Ok(ResolvedCall {
        callee_impl_hash: super::scalar_source::exact_hash(
            args.next(),
            call.span(),
            "implementation",
        )?,
        required_contract_hash: super::scalar_source::exact_hash(
            args.next(),
            call.span(),
            "contract",
        )?,
        binding: None,
    })
}

impl SourceCalls<'_> {
    fn visit_fiber_entry(&mut self, argument: &mut Expr, movable: bool) {
        if let Expr::Closure(closure) = argument {
            if closure.inputs.is_empty() && closure.asyncness.is_none()
                && closure.constness.is_none() && closure.lifetimes.is_none()
                && closure.movability.is_none() && closure.attrs.is_empty()
                && matches!(closure.output, syn::ReturnType::Default)
            {
                if let Expr::Call(call) = closure.body.as_mut() {
                    if let Expr::Path(path) = call.func.as_ref() {
                        let name = call_spelling(&path.path);
                        if (name == "call" && call.args.len() == 2)
                            || (name.contains("::") && call.args.is_empty())
                        {
                            self.fiber_entry = true;
                            self.movable_fiber_entry = movable;
                            self.visit_expr_call_mut(call);
                            return;
                        }
                    }
                }
            }
        }
        self.error.get_or_insert_with(|| validation(
            "fiber entry requires a zero-argument closure calling a declared suspending provider",
        ));
    }
}

impl VisitMut for SourceCalls<'_> {
    fn visit_expr_unsafe_mut(&mut self, expr: &mut syn::ExprUnsafe) {
        if self.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || self.callable_kind != llmlang_spg::CallableKind::Synchronous
        {
            self.error.get_or_insert_with(|| validation("unsafe blocks require a synchronous callable-effects body"));
            return;
        }
        self.unsafe_depth += 1;
        visit_mut::visit_expr_unsafe_mut(self, expr);
        self.unsafe_depth -= 1;
    }

    fn visit_expr_await_mut(&mut self, expr: &mut syn::ExprAwait) {
        if self.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || self.callable_kind != llmlang_spg::CallableKind::Async
            || self.closure_depth != 0
        {
            self.error.get_or_insert_with(|| validation("await requires an async function body"));
            return;
        }
        let mut operand = expr.base.as_ref();
        while let Expr::Paren(wrapped) = operand {
            operand = &wrapped.expr;
        }
        match operand {
            Expr::Call(call) if matches!(call.func.as_ref(), Expr::Path(_)) => {
                let Expr::Path(path) = call.func.as_ref() else { unreachable!() };
                let name = call_spelling(&path.path);
                if name == "call" {
                    match direct_pin(call) {
                        Ok(pin) => { self.awaited_direct.insert(pin); }
                        Err(error) => { self.error.get_or_insert(error); }
                    }
                } else {
                    self.awaited_names.insert(name);
                }
            }
            _ => {
                self.error.get_or_insert_with(|| validation("await currently requires a direct computation call"));
            }
        }
        visit_mut::visit_expr_await_mut(self, expr);
    }

    fn visit_expr_closure_mut(&mut self, closure: &mut syn::ExprClosure) {
        if closure.asyncness.is_some() {
            self.error.get_or_insert_with(|| validation("async closures are outside this source edition"));
        }
        self.closure_depth += 1;
        visit_mut::visit_expr_closure_mut(self, closure);
        self.closure_depth -= 1;
    }

    fn visit_attribute_mut(&mut self, _: &mut syn::Attribute) {
        self.error
            .get_or_insert_with(|| invalid("attributes are unsupported in LLMLang source"));
    }

    fn visit_macro_mut(&mut self, _: &mut syn::Macro) {
        self.error
            .get_or_insert_with(|| invalid("macros are unsupported in LLMLang source"));
    }

    fn visit_item_mut(&mut self, _: &mut Item) {
        self.error
            .get_or_insert_with(|| invalid("nested items are unsupported in LLMLang source"));
    }

    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        if !matches!(
            expr,
            Expr::Array(_)
                | Expr::Assign(_)
                | Expr::Await(_)
                | Expr::Binary(_)
                | Expr::Block(_)
                | Expr::Break(_)
                | Expr::Call(_)
                | Expr::Cast(_)
                | Expr::Closure(_)
                | Expr::Continue(_)
                | Expr::Field(_)
                | Expr::ForLoop(_)
                | Expr::Group(_)
                | Expr::If(_)
                | Expr::Index(_)
                | Expr::Let(_)
                | Expr::Lit(_)
                | Expr::Loop(_)
                | Expr::Macro(_)
                | Expr::Match(_)
                | Expr::MethodCall(_)
                | Expr::Paren(_)
                | Expr::Path(_)
                | Expr::Range(_)
                | Expr::Reference(_)
                | Expr::Repeat(_)
                | Expr::Return(_)
                | Expr::Struct(_)
                | Expr::Tuple(_)
                | Expr::Unary(_)
                | Expr::Unsafe(_)
                | Expr::While(_)
        ) {
            self.error.get_or_insert_with(|| {
                invalid("expression is outside the LLMLang native source fragment")
            });
        }
        visit_mut::visit_expr_mut(self, expr);
    }

    fn visit_lit_mut(&mut self, literal: &mut syn::Lit) {
        let result = match literal {
            syn::Lit::Float(value) if value.suffix() == "f80" => {
                if llmlang_spg::float_kind(self.language_version, "F80").is_none() {
                    Err("F80 literals require LLMLang 0.5.5.0.0")
                } else {
                    super::f80_literal::encode(value.base10_digits()).map(|_| ())
                }
            }
            syn::Lit::Int(value) if matches!(value.suffix(), "ui8" | "ui16" | "ui32" | "ui64") => {
                Err("unsigned integer literals use u8, u16, u32, or u64 suffixes")
            }
            syn::Lit::Int(value) if value.suffix() == "f80" => {
                Err("F80 literals require a decimal point or an exponent")
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            self.error.get_or_insert_with(|| invalid(error));
        }
    }

    fn visit_expr_struct_mut(&mut self, record: &mut syn::ExprStruct) {
        if record.qself.is_none() {
            if let Some((package, hash)) = self.package.zip(native_record::exact_path(&record.path)) {
                if let Err(error) = native_record::order_literal(package, &hash, record) {
                    self.error.get_or_insert(error);
                }
                visit_mut::visit_expr_struct_mut(self, record);
                return;
            }
        }
        if record.qself.is_some()
            || !(record.path.is_ident("pollfd")
                || record.path.is_ident("sockaddr_in")
                || record.path.is_ident("OpenOptions")
                || record.path.is_ident("TransferError"))
        {
            self.error.get_or_insert_with(|| {
                invalid("record is outside the LLMLang native source fragment")
            });
        }
        visit_mut::visit_expr_struct_mut(self, record);
    }

    fn visit_type_mut(&mut self, kind: &mut Type) {
        if matches!(kind, Type::Path(_)) {
            let spelling = kind.to_token_stream().to_string().replace(' ', "");
            if host_thread::rust_type(self.language_version, &spelling).is_some()
                || host_thread::local_task_type(self.language_version, &spelling).is_some()
                || llmlang_spg::is_c_indirect_type(self.language_version, &spelling)
            {
                return;
            }
        }
        let supported = match kind {
            Type::Path(path) if path.qself.is_none() && path.path.leading_colon.is_none() => {
                if let Some(part) = path
                    .path
                    .segments
                    .first()
                    .filter(|_| path.path.segments.len() == 1)
                {
                    let name = part.ident.to_string();
                    match &part.arguments {
                        syn::PathArguments::None => {
                            (self.package.is_some() && llmlang_spg::structure::source_record_pin(&name).is_some())
                                || (self.constant_package.is_some() && llmlang_spg::constant::source_constant_pin(&name).is_some())
                                || llmlang_spg::float_kind(self.language_version, &name).is_some()
                                || llmlang_spg::scalar_integer_kind(&name).is_some()
                                || io_value_type(&name)
                                || matches!(
                                    name.as_str(),
                                    "Bool"
                                        | "bool"
                                        | "char"
                                        | "str"
                                        | "i8"
                                        | "i16"
                                        | "i32"
                                        | "i64"
                                        | "u8"
                                        | "u16"
                                        | "u32"
                                        | "u64"
                                        | "Usize"
                                        | "ExitStatus"
                                        | "AbiResult"
                                        | "IoResult"
                                        | "LaunchArgs"
                                        | "String"
                                        | "CString"
                                        | "pollfd"
                                        | "sockaddr"
                                        | "sockaddr_in"
                                )
                        }
                        syn::PathArguments::AngleBracketed(_)
                            if llmlang_spg::is_simd_constructor(&name) || llmlang_spg::is_atomic_constructor(&name) =>
                        {
                            let spelling = kind.to_token_stream().to_string().replace(' ', "");
                            llmlang_spg::simd_type(self.language_version, &spelling).is_some()
                                || llmlang_spg::atomic_type(self.language_version, &spelling).is_some()
                        }
                        syn::PathArguments::AngleBracketed(args) => {
                            let arity = match name.as_str() {
                                "Vec" | "Option" | "MutPtr" => 1,
                                "Result" => 2,
                                _ => 0,
                            };
                            arity != 0
                                && args.args.len() == arity
                                && args
                                    .args
                                    .iter()
                                    .all(|arg| matches!(arg, syn::GenericArgument::Type(_)))
                        }
                        _ => false,
                    }
                } else {
                    false
                }
            }
            Type::Array(_)
            | Type::Group(_)
            | Type::Infer(_)
            | Type::Paren(_)
            | Type::Reference(_)
            | Type::Slice(_)
            | Type::Tuple(_) => true,
            _ => false,
        };
        if !supported {
            self.error.get_or_insert_with(|| {
                invalid("type is outside the LLMLang native source fragment")
            });
        }
        visit_mut::visit_type_mut(self, kind);
    }

    fn visit_expr_method_call_mut(&mut self, call: &mut syn::ExprMethodCall) {
        self.error.get_or_insert_with(|| {
            invalid(format!(
                "unsupported LLMLang method {}. Use a builtin interface",
                call.method
            ))
        });
        visit_mut::visit_expr_method_call_mut(self, call);
    }

    fn visit_expr_path_mut(&mut self, path: &mut syn::ExprPath) {
        let error_variant = path.qself.is_none()
            && path.path.leading_colon.is_none()
            && matches!(
                call_spelling(&path.path).as_str(),
                "LlmlangError::ArithmeticOverflow"
                    | "LlmlangError::DivisionByZero"
                    | "LlmlangError::InvalidInput"
                    | "TaskChannelReceiveOutcomeI64::Closed"
                    | "TaskChannelReceiveOutcomeI64::TimedOut"
            );
        if (path.qself.is_some()
            || path.path.leading_colon.is_some()
            || path.path.segments.len() > 1)
            && !error_variant
            && !(path.qself.is_none() && (io_variant(&path.path)
                || self.package.and_then(|package| native_record::variant_arity(package, &path.path)) == Some(0)))
            && !(path.qself.is_none() && self.constant_package
                .and_then(|package| super::native_constant::variant_arity(package, &path.path)) == Some(0))
        {
            self.error.get_or_insert_with(|| {
                invalid(format!(
                    "qualified value path is outside LLMLang: {}",
                    call_spelling(&path.path)
                ))
            });
        }
        visit_mut::visit_expr_path_mut(self, path);
    }

    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        let fiber_entry = std::mem::take(&mut self.fiber_entry);
        let movable_fiber_entry = std::mem::take(&mut self.movable_fiber_entry);
        if let Expr::Path(path) = call.func.as_ref() {
            let name = call_spelling(&path.path);
            if let Some(direction) = name.strip_prefix("builtin::").and_then(f80_integer_direction)
            {
                if direction != "from" && !call.args.first().is_some_and(explicit_f80_truncation) {
                    self.error.get_or_insert_with(|| invalid(
                        "F80 to integer conversion requires an explicit libm::trunc_f80(value) or libm::truncl(value) argument",
                    ));
                }
            }
            if path.qself.is_some()
                || path.path.leading_colon.is_some()
                || (name != "builtin__size_of"
                    && path
                        .path
                        .segments
                        .iter()
                        .any(|part| !part.arguments.is_empty()))
            {
                self.error
                    .get_or_insert_with(|| invalid("LLMLang calls require a direct source name"));
            }
            let scoped_callbacks: &[(usize, &str)] = match name.as_str() {
                "builtin::task_local_with_i64" | "builtin::task_local_with_secondary_i64" => &[(0, "task-local")],
                "builtin::task_mutex_with_i64" => &[(1, "task mutex")],
                "builtin::task_condition_with_i64" => &[(1, "task condition")],
                "builtin::task_condition_wait_while_i64" => &[(1, "task condition predicate"), (2, "task condition consumer")],
                _ => &[],
            };
            for &(index, operation) in scoped_callbacks {
                if let Err(error) = host_thread::check_scoped_i64_callback(call.args.iter_mut().nth(index), operation) {
                    self.error.get_or_insert(error);
                }
            }
            let is_offload = matches!(name.as_str(), "builtin::task_offload_i64" | "builtin::task_offload_libc_i64");
            if self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                && super::native_region::intrinsic(&name)
            {
                if let Err(error) = super::native_region::lower(
                    self.package.expect("package native source"), &name, call,
                ) {
                    self.error.get_or_insert(error);
                }
                visit_mut::visit_expr_call_mut(self, call);
                return;
            }
            if self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                && matches!(name.as_str(), "bind_method" | "call_bound")
            {
                for attr in &mut call.attrs {
                    self.visit_attribute_mut(attr);
                }
                for (index, argument) in call.args.iter_mut().enumerate() {
                    // A callable value must be safe to invoke after it leaves
                    // the lexical context in which it was bound.
                    if name == "bind_method" && index == 1 {
                        let outer_depth = std::mem::take(&mut self.unsafe_depth);
                        self.visit_expr_mut(argument);
                        self.unsafe_depth = outer_depth;
                    } else {
                        self.visit_expr_mut(argument);
                    }
                }
                return;
            }
            if let Some(operation) = super::native_resource::Operation::from_name(&name) {
                use super::native_resource::{self, Operation};
                let Some(package) = self.package else {
                    self.error.get_or_insert_with(|| validation("resource contracts require the callable-effects edition"));
                    return;
                };
                if let Err(error) = operation.validate(call) {
                    self.error.get_or_insert(error);
                    return;
                }
                for attribute in &mut call.attrs {
                    self.visit_attribute_mut(attribute);
                }
                match operation {
                    Operation::Acquire => {
                        let Expr::Struct(record) = &mut call.args[0] else { unreachable!() };
                        if let Err(error) = native_resource::acquire_record(package, record) {
                            self.error.get_or_insert(error);
                            return;
                        }
                        visit_mut::visit_expr_struct_mut(self, record);
                        self.resource_boundaries.insert("linux::syscalls::openat".into(), operation);
                        self.resource_boundaries.insert("syscalls::openat".into(), operation);
                        self.visit_expr_mut(&mut call.args[1]);
                    }
                    Operation::Get => self.visit_expr_mut(&mut call.args[0]),
                    Operation::Release => {
                        self.resource_boundaries.insert("linux::syscalls::close".into(), operation);
                        self.resource_boundaries.insert("syscalls::close".into(), operation);
                        for argument in &mut call.args {
                            self.visit_expr_mut(argument);
                        }
                    }
                }
                return;
            }
            if name == "call" {
                match direct_pin(call) {
                    Ok(pin) => {
                        if self.closure_depth != 0 {
                            self.closure_direct.insert(pin.clone());
                        }
                        if self.unsafe_depth == 0 {
                            self.safe_direct.insert(pin.clone());
                        }
                        if fiber_entry {
                            self.fiber_entry_direct.insert(pin.clone());
                            if movable_fiber_entry {
                                self.movable_fiber_direct_entries.insert(pin.clone());
                            }
                        } else {
                            self.ordinary_direct.insert(pin.clone());
                        }
                        self.direct.insert(pin);
                    }
                    Err(error) => {
                        self.error.get_or_insert(error);
                    }
                }
            } else if vector_conversion(&name).is_some() {
                if !llmlang_spg::supports_simd(self.language_version) || call.args.len() != 1 {
                    self.error.get_or_insert_with(|| invalid(format!("{name} requires a SIMD edition and one operand")));
                }
            } else if name == "cpu_supports" {
                if let Err(error) = cpu_feature(call, self.language_version) {
                    self.error.get_or_insert(error);
                }
            } else if register_asm_name(&name) {
                if let Err(error) = register_asm_template(call, &name, self.language_version) {
                    self.error.get_or_insert(error);
                }
            } else if name == "c_invoke" && self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
                if call.args.is_empty() {
                    self.error.get_or_insert_with(|| invalid("c_invoke requires a function pointer"));
                } else if self.unsafe_depth == 0 {
                    self.error.get_or_insert_with(|| validation("C function pointer calls require an unsafe block"));
                }
            } else if let Some(arity) = c_pointer_intrinsic(&name)
                .filter(|_| self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION)
            {
                if call.args.len() != arity {
                    self.error.get_or_insert_with(|| invalid(format!("invalid C pointer intrinsic {name}")));
                } else if name == "c_offset" && self.unsafe_depth == 0 {
                    self.error.get_or_insert_with(|| validation("C pointer offset requires an unsafe block"));
                }
            } else if let Some(arity) = self.package.and_then(|package| native_record::variant_arity(package, &path.path))
                .or_else(|| self.constant_package.and_then(|package| super::native_constant::variant_arity(package, &path.path)))
            {
                if arity == 0 || call.args.len() != arity {
                    self.error.get_or_insert_with(|| invalid(format!("wrong enum constructor arity for {name}")));
                }
            } else if matches!(name.as_str(), "Some" | "Ok" | "Err")
                || io_constructor(&name)
                || self.callable_parameters.contains(&name)
            {
                if call.args.len() != 1 {
                    self.error
                        .get_or_insert_with(|| invalid(format!("{name} requires one argument")));
                }
            } else {
                if self.closure_depth != 0 {
                    self.closure_names.insert(name.clone());
                }
                self.arities
                    .entry(name.clone())
                    .or_default()
                    .insert(call.args.len());
                if name.starts_with("builtin::atomic_") {
                    self.atomic_arguments.entry(name.clone()).or_default().push(atomic::argument_names(&call.args));
                }
                if name.strip_prefix("builtin::").is_some_and(host_thread::interface_name) {
                    self.thread_arguments.entry(name.clone()).or_default().push(host_thread::argument_shapes(&call.args));
                }
                if self.unsafe_depth == 0 {
                    self.safe_names.insert(name.clone());
                }
                if fiber_entry {
                    self.fiber_entry_names.insert(name.clone());
                    if movable_fiber_entry {
                        self.movable_fiber_entries.insert(name.clone());
                    }
                } else {
                    self.ordinary_names.insert(name.clone());
                }
                self.names.insert(name.clone());
            }
            // The callee path itself is checked by the binding resolver.
            for attr in &mut call.attrs {
                self.visit_attribute_mut(attr);
            }
            if let Expr::Path(path) = call.func.as_mut() {
                visit_mut::visit_expr_path_mut(self, path);
            }
            if is_offload {
                let entry = call.args.first().and_then(|argument| {
                    let Expr::Closure(closure) = argument else { return None };
                    if closure.capture.is_none() || closure.asyncness.is_some() || !closure.inputs.is_empty() {
                        return None;
                    }
                    let Expr::Call(entry) = closure.body.as_ref() else { return None };
                    let Expr::Path(path) = entry.func.as_ref() else { return None };
                    if !entry.args.iter().all(|arg| match arg {
                        Expr::Lit(_) => true,
                        Expr::Path(path) => path.qself.is_none() && path.path.get_ident().is_some(),
                        _ => false,
                    }) {
                        return None;
                    }
                    Some((entry, call_spelling(&path.path)))
                });
                match entry {
                    Some((entry, name)) if name == "call" => match direct_pin(entry) {
                        Ok(pin) => { self.offload_direct.insert(pin); }
                        Err(error) => { self.error.get_or_insert(error); }
                    },
                    Some((_, name))
                        if !name.starts_with("builtin::")
                            && !name.starts_with("builtin__")
                            && !self.callable_parameters.contains(&name) =>
                    {
                        self.offload_names.insert(name);
                    }
                    _ => {
                        self.error.get_or_insert_with(|| validation(
                            "task offload requires a zero-argument move closure making one direct call",
                        ));
                    }
                }
            }
            for (index, argument) in call.args.iter_mut().enumerate() {
                let movable_entry = index == 0 && matches!(name.as_str(),
                    "builtin::task_run_movable_fiber_i64" | "builtin::task_run_cancellable_movable_fiber_pair_i64");
                if (movable_entry || matches!((name.as_str(), index), ("builtin::task_run_fiber_pair_i64", 0)
                    | ("builtin::task_run_cancellable_fiber_pair_i64", 1))
                    )
                    && self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                {
                    self.visit_fiber_entry(argument, movable_entry);
                } else {
                    self.visit_expr_mut(argument);
                }
            }
            return;
        }
        self.error
            .get_or_insert_with(|| invalid("LLMLang calls require a direct source name"));
        visit_mut::visit_expr_call_mut(self, call);
    }
}

fn io_value_type(name: &str) -> bool {
    matches!(
        name,
        "File" | "Path" | "FileAccess" | "FileCreation" | "IoError" | "OpenOptions"
            | "ReadOutcome" | "SeekFrom" | "TransferError"
    )
}

fn io_result_type(name: &str) -> Option<(&str, &str)> {
    let (value, error) = name
        .strip_prefix("Result<")?
        .strip_suffix('>')?
        .split_once(',')?;
    matches!(error, "IoError" | "TransferError").then_some((value, error))
}

fn io_signature_type(name: &str) -> bool {
    io_value_type(name) || matches!(name, "&Path" | "&mut File") || io_result_type(name).is_some()
}

fn contains_io_signature_type(kind: &Value) -> bool {
    kind.as_str().is_some_and(io_signature_type)
        || kind.get("result").and_then(Value::as_array)
            .is_some_and(|arguments| arguments.iter().any(contains_io_signature_type))
}

fn io_constructor(name: &str) -> bool {
    matches!(
        name,
        "SeekFrom::Start" | "SeekFrom::Current" | "SeekFrom::End" | "ReadOutcome::Bytes"
    )
}

fn io_variant(path: &syn::Path) -> bool {
    path.leading_colon.is_none()
        && path.segments.iter().all(|part| part.arguments.is_empty())
        && matches!(
            call_spelling(path).as_str(),
            "FileAccess::ReadOnly" | "FileAccess::WriteOnly" | "FileAccess::ReadWrite"
                | "FileCreation::OpenExisting" | "FileCreation::OpenOrCreate" | "FileCreation::CreateNew"
                | "ReadOutcome::Eof" | "ReadOutcome::EmptyRequest"
                | "IoError::InvalidInput" | "IoError::InvalidAccess" | "IoError::NotFound"
                | "IoError::AlreadyExists" | "IoError::PermissionDenied" | "IoError::NotRegularFile"
                | "IoError::Interrupted" | "IoError::UnexpectedEof" | "IoError::WriteZero"
                | "IoError::StorageFull" | "IoError::Unsupported" | "IoError::Other"
        )
}

// Keep the hosted ABI signatures exact at the registered builtin boundary.
pub(super) fn validate_io_primitive(package: &Package, row: &Value, operation: &str) -> Result<()> {
    let (signature, arguments) = match operation {
        "file_open" => (
            r#"(path: "&Path", options: OpenOptions) -> Result<File,IoError>"#,
            "path, options",
        ),
        "file_read" => (
            r#"(file: "&mut File", dst: "&mut [U8]") -> Result<ReadOutcome,IoError>"#,
            "file, dst",
        ),
        "file_write" => (
            r#"(file: "&mut File", src: "&[U8]") -> Result<U64,IoError>"#,
            "file, src",
        ),
        "file_seek" => (
            r#"(file: "&mut File", from: SeekFrom) -> Result<U64,IoError>"#,
            "file, from",
        ),
        "file_close" => ("(file: File) -> Result<Unit,IoError>", "file"),
        _ => return Ok(()),
    };
    let source = format!("{{ builtin__{operation}({arguments}) }}");
    let typed = package.function_signature(row).map_err(validation)?.typed;
    if row["canonical_body"] != source
        || llmlang_spg::target_scope(row).map_err(validation)? != LINUX_X86_64
        || llmlang_spg::function_signature_text(&typed).map_err(validation)? != signature
    {
        return Err(validation(
            "hosted I/O builtin requires its exact wrapper and Linux x86-64 scope",
        ));
    }
    Ok(())
}

fn check_movable_body(signature: &Value, body: &mut syn::Block) -> Result<()> {
    fn scalar(kind: &Value) -> bool {
        matches!(kind.as_str(), Some("Bool" | "Unit"))
            || kind.as_str().and_then(llmlang_spg::scalar_integer_kind).is_some()
    }

    let parameters = signature["parameters"].as_array().expect("decoded parameters");
    if signature.get("type_parameters").is_some() || signature["safety"] == "unsafe"
        || !scalar(&signature["result"]) || parameters.iter().any(|param| !scalar(&param["type"]))
    {
        return Err(validation("movable fiber frames require scalar parameters and results"));
    }

    fn bare_local(expr: &Expr) -> Option<&syn::Ident> {
        match expr {
            Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() => path.path.get_ident(),
            _ => None,
        }
    }

    fn dereferences_local(expr: &Expr, name: &syn::Ident) -> bool {
        matches!(expr, Expr::Unary(read)
            if matches!(read.op, syn::UnOp::Deref(_)) && read.attrs.is_empty()
                && bare_local(&read.expr) == Some(name))
    }

    fn scoped_scalar_access(block: &syn::ExprBlock) -> bool {
        let [syn::Stmt::Local(local), rest @ ..] = block.block.stmts.as_slice() else {
            return false;
        };
        let (syn::Pat::Ident(binding), Some(init)) = (&local.pat, &local.init) else {
            return false;
        };
        let Expr::Reference(borrow) = init.expr.as_ref() else {
            return false;
        };
        if !block.attrs.is_empty() || block.label.is_some() || !local.attrs.is_empty()
            || init.diverge.is_some() || !binding.attrs.is_empty() || binding.by_ref.is_some()
            || binding.mutability.is_some() || binding.subpat.is_some()
            || !borrow.attrs.is_empty() || bare_local(&borrow.expr).is_none()
        {
            return false;
        }
        let name = &binding.ident;
        match (borrow.mutability.is_some(), rest) {
            (false, [syn::Stmt::Expr(read, None)]) => dereferences_local(read, name),
            (true, [syn::Stmt::Expr(Expr::Assign(write), Some(_)), syn::Stmt::Expr(read, None)]) => {
                let scalar_value = match write.right.as_ref() {
                    Expr::Lit(literal) => literal.attrs.is_empty()
                        && matches!(literal.lit, syn::Lit::Int(_) | syn::Lit::Bool(_)),
                    other => bare_local(other).is_some_and(|local| local != name),
                };
                write.attrs.is_empty() && dereferences_local(&write.left, name)
                    && scalar_value && dereferences_local(read, name)
            }
            _ => false,
        }
    }

    struct Scalars {
        valid: bool,
        seen_potential_park: bool,
    }

    impl VisitMut for Scalars {
        fn visit_expr_mut(&mut self, expr: &mut Expr) {
            match expr {
                // The reference is created and consumed inside a call-free
                // block. Only its scalar value can leave the block.
                Expr::Block(block) if !self.seen_potential_park && scoped_scalar_access(block) => return,
                Expr::Call(call) => {
                    let Expr::Path(path) = call.func.as_ref() else { self.valid = false; return };
                    let exact = path.path.is_ident("call");
                    if path.qself.is_some() || !exact && path.path.segments.len() == 1 {
                        self.valid = false;
                        return;
                    }
                    // The exact hosted wrapper is checked during binding. It
                    // either returns from the frame or continues without a park.
                    let cancel_exit = path.path.leading_colon.is_none()
                        && call.args.is_empty()
                        && path.path.segments.iter().all(|part| part.arguments.is_none())
                        && call_spelling(&path.path) == "builtin::task_fiber_cancel_current";
                    self.seen_potential_park |= !cancel_exit;
                    for argument in call.args.iter_mut().skip(if exact { 2 } else { 0 }) {
                        self.visit_expr_mut(argument);
                    }
                    return;
                }
                Expr::Lit(literal) if matches!(literal.lit, syn::Lit::Int(_) | syn::Lit::Bool(_)) => {}
                Expr::Path(path) if path.qself.is_none() && path.path.get_ident().is_some() => {}
                Expr::Tuple(tuple) if tuple.elems.is_empty() => {}
                Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Neg(_) | syn::UnOp::Not(_)) => {}
                Expr::Binary(_) | Expr::Block(_) | Expr::Group(_) | Expr::If(_) | Expr::Paren(_)
                | Expr::Return(_) => {}
                _ => { self.valid = false; return; }
            }
            visit_mut::visit_expr_mut(self, expr);
        }

        fn visit_pat_mut(&mut self, pattern: &mut syn::Pat) {
            self.valid &= matches!(pattern, syn::Pat::Wild(_)) || matches!(pattern, syn::Pat::Ident(binding)
                if binding.by_ref.is_none() && binding.subpat.is_none());
        }
    }

    let mut scalars = Scalars { valid: true, seen_potential_park: false };
    scalars.visit_block_mut(body);
    if !scalars.valid {
        return Err(validation("movable fiber frames require scalar locals and direct calls"));
    }
    Ok(())
}

fn source_calls<'a>(owner: &str, package: &'a Package, row: &Value, catalog: &Catalog) -> Result<SourceCalls<'a>> {
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| invalid("native implementation requires plain source"))?;
    let signature = package.function_signature(row).map_err(validation)?;
    let mut calls = SourceCalls {
        callable_parameters: callable_parameters(&signature.typed),
        language_version: &package.manifest.language_version,
        package: (package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION).then_some(package),
        constant_package: llmlang_spg::constant::supports(&package.manifest.language_version).then_some(package),
        callable_kind: signature.callable_kind(),
        ..SourceCalls::default()
    };
    if is_syscall_wrapper(owner, row) {
        // Some ABI operand names are reserved Rust words.
        calls.names.insert("builtin::syscall".into());
        if source.trim() == "{\n    builtin::syscall(15); builtin::trap()\n}" {
            calls.names.insert("builtin::trap".into());
        }
    } else {
        let mut body = prepared_body(package, row, catalog)?;
        super::native_region::check_provider(package, &signature.typed, &body)?;
        if calls.package.is_some() && source.contains("region_admit") {
            super::native_region::check_local_fields(&mut body)?;
        }
        if signature.is_movable_fiber()
            && !host_thread::primitive(package, row, LINUX_X86_64)?
                .is_some_and(|primitive| matches!(primitive.name,
                    "task_fiber_switch_worker" | "task_fiber_return_worker"))
        {
            check_movable_body(&signature.typed, &mut body)?;
        }
        calls.visit_block_mut(&mut body);
    }
    if let Some(error) = calls.error.take() {
        return Err(error);
    }
    Ok(calls)
}

fn check_callable_use(
    caller: llmlang_spg::CallableKind, callee: llmlang_spg::CallableKind,
    awaited: bool, in_closure: bool, fiber_entry: bool, ordinary: bool,
) -> Result<()> {
    use llmlang_spg::CallableKind::{Async, Suspending};
    if awaited && callee != Async {
        return Err(validation("await requires an async computation"));
    }
    if fiber_entry && callee != Suspending {
        return Err(validation("fiber entry requires a declared suspending provider"));
    }
    if callee == Suspending && (!fiber_entry || ordinary) && (caller != Suspending || in_closure) {
        return Err(validation("stackful suspension requires a declared suspending caller"));
    }
    Ok(())
}

fn check_fiber_entry_signature(signature: &llmlang_spg::FunctionSignature) -> Result<()> {
    let typed = &signature.typed;
    if typed["result"] != "I64"
        || !typed["parameters"].as_array().is_some_and(Vec::is_empty)
        || typed.get("type_parameters").is_some()
    {
        return Err(validation("fiber entry requires a provider with signature () -> I64 effects(suspends)"));
    }
    Ok(())
}

fn check_offload_target(signature: &llmlang_spg::FunctionSignature) -> Result<()> {
    let scalar_parameters = signature.typed["parameters"].as_array().is_some_and(|parameters| {
        parameters.iter().all(|parameter| parameter["type"].as_str().is_some_and(|kind| {
            matches!(kind, "Bool" | "Usize") || llmlang_spg::scalar_integer_kind(kind).is_some()
        }))
    });
    if signature.callable_kind() == llmlang_spg::CallableKind::Synchronous
        && signature.typed.get("type_parameters").is_none()
        && signature.typed["result"] == "I64"
        && scalar_parameters
    {
        return Ok(());
    }
    Err(validation("task offload requires a concrete synchronous provider returning I64 and taking only scalar arguments"))
}

fn is_direct_safe_i64_identity(callee: &Value, signature: &llmlang_spg::FunctionSignature) -> bool {
    let typed = &signature.typed;
    if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || typed.get("type_parameters").is_some()
        || typed["safety"] != "safe"
        || typed["result"] != "I64"
        || callee.get("c_import").is_some()
    {
        return false;
    }
    let Some([parameter]) = typed["parameters"].as_array().map(Vec::as_slice) else {
        return false;
    };
    let Some(name) = parameter["name"].as_str() else { return false };
    if parameter["type"] != "I64" {
        return false;
    }
    let Some(body) = callee["canonical_body"].as_str()
        .and_then(|source| syn::parse_str::<syn::Block>(source).ok()) else {
        return false;
    };
    let [syn::Stmt::Expr(Expr::Return(returned), Some(_))] = body.stmts.as_slice() else {
        return false;
    };
    returned.attrs.is_empty()
        && matches!(returned.expr.as_deref(), Some(Expr::Path(path))
            if path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident(name))
}

pub(super) fn interface_call<'a>(name: &str, catalog: &'a Catalog) -> Result<&'a InterfaceBinding> {
    let mut matches = catalog.values().filter(|binding| {
        let (namespace, symbol) = binding.pin.name.rsplit_once('.').unwrap();
        name == binding.pin.name.replace('.', "::")
            || (!binding.associated && !matches!(namespace, BUILTIN | "stdlib.io") && name == symbol)
    });
    let binding = matches.next().ok_or_else(|| {
        invalid(format!("call is outside the native profile or has no interface: {name}"))
    })?;
    if matches.next().is_some() {
        return Err(invalid(format!("ambiguous native interface call {name}")));
    }
    Ok(binding)
}

fn interface_calls(
    names: BTreeSet<String>, catalog: &Catalog,
) -> Result<BTreeMap<String, &InterfaceBinding>> {
    names.into_iter()
        .filter(|name| !name.starts_with("builtin__"))
        .map(|name| Ok((name.clone(), interface_call(&name, catalog)?)))
        .collect()
}

pub(super) fn implementation_identity(
    owner: &str,
    package: &Package,
    row: &Value,
    catalog: &Catalog,
) -> Result<String> {
    implementation_identity_for_body(owner, package, row, catalog, &row["canonical_body"])
}

pub(super) fn implementation_identity_for_body(
    owner: &str,
    package: &Package,
    row: &Value,
    catalog: &Catalog,
    body: &Value,
) -> Result<String> {
    let calls = interface_calls(source_calls(owner, package, row, catalog)?.names, catalog)?;
    let mut material = json!({
        "typed_signature": package.function_signature(row).map_err(validation)?.typed,
        "canonical_body": body,
        "provided_contract_hash": row["provided_contract_hash"],
        "interface_calls": calls.iter().map(|(name, binding)| (name, &binding.pin)).collect::<BTreeMap<_, _>>(),
    });
    let (arch, os) = llmlang_spg::target_scope(row).map_err(validation)?;
    if !arch.is_empty() || !os.is_empty() {
        material["arch"] = json!(arch);
        material["os"] = json!(os);
    }
    super::hash(&("llmlang-native-source-impl/v2", material))
}

pub(super) fn implicit_resource_cleanup(package: &Package, row: &Value) -> Result<bool> {
    use llmlang_spg::structure::{receiver_type, ReceiverMode};

    let signature = package.function_signature(row).map_err(validation)?.typed;
    let parameters = signature["parameters"].as_array().expect("parsed signature");
    let [receiver] = parameters.as_slice() else {
        return Ok(false);
    };
    if receiver["name"] != "self" || signature["result"] != "Unit" {
        return Ok(false);
    }
    let Some((hash, ReceiverMode::Exclusive)) = receiver_type(&receiver["type"]) else {
        return Ok(false);
    };
    Ok(native_record::declaration(package, hash)?.resource.is_some()
        && super::native_resource::require_consuming_cleanup(row).is_ok())
}

fn resolve_source(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
    target: Target<'_>,
) -> Result<(BTreeMap<String, Call>, BTreeSet<ResolvedCall>)> {
    if target != LINUX_X86_64 && row["canonical_body"].as_str().is_some_and(uses_register_asm) {
        return Err(ServerError::new("MissingImplementation", "register assembly requires Linux x86-64"));
    }
    if target != LINUX_X86_64 && row["canonical_body"].as_str().is_some_and(uses_cpu_supports) {
        return Err(ServerError::new("MissingImplementation", "cpu_supports requires Linux x86-64"));
    }
    let catalog = bindings
        .get(row["impl_hash"].as_str().unwrap())
        .ok_or_else(|| validation("missing native interface catalog"))?;
    let mut calls = BTreeMap::new();
    let source = source_calls(owner, package, row, catalog)?;
    let movable = package.function_signature(row).map_err(validation)?.is_movable_fiber();
    let mut resolved = source.direct;
    for pin in &resolved {
        let callee = package.tables["functions"]
            .get(&pin.callee_impl_hash)
            .ok_or_else(|| validation("missing direct callee"))?;
        if implicit_resource_cleanup(package, callee)? {
            return Err(validation("resource cleanup is called only by destruction"));
        }
        if super::primitive_contracts::operation(package, callee, target)?.is_some() {
            return Err(validation("source builtins require an interface binding"));
        }
        check_direct_target(callee)?;
        let signature = package.function_signature(callee).map_err(validation)?;
        if source.offload_direct.contains(pin) {
            check_offload_target(&signature)?;
        }
        if (movable || source.movable_fiber_direct_entries.contains(pin)) && !signature.is_movable_fiber() {
            return Err(validation("movable fiber requires an explicitly movable direct provider"));
        }
        if source.safe_direct.contains(pin)
            && requires_unsafe_call(&package.manifest.language_version, &signature.typed, callee) {
            return Err(validation("calls to unsafe functions require an unsafe block"));
        }
        let fiber_entry = source.fiber_entry_direct.contains(pin);
        check_callable_use(
            source.callable_kind,
            signature.callable_kind(),
            source.awaited_direct.contains(pin),
            source.closure_direct.contains(pin),
            fiber_entry,
            source.ordinary_direct.contains(pin),
        )?;
        if fiber_entry {
            check_fiber_entry_signature(&signature)?;
        }
        let required = package.tables["contracts"]
            .get(&pin.required_contract_hash)
            .ok_or_else(|| validation("missing required direct call contract"))?;
        if required["contract_kind"] != "function" {
            return Err(validation("direct call requires a function contract"));
        }
    }
    for awaited in &source.awaited_names {
        if !source.names.contains(awaited) || awaited.starts_with("builtin__") {
            return Err(validation("await requires an async computation"));
        }
    }
    for (source_name, binding) in interface_calls(source.names, catalog)? {
        let ((binding_arch, binding_os), implementation) = binding.select(target, &package.tables["functions"])?;
        let (namespace, name) = binding.pin.name.rsplit_once('.').unwrap();
        let contract = &binding.pin.required_contract_hash;
        let callee = package.tables["functions"]
            .get(implementation)
            .ok_or_else(|| invalid("unresolved native implementation"))?;
        if implicit_resource_cleanup(package, callee)? {
            return Err(validation("resource cleanup is called only by destruction"));
        }
        if let Some(operation) = source.resource_boundaries.get(&source_name) {
            if !is_syscall_wrapper(namespace, callee) {
                return Err(validation("resource ownership requires a native syscall provider"));
            }
            let (primitive, _) = syscall_target(namespace, package, callee, bindings, target)?;
            super::syscall_contracts::resource_boundary(package, callee, target, &primitive, *operation)?;
        }
        let signature = package.function_signature(callee).map_err(validation)?;
        if source.offload_names.contains(&source_name) {
            check_offload_target(&signature)?;
        }
        let movable_entry = source.movable_fiber_entries.contains(&source_name);
        if (movable || movable_entry) && !signature.is_movable_fiber() {
            // These exact runtime calls use the selected context on either worker.
            // Scalar errno access never lends the slot or crosses a foreign frame.
            let transfer_safe_operation = movable && !movable_entry && namespace == BUILTIN
                && match name {
                    "task_fiber_yield" | "task_fiber_wait_cancel"
                    | "task_fiber_wait_cancel_forced" | "task_fiber_cancel_current" => {
                        host_thread::primitive(package, callee, target)?
                            .is_some_and(|primitive| primitive.name == name)
                    }
                    "libc_errno_get" | "libc_errno_set" => libc_io::primitive(package, callee, target)?
                        .is_some_and(|primitive| primitive.name == name),
                    _ => false,
                };
            let scalar_identity = movable && !movable_entry && namespace != BUILTIN
                && is_direct_safe_i64_identity(callee, &signature);
            if !transfer_safe_operation && !scalar_identity {
                return Err(validation("movable fiber requires an explicitly movable direct provider"));
            }
        }
        if source.safe_names.contains(&source_name)
            && requires_unsafe_call(&package.manifest.language_version, &signature.typed, callee)
        {
            return Err(validation(format!("{source_name}: calls to unsafe functions require an unsafe block")));
        }
        if callee.get("c_import").is_some()
            && source.callable_kind != llmlang_spg::CallableKind::Synchronous
        {
            return Err(validation(format!(
                "{source_name} requires a synchronous C import caller"
            )));
        }
        let fiber_entry = source.fiber_entry_names.contains(&source_name);
        check_callable_use(
            source.callable_kind, signature.callable_kind(),
            source.awaited_names.contains(&source_name),
            source.closure_names.contains(&source_name),
            fiber_entry,
            source.ordinary_names.contains(&source_name),
        )?;
        if fiber_entry {
            check_fiber_entry_signature(&signature)?;
        }
        let suspending = signature.callable_kind() == llmlang_spg::CallableKind::Suspending;
        let signature = signature.typed;
        let call = if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            && namespace == BUILTIN && name.starts_with("atomic_")
        {
            let primitive = atomic::primitive(package, callee, target)?
                .filter(|primitive| primitive.name == name)
                .ok_or_else(|| validation(format!("{source_name} requires its exact atomic wrapper")))?;
            for arguments in &source.atomic_arguments[&source_name] {
                primitive.check_arguments(arguments)?;
            }
            Call::Atomic(primitive)
        } else if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            && namespace == BUILTIN && host_thread::interface_name(name)
        {
            let primitive = host_thread::primitive(package, callee, target)?
                .filter(|primitive| primitive.name == name)
                .ok_or_else(|| validation(format!("{source_name} requires its exact hosted thread wrapper")))?;
            if source.callable_kind != llmlang_spg::CallableKind::Synchronous
                && primitive.blocks_current_thread()
            {
                return Err(validation(format!(
                    "{source_name} can block the OS thread and requires a synchronous body"
                )));
            }
            for arguments in &source.thread_arguments[&source_name] {
                primitive.check_arguments(arguments)?;
            }
            Call::HostThread(primitive)
        } else if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            && namespace == BUILTIN && name.starts_with("libc_")
        {
            let primitive = libc_io::primitive(package, callee, target)?
                .filter(|primitive| primitive.name == name)
                .ok_or_else(|| validation(format!("{source_name} requires its exact libc primitive")))?;
            if source.arities[&source_name].iter().any(|count| *count != primitive.arity()) {
                return Err(validation(format!("{source_name}: wrong libc primitive argument count")));
            }
            Call::LibcIo(primitive)
        } else if is_syscall_wrapper(namespace, callee) {
            Call::Syscall(Syscall {
                owner: namespace.to_owned(),
                ..native_call(name, package, callee)?
            })
        } else if let Some(operation) = super::primitive_contracts::operation(package, callee, target)? {
            if source.arities[&source_name]
                .iter()
                .any(|count| *count != operation.arity)
            {
                return Err(validation(format!(
                    "{source_name}: wrong builtin argument count"
                )));
            }
            Call::Operation(operation)
        } else if callee["canonical_body"]
            .as_str()
            .is_some_and(uses_source_primitive)
        {
            return Err(validation(format!(
                "no registered source operation for {source_name}"
            )));
        } else {
            let params = signature["parameters"]
                .as_array()
                .ok_or_else(|| invalid("missing native parameters"))?;
            let arity = params.len();
            if source.arities.get(&source_name).is_some_and(|counts| {
                counts.iter().any(|count| *count != arity)
            }) {
                return Err(validation(format!("{source_name}: wrong native argument count")));
            }
            Call::Source {
                implementation: implementation.into(),
                arity,
                raw_abi: signature["result"] == "AbiResult",
                slice_arguments: slice_parameters(&signature),
                suspending,
            }
        };
        calls.insert(source_name, call);
        resolved.insert(ResolvedCall {
            callee_impl_hash: implementation.into(),
            required_contract_hash: contract.clone(),
            binding: Some(super::obligations::ResolvedBinding {
                target_arch: target.0.into(),
                target_os: target.1.into(),
                binding_arch: binding_arch.into(),
                binding_os: binding_os.into(),
                interface: binding.pin.clone(),
            }),
        });
    }
    Ok((calls, resolved))
}

fn authoring_resolution(
    owner: &str, package: &Package, row: &Value, bindings: &CallBindings,
) -> Result<(Target<'static>, BTreeSet<ResolvedCall>)> {
    let scope = llmlang_spg::target_scope(row).map_err(validation)?;
    let mut missing = None;
    for target in llmlang_spg::BUILD_TARGETS.iter().copied()
        .filter(|&target| llmlang_spg::target_matches(scope, target))
    {
        match resolve_source(owner, package, row, bindings, target) {
            Ok((_, calls)) => return Ok((target, calls)),
            Err(error) if error.code == "MissingImplementation" => {
                missing.get_or_insert(error);
            }
            Err(error) => return Err(error),
        }
    }
    Err(missing.unwrap_or_else(|| validation("function has no registered target")))
}

pub(super) fn resolved_calls(
    owner: &str, package: &Package, row: &Value, bindings: &CallBindings,
) -> Result<BTreeSet<ResolvedCall>> {
    Ok(authoring_resolution(owner, package, row, bindings)?.1)
}

pub(super) fn proof_call_names(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
) -> Result<BTreeMap<String, (String, String)>> {
    let hash = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing implementation hash"))?;
    let catalog = bindings
        .get(hash)
        .ok_or_else(|| validation("missing native interface catalog"))?;
    let source = source_calls(owner, package, row, catalog)?;
    let (target, _) = authoring_resolution(owner, package, row, bindings)?;
    interface_calls(source.names, catalog)?
        .into_iter()
        .map(|(name, binding)| {
            let (_, implementation) = binding.select(target, &package.tables["functions"])?;
            Ok((
                name,
                (
                    implementation.into(),
                    binding.pin.required_contract_hash.clone(),
                ),
            ))
        })
        .collect()
}

#[derive(Default)]
struct RuntimeRequirements {
    builtins: BTreeSet<String>,
    requires_std: bool,
    host_threads: bool,
    host_pthreads: bool,
    local_tasks: bool,
    stackful: bool,
    managed_regions: bool,
    libc_errno: bool,
    requires_io_types: bool,
    requires_io: bool,
}

impl RuntimeRequirements {
    fn freestanding(&self) -> bool {
        !self.requires_std
            && !self.host_threads
            && !self.local_tasks
            && (self.libc_errno || self.builtins.contains("builtin__syscall"))
            && self.builtins.iter().all(|name| {
                matches!(
                    name.as_str(),
                    "builtin__syscall"
                        | "builtin__size_of"
                        | "builtin__sockaddr_in_loopback"
                        | "builtin__write_utf8"
                )
            })
    }
}

struct Lower<'a> {
    calls: &'a BTreeMap<String, Call>,
    used: BTreeSet<String>,
    requirements: &'a mut RuntimeRequirements,
    language_version: &'a str,
    package: &'a Package,
    receiver: Option<syn::Ident>,
    callable_parameters: BTreeSet<String>,
    suspending: bool,
    closure_depth: usize,
    error: Option<ServerError>,
}

impl Lower<'_> {
    fn reject(&mut self, message: impl Into<String>) {
        if self.error.is_none() {
            self.error = Some(invalid(message));
        }
    }

    fn word(&mut self, kind: &str, arg: &Expr) -> Expr {
        if matches!(arg, Expr::Path(path) if path.path.is_ident("null")) {
            return parse_quote!(0usize);
        }
        let kind = kind
            .strip_prefix("Nullable<")
            .and_then(|s| s.strip_suffix('>'))
            .unwrap_or(kind);
        match kind {
            kind if llmlang_spg::scalar_integer_kind(kind).is_some()
                || kind == "Usize" =>
            {
                parse_quote!((#arg) as usize)
            }
            "CString" => {
                // A C ABI adapter can forward an explicit raw pointer without reading
                // the path. The kernel retains responsibility for reporting EFAULT.
                let address = matches!(arg, Expr::Cast(cast) if matches!(cast.ty.as_ref(), Type::Ptr(_)))
                    || matches!(arg, Expr::MethodCall(call) if call.method == "as_ptr");
                if address {
                    parse_quote!((#arg) as usize)
                } else {
                    parse_quote!((#arg).as_ptr() as usize)
                }
            }
            kind if kind.starts_with("MutPtr<") || kind.starts_with("WriteBuffer<") => {
                // Keep the exclusive reborrow writable until the ABI boundary.
                parse_quote!((#arg) as *mut _ as *mut u8 as usize)
            }
            kind if ["ConstPtr<", "NulTerminatedArray<", "ReadBuffer<"]
                .iter()
                .any(|prefix| kind.starts_with(prefix)) =>
            {
                parse_quote!((#arg) as *const _ as *const u8 as usize)
            }
            _ => {
                self.reject(format!("unsupported syscall parameter type {kind}"));
                parse_quote!(0usize)
            }
        }
    }
}

impl VisitMut for Lower<'_> {
    fn visit_expr_closure_mut(&mut self, expr: &mut syn::ExprClosure) {
        self.closure_depth += 1;
        visit_mut::visit_expr_closure_mut(self, expr);
        self.closure_depth -= 1;
    }

    fn visit_expr_return_mut(&mut self, expr: &mut syn::ExprReturn) {
        visit_mut::visit_expr_return_mut(self, expr);
        if self.suspending && self.closure_depth == 0 {
            let value = expr.expr.take().unwrap_or_else(|| Box::new(parse_quote!(())));
            expr.expr = Some(Box::new(parse_quote!(core::option::Option::Some(#value))));
        }
    }

    fn visit_expr_path_mut(&mut self, expr: &mut syn::ExprPath) {
        if expr.qself.is_none() && expr.path.is_ident("self") {
            if let Some(receiver) = &self.receiver {
                expr.path = parse_quote!(#receiver);
            }
        }
        visit_mut::visit_expr_path_mut(self, expr);
    }

    fn visit_expr_struct_mut(&mut self, record: &mut syn::ExprStruct) {
        if self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
            if let Some(hash) = native_record::exact_path(&record.path) {
                if let Err(error) = native_record::order_literal(self.package, &hash, record) {
                    self.error.get_or_insert(error);
                }
            }
        }
        visit_mut::visit_expr_struct_mut(self, record);
    }

    fn visit_attribute_mut(&mut self, _: &mut syn::Attribute) {
        self.reject("attributes are unsupported in native source");
    }
    fn visit_macro_mut(&mut self, _: &mut syn::Macro) {
        self.reject("macros are unsupported in native source");
    }
    fn visit_item_mut(&mut self, _: &mut Item) {
        self.reject("nested items are unsupported in native source");
    }

    fn visit_type_mut(&mut self, kind: &mut Type) {
        if let Type::Path(_) = kind {
            let spelling = kind.to_token_stream().to_string().replace(' ', "");
            if let Some(pointer) = c_pointer_rust_type(self.language_version, &spelling) {
                *kind = pointer;
                return;
            }
            match c_function_rust_type(self.language_version, &spelling) {
                Ok(Some(callback)) => { *kind = callback; return; }
                Ok(None) => {}
                Err(error) => { self.error.get_or_insert(error); return; }
            }
            if let Some(task_type) = host_thread::local_task_type(self.language_version, &spelling) {
                self.requirements.local_tasks = true;
                self.requirements.stackful |= spelling == "MovableFiberCancelRequestRef";
                *kind = task_type;
                return;
            }
            if let Some(thread_type) = host_thread::rust_type(self.language_version, &spelling) {
                self.requirements.host_threads = true;
                *kind = thread_type;
                return;
            }
        }
        if matches!(kind, Type::Path(path) if path.path.segments.first().is_some_and(|segment|
            llmlang_spg::is_atomic_constructor(&segment.ident.to_string())
        )) {
            let spelling = kind.to_token_stream().to_string().replace(' ', "");
            match atomic::rust_type(self.language_version, &spelling, true) {
                Ok(Some(atomic)) => { *kind = atomic; return; }
                Ok(None) => {}
                Err(error) => { self.error.get_or_insert(error); return; }
            }
        }
        if let Type::Path(path) = kind {
            if let Some(name) = path.path.get_ident().filter(|_| path.qself.is_none()) {
                let spelling = name.to_string();
                let lowered = llmlang_spg::scalar_integer_kind(&spelling)
                    .and_then(super::scalar_source::rust_integer)
                    .or_else(|| {
                        let lowered = match spelling.as_str() {
                            "Bool" => Some("bool"),
                            name => llmlang_spg::float_kind(self.language_version, name),
                        };
                        lowered.map(|target| syn::Ident::new(target, name.span()))
                    });
                if let Some(lowered) = lowered {
                    *kind = parse_quote!(#lowered);
                }
            }
        }
        visit_mut::visit_type_mut(self, kind);
    }

    fn visit_path_mut(&mut self, path: &mut syn::Path) {
        if self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            && path.leading_colon.is_none()
            && path.segments.iter().all(|segment| segment.arguments.is_empty())
            && matches!(call_spelling(path).as_str(),
                "TaskChannelSendErrorI64::Closed" | "TaskChannelSendErrorI64::TimedOut"
                    | "TaskChannelSendErrorCancelToken::Closed" | "TaskChannelSendErrorCancelToken::TimedOut"
                    | "TaskChannelTrySendErrorCancelToken::Full" | "TaskChannelTrySendErrorCancelToken::Closed"
                    | "TaskChannelReceiveOutcomeI64::Value" | "TaskChannelReceiveOutcomeI64::Closed"
                    | "TaskChannelReceiveOutcomeI64::TimedOut")
        {
            *path = parse_quote!(__llmlang_local_tasks::#path);
            self.requirements.local_tasks = true;
            return;
        }
        if let Some(first) = path.segments.first().map(|segment| segment.ident.to_string()) {
            self.requirements.requires_io_types |= io_value_type(&first);
            self.requirements.requires_io |= first == "File";
            self.requirements.requires_std |= first == "File";
        }
        if path.segments.first().is_some_and(|segment| {
            matches!(
                segment.ident.to_string().as_str(),
                "std" | "Vec" | "String" | "CString" | "LaunchArgs"
            )
        }) {
            self.requirements.requires_std = true;
        }
        visit_mut::visit_path_mut(self, path);
    }

    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        use super::native_resource::{self, Operation};
        if let Expr::Call(call) = expr {
            if let Expr::Path(path) = call.func.as_ref() {
                if let Some(operation) = Operation::from_name(&call_spelling(&path.path)) {
                    match operation {
                        Operation::Acquire => {
                            let Expr::Struct(record) = &mut call.args[0] else {
                                unreachable!("validated resource acquisition");
                            };
                            if let Err(error) = native_resource::acquire_record(self.package, record) {
                                self.error.get_or_insert(error);
                                return;
                            }
                            for member in &mut record.fields {
                                self.visit_expr_mut(&mut member.expr);
                            }
                            let record = record.clone();
                            self.visit_expr_mut(&mut call.args[1]);
                            let raw = &call.args[1];
                            let ty = &record.path;
                            let arguments = record.fields.iter().map(|member| &member.expr);
                            *expr = parse_quote!(#ty::__llmlang_resource_acquire(#(#arguments,)* #raw));
                        }
                        Operation::Get => {
                            self.visit_expr_mut(&mut call.args[0]);
                            let resource = &call.args[0];
                            *expr = parse_quote!((#resource).__llmlang_resource_get());
                        }
                        Operation::Release => {
                            for argument in &mut call.args {
                                self.visit_expr_mut(argument);
                            }
                            let resource = &call.args[0];
                            let close = &call.args[1];
                            *expr = parse_quote!((#resource).__llmlang_resource_release(#close));
                        }
                    }
                    return;
                }
            }
        }
        visit_mut::visit_expr_mut(self, expr);

        if let Expr::Lit(literal) = expr {
            if let syn::Lit::Float(value) = &literal.lit {
                if value.suffix() == "f80" {
                    match super::f80_literal::encode(value.base10_digits()) {
                        Ok((exponent, significand)) => {
                            *expr = parse_quote!(F80::from_words(#exponent, #significand));
                        }
                        Err(error) => self.reject(error),
                    }
                    return;
                }
            }
        }
        if matches!(expr, Expr::Verbatim(_))
            || matches!(expr, Expr::Unsafe(_))
                && self.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        {
            self.reject("unsupported native source expression");
            return;
        }
        if let Expr::Array(array) = expr {
            for value in &mut array.elems {
                if matches!(value, Expr::Path(path) if path.path.is_ident("null")) {
                    *value = parse_quote!(core::ptr::null::<core::ffi::c_char>());
                } else if matches!(value, Expr::Lit(literal) if matches!(literal.lit, syn::Lit::CStr(_)))
                {
                    *value = parse_quote!((#value).as_ptr());
                }
            }
        }
        if let Expr::Cast(cast) = expr {
            if matches!(cast.ty.as_ref(), Type::Path(path) if path.path.segments.last().is_some_and(|segment| segment.ident == "MutPtr"))
            {
                let ty = &cast.ty;
                let value = &cast.expr;
                *expr = parse_quote!((#value as *mut _) as #ty);
            }
        }
        let Expr::Call(call) = expr else { return };
        let Expr::Path(ref callee) = *call.func else {
            self.reject("native source requires direct calls");
            return;
        };
        let name = call_spelling(&callee.path);
        if let Some(method) = vector_conversion(&name) {
            let value = &call.args[0];
            *expr = parse_quote!(Vector::#method(#value));
            return;
        }
        if name == "cpu_supports" {
            match cpu_feature(call, self.language_version) {
                Ok(Some(flag)) => *expr = parse_quote!(llmlang_simd::cpu_supports(llmlang_simd::#flag)),
                Ok(None) => *expr = parse_quote!(true),
                Err(error) => { self.error.get_or_insert(error); }
            }
            return;
        }
        if register_asm_name(&name) {
            let template = match register_asm_template(call, &name, self.language_version) {
                Ok(template) => template,
                Err(error) => {
                    self.error.get_or_insert(error);
                    return;
                }
            };
            let left = &call.args[1];
            if name == REGISTER_ASM_F16C {
                *expr = lower_f16c(&template.value(), left);
                return;
            }
            let right = &call.args[2];
            if name == REGISTER_ASM_U32 {
                *expr = parse_quote!({
                    let (mut dst, src): (u32, u32) = (#left, #right);
                    unsafe {
                        core::arch::asm!(
                            #template,
                            dst = inout(reg) dst,
                            src = in(reg) src,
                            options(pure, nomem, nostack, preserves_flags),
                        );
                    }
                    dst
                });
                return;
            }
            let instruction = if matches!(template.value().as_str(), "haddpd {dst}, {src}" | "addpd {dst}, {src}") {
                quote!(
                    let mut saved = 0u32;
                    let control = 0x1f80u32;
                    core::arch::asm!(
                        "stmxcsr [{saved}]",
                        "ldmxcsr [{control}]",
                        #template,
                        "ldmxcsr [{saved}]",
                        dst = inout(xmm_reg) dst,
                        src = in(xmm_reg) src,
                        saved = in(reg) &mut saved,
                        control = in(reg) &control,
                        options(nostack, preserves_flags),
                    );
                )
            } else {
                quote!(core::arch::asm!(
                    #template,
                    dst = inout(xmm_reg) dst,
                    src = in(xmm_reg) src,
                    options(nomem, nostack, preserves_flags),
                );)
            };
            if let Some(vector) = register_asm_vector_type(&template.value()) {
                *expr = parse_quote!({
                    let (left, right): (#vector, #vector) = (#left, #right);
                    unsafe {
                        let mut dst: core::arch::x86_64::__m128i = core::mem::transmute(left);
                        let src: core::arch::x86_64::__m128i = core::mem::transmute(right);
                        #instruction
                        core::mem::transmute::<core::arch::x86_64::__m128i, #vector>(dst)
                    }
                });
            } else {
                *expr = parse_quote!({
                    let (left, right): (u64, u64) = (#left, #right);
                    unsafe {
                        let mut dst: core::arch::x86_64::__m128i = core::mem::transmute([left, 0u64]);
                        let src: core::arch::x86_64::__m128i = core::mem::transmute([right, 0u64]);
                        #instruction
                        let words: [u64; 2] = core::mem::transmute(dst);
                        words[0]
                    }
                });
            }
            return;
        }
        if self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
            if super::native_region::intrinsic(&name) {
                match super::native_region::lower(self.package, &name, call) {
                    Ok(lowered) => {
                        self.requirements.requires_std = true;
                        self.requirements.managed_regions = true;
                        *expr = lowered;
                    }
                    Err(error) => { self.error.get_or_insert(error); }
                }
                return;
            }
            match (name.as_str(), call.args.first()) {
                ("bind_method", Some(receiver)) => {
                    let Expr::Closure(closure) = &call.args[1] else {
                        unreachable!("validated bound method");
                    };
                    let mut inputs = closure.inputs.iter();
                    let capture = inputs.next().expect("bound receiver parameter");
                    let body = &closure.body;
                    *expr = parse_quote!(match #receiver { #capture => move |#(#inputs),*| #body });
                    return;
                }
                ("call_bound", Some(method)) => {
                    let args = call.args.iter().skip(1);
                    *expr = parse_quote!((#method)(#(#args),*));
                    return;
                }
                ("c_null", None) => { *expr = parse_quote!(core::ptr::null()); return; }
                ("c_null_mut", None) => { *expr = parse_quote!(core::ptr::null_mut()); return; }
                ("c_is_null", Some(pointer)) => { *expr = parse_quote!((#pointer).is_null()); return; }
                ("c_invoke", Some(function)) => {
                    let args: Vec<_> = call.args.iter().skip(1).collect();
                    let slots: Vec<_> = (0..args.len()).map(|index| format_ident!("arg_{index}")).collect();
                    let types: Vec<Type> = slots.iter().map(|_| parse_quote!(_)).collect();
                    *expr = parse_quote!({
                        let (function, #(#slots,)*): (Option<unsafe extern "C" fn(#(#types),*) -> _>, #(#types,)*) =
                            (#function, #(#args,)*);
                        function.map(|entry| unsafe { entry(#(#slots),*) })
                    });
                    return;
                }
                ("c_offset", Some(pointer)) => {
                    let offset = &call.args[1];
                    *expr = parse_quote!({
                        let (address, distance): (_, i64) = (#pointer, #offset);
                        address.offset(distance as isize)
                    });
                    return;
                }
                _ => {}
            }
        }
        if let Some(Call::LibcIo(operation)) = self.calls.get(&name) {
            self.used.insert(name);
            self.requirements.libc_errno = true;
            *expr = operation.lower(&call.args);
            return;
        }
        if let Some(Call::HostThread(operation)) = self.calls.get(&name) {
            self.used.insert(name);
            self.requirements.host_threads |= !operation.is_local_task();
            self.requirements.host_pthreads |= operation.is_pthread();
            self.requirements.local_tasks |= operation.is_local_task();
            self.requirements.stackful |= operation.is_stackful();
            self.requirements.libc_errno |= operation.uses_libc_errno();
            *expr = operation.lower(&call.args);
            return;
        }
        if let Some(Call::Atomic(operation)) = self.calls.get(&name) {
            match operation.lower(&call.args) {
                Ok(lowered) => {
                    self.used.insert(name);
                    *expr = lowered;
                }
                Err(error) => { self.error.get_or_insert(error); }
            }
            return;
        }
        if let Some(Call::Operation(operation)) = self.calls.get(&name) {
            if call.args.len() != operation.arity {
                self.reject(format!("{name}: wrong builtin argument count"));
                return;
            }
            self.used.insert(name);
            self.requirements.requires_std |= operation.needs_std;
            self.requirements.requires_io |= operation.needs_io;
            *expr = operation.lower(&call.args);
            return;
        }
        if name == "call" {
            match direct_pin(call) {
                Ok(pin) => {
                    let target = source_symbol(&pin.callee_impl_hash);
                    let callee = &self.package.tables["functions"][&pin.callee_impl_hash];
                    match self.package.function_signature(callee) {
                        Ok(signature) => {
                            let slice_arguments = slice_parameters(&signature.typed);
                            let arguments = adapt_sequence_arguments(call.args.iter().skip(2), &slice_arguments);
                            *expr = parse_quote!(#target(#(#arguments),*));
                            if signature.callable_kind() == llmlang_spg::CallableKind::Suspending
                                && self.closure_depth == 0
                            {
                                *expr = parse_quote!((#expr)?);
                            }
                        }
                        Err(error) => { self.error.get_or_insert_with(|| validation(error)); }
                    }
                }
                Err(error) => {
                    self.error.get_or_insert(error);
                }
            }
            return;
        }
        if let Some(Call::Source {
            implementation,
            arity,
            raw_abi,
            slice_arguments,
            suspending,
        }) = self.calls.get(&name)
        {
            if call.args.len() != *arity {
                self.reject(format!("{name}: wrong native argument count"));
                return;
            }
            self.used.insert(name);
            let symbol = source_symbol(implementation);
            let args = adapt_sequence_arguments(call.args.iter(), slice_arguments);
            *expr = if *raw_abi {
                parse_quote!(unsafe { #symbol(#(#args),*) })
            } else {
                parse_quote!(#symbol(#(#args),*))
            };
            if *suspending && self.closure_depth == 0 {
                *expr = parse_quote!((#expr)?);
            }
            return;
        }
        if let Some(Call::Syscall(native)) = self.calls.get(&name).cloned() {
            if call.args.len() != native.types.len() {
                self.reject(format!("{name}: wrong native argument count"));
                return;
            }
            self.used.insert(name);
            if native.name == "pipe2" {
                if let Some(Expr::Reference(reference)) = call.args.first_mut() {
                    if let Expr::Index(indexed) = reference.expr.as_ref() {
                        if matches!(indexed.index.as_ref(), Expr::Lit(lit) if matches!(&lit.lit, syn::Lit::Int(n) if n.base10_digits() == "0"))
                        {
                            let base = &indexed.expr;
                            let source: Expr = parse_quote!((#base).as_mut_ptr());
                            call.args[0] = source;
                        }
                    }
                }
            }
            let words: Vec<_> = native
                .types
                .iter()
                .zip(&call.args)
                .map(|(kind, arg)| self.word(kind, arg))
                .collect();
            let func = native.symbol();
            *expr = parse_quote!(unsafe { #func(#(#words),*) });
            return;
        }
        if let Some(operation) = name.strip_prefix("builtin__").and_then(source_operation) {
            if operation.needs_io {
                self.reject("hosted I/O lowering requires a registered builtin interface binding");
                return;
            }
            if call.args.len() != operation.arity {
                self.reject(format!("{name}: wrong primitive argument count"));
                return;
            }
            self.requirements.requires_std |= operation.needs_std;
            *expr = operation.lower(&call.args);
            return;
        }
        if name.starts_with("builtin__") {
            self.requirements.builtins.insert(name.clone());
        }
        let sqrt_type = match name.as_str() {
            "builtin__sqrt_f80" => Some("F80"),
            "builtin__sqrt_f64" => Some("f64"),
            "builtin__sqrt_f32" => Some("f32"),
            "builtin__sqrt_f16" => Some("F16"),
            "builtin__sqrt_e4m3fn" => Some("F8E4M3FN"),
            "builtin__sqrt_e5m2" => Some("F8E5M2"),
            _ => None,
        };
        if let (Some(kind), 1) = (sqrt_type, call.args.len()) {
            let kind = format_ident!("{kind}");
            call.func = Box::new(parse_quote!(#kind::sqrt));
            return;
        }
        match name.as_str() {
            "Some" | "Ok" | "Err" if call.args.len() == 1 => {}
            _ if (io_constructor(&name) || self.callable_parameters.contains(&name))
                && call.args.len() == 1 => {}
            _ if native_record::variant_arity(self.package, &callee.path) == Some(call.args.len()) => {}
            _ if llmlang_spg::constant::supports(self.language_version)
                && super::native_constant::variant_arity(self.package, &callee.path) == Some(call.args.len()) => {}
            "builtin__size_of" if call.args.is_empty() => {
                let generics = &callee.path.segments.last().unwrap().arguments;
                call.func = Box::new(parse_quote!(core::mem::size_of #generics));
            }
            "builtin__trap" if call.args.is_empty() => {
                *expr = parse_quote!(std::process::abort());
            }
            "builtin__cstring_from_bytes" if call.args.len() == 1 => {
                let arg = &call.args[0];
                *expr = parse_quote!(CString::new(#arg));
            }
            "builtin__errno_message" if call.args.len() == 1 => {
                call.func = Box::new(parse_quote!(errno_message));
            }
            "builtin__sockaddr_in_loopback" if call.args.len() == 1 => {
                call.func = Box::new(parse_quote!(sockaddr_in::loopback));
            }
            "builtin__syscall" if call.args.len() == 7 => {
                let mut args = call.args.iter();
                let number = args.next().unwrap();
                *expr = parse_quote!(unsafe { invoke_syscall(#number, [#(#args),*]) });
            }
            "builtin__write_utf8" if call.args.len() == 2 => {
                call.func = Box::new(parse_quote!(write_utf8));
            }
            _ => self.reject(format!(
                "call is outside the native profile or has no pin: {name}"
            )),
        }
    }
}

// The LLMLang callers handle NaNs by bits before entering these templates.
fn lower_f16c(template: &str, operand: &Expr) -> Expr {
    if template == "vcvtph2ps" {
        return parse_quote!({
            let operand: F16 = #operand;
            let bits = u32::from(operand.to_bits());
            let result: f32;
            unsafe {
                core::arch::asm!(
                    "vmovd {result}, {bits:e}",
                    "vcvtph2ps {result}, {result}",
                    result = out(xmm_reg) result,
                    bits = in(reg) bits,
                    options(nomem, nostack, preserves_flags),
                );
            }
            result
        });
    }
    let (setup, operation) = if template == "vcvtps2ph" {
        (quote!(let input: f32 = #operand;), quote!("vcvtps2ph {input}, {input}, 0",))
    } else {
        (
            quote!(let input = f32::from_bits(u32::from(F16::to_bits(#operand)));),
            quote!(
                "vcvtph2ps {input}, {input}",
                "sqrtss {input}, {input}",
                "vcvtps2ph {input}, {input}, 0",
            ),
        )
    };
    parse_quote!({
        #setup
        let mut saved = 0u32;
        let control = 0x1f80u32;
        let result: u32;
        unsafe {
            core::arch::asm!(
                "stmxcsr [{saved}]",
                "ldmxcsr [{control}]",
                #operation
                "vmovd {result:e}, {input}",
                "ldmxcsr [{saved}]",
                input = inout(xmm_reg) input => _,
                result = out(reg) result,
                saved = in(reg) &mut saved,
                control = in(reg) &control,
                options(nostack, preserves_flags),
            );
        }
        F16::from_bits(result as u16)
    })
}

impl SourceOperation {
    fn lower(&self, args: &syn::punctuated::Punctuated<Expr, syn::Token![,]>) -> Expr {
        let target: Expr = syn::parse_str(&self.target).expect("valid compiler operation");
        let mut args = args.iter();
        let receiver = args.next().expect("primitive arity was checked");
        let receiver = match self.receiver {
            Receiver::Value => quote!(#receiver),
            Receiver::Shared => quote!(&(#receiver)),
            Receiver::Mutable => quote!(&mut (#receiver)),
            Receiver::Slice => quote!(&(#receiver)[..]),
            Receiver::MutableSlice => quote!(&mut (#receiver)[..]),
        };
        parse_quote!(#target(#receiver #(, #args)*))
    }
}

pub(super) struct Output {
    pub source: String,
    pub executable: bool,
    freestanding: bool,
    pub exports: Value,
    pub calls: CallsByCaller,
    pub imports: BTreeMap<String, llmlang_spg::CImport>,
    pub local_tasks: bool,
    pub stackful: bool,
    pub requires_state_verification: bool,
    hosted_errno: bool,
}

fn lower_body(
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
    target: Target<'_>,
    syscalls: &mut BTreeMap<syn::Ident, Syscall>,
    pending: &mut BTreeSet<String>,
    requirements: &mut RuntimeRequirements,
) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    require_function_target(row, target)?;
    if super::scalar_source::supported_signature(package, row) {
        let body = super::scalar_source::body(package, row)?;
        let mut resolved = BTreeSet::new();
        super::obligations::collect_pins(&body, &mut resolved);
        for call in &resolved {
            let callee = &package.tables["functions"][&call.callee_impl_hash];
            check_direct_target(callee)?;
            require_function_target(callee, target)?;
        }
        pending.extend(resolved.iter().map(|call| call.callee_impl_hash.clone()));
        return Ok((super::scalar_source::compile(&body)?, resolved));
    }
    let (calls, resolved) = resolve_source("", package, row, bindings, target)?;
    let mut body = prepared_body(package, row, &bindings[row["impl_hash"].as_str().unwrap()])?;
    let signature = package.function_signature(row).map_err(validation)?;
    let suspending = signature.callable_kind() == llmlang_spg::CallableKind::Suspending;
    let mut lower = Lower {
        calls: &calls,
        used: BTreeSet::new(),
        requirements,
        language_version: &package.manifest.language_version,
        package,
        receiver: native_record::receiver_binding(package, row)?.map(|(ident, _)| ident),
        callable_parameters: callable_parameters(&signature.typed),
        suspending,
        closure_depth: 0,
        error: None,
    };
    lower.visit_block_mut(&mut body);
    if let Some(error) = lower.error {
        return Err(error);
    }
    if lower.used.len() != calls.len() {
        return Err(invalid("unused pin in native implementation"));
    }
    for call in calls.into_values() {
        match call {
            Call::Operation(_) | Call::Atomic(_) | Call::HostThread(_) | Call::LibcIo(_) => {}
            Call::Syscall(call) => {
                syscalls.insert(call.symbol(), call);
            }
            Call::Source { implementation, .. } => {
                pending.insert(implementation);
            }
        }
    }
    pending.extend(
        resolved
            .iter()
            .filter(|call| call.binding.is_none())
            .map(|call| call.callee_impl_hash.clone()),
    );
    if suspending {
        // The extra option carries cooperative cancellation independently of
        // the provider's source return type.
        body = parse_quote!({ core::option::Option::Some(#body) });
    }
    Ok((body, resolved))
}

fn callable_parameters(signature: &Value) -> BTreeSet<String> {
    signature["parameters"].as_array().into_iter().flatten()
        .filter(|parameter| parameter["type"].as_str().is_some_and(|kind| kind.starts_with("Callable<")))
        .filter_map(|parameter| parameter["name"].as_str().map(str::to_owned))
        .collect()
}

fn slice_parameters(signature: &Value) -> BTreeSet<usize> {
    signature["parameters"].as_array().into_iter().flatten().enumerate()
        .filter(|(_, parameter)| {
            parameter["type"].as_str().is_some_and(|kind| kind.starts_with("Sequence<"))
        })
        .map(|(index, _)| index)
        .collect()
}

fn adapt_sequence_arguments<'a>(
    arguments: impl Iterator<Item = &'a Expr> + 'a,
    slice_arguments: &'a BTreeSet<usize>,
) -> impl Iterator<Item = TokenStream> + 'a {
    arguments.enumerate().map(|(index, argument)| {
        if slice_arguments.contains(&index) {
            quote!(&(#argument)[..])
        } else {
            quote!(#argument)
        }
    })
}

fn generic_library_type(
    version: &str,
    kind: &Type,
    variables: &[syn::Ident],
    parameter: bool,
) -> Result<Type> {
    let bad_type = || invalid("unsupported native generic signature type");
    let Type::Path(path) = kind else {
        return Err(bad_type());
    };
    let segment = path.path.segments.first().filter(|_| path.path.segments.len() == 1)
        .ok_or_else(bad_type)?;
    if path.qself.is_some() || path.path.leading_colon.is_some() {
        return Err(bad_type());
    }
    if segment.arguments.is_empty() {
        if variables.contains(&segment.ident) {
            return Ok(kind.clone());
        }
        return library_type(version, &json!(segment.ident.to_string()), parameter);
    }
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return Err(bad_type());
    };
    let args = arguments
        .args
        .iter()
        .map(|argument| match argument {
            syn::GenericArgument::Type(kind) => {
                generic_library_type(version, kind, variables, false)
            }
            _ => Err(bad_type()),
        })
        .collect::<Result<Vec<_>>>()?;
    match (segment.ident.to_string().as_str(), args.as_slice()) {
        ("Option", [value]) => Ok(parse_quote!(Option<#value>)),
        ("Result", [value, error]) => Ok(parse_quote!(Result<#value, #error>)),
        ("Sequence", [element]) if parameter => Ok(parse_quote!(&[#element])),
        ("Callable", [input, output]) if parameter => Ok(parse_quote!(impl FnOnce(#input) -> #output)),
        _ => Err(bad_type()),
    }
}

fn signature_rust_type(
    version: &str, kind: &Value, parameter: bool, variables: &[syn::Ident],
) -> Result<Type> {
    if variables.is_empty() {
        return library_type(version, kind, parameter);
    }
    let spelling = kind.as_str().ok_or_else(|| invalid("expected native generic signature type"))?;
    let parsed = syn::parse_str(spelling).map_err(validation)?;
    generic_library_type(version, &parsed, variables, parameter)
        .or_else(|_| library_type(version, kind, parameter))
}

fn generic_variables(signature: &Value) -> Result<Vec<syn::Ident>> {
    signature["type_parameters"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|variable| {
            syn::parse_str::<syn::Ident>(variable.as_str().unwrap_or_default()).map_err(validation)
        })
        .collect()
}

pub(super) fn validate_generic_signature(version: &str, signature: &Value) -> Result<()> {
    let variables = generic_variables(signature)?;
    for parameter in signature["parameters"].as_array().into_iter().flatten() {
        signature_rust_type(version, &parameter["type"], true, &variables)?;
    }
    signature_rust_type(version, &signature["result"], false, &variables)?;
    Ok(())
}

pub(super) fn library_type(version: &str, kind: &Value, parameter: bool) -> Result<Type> {
    if let Some(region) = super::native_region::signature_type(kind)? {
        return Ok(region);
    }
    if let Some(hash) = kind.get("constant_hash").and_then(Value::as_str) {
        if !llmlang_spg::constant::supports(version) {
            return Err(validation("enum constants are unavailable in this language edition"));
        }
        let name = super::native_constant::symbol(hash);
        return Ok(parse_quote!(#name));
    }
    if kind["type"]["constant_hash"].is_string() {
        let value = library_type(version, &kind["type"], false)?;
        return match (kind.as_object().map(|fields| fields.len()), parameter, kind["borrow"].as_str()) {
            (Some(2), true, Some("shared")) => Ok(parse_quote!(&#value)),
            (Some(2), true, Some("exclusive")) => Ok(parse_quote!(&mut #value)),
            _ => Err(validation("enum borrows require a shared or exclusive parameter")),
        };
    }
    if let Some(name) = kind.as_str() {
        if let Some(pointer) = c_pointer_rust_type(version, name) {
            return Ok(pointer);
        }
        if let Some(callback) = c_function_rust_type(version, name)? {
            return Ok(callback);
        }
        if let Some(task_type) = host_thread::local_task_type(version, name) {
            return Ok(task_type);
        }
        if let Some(thread_type) = host_thread::rust_type(version, name) {
            return Ok(thread_type);
        }
        if let Some(atomic) = atomic::rust_type(version, name, parameter)? {
            return Ok(atomic);
        }
    }
    if version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        if let Some(result) = kind.get("result") {
            let arguments = result.as_array().filter(|items| items.len() == 2)
                .ok_or_else(|| validation("Result requires two type arguments"))?;
            let value = library_type(version, &arguments[0], false)?;
            let error = library_type(version, &arguments[1], false)?;
            return Ok(parse_quote!(core::result::Result<#value, #error>));
        }
        if kind["type"]["slice"] == "U8" {
            return match (kind.as_object().map(|fields| fields.len()), parameter, kind["borrow"].as_str()) {
                (Some(2), true, Some("shared")) => Ok(parse_quote!(&[u8])),
                (Some(2), true, Some("exclusive")) => Ok(parse_quote!(&mut [u8])),
                _ => Err(validation("native slice borrows require a shared or exclusive parameter")),
            };
        }
        if let Some(record) = native_record::signature_type(kind, parameter)? {
            return Ok(record);
        }
    }
    if let Some((constructor, lane, count)) = kind.as_str()
        .and_then(|kind| llmlang_spg::simd_type(version, kind))
    {
        let lane = format_ident!("{lane}");
        return match (constructor, parameter) {
            (llmlang_spg::SimdType::Vector, _) => Ok(parse_quote!(Vector<#lane, #count>)),
            (llmlang_spg::SimdType::ReadBlock, true) => Ok(parse_quote!(&[#lane; #count])),
            (llmlang_spg::SimdType::WriteBlock, true) => Ok(parse_quote!(&mut [#lane; #count])),
            _ => Err(invalid("SIMD block borrows are parameter types")),
        };
    }
    if kind == "Unit" && !parameter && llmlang_spg::supports_simd(version) {
        return Ok(parse_quote!(()));
    }
    if kind == "I32" {
        return Ok(parse_quote!(I32));
    }
    if let Some(integer) = kind
        .as_str()
        .and_then(llmlang_spg::scalar_integer_kind)
        .and_then(super::scalar_source::rust_integer)
    {
        return Ok(parse_quote!(#integer));
    }
    if let Some(float) = kind
        .as_str()
        .and_then(|name| llmlang_spg::float_kind(version, name))
    {
        let float = format_ident!("{float}");
        return Ok(parse_quote!(#float));
    }
    if let Some(integer) = kind.as_str()
        .and_then(|name| name.strip_prefix("Option<")?.strip_suffix('>'))
        .and_then(llmlang_spg::scalar_integer_kind)
        .and_then(super::scalar_source::rust_integer)
    {
        return Ok(parse_quote!(Option<#integer>));
    }
    if let Some((value, error)) = kind.as_str().and_then(io_result_type).filter(|_| !parameter) {
        let value = match value {
            "Unit" => parse_quote!(()),
            "File" => parse_quote!(File),
            "ReadOutcome" => parse_quote!(ReadOutcome),
            "U64" => parse_quote!(u64),
            _ => return Err(invalid("unsupported native I/O result type")),
        };
        let value: Type = value;
        let error = format_ident!("{error}");
        return Ok(parse_quote!(Result<#value, #error>));
    }
    match (kind.as_str(), parameter) {
        (Some("Bool"), _) => Ok(parse_quote!(bool)),
        (Some("Usize"), _) => Ok(parse_quote!(Usize)),
        (Some("AbiResult"), _) => Ok(parse_quote!(AbiResult)),
        (Some("ByteSlice"), true) => Ok(parse_quote!(&[u8])),
        (Some("ByteVec"), false) => Ok(parse_quote!(Vec<u8>)),
        (Some("CStringResult"), false) => {
            Ok(parse_quote!(std::result::Result<CString, std::ffi::NulError>))
        }
        (Some("Never"), false) => Ok(parse_quote!(!)),
        (Some("sockaddr_in"), false) => Ok(parse_quote!(sockaddr_in)),
        (Some("Utf8"), true) => Ok(parse_quote!(Utf8<'_>)),
        (Some("IoResult"), false) => Ok(parse_quote!(IoResult)),
        (Some("&Path"), true) => Ok(parse_quote!(&Path)),
        (Some("&mut File"), true) => Ok(parse_quote!(&mut File)),
        (Some("&mut [U8]"), true) => Ok(parse_quote!(&mut [u8])),
        (Some("&[U8]"), true) => Ok(parse_quote!(&[u8])),
        (Some(name), _) if name != "Path" && io_value_type(name) => {
            let name = format_ident!("{name}");
            Ok(parse_quote!(#name))
        }
        _ => Err(invalid("unsupported native library type")),
    }
}

fn syscall_target(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
    target: Target<'_>,
) -> Result<(String, BTreeSet<ResolvedCall>)> {
    let (calls, resolved) = resolve_source(owner, package, row, bindings, target)?;
    let Some(Call::Source {
        implementation,
        arity: 7,
        raw_abi: true,
        ..
    }) = calls.get("builtin::syscall")
    else {
        return Err(invalid("native syscall wrapper must pin builtin.syscall"));
    };
    // The unbound signal restorer traps if the syscall unexpectedly returns.
    let body = row["canonical_body"].as_str().unwrap();
    let restorer = body.trim() == "{\n    builtin::syscall(15); builtin::trap()\n}";
    if restorer {
        let Some(Call::Source {
            arity: 0,
            raw_abi: false,
            ..
        }) = calls.get("builtin::trap")
        else {
            return Err(invalid("signal restorer must pin builtin.trap"));
        };
        if calls.len() != 2 {
            return Err(invalid(
                "signal restorer must pin builtin.syscall and builtin.trap",
            ));
        }
    } else if calls.len() != 1 {
        return Err(invalid(
            "native syscall wrapper must pin only builtin.syscall",
        ));
    }
    Ok((implementation.clone(), resolved))
}

fn cleanup_provider(
    package: &Package,
    bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>,
    hash: &str,
    target: Target<'_>,
) -> Result<String> {
    use llmlang_spg::structure::{receiver_type, ReceiverMode};

    let declaration = native_record::declaration(package, hash)?;
    let owner = declaration.name.rsplit_once('.').expect("qualified record").0;
    let operation = declaration.cleanup.as_deref().expect("cleanup record");
    let name = format!("{}.{operation}", declaration.name);
    let binding = bindings.values().find_map(|catalog| catalog.get(&name))
        .filter(|binding| binding.associated)
        .ok_or_else(|| validation(format!("no selected structure cleanup {name}")))?;
    let (_, implementation) = binding.select(target, &package.tables["functions"])?;
    let row = &package.tables["functions"][implementation];
    let signature = package.function_signature(row).map_err(validation)?;
    let parameters = signature.typed["parameters"].as_array().expect("parsed signature");
    let valid_receiver = parameters.len() == 1
        && parameters[0]["name"] == "self"
        && receiver_type(&parameters[0]["type"]) == Some((hash, ReceiverMode::Exclusive));
    if owners.get(implementation).and_then(|owner| owner.as_deref()) != Some(owner)
        || !valid_receiver
        || signature.typed["result"] != "Unit"
        || signature.typed.get("type_parameters").is_some()
        || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || row.get("c_import").is_some()
        || requires_unsafe_call(&package.manifest.language_version, &signature.typed, row)
    {
        return Err(validation(format!(
            "structure cleanup {name} requires an owner-defined safe synchronous (self: &mut exact record) -> Unit implementation"
        )));
    }
    if declaration.resource.is_some() {
        super::native_resource::require_consuming_cleanup(row)?;
    }
    if package.tables["contract_rules"].values().any(|rule| {
        (rule["contract_hash"] == binding.pin.required_contract_hash.as_str()
            || rule["contract_hash"] == row["provided_contract_hash"])
            && rule["kind"] == "requires"
    }) {
        return Err(validation(format!("structure cleanup {name} cannot require preconditions")));
    }
    Ok(implementation.into())
}

pub(super) fn lower(
    package_name: &str,
    package: &Package,
    exports: &BTreeMap<String, String>,
    bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>,
    target: Target<'_>,
) -> Result<Output> {
    if exports.is_empty() {
        return Err(invalid("package has no public bindings"));
    }
    let main_name = format!("{package_name}.main");
    let main = exports.get(&main_name);
    let mut source = String::new();
    let mut imports = BTreeMap::new();
    let mut import_signatures = BTreeMap::new();
    let mut main_wrapper = TokenStream::new();
    let mut requirements = RuntimeRequirements::default();
    let mut records = native_record::Reachable::default();
    let mut cleanups = BTreeMap::new();
    let mut functions = Vec::new();
    let mut reachable = BTreeMap::new();
    let mut pending = BTreeSet::new();
    let mut symbols = BTreeMap::new();
    let mut resolved_calls = BTreeMap::new();
    let mut emitted = BTreeSet::new();
    let mut public_sources = BTreeSet::new();
    let mut checked_arithmetic = false;
    let mut emitted_syscalls = BTreeSet::new();
    for (export, implementation) in exports {
        let row = &package.tables["functions"][implementation];
        if implicit_resource_cleanup(package, row)? {
            continue;
        }
        require_function_target(row, target)?;
        let signature = package.function_signature(row).map_err(validation)?;
        if export == &main_name
            && (signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
                || signature.typed["safety"] == "unsafe")
        {
            return Err(validation("main requires an ordinary synchronous signature without an explicit unsafe requirement"));
        }
        let signature = signature.typed;
        if atomic::primitive(package, row, target)?.is_some()
            || host_thread::primitive(package, row, target)?.is_some()
            || libc_io::primitive(package, row, target)?.is_some()
        {
            continue;
        }
        if super::primitive_contracts::operation(package, row, target)?.is_some_and(|model| !model.floating)
        {
            // Source operations are instantiated in LLMLang callers. The
            // native library export table describes ABI-ready symbols.
            continue;
        }
        if export == &main_name {
            let (body, resolved) = lower_body(
                package,
                row,
                bindings,
                target,
                &mut reachable,
                &mut pending,
                &mut requirements,
            )?;
            resolved_calls.insert(implementation.clone(), resolved);
            let source = row["canonical_body"].as_str().expect("native main source");
            if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
                records.add_source(source)?;
            }
            records.add_constant_source(source)?;
            let params = signature["parameters"]
                .as_array()
                .ok_or_else(|| invalid("missing main signature"))?;
            if signature["result"] != "ExitStatus" {
                return Err(invalid("expected ordinary main with an ADR-032 signature"));
            }
            let (declaration, arguments) = match params.as_slice() {
                [] => (quote!(), quote!()),
                [param] if param["type"] == "LaunchArgs" => {
                    requirements.requires_std = true;
                    let name: syn::Ident =
                        syn::parse_str(param["name"].as_str().unwrap_or("")).map_err(validation)?;
                    (
                        quote!(#name: LaunchArgs),
                        quote!(std::env::args_os()
                            .skip(1)
                            .map(std::os::unix::ffi::OsStringExt::into_vec)
                            .collect()),
                    )
                }
                _ => return Err(invalid("unsupported ordinary main parameters")),
            };
            functions.push(native_record::Function {
                owner: owners.get(implementation).cloned().flatten(),
                name: format_ident!("llmlang_main"),
                public: false,
                item: parse_quote!(fn llmlang_main(#declaration) -> ExitStatus #body),
            });
            main_wrapper = quote!(fn main() { std::process::exit(llmlang_main(#arguments)); });
        } else if is_syscall_wrapper(package_name, row) {
            let (_, name) = export
                .rsplit_once('.')
                .ok_or_else(|| invalid("missing native namespace"))?;
            let call = Syscall {
                owner: package_name.to_owned(),
                ..native_call(name, package, row)?
            };
            let symbol = call.symbol();
            symbols.insert(export, symbol.to_string());
            reachable.insert(symbol, call);
        } else {
            symbols.insert(export, source_symbol(implementation).to_string());
            pending.insert(implementation.clone());
            public_sources.insert(implementation.clone());
        }
    }
    loop {
        if reachable.is_empty() && pending.is_empty() {
            for hash in records.cleanup_records(package)? {
                if let std::collections::btree_map::Entry::Vacant(entry) = cleanups.entry(hash) {
                    let implementation = cleanup_provider(package, bindings, owners, entry.key(), target)?;
                    if !emitted.contains(&implementation) {
                        pending.insert(implementation.clone());
                    }
                    entry.insert(implementation);
                }
            }
            if pending.is_empty() {
                break;
            }
        }
        if let Some((name, call)) = reachable.pop_first() {
            if !emitted_syscalls.insert(name.clone()) {
                continue;
            }
            let row = &package.tables["functions"][&call.implementation];
            require_function_target(row, target)?;
            let (implementation, resolved) = syscall_target(&call.owner, package, row, bindings, target)?;
            let target = source_symbol(&implementation);
            pending.insert(implementation);
            resolved_calls.insert(call.implementation, resolved);
            let number = call.number;
            let params: Vec<_> = (0..call.types.len())
                .map(|index| format_ident!("word_{index}"))
                .collect();
            let words = (0..6).map(|index| {
                params
                    .get(index)
                    .map_or_else(|| quote!(0), |id| quote!(#id))
            });
            source.push_str(
                &quote! {
                    pub unsafe fn #name(#(#params: usize),*) -> isize {
                        unsafe { #target(#number as usize, #(#words),*) }
                    }
                }
                .to_string(),
            );
            continue;
        }
        let implementation = pending.pop_first().unwrap();
        if !emitted.insert(implementation.clone()) {
            continue;
        }
        let row = &package.tables["functions"][&implementation];
        if let Some(import) = c_abi::import_declaration(package, row)? {
            require_function_target(row, target)?;
            let typed = package.function_signature(row).map_err(validation)?.typed;
            records.add_signature(&typed);
            let kinds = typed["parameters"].as_array().expect("parsed signature").iter()
                .map(|parameter| &parameter["type"]).chain([&typed["result"]])
                .cloned().collect::<Vec<_>>();
            let key = (import.archive_sha256.clone(), import.symbol.clone());
            if import_signatures.insert(key, kinds.clone()).is_some_and(|prior| prior != kinds) {
                return Err(validation(format!("conflicting C import signatures for {}", import.symbol)));
            }
            source.push_str(&c_abi::emit_import(package, row, &import, public_sources.contains(&implementation))?.to_string());
            imports.insert(implementation.clone(), import);
            resolved_calls.insert(implementation, BTreeSet::new());
            requirements.requires_std = true;
            continue;
        }
        let (body, resolved) = lower_body(
            package,
            row,
            bindings,
            target,
            &mut reachable,
            &mut pending,
            &mut requirements,
        )?;
        let signature = package.function_signature(row).map_err(validation)?;
        let async_prefix = (signature.callable_kind() == llmlang_spg::CallableKind::Async)
            .then(|| quote!(async));
        let suspending = signature.callable_kind() == llmlang_spg::CallableKind::Suspending;
        let signature = signature.typed;
        let source = row["canonical_body"].as_str().expect("native function source");
        records.add_signature(&signature);
        if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
            records.add_source(source)?;
        }
        records.add_constant_source(source)?;
        let parameters = signature["parameters"]
            .as_array()
            .ok_or_else(|| invalid("missing native library parameters"))?;
        let version = &package.manifest.language_version;
        requirements.host_threads |= parameters.iter()
            .map(|parameter| &parameter["type"])
            .chain(std::iter::once(&signature["result"]))
            .filter_map(Value::as_str)
            .any(|kind| host_thread::rust_type(version, kind).is_some());
        requirements.local_tasks |= parameters.iter()
            .map(|parameter| &parameter["type"])
            .chain(std::iter::once(&signature["result"]))
            .filter_map(Value::as_str)
            .any(|kind| host_thread::local_task_type(version, kind).is_some());
        requirements.stackful |= parameters.iter().any(|parameter|
            parameter["type"] == "MovableFiberCancelRequestRef");
        let receiver = native_record::receiver_binding(package, row)?;
        let variables = generic_variables(&signature)?;
        let generics = (!variables.is_empty()).then(|| quote!(<#(#variables),*>));
        for kind in parameters.iter().map(|parameter| &parameter["type"]).chain([&signature["result"]]) {
            requirements.managed_regions |= kind.get("managed_region").is_some();
            requirements.requires_io_types |= contains_io_signature_type(kind);
            requirements.requires_io |= kind.as_str().is_some_and(|kind| {
                matches!(kind, "File" | "&mut File")
                    || io_result_type(kind).is_some_and(|(value, _)| value == "File")
            });
        }
        requirements.requires_std |= requirements.requires_io || requirements.managed_regions;
        let parameters = parameters
            .iter()
            .map(|parameter| {
                let kind = signature_rust_type(version, &parameter["type"], true, &variables)?;
                let name = parameter["name"].as_str().unwrap_or("");
                if name == "self" {
                    if let Some((binding, mode)) = &receiver {
                        let mutable = (*mode == llmlang_spg::structure::ReceiverMode::Owned)
                            .then(|| quote!(mut));
                        return Ok(quote!(#mutable #binding: #kind));
                    }
                }
                let name: syn::Ident = syn::parse_str(name).map_err(validation)?;
                Ok(quote!(#name: #kind))
            })
            .collect::<Result<Vec<_>>>()?;
        let mut result = signature_rust_type(version, &signature["result"], false, &variables)?;
        if super::scalar_source::supported_signature(package, row) {
            checked_arithmetic = true;
            result = parse_quote!(core::result::Result<#result, LlmlangError>);
        }
        if suspending {
            result = parse_quote!(core::option::Option<#result>);
        }
        if matches!(
            signature["result"].as_str(),
            Some("ByteVec" | "CStringResult")
        ) {
            requirements.requires_std = true;
        }
        let unsafe_call = requires_unsafe_call(version, &signature, row);
        let safety = (unsafe_call || signature["result"] == "AbiResult").then(|| quote!(unsafe));
        let unsafe_lint = unsafe_call.then(|| quote!(#[deny(unsafe_op_in_unsafe_fn)]));
        let symbol = source_symbol(&implementation);
        let inline = (row["canonical_body"].as_str().is_some_and(|source| {
            uses_register_asm(source) || uses_vector_conversion(source)
        })
            || resolved.iter().any(|call| call.binding.as_ref().is_some_and(|binding| {
            binding.interface.name.starts_with("libm.simd_")
        }))).then(|| quote!(#[inline]));
        functions.push(native_record::Function {
            owner: owners.get(&implementation).cloned().flatten(),
            name: symbol.clone(),
            public: public_sources.contains(&implementation),
            item: parse_quote!(#unsafe_lint #inline #async_prefix #safety fn #symbol #generics (#(#parameters),*) -> #result #body),
        });
        resolved_calls.insert(implementation, resolved);
    }
    let freestanding = main.is_some() && requirements.freestanding();
    let mut translation_unit = String::new();
    if freestanding {
        translation_unit.push_str("#![no_std]\n#![no_main]\n");
    }
    translation_unit.push_str(include_str!("native_runtime.rs"));
    if llmlang_spg::supports_simd(&package.manifest.language_version) {
        translation_unit.push_str(include_str!("native_simd.rs"));
    }
    if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        translation_unit.push_str(include_str!("native_atomic_runtime.rs"));
        if requirements.host_threads {
            translation_unit.push_str(include_str!("native_host_thread.rs"));
        }
        if requirements.host_pthreads {
            translation_unit.push_str(include_str!("native_pthread.rs"));
        }
        if requirements.local_tasks {
            translation_unit.push_str(include_str!("native_local_tasks.rs"));
        }
        if requirements.stackful {
            translation_unit.push_str("\nmod native_fiber_stack {\n");
            translation_unit.push_str(include_str!("native_fiber_stack.rs"));
            translation_unit.push_str("}\n");
        }
    }
    if requirements.managed_regions {
        translation_unit.push_str(include_str!("native_region_runtime.rs"));
    }
    if llmlang_spg::float_kind(&package.manifest.language_version, "F16").is_some() {
        translation_unit.push_str(include_str!("native_small_float.rs"));
    }
    if llmlang_spg::float_kind(&package.manifest.language_version, "F80").is_some() {
        translation_unit.push_str(include_str!("native_f80.rs"));
    }
    if package.manifest.language_version == llmlang_spg::INITIAL_SMALL_FLOAT_LANGUAGE_VERSION {
        translation_unit.push_str("pub use self::{F8E4M3FN as E4M3FN, F8E5M2 as E5M2};\n");
    }
    if freestanding {
        if requirements.libc_errno {
            translation_unit.push_str(include_str!("native_errno_start.rs"));
        } else {
            translation_unit.push_str("fn llmlang_initialize_runtime() {}");
        }
        translation_unit.push_str(include_str!("native_start.rs"));
    } else {
        if requirements.libc_errno {
            if requirements.local_tasks {
                translation_unit.push_str("#[cfg(not(llmlang_shared_context))] use self::__llmlang_local_tasks::current_errno as __llmlang_task_errno;\n");
            } else {
                translation_unit.push_str("#[cfg(not(llmlang_shared_context))] fn __llmlang_task_errno() -> Option<*mut i32> { None }\n");
            }
            translation_unit.push_str(include_str!("native_errno.rs"));
        }
        translation_unit.push_str(include_str!("native_runtime_std.rs"));
        translation_unit.push_str(&main_wrapper.to_string());
    }
    if checked_arithmetic {
        translation_unit.push_str(
            &quote! {
                #[derive(Debug, PartialEq, Eq)]
                pub enum LlmlangError { ArithmeticOverflow, DivisionByZero, InvalidInput }
            }
            .to_string(),
        );
    }
    if requirements.requires_io || requirements.requires_io_types {
        translation_unit.push_str(include_str!("native_io_types.rs"));
    }
    if requirements.requires_io {
        translation_unit.push_str(include_str!("native_io.rs"));
    }
    translation_unit.push_str(&source);
    let (record_source, requires_state_verification) = native_record::emit(package, records, functions, &cleanups)?;
    translation_unit.push_str(&record_source);
    Ok(Output {
        source: translation_unit,
        executable: main.is_some(),
        freestanding,
        exports: json!(symbols),
        calls: resolved_calls,
        imports,
        local_tasks: requirements.local_tasks,
        stackful: requirements.stackful,
        requires_state_verification,
        hosted_errno: requirements.libc_errno && !freestanding,
    })
}

pub(super) fn compile(
    output: &Output, artifact: &Path, c_shared: bool, optimize: bool,
    native_archives: &BTreeMap<String, PathBuf>,
) -> Result<Option<PathBuf>> {
    let directory = tempfile::tempdir()?;
    let archives = c_abi::stage_archives(&output.imports, native_archives, directory.path())?;
    let source = directory.path().join("package.rs");
    fs::write(&source, &output.source)?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut compiler = Command::new(&rustc);
    compiler.current_dir(directory.path()).args([
        "--edition=2021",
        "--target",
        "x86_64-unknown-linux-gnu",
        "-C",
        "target-cpu=x86-64",
        "--crate-name",
        "llmlang_native",
        "--crate-type",
        if c_shared { "cdylib" } else if output.executable { "bin" } else { "rlib" },
        "-C",
        "overflow-checks=yes",
    ]);
    if !archives.is_empty() {
        compiler.arg("-L").arg(directory.path());
        for archive in archives {
            compiler.arg("-l").arg(format!("static={archive}"));
        }
        if c_shared {
            compiler.args(["-C", "link-arg=-Wl,-z,defs"]);
        }
    }
    if output.executable {
        compiler.args(["-C", "debuginfo=2"]);
    }
    if output.stackful {
        compiler.args(["--cfg", "llmlang_stackful"]);
    }
    if c_shared {
        compiler.args(["-C", "panic=abort", "-C", "relocation-model=pic"]);
    }
    if optimize && !output.freestanding {
        compiler.args(["-C", "opt-level=3"]);
    }
    if output.freestanding {
        compiler.args([
            "-C",
            "panic=abort",
            "-C",
            "opt-level=s",
            "-C",
            "relocation-model=static",
            "-C",
            "link-arg=-nostartfiles",
            "-C",
            "link-arg=-static",
        ]);
    }
    let provider = if (c_shared || output.executable) && (output.hosted_errno || output.local_tasks) {
        let provider_source = include_str!("native_errno_provider.rs");
        let identity = Sha256::digest(provider_source);
        let library = format!("llmlang_context_v1_{identity:x}");
        let soname = format!("lib{library}.so");
        let provider = artifact.with_file_name(&soname);
        let input = directory.path().join("context.rs");
        fs::write(&input, provider_source)?;
        run_build_tool(
            Command::new(&rustc)
                .current_dir(directory.path())
                .args([
                    "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
                    "--crate-name", "llmlang_errno_context", "--crate-type", "cdylib",
                    "-C", "panic=abort", "-C", "opt-level=2",
                ])
                .arg("-C")
                .arg(format!("link-arg=-Wl,-soname,{soname}"))
                .arg("-o").arg(&provider).arg(input),
        )?;
        compiler.args(["--cfg", "llmlang_shared_context", "-L"])
            .arg(provider.parent().expect("artifact directory"))
            .arg("-l").arg(format!("dylib={library}"))
            .args(["-C", "link-arg=-Wl,-rpath,$ORIGIN"]);
        Some(provider)
    } else {
        None
    };
    run_build_tool(compiler.arg("-o").arg(artifact).arg(&source))?;
    Ok(provider)
}

fn run_build_tool(command: &mut Command) -> Result<()> {
    super::run_timing::measure("compiler", "rustc", || {
        let program = command.get_program().to_string_lossy().into_owned();
        let result = command
            .output()
            .map_err(|error| ServerError::new("BuildFailed", format!("{program}: {error}")))?;
        if !result.status.success() {
            return Err(ServerError::new(
                "BuildFailed",
                format!(
                    "{program}: {}",
                    String::from_utf8_lossy(&result.stderr).trim()
                ),
            ));
        }
        Ok(())
    })
}

pub(super) fn split_debug(artifact: &Path, name: &str) -> Result<PathBuf> {
    let objcopy = std::env::var_os("OBJCOPY").unwrap_or_else(|| "objcopy".into());
    let extracted = artifact.with_extension("debug");
    run_build_tool(
        Command::new(&objcopy)
            .arg("--only-keep-debug")
            .arg(artifact)
            .arg(&extracted),
    )?;
    let digest = Sha256::digest(fs::read(&extracted)?);
    let debug = artifact.with_file_name(format!("{name}.{digest:x}.debug"));
    fs::rename(extracted, &debug)?;
    let mut debuglink = OsString::from("--add-gnu-debuglink=");
    debuglink.push(&debug);
    run_build_tool(
        Command::new(&objcopy)
            .arg("--strip-all")
            .arg(debuglink)
            .arg(artifact),
    )?;
    Ok(debug)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_bindings_by_specificity_and_reports_overlapping_partial_matches() {
        let mut binding = InterfaceBinding {
            associated: false,
            pin: InterfacePin {
                name: "example.write".into(),
                version_hash: "version".into(),
                interface_hash: "interface".into(),
                required_contract_hash: "contract".into(),
            },
            version: "1".into(),
            implementations: BTreeMap::new(),
        };
        let mut functions = llmlang_spg::Rows::new();
        for (arch, os, implementation) in [
            ("", "", "portable"),
            ("x86_64", "", "architecture-only"),
            ("", "linux", "os-only"),
            ("x86_64", "linux", "exact"),
            ("aarch64", "ios", "device"),
            ("aarch64", "ios-simulator", "simulator"),
        ] {
            functions.insert(implementation.into(), json!({"arch": "", "os": ""}));
            binding
                .implementations
                .entry(arch.into())
                .or_default()
                .insert(os.into(), implementation.into());
        }
        for (target, selected) in [
            (LINUX_X86_64, (LINUX_X86_64, "exact")),
            (("x86_64", "windows"), (("x86_64", ""), "architecture-only")),
            (("i686", "linux"), (("", "linux"), "os-only")),
            (("aarch64", "android"), (("", ""), "portable")),
            (("aarch64", "ios"), (("aarch64", "ios"), "device")),
            (
                ("aarch64", "ios-simulator"),
                (("aarch64", "ios-simulator"), "simulator"),
            ),
        ] {
            assert_eq!(binding.select(target, &functions).unwrap(), selected);
        }
        binding
            .implementations
            .get_mut("x86_64")
            .unwrap()
            .remove("linux");
        let error = binding.select(LINUX_X86_64, &functions).unwrap_err();
        assert_eq!(error.code, "AmbiguousBinding");
        assert!(error
            .message
            .contains(r#"("x86_64", "") and ("", "linux")"#));
        functions.get_mut("architecture-only").unwrap()["os"] = json!("windows");
        assert_eq!(
            binding.select(LINUX_X86_64, &functions).unwrap(),
            (("", "linux"), "os-only"),
        );
    }

    #[test]
    fn builtin_references_ignore_comments_and_literals() {
        assert_eq!(
            referenced_builtin(r#"{ /* builtin__trap() */ let name = "builtin__trap"; }"#).unwrap(),
            None,
        );
        assert_eq!(
            referenced_builtin("{ wrapper::<u32>(qualified::r#builtin__size_of::<u32>()); }")
                .unwrap()
                .as_deref(),
            Some("builtin__size_of"),
        );
    }

    #[test]
    fn recognizes_syscall_wrappers_under_both_package_names() {
        let wrapper =
            json!({"canonical_body": "{\n    builtin::syscall(257, df, path, flags, mode)\n}"});
        let plain = json!({"canonical_body": "{ () }"});
        for name in ["syscalls", "linux.syscalls"] {
            assert!(is_syscall_wrapper(name, &wrapper));
            assert!(!is_syscall_wrapper(name, &plain));
        }
        assert!(!is_syscall_wrapper("other", &wrapper));
        assert!(!is_syscall_wrapper("other", &plain));
    }

    #[test]
    fn direct_calls_reject_syscall_wrapper_callees() {
        let wrapper = json!({"canonical_body": "{ builtin::syscall(3, fd) }", "arch": "", "os": ""});
        let error = check_direct_target(&wrapper).unwrap_err();
        assert_eq!(error.message, "platform-dependent calls require a binding");
        check_direct_target(&json!({"canonical_body": "{ () }", "arch": "", "os": ""})).unwrap();
    }

    #[test]
    fn source_calls_treat_wrapper_bodies_as_syscalls_under_both_package_names() {
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let signature = json!({"parameters": [], "result": "I64"});
        let signature_hash = package.stage_function_signature(&signature).unwrap();
        let row = json!({
            "canonical_body": "{ builtin::syscall(257, df, path, flags, mode) }",
            "function_signature_hash": signature_hash,
        });
        let catalog = BTreeMap::new();
        for owner in ["syscalls", "linux.syscalls"] {
            let calls = source_calls(owner, &package, &row, &catalog).unwrap();
            assert_eq!(calls.names, BTreeSet::from(["builtin::syscall".into()]));
            assert!(calls.safe_names.is_empty());
        }
        let calls = source_calls("other", &package, &row, &catalog).unwrap();
        assert!(calls.safe_names.contains("builtin::syscall"));
    }

    #[test]
    fn resource_operations_accept_both_syscall_call_spellings() {
        use crate::native_resource::Operation;
        for openat in ["linux::syscalls::openat", "syscalls::openat"] {
            let acquire = syn::parse_str::<syn::ExprCall>(&format!(
                "resource::acquire(Record {{ data: 0 }}, unsafe {{ {openat}(df, path, flags, mode) }})"
            ))
            .unwrap();
            Operation::Acquire.validate(&acquire).unwrap();
        }
        for close in ["linux::syscalls::close", "syscalls::close"] {
            let release = syn::parse_str::<syn::ExprCall>(&format!(
                "resource::release(resource, |fd| unsafe {{ {close}(fd) }})"
            ))
            .unwrap();
            Operation::Release.validate(&release).unwrap();
        }
        let foreign = syn::parse_str::<syn::ExprCall>(
            "resource::acquire(Record { data: 0 }, unsafe { other::openat(df, path, flags, mode) })",
        )
        .unwrap();
        assert!(Operation::Acquire.validate(&foreign).is_err());
        let foreign_release = syn::parse_str::<syn::ExprCall>(
            "resource::release(resource, |fd| unsafe { other::close(fd) })",
        )
        .unwrap();
        assert!(Operation::Release.validate(&foreign_release).is_err());
    }
}
