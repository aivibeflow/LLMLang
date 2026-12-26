//! Lower a package to a temporary Rust translation unit for a native target.

use super::{
    builtin::{self, atomic, c_pointer_intrinsic, cpu_feature, errno, host_thread,
        register_asm_name, register_asm_template,
        source_operation, uses_cpu_supports, uses_source_primitive, uses_vector_conversion,
        uses_register_asm, vector_conversion, SourceOperation},
    bitcast, c_abi, invalid,
    native_methods, native_record,
    obligations::{CallsByCaller, ResolvedCall},
    validation, Package, Path, Result, ServerError, BUILTIN,
};
mod shared_action;
mod direct_await;
pub(super) mod scheduling;
mod submitted;
mod checked_callback;
pub(super) mod dependent_tail;
pub(super) mod fixed_output_address;
mod hosted_main;
#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
pub(crate) mod adapter_probe;
#[cfg(test)]
pub(super) mod movable_handoff;
pub(super) mod cleanup_edge;
mod cleanup_lowering;
pub(super) mod cleanup_verification;
pub(super) mod provider_cleanup;
mod pinned_heavy_loop;
pub(super) use pinned_heavy_loop::{PinnedHeavyLoop, PinnedHeavyPolicy};
#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
pub(super) use pinned_heavy_loop::execute_experimental_pair;
#[cfg(test)]
pub(super) use pinned_heavy_loop::{LifecycleProbe, ProvedLifecycle};

#[cfg(test)]
pub(super) enum PinnedProbe<'a> {
    Pair(PinnedPairProbe<'a>),
    Lifecycle(LifecycleProbe<'a>),
}

#[cfg(test)]
pub(super) struct PinnedPairProbe<'a> {
    pub(super) entries: [(&'a str, &'a str); 2],
    pub(super) prepared: &'a mut Option<[native_record::Function; 2]>,
}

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

#[derive(Clone)]
#[cfg_attr(test, derive(Debug, Eq, PartialEq))]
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
    Errno(errno::Primitive),
    Syscall(Syscall),
    Operation(SourceOperation),
    Source {
        implementation: String,
        arity: usize,
        raw_abi: bool,
        borrowed_arguments: BTreeMap<usize, ArgumentBorrow>,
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
    if owner == BUILTIN {
        if let Some(name) = super::unified_source::primitive_name(row)? {
            return Ok(name == builtin::SYSCALL || name.starts_with(errno::PREFIX) || llmlang_spg::primitive::hosted_signature(name).is_some());
        }
    }
    Ok(llmlang_spg::is_c_import(row) || is_syscall_wrapper(owner, row)
        || (owner == BUILTIN
            && builtin::find_builtin(row["canonical_body"].as_str().unwrap_or_default(), |name| {
                name == builtin::SYSCALL || name.starts_with(atomic::PREFIX) || host_thread::raw_name(name) || name.starts_with(errno::PREFIX)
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
    !name.starts_with(builtin::PREFIX)
        && bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub(super) type Target<'a> = (&'a str, &'a str);
pub(super) const SLICE_LEN: &str = "slice::len";

pub(super) const LINUX_I686: Target<'static> = ("i686", "linux");
pub(super) const LINUX_X86_64: Target<'static> = ("x86_64", "linux");
pub(super) const MACOS_AARCH64: Target<'static> = ("aarch64", "macos");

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

pub(super) fn require_function_target(row: &Value, target: Target<'_>) -> Result<()> {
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

pub(super) fn slice_len_is_intrinsic(version: &str, catalog: &Catalog) -> bool {
    collection_operation_is_intrinsic(SLICE_LEN, version, catalog)
}

fn collection_operation_supported(name: &str, version: &str) -> bool {
    if name == FD_WRITE {
        return matches!(version, llmlang_spg::LANGUAGE_VERSION | llmlang_spg::UNSIGNED_LANGUAGE_VERSION);
    }
    version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || matches!(version, llmlang_spg::LANGUAGE_VERSION | llmlang_spg::UNSIGNED_LANGUAGE_VERSION)
            && matches!(name, VECTOR_NEW | VECTOR_RESERVE | VECTOR_PUSH | SLICE_LEN)
}

pub(super) fn collection_operation_is_intrinsic(name: &str, version: &str, catalog: &Catalog) -> bool {
    collection_operation_supported(name, version)
        && name.split_once("::").is_some_and(|(namespace, symbol)| {
            !catalog.values().any(|binding| {
                binding.pin.name.rsplit_once('.') == Some((namespace, symbol))
            })
        })
}

pub(super) fn f80_words_operation(name: &str) -> Option<(&'static str, &'static [&'static str])> {
    match name {
        "f80::sign_exponent" => Some(("sign_exponent", &["F80"])),
        "f80::significand" => Some(("significand", &["F80"])),
        "f80::from_words" => Some(("from_canonical_words", &["U16", "U64"])),
        _ => None,
    }
}

fn registered_thread_operation(name: &str) -> Option<(&'static str, usize, bool)> {
    match name {
        "thread::start_unregistered" => Some(("start_unregistered", 2, true)),
        "thread::register_started" => Some(("register_started", 1, false)),
        "thread::claim_registered" => Some(("claim_registered", 1, true)),
        "thread::wait_claimed" => Some(("wait_claimed", 1, false)),
        _ => None,
    }
}

fn archived_copy_storage(version: &str, source: &str, catalog: &Catalog) -> bool {
    super::upgrade::archived_syscall_copy_uses_storage(version, source)
        && ["allocation::values", "allocation::push", "c_string::from_terminated", SLICE_LEN]
            .into_iter().all(|operation| collection_operation_is_intrinsic(
                operation, llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION, catalog,
            ))
}

fn hosted_storage_operation(name: &str) -> Option<(&'static str, usize)> {
    match name {
        "allocation::try_bytes" => Some(("llmlang_allocate_bytes", 1)),
        "allocation::bytes_mut" => Some(("llmlang_allocation_bytes_mut", 1)),
        "allocation::try_values" => Some(("llmlang_allocate_values", 1)),
        "allocation::values" => Some(("llmlang_allocate_values_or_abort", 1)),
        "allocation::push" => Some(("llmlang_allocation_push", 2)),
        "allocation::pop" => Some(("llmlang_allocation_pop", 1)),
        "allocation::len" => Some(("llmlang_allocation_len", 1)),
        "allocation::capacity" => Some(("llmlang_allocation_capacity", 1)),
        "allocation::prefix" => Some(("llmlang_allocation_prefix", 1)),
        "allocation::into_values" => Some(("llmlang_allocation_into_values", 1)),
        "c_string::from_terminated" => Some(("llmlang_c_string_from_terminated", 1)),
        "c_string::nul_error" => Some(("llmlang_c_string_nul_error", 2)),
        "allocation::into_utf8" => Some(("llmlang_allocation_into_utf8", 1)),
        "allocation::reserve" => Some(("llmlang_allocation_reserve", 2)),
        "text::bytes" => Some(("llmlang_text_bytes", 1)),
        "text::take_bytes" => Some(("llmlang_text_take_bytes", 1)),
        "text::encode_scalar" => Some(("llmlang_text_encode_scalar", 2)),
        _ => None,
    }
}

fn uses_hosted_collection(kind: &Value) -> bool {
    match kind {
        Value::String(spelling) => spelling
            .split(|character: char| !character.is_ascii_alphanumeric() && character != '_')
            .any(|identifier| matches!(identifier, "Allocation" | "ByteAllocation" | "Text")),
        Value::Array(values) => values.iter().any(uses_hosted_collection),
        Value::Object(fields) => fields.values().any(uses_hosted_collection),
        _ => false,
    }
}

fn hosted_collection_type(version: &str, spelling: &str) -> Result<Option<Type>> {
    if version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return Ok(None);
    }
    if let Some(inner) = spelling.strip_prefix("&mut ") {
        let inner = hosted_collection_type(version, inner)?;
        return Ok(inner.map(|kind| parse_quote!(&mut #kind)));
    }
    if spelling == "ByteAllocation" {
        return Ok(Some(parse_quote!(ByteAllocation)));
    }
    if spelling == "Char" {
        return Ok(Some(parse_quote!(char)));
    }
    if spelling == "Text" {
        return Ok(Some(parse_quote!(String)));
    }
    if let Some(element) = spelling
        .strip_prefix("Allocation<")
        .and_then(|kind| kind.strip_suffix('>'))
    {
        let kind = library_type(version, &json!(element), false)?;
        return Ok(Some(parse_quote!(Allocation<#kind>)));
    }
    if let Some(inner) = spelling
        .strip_prefix("Option<")
        .and_then(|kind| kind.strip_suffix('>'))
    {
        let inner = hosted_collection_type(version, inner)?;
        return Ok(inner.map(|kind| parse_quote!(Option<#kind>)));
    }
    Ok(None)
}

pub(super) const ITERATOR_FROM_FN: &str = "iterator::from_fn";
pub(super) const SLICE_SPLIT_FIRST_MUT: &str = "slice::split_first_mut";
pub(super) const OPTION_TAKE: &str = "option::take";
pub(super) const ITERATOR_INTO_ITER: &str = "iterator::into_iter";
pub(super) const VALUE_CLONE: &str = "value::clone";
const FD_WRITE: &str = "fd::write";
const VECTOR_NEW: &str = "vector::new";
pub(super) const VECTOR_RESERVE: &str = "vector::reserve";
pub(super) const VECTOR_PUSH: &str = "vector::push";

fn collection_operation(name: &str) -> Option<(&'static str, usize)> {
    match name {
        SLICE_LEN => Some(("len", 1)),
        "slice::as_c_str" => Some(("as_c_str", 1)),
        "slice::split_at_mut" => Some(("split_at_mut_checked", 2)),
        SLICE_SPLIT_FIRST_MUT => Some(("split_first_mut", 1)),
        OPTION_TAKE => Some(("take", 1)),
        ITERATOR_FROM_FN => Some(("from_fn", 1)),
        ITERATOR_INTO_ITER => Some(("into_iter", 1)),
        VALUE_CLONE => Some(("clone", 1)),
        FD_WRITE => Some(("write", 2)),
        VECTOR_NEW => Some(("new", 0)),
        VECTOR_RESERVE => Some(("reserve", 2)),
        VECTOR_PUSH => Some(("push", 2)),
        _ => None,
    }
}

#[derive(Default)]
pub(super) struct CallBindings {
    // Populated only by the private pre-publication replay.
    pub scoped_read: Option<super::memory_read::lowering::Plan>,
    // Authoring and replay use the same owner attribution as native emission.
    pub cleanup_owners: BTreeMap<String, Option<String>>,
    pub callbacks: super::publication::CallbackSelections,
    pub statics: super::native_static::Plan,
    pub foreign: Option<BTreeMap<String, super::unified_native::ForeignSlot>>,
    pub package_links: BTreeMap<(String, llmlang_spg::canonical_ast::PackageCall), String>,
    pub dependent_bindings: BTreeMap<(String, llmlang_spg::canonical_ast::PackageCall), super::obligations::ResolvedBinding>,
    pub file_cleanups: BTreeMap<String, super::native_resource::stdio_shape::NativeRelease>,
    pub file_acquisitions: BTreeMap<String, super::native_resource::stdio_shape::NativeAcquisition>,
    pub file_closes: BTreeMap<String, super::native_resource::affine::owned_close::NativeClose>,
    pub file_opens: BTreeMap<String, super::file_open_native::Plan>,
    pub imported_byte_constructions: BTreeMap<String, (Vec<ResolvedCall>, llmlang_spg::canonical_ast::PackageCall)>,
    pub file_seeks: BTreeMap<String, super::file_seek_native::admission::AdmissionInput>,
    pub file_transfers: BTreeMap<String, super::read_prefix::NativeFileTransfer>,
    pub file_write_loops: BTreeMap<String, super::write_all::Plan>,
    pub errno_adapters: BTreeMap<String, super::errno_adapter::Plan>,
    pub literal_writes: BTreeMap<String, super::write_loop::Plan>,
    pub stdio_entries: BTreeMap<String, super::stdio_entry::Plan>,
    pub stdio_forwards: BTreeMap<String, super::bootstrap_stdio_forward::Plan>,
    pub reserved_renderers: BTreeMap<String, super::startup_frame::reserved_output::Plan>,
    pub layout_sizes: BTreeMap<String, super::layout_size::CheckedSize>,
    #[cfg(test)]
    pub byte_transfer_comparisons: BTreeMap<String, ResolvedCall>,
    #[cfg(test)]
    pub ordinary_validator_comparisons: BTreeMap<String, super::frame_validator::active_native_comparison::ordinary_body_comparison::ordinary_native_assembly::Input>,
    pub interfaces: BTreeMap<String, std::sync::Arc<Catalog>>,
    pub syscall_contracts: super::syscall_contracts::Catalogs,
}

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
    resource_boundaries: BTreeMap<String, BTreeSet<super::native_resource::Operation>>,
    non_stdio_acquisitions: BTreeSet<String>,
    callable_parameters: BTreeSet<String>,
    catalog: Option<&'a Catalog>,
    target: Option<Target<'a>>,
    atomic_arguments: BTreeMap<String, Vec<Vec<Option<String>>>>,
    thread_arguments: BTreeMap<String, Vec<Vec<host_thread::ArgumentShape>>>,
    direct: BTreeSet<ResolvedCall>,
    untruncated_direct: BTreeSet<ResolvedCall>,
    untruncated_names: BTreeSet<String>,
    awaited_names: BTreeSet<String>,
    awaited_direct: BTreeSet<ResolvedCall>,
    awaited_callbacks: BTreeSet<(String, String)>,
    closure_names: BTreeSet<String>,
    closure_direct: BTreeSet<ResolvedCall>,
    offload_names: BTreeSet<String>,
    offload_direct: BTreeSet<ResolvedCall>,
    deferred_entry: bool,
    discarded_callback: bool,
    closure_depth: usize,
    fiber_entry: Option<(FiberEntryKind, String)>,
    fiber_entry_names: BTreeMap<String, BTreeSet<(FiberEntryKind, String)>>,
    fiber_entry_direct: BTreeMap<ResolvedCall, BTreeSet<(FiberEntryKind, String)>>,
    ordinary_names: BTreeSet<String>,
    ordinary_direct: BTreeSet<ResolvedCall>,
    thread_block: ThreadBlockSummary,
    block_depth: usize,
    owned_parameters: BTreeMap<String, String>,
    local_cleanup_records: BTreeSet<String>,
    submissions: submitted::Submissions,
    unsafe_depth: usize,
    safe_names: BTreeSet<String>,
    safe_direct: BTreeSet<ResolvedCall>,
    callable_kind: llmlang_spg::CallableKind,
    error: Option<ServerError>,
    archived_copy_storage: bool,
    language_version: &'a str,
    package: Option<&'a Package>,
    constant_package: Option<&'a Package>,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum FiberEntryKind {
    Pinned,
    PinnedCompletionBorrow,
    Movable,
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
    let operand = |name: &str| llmlang_spg::c_callback_record(name)
        .map_or_else(|| json!(name), |(pin, _)| json!({"struct_impl_hash":pin}));
    let parameters = parameters.into_iter().map(|name| library_type(version, &operand(name), true))
        .collect::<Result<Vec<_>>>()?;
    let result = library_type(version, &operand(result), false)?;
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

pub(super) fn uses_native_operation(source: &str, language_version: &str) -> bool {
    fn scan(tokens: TokenStream, native_interfaces: bool, bitcasts: bool) -> bool {
        let nodes: Vec<_> = tokens.into_iter().collect();
        nodes.iter().any(|token| {
            matches!(token, TokenTree::Group(group) if scan(group.stream(), native_interfaces, bitcasts))
                || matches!(token, TokenTree::Literal(value) if value.to_string().ends_with("f80"))
                || native_interfaces && matches!(token, TokenTree::Ident(name)
                    if name == "c_invoke" || name == "CFunction" || c_pointer_intrinsic(&name.to_string()).is_some()
                        || builtin::region_intrinsic(&name.to_string())
                        || llmlang_spg::c_pointer_constructor(&name.to_string()))
        }) || bitcasts && nodes.windows(4).any(|path| {
            matches!(path, [TokenTree::Ident(name), TokenTree::Punct(first),
                TokenTree::Punct(second), TokenTree::Punct(open)]
                if name == bitcast::NAME && first.as_char() == ':' && second.as_char() == ':'
                    && open.as_char() == '<')
        }) || nodes.windows(4).any(|path| {
            matches!(path, [TokenTree::Ident(owner), TokenTree::Punct(first),
                TokenTree::Punct(second), TokenTree::Ident(name)]
                if first.as_char() == ':' && second.as_char() == ':'
                    && ((owner == BUILTIN && name.to_string().starts_with("atomic_"))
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
        || source.parse::<TokenStream>().is_ok_and(|tokens| scan(tokens, native_interfaces, bitcast::supports(language_version)))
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

const EXPLICIT_F80_TRUNCATION: &str =
    "F80 to integer conversion requires an explicit libm::trunc_f80(value) or libm::truncl(value) argument";

fn requires_explicit_f80_truncation(package: &Package, callee: &Value, required: &str) -> Result<bool> {
    let provided = callee["provided_contract_hash"].as_str().expect("provided contract");
    Ok(super::float_verification::integral_conversion(package, callee, required)?.is_some()
        || provided != required && super::float_verification::integral_conversion(package, callee, provided)?.is_some())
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
    // An initializer can transfer one of several branch results into
    // this scope. Check every potential result, not just the first arm.
    fn owned_results(&self, expr: &Expr) -> BTreeSet<String> {
        fn tail(block: &syn::Block) -> Option<&Expr> {
            match block.stmts.last()? {
                syn::Stmt::Expr(value, None) => Some(value),
                _ => None,
            }
        }
        let mut records = BTreeSet::new();
        let mut pending = vec![expr];
        while let Some(value) = pending.pop() {
            match value {
                Expr::Paren(p) => pending.push(&p.expr),
                Expr::Block(b) => pending.extend(tail(&b.block)),
                Expr::If(branch) => {
                    pending.extend(tail(&branch.then_branch));
                    if let Some((_, other)) = &branch.else_branch {
                        pending.push(other);
                    }
                }
                Expr::Match(branch) => pending.extend(branch.arms.iter().map(|arm| arm.body.as_ref())),
                _ => records.extend(self.owned_initializer(value)),
            }
        }
        records
    }

    // This only identifies already selected record results. Normal source
    // resolution still validates each call, signature, target and contract.
    fn owned_initializer(&self, expr: &Expr) -> Option<String> {
        if let Some(hash) = native_record::exact_record_literal(expr) {
            return Some(hash);
        }
        let package = self.package?;
        if package.tables["structures"].is_empty() {
            return None;
        }
        let mut operand = expr;
        while let Expr::Paren(p) = operand { operand = &p.expr; }
        let polled = matches!(operand, Expr::Await(_));
        if let Expr::Await(poll) = operand {
            operand = &poll.base;
            while let Expr::Paren(p) = operand { operand = &p.expr; }
        }
        let Expr::Call(call) = operand else { return None };
        let Expr::Path(path) = call.func.as_ref() else { return None };
        let functions = &package.tables["functions"];
        let name = call_spelling(&path.path);
        let row = if name == "call" {
            functions.get(&direct_pin(call).ok()?.callee_impl_hash)?
        } else {
            let binding = interface_call(&name, self.catalog?).ok()?;
            let (_, implementation) = binding.select(self.target?, functions).ok()?;
            functions.get(implementation)?
        };
        let signature = package.function_signature(row).ok()?;
        if polled != (signature.callable_kind() == llmlang_spg::CallableKind::Async) {
            return None;
        }
        signature.typed["result"]["struct_impl_hash"].as_str().map(str::to_owned)
    }

    fn visit_fiber_entry(&mut self, argument: &mut Expr, movable: bool, runner: &str) {
        if let Expr::Closure(closure) = argument {
            if closure.inputs.is_empty() && closure.asyncness.is_none()
                && closure.constness.is_none() && closure.lifetimes.is_none()
                && closure.movability.is_none() && closure.attrs.is_empty()
                && matches!(closure.output, syn::ReturnType::Default)
            {
                if let Expr::Call(call) = closure.body.as_mut() {
                    if let Expr::Path(path) = call.func.as_ref() {
                        let name = call_spelling(&path.path);
                        let prefix = match name.as_str() {
                            "call" => Some(2),
                            name if name.contains("::") => Some(0),
                            _ => None,
                        };
                        let entry = prefix.and_then(|prefix| match call.args.len().checked_sub(prefix) {
                            Some(0) if movable => Some(FiberEntryKind::Movable),
                            Some(0) => Some(FiberEntryKind::Pinned),
                            Some(1) if !movable && matches!(call.args.last(), Some(Expr::Reference(borrow))
                                if borrow.attrs.is_empty() && borrow.mutability.is_none()
                                    && matches!(borrow.expr.as_ref(), Expr::Path(local)
                                        if local.attrs.is_empty() && local.qself.is_none()
                                            && local.path.get_ident().is_some())) =>
                            {
                                Some(FiberEntryKind::PinnedCompletionBorrow)
                            }
                            _ => None,
                        });
                        if let Some(entry) = entry {
                            self.fiber_entry = Some((entry, runner.into()));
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
                    self.awaited_callbacks.extend(literal_task_callback(operand));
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

    fn visit_block_mut(&mut self, block: &mut syn::Block) {
        if self.closure_depth == 0 {
            if let Some(package) = self.package {
                match native_record::scope_owned_records(
                    package, block, self.block_depth == 0, &self.owned_parameters, |value| self.owned_results(value),
                ) {
                    Ok(records) => self.local_cleanup_records.extend(records),
                    Err(error) => { self.error.get_or_insert(error); }
                }
            }
        }
        self.block_depth += 1;
        visit_mut::visit_block_mut(self, block);
        self.block_depth -= 1;
    }

    fn visit_stmt_mut(&mut self, statement: &mut syn::Stmt) {
        if self.package.is_some() && self.closure_depth == 0 {
            let discarded = match statement {
                syn::Stmt::Expr(value, Some(_)) => Some(&*value),
                syn::Stmt::Local(local) if matches!(local.pat, syn::Pat::Wild(_)) => {
                    local.init.as_ref().map(|init| init.expr.as_ref())
                }
                _ => None,
            };
            if let Some(value) = discarded {
                self.local_cleanup_records.extend(self.owned_results(value));
            }
            self.discarded_callback = discarded.and_then(literal_task_callback).is_some();
        }
        visit_mut::visit_stmt_mut(self, statement);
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
            || !record.path.is_ident("pollfd")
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
            let storage_version = if self.archived_copy_storage {
                llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            } else {
                self.language_version
            };
            match hosted_collection_type(storage_version, &spelling) {
                Ok(Some(_)) => return,
                Ok(None) => {}
                Err(error) => {
                    self.error.get_or_insert(error);
                    return;
                }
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
                                        | "U128"
                                        | "Usize"
                                        | "ExitStatus"
                                        | "AbiResult"
                                        | "IoResult"
                                        | "LaunchArgs"
                                        | "String"
                                        | "CString"
                                        | "pollfd"
                                        | "sockaddr"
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
                    | "JoinClaimError::Missing"
                    | "JoinClaimError::SelfJoin"
                    | "TaskChannelReceiveOutcomeI64::Closed"
                    | "TaskChannelReceiveOutcomeI64::TimedOut"
                    | "FiberCompletionWaitOutcome::Ready" | "FiberCompletionWaitOutcome::TimedOut"
                    | "FiberCompletionWaitOutcome::Cancelled" | "FiberCompletionWaitOutcome::Unavailable"
            );
        if (path.qself.is_some()
            || path.path.leading_colon.is_some()
            || path.path.segments.len() > 1)
            && !error_variant
            && !(path.qself.is_none()
                && self.package.and_then(|package| native_record::variant_arity(package, &path.path)) == Some(0))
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
        let fiber_entry = self.fiber_entry.take();
        let deferred_entry = std::mem::take(&mut self.deferred_entry);
        let discarded_callback = std::mem::take(&mut self.discarded_callback);
        if let Expr::Path(path) = call.func.as_ref() {
            let name = call_spelling(&path.path);
            if bitcast::has_type_arguments(&path.path) {
                let checked = if bitcast::supports(self.language_version) {
                    bitcast::Pair::parse(call).map(|_| ())
                } else {
                    Err(validation("bitcast requires the fixed-width unsigned edition or later"))
                };
                if let Err(error) = checked {
                    self.error.get_or_insert(error);
                }
                for operand in &mut call.args {
                    self.visit_expr_mut(operand);
                }
                return;
            }
            if let Some((_, operands)) = f80_words_operation(&name) {
                if !bitcast::supports(self.language_version) {
                    self.error.get_or_insert_with(|| validation("F80 word access requires the fixed-width unsigned edition or later"));
                } else if path.qself.is_some() || path.path.leading_colon.is_some()
                    || path.path.segments.iter().any(|segment| !segment.arguments.is_empty())
                    || !call.attrs.is_empty() || !path.attrs.is_empty() || call.args.len() != operands.len()
                {
                    self.error.get_or_insert_with(|| validation(format!("{name} requires {} operand(s) and no type arguments", operands.len())));
                }
                for operand in &mut call.args {
                    self.visit_expr_mut(operand);
                }
                return;
            }
            if let Some((package, record)) = self.package.zip(native_record::size_query(call)) {
                if let Err(error) = native_record::size_type_hash(package, &record) {
                    self.error.get_or_insert(error);
                }
                return;
            }
            if path.qself.is_some()
                || path.path.leading_colon.is_some()
                || path.path.segments.iter().any(|part| !part.arguments.is_empty())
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
                if let Err(error) = host_thread::check_scoped_scalar_callback(call.args.iter_mut().nth(index), operation, "I64") {
                    self.error.get_or_insert(error);
                }
            }
            if let Some((package, scalar)) = self.package.zip(
                name.strip_prefix("builtin::").and_then(host_thread::fiber_local_key_type)
            ) {
                let checked = host_thread::constant_local_seed(package, call.args.first(), scalar)
                    .and_then(|_| host_thread::check_scoped_scalar_callback(
                        call.args.iter_mut().nth(1), "task-local", scalar,
                    ));
                if let Err(error) = checked {
                    self.error.get_or_insert(error);
                }
            }
            let stackful_offload = name == "builtin::task_fiber_offload_libc_i64";
            let is_offload = stackful_offload
                || matches!(name.as_str(), "builtin::task_offload_i64" | "builtin::task_offload_libc_i64");
            if self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                && builtin::region_intrinsic(&name)
            {
                self.thread_block.include(ThreadBlockSummary::Unknown(vec![name.clone()]));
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
            if let Some(operation) = builtin::resource_intrinsic(&name) {
                self.thread_block.include(ThreadBlockSummary::Unknown(vec![name.clone()]));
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
                        let source = Operation::acquisition_source(&call.args[1])
                            .expect("validated resource acquisition");
                        if !Operation::darwin_stdio_duplicate(&call.args[1]) {
                            self.non_stdio_acquisitions.insert(source.clone());
                        }
                        self.resource_boundaries.entry(source).or_default().insert(operation);
                        self.visit_expr_mut(&mut call.args[1]);
                    }
                    Operation::Get => self.visit_expr_mut(&mut call.args[0]),
                    Operation::Release => {
                        let source = Operation::release_source(&call.args[1])
                            .expect("validated resource release");
                        self.resource_boundaries.entry(source).or_default().insert(operation);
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
                        if let Some(entry) = fiber_entry {
                            self.fiber_entry_direct.entry(pin.clone()).or_default().insert(entry);
                        } else if !deferred_entry {
                            self.ordinary_direct.insert(pin.clone());
                        }
                        if call.args.len() == 3 && !call.args.iter().nth(2).is_some_and(explicit_f80_truncation) {
                            self.untruncated_direct.insert(pin.clone());
                        }
                        self.direct.insert(pin);
                    }
                    Err(error) => {
                        self.error.get_or_insert(error);
                    }
                }
            } else if let Some((_, arity, unsafe_call)) = registered_thread_operation(&name).filter(|_| {
                self.catalog.is_some_and(|catalog| {
                    collection_operation_is_intrinsic(&name, self.language_version, catalog)
                })
            }) {
                let message = if call.args.len() != arity {
                    Some(format!("{name} requires {arity} operand(s)"))
                } else if self.callable_kind != llmlang_spg::CallableKind::Synchronous {
                    Some(format!("{name} can block the OS thread and requires a synchronous body"))
                } else if unsafe_call && self.unsafe_depth == 0 {
                    Some(format!("{name} requires an unsafe block for the hosted thread operation"))
                } else {
                    None
                };
                if let Some(message) = message {
                    self.error.get_or_insert_with(|| validation(message));
                } else {
                    self.thread_block.include(ThreadBlockSummary::MayBlock(vec![name.clone()]));
                }
            } else if let Some(arity) = collection_operation(&name).map(|(_, arity)| arity)
                .or_else(|| hosted_storage_operation(&name).map(|(_, arity)| arity))
                .filter(|_| self.catalog.is_some_and(|catalog| {
                    collection_operation_is_intrinsic(&name, self.language_version, catalog)
                        || self.archived_copy_storage
                            && (name == SLICE_LEN || hosted_storage_operation(&name).is_some())
                }))
            {
                self.thread_block.include(ThreadBlockSummary::Unknown(vec![name.clone()]));
                if call.args.len() != arity {
                    self.error.get_or_insert_with(|| validation(format!(
                        "{name} requires {arity} operand(s)"
                    )));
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
                self.thread_block.include(ThreadBlockSummary::Unknown(vec![name.clone()]));
                if let Err(error) = register_asm_template(call, &name, self.language_version) {
                    self.error.get_or_insert(error);
                }
            } else if name == "c_invoke" && self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
                self.thread_block.include(ThreadBlockSummary::IndirectInvocation(vec![name.clone()]));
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
                || self.callable_parameters.contains(&name)
            {
                if self.callable_parameters.contains(&name) {
                    self.thread_block.include(ThreadBlockSummary::IndirectInvocation(vec![name.clone()]));
                }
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
                if let Some(entry) = fiber_entry {
                    self.fiber_entry_names.entry(name.clone()).or_default().insert(entry);
                } else if !deferred_entry {
                    self.ordinary_names.insert(name.clone());
                }
                if call.args.len() == 1 && !call.args.first().is_some_and(explicit_f80_truncation) {
                    self.untruncated_names.insert(name.clone());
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
                            && !name.starts_with(builtin::PREFIX)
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
            // The exact one-call forwarder cannot invoke its literal callback
            // at construction. Direct awaits and selected submissions add their
            // own activation edges. Preserve conservative treatment elsewhere.
            let deferred_callback = literal_callback_argument(call.args.first()).is_some_and(|callback| {
                self.callable_kind == llmlang_spg::CallableKind::Synchronous
                    || discarded_callback && self.callable_kind == llmlang_spg::CallableKind::Async
                    || self.awaited_callbacks.contains(&(name.clone(), callback))
            })
                && self.package.zip(self.catalog).zip(self.target)
                    .is_some_and(|((package, catalog), target)| {
                        exact_callback_factory(package, catalog, target, &name).unwrap_or(false)
                    });
            for (index, argument) in call.args.iter_mut().enumerate() {
                let movable_entry = index == 0 && matches!(name.as_str(),
                    "builtin::task_run_movable_fiber_i64" | "builtin::task_run_cancellable_movable_fiber_pair_i64"
                        | "builtin::task_run_movable_fiber_with_peer_i64");
                if (movable_entry || matches!((name.as_str(), index), ("builtin::task_run_fiber_pair_i64", 0)
                    | ("builtin::task_run_cancellable_fiber_pair_i64", 1))
                    )
                    && self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                {
                    self.visit_fiber_entry(argument, movable_entry, &name);
                } else if (is_offload || deferred_callback) && index == 0 {
                    self.deferred_entry = true;
                    self.visit_expr_mut(argument);
                    self.deferred_entry = false;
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

fn check_movable_body(
    signature: &Value,
    body: &mut syn::Block,
    nonparking_call: &dyn Fn(&syn::Path) -> bool,
) -> Result<()> {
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

    fn dereferenced_local(expr: &Expr) -> Option<&syn::Ident> {
        match expr {
            Expr::Unary(read) if matches!(read.op, syn::UnOp::Deref(_)) && read.attrs.is_empty() => {
                bare_local(&read.expr)
            }
            _ => None,
        }
    }

    fn calls(call: &syn::ExprCall, name: &str) -> bool {
        matches!(call.func.as_ref(), Expr::Path(path)
            if path.qself.is_none() && path.path.leading_colon.is_none()
                && call_spelling(&path.path) == name)
    }

    fn offload_call(call: &syn::ExprCall) -> bool {
        calls(call, "builtin::task_fiber_offload_libc_i64")
    }

    fn local_pattern(pattern: &syn::Pat) -> Option<&syn::Ident> {
        match pattern {
            syn::Pat::Ident(ident)
                if ident.attrs.is_empty() && ident.subpat.is_none()
                    && ident.by_ref.is_none() && ident.mutability.is_none() =>
            {
                Some(&ident.ident)
            }
            _ => None,
        }
    }

    fn receipt_arm(pattern: &syn::Pat, bindings: &mut Vec<syn::Ident>) -> bool {
        match pattern {
            syn::Pat::Wild(_) => true,
            syn::Pat::Ident(ident) => ident.ident == "None" && ident.subpat.is_none()
                && ident.by_ref.is_none() && ident.mutability.is_none(),
            syn::Pat::TupleStruct(some) if some.path.is_ident("Some") && some.elems.len() == 1 => {
                let Some(ident) = local_pattern(&some.elems[0]) else { return false };
                bindings.push(ident.clone());
                true
            }
            _ => false,
        }
    }

    #[derive(Clone)]
    struct Borrow {
        name: syn::Ident,
        exclusive: bool,
        crossed_call: bool,
    }

    struct Scalars<'a> {
        nonparking_call: &'a dyn Fn(&syn::Path) -> bool,
        valid: bool,
        borrows: Vec<Borrow>,
        receipt_bindings: Vec<syn::Ident>,
        owners: Vec<syn::Ident>,
        borrowed_descriptors: Vec<syn::Ident>,
    }

    impl Scalars<'_> {
        fn protected_local(&self, name: &syn::Ident) -> bool {
            self.owners.contains(name) || self.borrowed_descriptors.contains(name)
        }

        fn borrow(&self, name: &syn::Ident) -> Option<&Borrow> {
            self.borrows.iter().find(|borrow| &borrow.name == name)
        }

        fn scalar_place(&self, name: &syn::Ident) -> bool {
            !self.protected_local(name) && !self.receipt_bindings.contains(name) && self.borrow(name).is_none()
        }

        fn suspension_boundary(&mut self) {
            for borrow in &mut self.borrows {
                borrow.crossed_call = true;
            }
        }

        fn descriptor_owner<'a>(&self, expression: &'a Expr) -> Option<&'a syn::Ident> {
            let Expr::Call(call) = expression else { return None };
            if !calls(call, "resource::get") || call.args.len() != 1 {
                return None;
            }
            let Expr::Reference(reference) = &call.args[0] else { return None };
            if reference.mutability.is_some() {
                return None;
            }
            bare_local(&reference.expr).filter(|name| self.owners.contains(name))
        }
    }

    impl VisitMut for Scalars<'_> {
        fn visit_block_mut(&mut self, block: &mut syn::Block) {
            let outer_descriptors = self.borrowed_descriptors.len();
            let outer_borrows = self.borrows.len();
            visit_mut::visit_block_mut(self, block);
            self.borrows.truncate(outer_borrows);
            self.borrowed_descriptors.truncate(outer_descriptors);
        }

        fn visit_local_mut(&mut self, local: &mut syn::Local) {
            if let Some(init) = &local.init {
                if init.diverge.is_none() && self.descriptor_owner(&init.expr).is_some() {
                    if let Some(name) = local_pattern(&local.pat).filter(|name| self.scalar_place(name)) {
                        self.borrowed_descriptors.push(name.clone());
                    } else {
                        self.valid = false;
                    }
                    return;
                }
                if let Expr::Reference(reference) = init.expr.as_ref() {
                    let name = local_pattern(&local.pat).filter(|name| self.scalar_place(name));
                    let place = bare_local(&reference.expr).filter(|name| self.scalar_place(name));
                    match (name, place) {
                        (Some(name), Some(place)) if name != place && init.diverge.is_none()
                            && local.attrs.is_empty() && reference.attrs.is_empty() =>
                        {
                            self.borrows.push(Borrow {
                                name: name.clone(), exclusive: reference.mutability.is_some(), crossed_call: false,
                            });
                        }
                        _ => self.valid = false,
                    }
                    return;
                }
            }
            visit_mut::visit_local_mut(self, local);
        }

        fn visit_expr_if_mut(&mut self, expr: &mut syn::ExprIf) {
            self.visit_expr_mut(&mut expr.cond);
            let entry = self.borrows.clone();
            self.visit_block_mut(&mut expr.then_branch);
            let then = std::mem::replace(&mut self.borrows, entry);
            if let Some((_, branch)) = &mut expr.else_branch {
                self.visit_expr_mut(branch);
            }
            for (borrow, then_borrow) in self.borrows.iter_mut().zip(then) {
                borrow.crossed_call |= then_borrow.crossed_call;
            }
        }

        fn visit_expr_mut(&mut self, expr: &mut Expr) {
            match expr {
                Expr::Call(call) if offload_call(call) => {
                    // The binding resolver checks the exact wrapper and the move
                    // closure's concrete scalar provider and arguments.
                    if let Some(Expr::Closure(closure)) = call.args.first() {
                        if let Expr::Call(entry) = closure.body.as_ref() {
                            self.valid &= entry.args.iter().all(|arg| match arg {
                                Expr::Path(path) => path.path.get_ident().is_none_or(|name| self.borrow(name).is_none()),
                                _ => true,
                            });
                        }
                    }
                    self.suspension_boundary();
                    return;
                }
                Expr::Match(receipt) if matches!(receipt.expr.as_ref(), Expr::Call(call) if offload_call(call)) => {
                    self.visit_expr_mut(&mut receipt.expr);
                    for arm in &mut receipt.arms {
                        let outer_bindings = self.receipt_bindings.len();
                        self.valid &= receipt_arm(&arm.pat, &mut self.receipt_bindings);
                        self.valid &= self.receipt_bindings[outer_bindings..].iter().all(|name|
                            !self.protected_local(name) && self.borrow(name).is_none());
                        if let Some((_, guard)) = &mut arm.guard {
                            self.visit_expr_mut(guard);
                        }
                        self.visit_expr_mut(&mut arm.body);
                        self.receipt_bindings.truncate(outer_bindings);
                    }
                    return;
                }
                Expr::Match(resource) if matches!(resource.expr.as_ref(), Expr::Call(call)
                    if calls(call, "stdlib::io::stdin") && call.args.is_empty()) =>
                {
                    self.suspension_boundary();
                    for arm in &mut resource.arms {
                        let outer_owners = self.owners.len();
                        match &arm.pat {
                            syn::Pat::TupleStruct(ok) if ok.path.is_ident("Ok") && ok.elems.len() == 1 => {
                                if let Some(owner) = local_pattern(&ok.elems[0]).filter(|name| self.scalar_place(name)) {
                                    self.owners.push(owner.clone());
                                } else {
                                    self.valid = false;
                                }
                            }
                            syn::Pat::TupleStruct(error) if error.path.is_ident("Err")
                                && matches!(error.elems.first(), Some(syn::Pat::Wild(_)))
                                && error.elems.len() == 1 => {}
                            syn::Pat::Wild(_) => {}
                            _ => self.valid = false,
                        }
                        self.valid &= arm.guard.is_none();
                        self.visit_expr_mut(&mut arm.body);
                        self.owners.truncate(outer_owners);
                    }
                    return;
                }
                Expr::Field(field) if bare_local(&field.base).is_some_and(|id| self.receipt_bindings.contains(id))
                    && matches!(&field.member, syn::Member::Named(name) if name == "value" || name == "errno") => {}
                Expr::Call(call) => {
                    if calls(call, "stdlib::io::stdin") || calls(call, "resource::get") {
                        self.valid = false;
                        return;
                    }
                    let Expr::Path(path) = call.func.as_ref() else { self.valid = false; return };
                    let exact = path.path.is_ident("call");
                    if path.qself.is_some() || !exact && path.path.segments.len() == 1 {
                        self.valid = false;
                        return;
                    }
                    // Keep the boundary before argument analysis for calls that may park.
                    // For the exact identity, any boundary in an argument is still visited.
                    if exact || !(self.nonparking_call)(&path.path) {
                        self.suspension_boundary();
                    }
                    for argument in call.args.iter_mut().skip(if exact { 2 } else { 0 }) {
                        self.visit_expr_mut(argument);
                    }
                    return;
                }
                Expr::Assign(assign) => {
                    self.visit_expr_mut(&mut assign.right);
                    self.valid &= dereferenced_local(&assign.left).and_then(|name| self.borrow(name))
                        .is_some_and(|borrow| borrow.exclusive && !borrow.crossed_call);
                    return;
                }
                Expr::Unary(read) if matches!(read.op, syn::UnOp::Deref(_)) => {
                    self.valid &= dereferenced_local(expr).and_then(|name| self.borrow(name))
                        .is_some_and(|borrow| !borrow.crossed_call);
                    return;
                }
                Expr::Binary(binary) if matches!(binary.op,
                    syn::BinOp::AddAssign(_) | syn::BinOp::SubAssign(_) | syn::BinOp::MulAssign(_)
                    | syn::BinOp::DivAssign(_) | syn::BinOp::RemAssign(_) | syn::BinOp::BitXorAssign(_)
                    | syn::BinOp::BitAndAssign(_) | syn::BinOp::BitOrAssign(_)
                    | syn::BinOp::ShlAssign(_) | syn::BinOp::ShrAssign(_)) => self.suspension_boundary(),
                Expr::Lit(literal) if matches!(literal.lit, syn::Lit::Int(_) | syn::Lit::Bool(_)) => {}
                Expr::Path(path) if path.qself.is_none()
                    && path.path.get_ident().is_some_and(|name| !self.protected_local(name) && self.borrow(name).is_none()) => {}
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
                if binding.by_ref.is_none() && binding.subpat.is_none()
                    && !self.protected_local(&binding.ident) && self.borrow(&binding.ident).is_none());
        }
    }

    let mut scalars = Scalars {
        nonparking_call,
        valid: true, borrows: Vec::new(), receipt_bindings: Vec::new(), owners: Vec::new(), borrowed_descriptors: Vec::new(),
    };
    scalars.visit_block_mut(body);
    if !scalars.valid {
        return Err(validation("movable fiber frames require scalar locals and direct calls"));
    }
    Ok(())
}

fn source_calls<'a>(
    owner: &str, package: &'a Package, row: &Value, catalog: &'a Catalog, target: Target<'a>,
) -> Result<SourceCalls<'a>> {
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| invalid("native implementation requires plain source"))?;
    let signature = package.function_signature(row).map_err(validation)?;
    let mut calls = SourceCalls {
        archived_copy_storage: archived_copy_storage(&package.manifest.language_version, source, catalog),
        owned_parameters: signature.typed["parameters"].as_array().into_iter().flatten()
            .filter_map(|p| Some((p["name"].as_str()?.into(), p["type"]["struct_impl_hash"].as_str()?.into())))
            .collect(),
        callable_parameters: callable_parameters(&signature.typed),
        catalog: Some(catalog),
        target: Some(target),
        language_version: &package.manifest.language_version,
        package: (package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION).then_some(package),
        constant_package: llmlang_spg::constant::supports(&package.manifest.language_version).then_some(package),
        callable_kind: signature.callable_kind(),
        ..SourceCalls::default()
    };
    if generic_arithmetic(package, row, &signature.typed).is_some() {
        super::scalar_source::lower_overflow_option(source)?;
        return Ok(calls);
    }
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
                    "task_fiber_switch_worker" | "task_fiber_return_worker" | "task_fiber_offload_libc_i64"
                        | "task_fiber_sleep_for"))
        {
            check_movable_body(&signature.typed, &mut body, &|path| {
                named_nonparking_scalar(package, catalog, target, path).unwrap_or(false)
            })?;
        }
        if calls.package.is_some() {
            calls.submissions = submitted::collect(package, catalog, target, &mut body)?;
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

fn check_fiber_entry_signature(
    signature: &llmlang_spg::FunctionSignature,
    entries: &BTreeSet<(FiberEntryKind, String)>,
) -> Result<()> {
    let typed = &signature.typed;
    let parameters = typed["parameters"].as_array().expect("decoded parameters");
    for (entry, _) in entries {
        let valid_parameters = match entry {
            FiberEntryKind::PinnedCompletionBorrow => matches!(parameters.as_slice(), [completion]
                if completion["type"] == "TaskCompletionRef" && !signature.is_movable_fiber()),
            FiberEntryKind::Pinned | FiberEntryKind::Movable => parameters.is_empty(),
        };
        if typed["result"] != "I64" || !valid_parameters || typed.get("type_parameters").is_some() {
            return Err(validation(match entry {
                FiberEntryKind::PinnedCompletionBorrow =>
                    "pinned fiber entry with a capture requires a provider with signature (completion: TaskCompletionRef) -> I64 effects(suspends)",
                _ => "fiber entry requires a provider with signature () -> I64 effects(suspends)",
            }));
        }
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
        || llmlang_spg::is_c_import(callee)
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

// A movable fiber can use the exact scalar identity exception only
// with closed evidence: the body returns its scalar operand unchanged
// and contains no nested invocation or resource cleanup.
fn require_nonparking_scalar_identity(
    name: &str, callee: &Value, signature: &llmlang_spg::FunctionSignature,
) -> Result<()> {
    let evidence = if is_direct_safe_i64_identity(callee, signature) {
        ThreadBlockSummary::Excludes
    } else {
        ThreadBlockSummary::Unknown(vec![name.into()])
    };
    evidence.require_exclusion(name)
}

fn named_nonparking_scalar(
    package: &Package, catalog: &Catalog, target: Target<'_>, path: &syn::Path,
) -> Result<bool> {
    if target != LINUX_X86_64 || path.leading_colon.is_some()
        || path.segments.iter().any(|segment| !segment.arguments.is_empty())
    {
        return Ok(false);
    }
    let name = call_spelling(path);
    let binding = interface_call(&name, catalog)?;
    let (namespace, _) = binding.pin.name.rsplit_once('.').unwrap();
    if namespace == BUILTIN {
        return Ok(false);
    }
    let functions = &package.tables["functions"];
    let (_, implementation) = binding.select(target, functions)?;
    let callee = &functions[implementation];
    let signature = package.function_signature(callee).map_err(validation)?;
    Ok(require_nonparking_scalar_identity(&name, callee, &signature).is_ok())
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
        .filter(|name| !name.starts_with(builtin::PREFIX))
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
    let calls = interface_calls(source_calls(owner, package, row, catalog, LINUX_X86_64)?.names, catalog)?;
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

    if llmlang_spg::canonical_ast::file_release::FileRelease::close_requirement(&row["canonical_body"])
        .map_err(validation)?.is_some()
    {
        return Ok(true);
    }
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

// Evidence for the tracked call edges. This is not a public function contract
// or a summary of implicit work outside the native call graph.
#[derive(Clone, Default)]
enum ThreadBlockSummary {
    #[default]
    Excludes,
    Unknown(Vec<String>),
    // An indirect invocation has no bound. This outranks partial local evidence,
    // including an earlier unclassified primitive on the same path.
    IndirectInvocation(Vec<String>),
    MayBlock(Vec<String>),
}

impl ThreadBlockSummary {
    fn include(&mut self, other: Self) {
        match (&*self, &other) {
            (Self::MayBlock(_), _) => {}
            (_, Self::MayBlock(_))
            | (Self::Excludes | Self::Unknown(_), Self::IndirectInvocation(_))
            | (Self::Excludes, Self::Unknown(_)) => *self = other,
            _ => {}
        }
    }

    fn under(self, path: &[String]) -> Self {
        let prepend = |mut boundary: Vec<String>| {
            let mut complete = path.to_vec();
            complete.append(&mut boundary);
            complete
        };
        match self {
            Self::Excludes => Self::Excludes,
            Self::IndirectInvocation(boundary) => Self::IndirectInvocation(prepend(boundary)),
            Self::Unknown(boundary) => Self::Unknown(prepend(boundary)),
            Self::MayBlock(boundary) => Self::MayBlock(prepend(boundary)),
        }
    }

    // Only a closed, checked invocation graph may supply exclusion evidence.
    // Partial native summaries still serve the existing known-block check.
    fn require_exclusion(&self, operation: &str) -> Result<()> {
        let (reason, path) = match self {
            Self::Excludes => return Ok(()),
            Self::Unknown(path) | Self::IndirectInvocation(path) => ("cannot establish the effect bound", path),
            Self::MayBlock(path) => ("can block the OS thread", path),
        };
        Err(validation(format!(
            "{operation} requires a no-thread-block guarantee (thread_block): {reason}: {}",
            path.join(" -> "),
        )))
    }
}

fn qualified_callee(expr: &Expr) -> Option<&syn::Path> {
    let Expr::Path(callee) = expr else { return None };
    if callee.qself.is_some() || callee.path.leading_colon.is_some()
        || callee.path.segments.len() < 2
        || callee.path.segments.iter().any(|part| !part.arguments.is_empty())
    {
        return None;
    }
    Some(&callee.path)
}

fn literal_task_callback(expr: &Expr) -> Option<(String, String)> {
    let Expr::Call(task) = expr else { return None };
    let name = call_spelling(qualified_callee(&task.func)?);
    Some((name, literal_callback_argument(task.args.first())?))
}

// Restrict effect tracking to a literal one-argument closure that
// forwards its operand to an exact qualified source call.
fn literal_callback_argument(argument: Option<&Expr>) -> Option<String> {
    let Expr::Closure(callback) = argument? else { return None };
    if callback.asyncness.is_some() || callback.inputs.len() != 1 {
        return None;
    }
    let syn::Pat::Ident(parameter) = callback.inputs.first()? else { return None };
    if parameter.by_ref.is_some() || parameter.subpat.is_some() {
        return None;
    }
    let Expr::Call(call) = callback.body.as_ref() else { return None };
    let callback_name = call_spelling(qualified_callee(&call.func)?);
    let Expr::Path(argument) = call.args.first()? else { return None };
    if call.args.len() != 1 || argument.qself.is_some() || !argument.path.is_ident(&parameter.ident) {
        return None;
    }
    Some(callback_name)
}

fn invokes_first_task_parameter(package: &Package, row: &Value) -> Result<bool> {
    let signature = package.function_signature(row).map_err(validation)?;
    if signature.callable_kind() != llmlang_spg::CallableKind::Async {
        return Ok(false);
    }
    let Some(parameter) = signature.typed["parameters"].as_array().and_then(|params| params.first()) else {
        return Ok(false);
    };
    if !parameter["type"].as_str().is_some_and(|kind| kind.starts_with("Callable<")) {
        return Ok(false);
    }
    let Some(name) = parameter["name"].as_str() else { return Ok(false) };
    let Some(body) = row["canonical_body"].as_str().and_then(|body| syn::parse_str::<syn::Block>(body).ok()) else {
        return Ok(false);
    };
    let [syn::Stmt::Expr(Expr::Call(call), None)] = body.stmts.as_slice() else { return Ok(false) };
    let Some(operand) = signature.typed["parameters"][1]["name"].as_str() else { return Ok(false) };
    Ok(call.args.len() == 1
        && matches!(call.args.first(), Some(Expr::Path(path))
            if path.qself.is_none() && path.path.is_ident(operand))
        && matches!(call.func.as_ref(), Expr::Path(path)
            if path.qself.is_none() && path.path.is_ident(name)))
}

fn exact_callback_factory(
    package: &Package, catalog: &Catalog, target: Target<'_>, name: &str,
) -> Result<bool> {
    let binding = interface_call(name, catalog)?;
    let functions = &package.tables["functions"];
    let (_, implementation) = binding.select(target, functions)?;
    invokes_first_task_parameter(package, &functions[implementation])
}

fn exact_callback_edges(
    package: &Package, calls: &BTreeMap<String, Call>, candidates: BTreeSet<(String, String)>,
    path_prefix: &str,
) -> Result<Vec<(String, String)>> {
    let mut edges = Vec::new();
    for (task_name, callback_name) in candidates {
        let Some(Call::Source { implementation: task, .. }) = calls.get(&task_name) else { continue };
        if !invokes_first_task_parameter(package, &package.tables["functions"][task])? {
            continue;
        }
        let Some(Call::Source { implementation: callback, .. }) = calls.get(&callback_name) else {
            return Err(validation("unclassified task callback thread_block boundary"));
        };
        if package.function_signature(&package.tables["functions"][callback]).map_err(validation)?.callable_kind()
            != llmlang_spg::CallableKind::Synchronous
        {
            return Err(validation("task callback requires a synchronous implementation"));
        }
        edges.push((format!("{path_prefix}{task_name} callback -> {callback_name}"), callback.clone()));
    }
    Ok(edges)
}

struct SourceResolution {
    cold: Vec<(String, String)>,
    submitted_callback_count: usize,
    offloaded: Vec<(String, String)>,
    effects: scheduling::Local,
    direct_await: Option<direct_await::WrapperOccurrence>,
    calls: BTreeMap<String, Call>,
    resolved: BTreeSet<ResolvedCall>,
    inline: Vec<(String, String)>,
    thread_block: ThreadBlockSummary,
    local_cleanup_records: BTreeSet<String>,
    activated_callbacks: Vec<(String, String)>,
    submitted_tasks: Vec<(String, String)>,
}

fn resolve_source_body(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
    target: Target<'_>,
) -> Result<SourceResolution> {
    let hosted;
    let row = if super::hosted::covers(row) {
        hosted = super::hosted::projected(row)?;
        &hosted
    } else { row };
    if target != LINUX_X86_64 && row["canonical_body"].as_str().is_some_and(uses_register_asm) {
        return Err(ServerError::new("MissingImplementation", "register assembly requires Linux x86-64"));
    }
    if target != LINUX_X86_64 && row["canonical_body"].as_str().is_some_and(uses_cpu_supports) {
        return Err(ServerError::new("MissingImplementation", "cpu_supports requires Linux x86-64"));
    }
    let caller = row["impl_hash"].as_str().unwrap();
    let catalog = bindings.interfaces
        .get(caller)
        .ok_or_else(|| validation("missing native interface catalog"))?;
    let mut calls = BTreeMap::new();
    let source = source_calls(owner, package, row, catalog, target)?;
    let movable = package.function_signature(row).map_err(validation)?.is_movable_fiber();
    let mut resolved = source.direct;
    let mut inline = Vec::new();
    let mut cold = Vec::new();
    let mut offloaded = Vec::new();
    let mut effects = scheduling::Local::new(&source.thread_block);
    let mut thread_block = source.thread_block;
    for pin in &resolved {
        let callee = package.tables["functions"]
            .get(&pin.callee_impl_hash)
            .ok_or_else(|| validation("missing direct callee"))?;
        if implicit_resource_cleanup(package, callee)? {
            return Err(validation("resource cleanup is called only by destruction"));
        }
        if super::primitive_contracts::operation(callee, target)?.is_some() {
            return Err(validation("source builtins require an interface binding"));
        }
        check_direct_target(callee)?;
        let signature = package.function_signature(callee).map_err(validation)?;
        if generic_arithmetic(package, callee, &signature.typed).is_some() {
            return Err(validation("generic checked arithmetic calls require a package binding"));
        }
        if source.offload_direct.contains(pin) {
            check_offload_target(&signature)?;
            offloaded.push((pin.callee_impl_hash.clone(), pin.callee_impl_hash.clone()));
        }
        let fiber_entry = source.fiber_entry_direct.get(pin);
        let delegated = source.offload_direct.contains(pin) && !source.ordinary_direct.contains(pin);
        if (movable && !delegated || fiber_entry.is_some_and(|entries| entries.iter().any(|(kind, _)| *kind == FiberEntryKind::Movable)))
            && !signature.is_movable_fiber()
        {
            return Err(validation("movable fiber requires an explicitly movable direct provider"));
        }
        if source.safe_direct.contains(pin)
            && requires_unsafe_call(&package.manifest.language_version, &signature.typed, callee) {
            return Err(validation("calls to unsafe functions require an unsafe block"));
        }
        check_callable_use(
            source.callable_kind,
            signature.callable_kind(),
            source.awaited_direct.contains(pin),
            source.closure_direct.contains(pin),
            fiber_entry.is_some(),
            source.ordinary_direct.contains(pin),
        )?;
        if let Some(entries) = fiber_entry {
            check_fiber_entry_signature(&signature, entries)?;
        }
        if source.awaited_direct.contains(pin) {
            effects.poll();
        } else if signature.callable_kind() == llmlang_spg::CallableKind::Async {
            cold.push((pin.callee_impl_hash.clone(), pin.callee_impl_hash.clone()));
        }
        if source.awaited_direct.contains(pin)
            || source.ordinary_direct.contains(pin) && signature.callable_kind() != llmlang_spg::CallableKind::Async
        {
            inline.push((pin.callee_impl_hash.clone(), pin.callee_impl_hash.clone()));
        }
        let required = package.tables["contracts"]
            .get(&pin.required_contract_hash)
            .ok_or_else(|| validation("missing required direct call contract"))?;
        if required["contract_kind"] != "function" {
            return Err(validation("direct call requires a function contract"));
        }
        if source.untruncated_direct.contains(pin)
            && requires_explicit_f80_truncation(package, callee, &pin.required_contract_hash)?
        {
            return Err(invalid(EXPLICIT_F80_TRUNCATION));
        }
    }
    for awaited in &source.awaited_names {
        if !source.names.contains(awaited) || awaited.starts_with(builtin::PREFIX) {
            return Err(validation("await requires an async computation"));
        }
    }
    let mut resource_boundaries = source.resource_boundaries;
    for (source_name, binding) in interface_calls(source.names, catalog)? {
        let ((binding_arch, binding_os), implementation) = binding.select(target, &package.tables["functions"])?;
        let (namespace, name) = binding.pin.name.rsplit_once('.').unwrap();
        let contract = &binding.pin.required_contract_hash;
        let callee = package.tables["functions"]
            .get(implementation)
            .ok_or_else(|| invalid("unresolved native implementation"))?;
        if source.untruncated_names.contains(&source_name)
            && requires_explicit_f80_truncation(package, callee, contract)?
        {
            return Err(invalid(EXPLICIT_F80_TRUNCATION));
        }
        if implicit_resource_cleanup(package, callee)? {
            return Err(validation("resource cleanup is called only by destruction"));
        }
        if let Some(operations) = resource_boundaries.remove(&source_name) {
            use super::native_resource::Operation;
            if operations.len() != 1 {
                return Err(validation("a descriptor boundary must have one ownership effect"));
            }
            let operation = operations.first().expect("recorded resource operation");
            if let Some(import) = c_abi::import_declaration(package, callee)? {
                use llmlang_spg::CImportEffect;
                let expected = match operation {
                    Operation::Acquire => CImportEffect::AcquireDescriptor,
                    Operation::Release => CImportEffect::CloseDescriptor,
                    Operation::Get => unreachable!("resource get has no external boundary"),
                };
                if matches!(import.linkage, llmlang_spg::CImportLinkage::SystemLibrary)
                    && import.symbol == "fcntl" && source.non_stdio_acquisitions.contains(&source_name)
                {
                    return Err(validation("descriptor acquisition through Darwin fcntl requires F_DUPFD_CLOEXEC on a standard descriptor"));
                }
                if import.effect != Some(expected) || callee["provided_contract_hash"] != contract.as_str() {
                    return Err(validation("resource operation requires the exact C import with a matching ownership effect"));
                }
            } else {
                if !is_syscall_wrapper(namespace, callee) {
                    return Err(validation("resource ownership requires a native syscall or C import with the declared ownership effect"));
                }
                let (primitive, _) = syscall_target(namespace, package, callee, bindings, target)?;
                super::syscall_contracts::resource_boundary(
                    &bindings.syscall_contracts, package, callee, target, &primitive, name, *operation,
                )?;
            }
        }
        let signature = package.function_signature(callee).map_err(validation)?;
        if source.offload_names.contains(&source_name) {
            check_offload_target(&signature)?;
            offloaded.push((source_name.clone(), implementation.into()));
        }
        let fiber_entry = source.fiber_entry_names.get(&source_name);
        let movable_entry = fiber_entry.is_some_and(|entries| entries.iter().any(|(kind, _)| *kind == FiberEntryKind::Movable));
        let delegated = source.offload_names.contains(&source_name) && !source.ordinary_names.contains(&source_name);
        if (movable && !delegated || movable_entry) && !signature.is_movable_fiber() {
            // These exact runtime calls use the selected context on either worker.
            // Scalar errno access never lends the slot or crosses a foreign frame.
            let transfer_safe_operation = movable && !movable_entry && namespace == BUILTIN
                && match name {
                    "task_fiber_yield" | "task_fiber_wait_cancel"
                    | "task_fiber_wait_cancel_forced" | "task_fiber_cancel_current" => {
                        host_thread::primitive(package, callee, target)?
                            .is_some_and(|primitive| primitive.name == name)
                    }
                    _ => false,
                };
            let scalar_identity = movable && !movable_entry && namespace != BUILTIN
                && require_nonparking_scalar_identity(&source_name, callee, &signature).is_ok();
            let scoped_errno_access = movable && !movable_entry
                && signature.typed["safety"] == "safe"
                && callee["provided_contract_hash"] == contract.as_str()
                && super::pointer_origin::scoped_access_contract(package, contract);
            let movable_stdio = movable && !movable_entry && source_name == "stdlib::io::stdin"
                && namespace == "stdlib.io" && name == "stdin" && target == LINUX_X86_64
                && !llmlang_spg::is_c_import(callee)
                && callee["provided_contract_hash"] == contract.as_str()
                && super::native_resource::movable_stdio_result(package, &signature.typed)?;
            if !transfer_safe_operation && !scalar_identity && !scoped_errno_access && !movable_stdio {
                return Err(validation("movable fiber requires an explicitly movable direct provider"));
            }
        }
        if source.safe_names.contains(&source_name)
            && requires_unsafe_call(&package.manifest.language_version, &signature.typed, callee)
        {
            return Err(validation(format!("{source_name}: calls to unsafe functions require an unsafe block")));
        }
        if llmlang_spg::is_c_import(callee)
            && source.callable_kind != llmlang_spg::CallableKind::Synchronous
        {
            return Err(validation(format!(
                "{source_name} requires a synchronous C import caller"
            )));
        }
        check_callable_use(
            source.callable_kind, signature.callable_kind(),
            source.awaited_names.contains(&source_name),
            source.closure_names.contains(&source_name),
            fiber_entry.is_some(),
            source.ordinary_names.contains(&source_name),
        )?;
        if let Some(entries) = fiber_entry {
            check_fiber_entry_signature(&signature, entries)?;
        }
        // Construction is cold. A poll runs the selected body inline. For
        // the exact generic forwarder the concrete callback edge replaces
        // the unresolved parameter invocation in that body.
        let executes_inline = if signature.callable_kind() == llmlang_spg::CallableKind::Async {
            if !source.awaited_names.contains(&source_name) {
                cold.push((source_name.clone(), implementation.into()));
            }
            source.awaited_names.contains(&source_name) && !invokes_first_task_parameter(package, callee)?
        } else {
            source.ordinary_names.contains(&source_name)
        };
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
            if matches!(primitive.thread_block(), host_thread::ThreadBlock::MayBlock)
                && source.callable_kind != llmlang_spg::CallableKind::Synchronous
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
            let primitive = errno::primitive(package, callee, target)?
                .filter(|primitive| primitive.name() == name)
                .ok_or_else(|| validation(format!("{source_name} requires its exact libc primitive")))?;
            if source.arities[&source_name].iter().any(|count| *count != 0) {
                return Err(validation(format!("{source_name}: wrong libc primitive argument count")));
            }
            Call::Errno(primitive)
        } else if is_syscall_wrapper(namespace, callee) {
            Call::Syscall(Syscall {
                owner: namespace.to_owned(),
                ..native_call(name, package, callee)?
            })
        } else if let Some(operation) = super::primitive_contracts::operation(callee, target)? {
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
            if executes_inline {
                inline.push((source_name.clone(), implementation.into()));
            }
            Call::Source {
                implementation: implementation.into(),
                arity,
                raw_abi: signature["result"] == "AbiResult",
                borrowed_arguments: borrowed_parameters(&signature),
                suspending,
            }
        };
        let pin = ResolvedCall {
            callee_impl_hash: implementation.into(),
            required_contract_hash: contract.clone(),
            binding: Some(super::obligations::ResolvedBinding {
                target_arch: target.0.into(),
                target_os: target.1.into(),
                binding_arch: binding_arch.into(),
                binding_os: binding_os.into(),
                provider_inputs_hash: None,
                interface: binding.pin.clone(),
            }),
        };
        let polled = source.awaited_names.contains(&source_name);
        if polled && matches!(call, Call::Source { .. }) {
            effects.poll();
        }
        if executes_inline {
            effects.call(&call, polled);
            match &call {
                Call::HostThread(primitive) => {
                    let effect = match primitive.thread_block() {
                        host_thread::ThreadBlock::Excludes => ThreadBlockSummary::Excludes,
                        host_thread::ThreadBlock::MayBlock => ThreadBlockSummary::MayBlock(vec![source_name.clone()]),
                    };
                    thread_block.include(effect);
                }
                Call::Syscall(op) if target == LINUX_X86_64 && matches!(op.number, 24 | 34)
                    && package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION =>
                {
                    // A possible pause is unsafe inline even without a usable receipt.
                    // Only report positive wrapper evidence for the exact admitted edge.
                    let pause = op.number == 34;
                    if op.types.is_empty() {
                        effects.syscall_candidate(namespace, &pin, pause);
                    }
                    thread_block.include(if pause {
                        ThreadBlockSummary::MayBlock(vec![source_name.clone()])
                    } else {
                        ThreadBlockSummary::Unknown(vec![source_name.clone()])
                    });
                }
                Call::Source { .. } => {}
                _ => thread_block.include(ThreadBlockSummary::Unknown(vec![source_name.clone()])),
            }
        }
        calls.insert(source_name, call);
        resolved.insert(pin);
    }
    if !resource_boundaries.is_empty() {
        return Err(validation("resource operations require a selected interface binding"));
    }
    let mut activated_callbacks = Vec::new();
    let mut submitted_tasks = Vec::new();
    // A stackful entry is a separate execution interval just like a
    // submitted computation. Keep its runner and selected provider together
    // so imported entries participate in the same blocking and effect walk.
    let mut submit_fiber = |runner: &str, name: &str, id: &str| -> Result<()> {
        if !matches!(calls.get(runner), Some(Call::HostThread(primitive))
            if runner.strip_prefix("builtin::") == Some(primitive.name))
        {
            return Err(validation("fiber submission requires the exact hosted runner"));
        }
        submitted_tasks.push((format!("{runner} fiber -> {name}"), id.to_owned()));
        Ok(())
    };
    for (name, entries) in source.fiber_entry_names {
        let Some(Call::Source { implementation, .. }) = calls.get(&name) else {
            return Err(validation("unresolved submitted fiber thread_block boundary"));
        };
        for (_, runner) in entries {
            submit_fiber(&runner, &name, implementation)?;
        }
    }
    for (pin, entries) in source.fiber_entry_direct {
        for (_, runner) in entries {
            submit_fiber(&runner, &pin.callee_impl_hash, &pin.callee_impl_hash)?;
        }
    }
    for (executor, tasks) in source.submissions.tasks {
        if !matches!(calls.get(&executor), Some(Call::HostThread(primitive))
            if executor.strip_prefix("builtin::") == Some(primitive.name))
        {
            return Err(validation("task submission requires the exact hosted executor"));
        }
        for name in tasks {
            match calls.get(&name) {
                Some(Call::Source { implementation, .. }) => {
                    submitted_tasks.push((format!("{executor} task -> {name}"), implementation.clone()));
                }
                Some(Call::HostThread(primitive))
                    if matches!(primitive.thread_block(), host_thread::ThreadBlock::Excludes) => (),
                _ => return Err(validation("unresolved submitted task thread_block boundary")),
            }
        }
    }
    for (executor, candidates) in source.submissions.callbacks {
        if matches!(calls.get(&executor), Some(Call::HostThread(primitive))
            if executor.strip_prefix("builtin::") == Some(primitive.name))
        {
            let expected = candidates.len();
            let edges = exact_callback_edges(package, &calls, candidates, "")?;
            if edges.len() != expected {
                return Err(validation("unresolved submitted callback thread_block boundary"));
            }
            activated_callbacks.extend(edges);
        } else {
            return Err(validation("task submission requires the exact hosted executor"));
        }
    }
    let submitted_callback_count = activated_callbacks.len();
    activated_callbacks.extend(exact_callback_edges(package, &calls, source.awaited_callbacks, "awaited ")?);
    // Call compatibility links collapse occurrences. Keep this separate and
    // corroborate it with the native resolver's direct-await observation.
    let direct_await = if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        row["canonical_body"].as_str()
            .and_then(llmlang_spg::scheduling::direct_await_wrapper)
            .map(|pins| {
                let pin = ResolvedCall {
                    callee_impl_hash: pins.0.clone(),
                    required_contract_hash: pins.1.clone(),
                    binding: None,
                };
                if !source.awaited_direct.contains(&pin) || !resolved.contains(&pin) {
                    return Err(validation("direct await wrapper does not match its resolved call"));
                }
                Ok((!llmlang_spg::is_c_import(&package.tables["functions"][&pin.callee_impl_hash]))
                    .then(|| direct_await::WrapperOccurrence::new(caller, target, pins)))
            })
            .transpose()?
            .flatten()
    } else {
        None
    };
    Ok(SourceResolution {
        submitted_callback_count, cold, offloaded,
        effects,
        direct_await,
        calls, resolved, inline, thread_block, local_cleanup_records: source.local_cleanup_records,
        activated_callbacks, submitted_tasks,
    })
}

fn resolve_source(
    owner: &str, package: &Package, row: &Value, bindings: &CallBindings, target: Target<'_>,
    cleanup_owners: Option<&BTreeMap<String, Option<String>>>,
) -> Result<SourceResolution> {
    let resolution = resolve_source_body(owner, package, row, bindings, target)?;
    let coroutine = package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        && package.function_signature(row).map_err(validation)?.callable_kind()
            != llmlang_spg::CallableKind::Synchronous;
    if coroutine || !resolution.activated_callbacks.is_empty() || !resolution.submitted_tasks.is_empty() {
        let summary = summarize_inline_thread_block(
            package, bindings, target, cleanup_owners, &resolution, coroutine,
        )?;
        if !resolution.activated_callbacks.is_empty() {
            summary.require_exclusion("activated coroutine callback")?;
        } else if matches!(summary, ThreadBlockSummary::IndirectInvocation(_))
            && !invokes_first_task_parameter(package, row)?
        {
            // The exact generic forwarding body is checked with the selected
            // callback at activation. Other opaque invocations have no bound.
            summary.require_exclusion("inline coroutine invocation")?;
        }
        if let ThreadBlockSummary::MayBlock(path) = summary {
            return Err(validation(format!(
                "inline coroutine call can block the OS thread (thread_block): {}", path.join(" -> "),
            )));
        }
    }
    Ok(resolution)
}

// Walk exact source implementations selected for this target, including
// implicit cleanup providers when native lowering has selected their owners.
// A cold async body and a delegated entry run in their own contexts.
fn summarize_inline_thread_block(
    package: &Package, bindings: &CallBindings, target: Target<'_>,
    cleanup_owners: Option<&BTreeMap<String, Option<String>>>, root: &SourceResolution, coroutine: bool,
) -> Result<ThreadBlockSummary> {
    let mut summary = ThreadBlockSummary::default();
    let mut visited = BTreeSet::new();
    let root_edge = |(name, implementation): &(String, String)| {
        (implementation.clone(), vec![name.clone()])
    };
    let mut pending = Vec::new();
    if coroutine {
        summary.include(root.thread_block.clone());
        pending.extend(root.inline.iter().rev().map(root_edge));
        if let Some(owners) = cleanup_owners {
            for (name, implementation) in local_cleanup_calls(package, bindings, owners, target, &root.local_cleanup_records)? {
                pending.push((implementation, vec![name]));
            }
        }
    }
    // Visit the concrete activation before any duplicate ordinary edge so a
    // shared implementation retains its callback and selected-provider witness.
    pending.extend(root.submitted_tasks.iter().rev().map(root_edge));
    pending.extend(root.activated_callbacks.iter().rev().map(root_edge));
    while let Some((implementation, path)) = pending.pop() {
        if !visited.insert(implementation.clone()) {
            continue;
        }
        let callee = package.tables["functions"].get(&implementation)
            .ok_or_else(|| validation("missing inline implementation"))?;
        if llmlang_spg::is_c_import(callee) {
            // Named foreign boundaries retain their existing hosted assumption
            // gate. They cannot supply a checked callback exclusion.
            summary.include(ThreadBlockSummary::Unknown(path));
            continue;
        }
        // Unified release bodies have no plain source. Replay the exact
        // selected receiver, public bound and helper-free typed writes.
        if path.last().is_some_and(|s| s.starts_with("cleanup "))
            && callee["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::record_mutation::KIND
        {
            let sig = package.function_signature(callee).map_err(validation)?;
            let (pin, _) = llmlang_spg::structure::receiver_type(&sig.typed["parameters"][0]["type"])
                .ok_or_else(||validation("invalid coroutine release receiver"))?;
            if target != LINUX_X86_64 || super::parent_record::frame_release(package, pin)?["callee_impl_hash"] != implementation {
                return Err(validation("wrong selected coroutine release"));
            }
            continue;
        }
        let inline = if super::scalar_source::supported_signature(package, callee) {
            let mut direct = BTreeSet::new();
            let body = super::scalar_source::body(package, callee)?;
            super::obligations::collect_pins(&body, &mut direct);
            direct.into_iter().map(|pin| (pin.callee_impl_hash.clone(), pin.callee_impl_hash)).collect()
        } else {
            let mut resolution = resolve_source_body("", package, callee, bindings, target)?;
            summary.include(resolution.thread_block.under(&path));
            if matches!(summary, ThreadBlockSummary::MayBlock(_)) {
                return Ok(summary);
            }
            resolution.inline.extend(resolution.activated_callbacks);
            resolution.inline.extend(resolution.submitted_tasks);
            if let Some(owners) = cleanup_owners {
                resolution.inline.extend(local_cleanup_calls(
                    package, bindings, owners, target, &resolution.local_cleanup_records,
                )?);
            }
            resolution.inline
        };
        for (name, implementation) in inline.into_iter().rev() {
            let mut call_path = path.clone();
            call_path.push(name);
            pending.push((implementation, call_path));
        }
    }
    Ok(summary)
}

fn authoring_resolution(
    owner: &str, package: &Package, row: &Value, bindings: &CallBindings,
) -> Result<(Target<'static>, BTreeSet<ResolvedCall>)> {
    let scope = llmlang_spg::target_scope(row).map_err(validation)?;
    let mut missing = None;
    for target in llmlang_spg::BUILD_TARGETS.iter().copied()
        .filter(|&target| llmlang_spg::target_matches(scope, target))
    {
        match resolve_source(owner, package, row, bindings, target, Some(&bindings.cleanup_owners)) {
            Ok(resolution) => return Ok((target, resolution.resolved)),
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
    let catalog = bindings.interfaces
        .get(hash)
        .ok_or_else(|| validation("missing native interface catalog"))?;
    let (target, _) = authoring_resolution(owner, package, row, bindings)?;
    let source = source_calls(owner, package, row, catalog, target)?;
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
#[cfg_attr(test, derive(Clone, Debug, Eq, PartialEq))]
struct RuntimeRequirements {
    words: BTreeMap<String, llmlang_spg::target_word::WordReceipt>,
    checked_bootstrap_prefix: bool,
    builtins: BTreeSet<String>,
    requires_std: bool,
    host_threads: bool,
    host_pthreads: bool,
    local_tasks: bool,
    stackful: bool,
    managed_regions: bool,
    libc_errno: bool,
}

impl RuntimeRequirements {
    fn freestanding(&self) -> bool {
        !self.requires_std
            && !self.host_threads
            && !self.local_tasks
            && (self.libc_errno || self.builtins.contains(builtin::SYSCALL))
            && self.builtins.iter().all(|name| builtin::permits_freestanding(name))
    }
}

struct Lower<'a> {
    calls: &'a BTreeMap<String, Call>,
    used: BTreeSet<String>,
    requirements: &'a mut RuntimeRequirements,
    archived_copy_storage: bool,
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

    fn syscall_c_string_borrow(kind: &str, arg: &Expr) -> bool {
        matches!(kind, "CString" | "Nullable<CString>")
            && !matches!(arg, Expr::Path(path) if path.path.is_ident("null"))
            // An explicit C ABI pointer forwards unchanged, leaving EFAULT
            // handling to the kernel instead of dereferencing the argument.
            && !matches!(arg, Expr::Cast(cast) if matches!(cast.ty.as_ref(), Type::Ptr(_)))
            && !matches!(arg, Expr::MethodCall(call) if call.method == "as_ptr")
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
                debug_assert!(!Self::syscall_c_string_borrow(kind, arg));
                parse_quote!((#arg) as usize)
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
            let storage_version = if self.archived_copy_storage {
                llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            } else {
                self.language_version
            };
            match hosted_collection_type(storage_version, &spelling) {
                Ok(Some(allocation)) => {
                    self.requirements.requires_std = true;
                    *kind = allocation;
                    return;
                }
                Ok(None) => {}
                Err(error) => {
                    self.error.get_or_insert(error);
                    return;
                }
            }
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
                            "U128" => Some("u128"),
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
            && matches!(call_spelling(path).as_str(), "JoinClaimError::Missing" | "JoinClaimError::SelfJoin")
        {
            *path = parse_quote!(__llmlang_pthread::#path);
            self.requirements.host_threads = true;
            self.requirements.host_pthreads = true;
            return;
        }
        if self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            && path.leading_colon.is_none()
            && path.segments.iter().all(|segment| segment.arguments.is_empty())
            && matches!(call_spelling(path).as_str(),
                "TaskChannelSendErrorI64::Closed" | "TaskChannelSendErrorI64::TimedOut"
                    | "TaskChannelSendErrorCancelToken::Closed" | "TaskChannelSendErrorCancelToken::TimedOut"
                    | "TaskChannelTrySendErrorCancelToken::Full" | "TaskChannelTrySendErrorCancelToken::Closed"
                    | "TaskChannelReceiveOutcomeI64::Value" | "TaskChannelReceiveOutcomeI64::Closed"
                    | "TaskChannelReceiveOutcomeI64::TimedOut"
                    | "FiberCompletionWaitOutcome::Ready" | "FiberCompletionWaitOutcome::TimedOut"
                    | "FiberCompletionWaitOutcome::Cancelled" | "FiberCompletionWaitOutcome::Unavailable")
        {
            *path = parse_quote!(__llmlang_local_tasks::#path);
            self.requirements.local_tasks = true;
            return;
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
                if bitcast::has_type_arguments(&path.path) {
                    let result = bitcast::Pair::parse(call).and_then(|pair| {
                        self.visit_expr_mut(&mut call.args[0]);
                        pair.lower(&call.args[0], self.language_version)
                    });
                    match result {
                        Ok(lowered) => *expr = lowered,
                        Err(error) => { self.error.get_or_insert(error); }
                    }
                    return;
                }
                if let Some(operation) = builtin::resource_intrinsic(&call_spelling(&path.path)) {
                    let boundary = match operation {
                        Operation::Acquire => Operation::acquisition_source(&call.args[1]),
                        Operation::Release => Operation::release_source(&call.args[1]),
                        Operation::Get => None,
                    };
                    // Resource intrinsics admit C boundaries returning I32 and
                    // syscall or foreign boundaries returning AbiResult.
                    let widen = boundary.as_ref().is_some_and(|name| {
                        matches!(self.calls.get(name), Some(Call::Source { raw_abi: false, .. }))
                    });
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
                            let raw = &mut call.args[1];
                            if widen {
                                *raw = parse_quote!((#raw) as AbiResult);
                            }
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
                            if widen {
                                let Expr::Closure(close) = &mut call.args[1] else {
                                    unreachable!("validated resource release");
                                };
                                let body = &close.body;
                                close.body = parse_quote!((#body) as AbiResult);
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
        if self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
            if let Some(record) = native_record::size_query(call) {
                let kind = native_record::symbol(&record);
                *expr = parse_quote!(core::mem::size_of::<#kind>() as u64);
                return;
            }
        }
        let name = call_spelling(&callee.path);
        if let Some((method, operands)) = f80_words_operation(&name) {
            if !bitcast::supports(self.language_version) || call.args.len() != operands.len() {
                self.reject("invalid F80 word operation");
                return;
            }
            let method = format_ident!("{method}");
            let args = &call.args;
            *expr = parse_quote!(F80::#method(#args));
            return;
        }
        if let Some((operation, arity, _)) = registered_thread_operation(&name).filter(|_| {
            self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                && !self.calls.contains_key(&name)
        }) {
            if call.args.len() != arity {
                self.reject(format!("{name} requires {arity} operand(s)"));
                return;
            }
            self.requirements.host_threads = true;
            self.requirements.host_pthreads = true;
            let operation = format_ident!("{operation}");
            let arguments = &call.args;
            *expr = parse_quote!(__llmlang_pthread::#operation(#arguments));
            return;
        }
        if let Some((operation, arity)) = hosted_storage_operation(&name).filter(|_| {
            (self.archived_copy_storage || self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION)
                && !self.calls.contains_key(&name)
        }) {
            if call.args.len() != arity {
                self.reject(format!("{name} requires {arity} operand(s)"));
                return;
            }
            self.requirements.requires_std = true;
            let operation = format_ident!("{operation}");
            let arguments = &call.args;
            *expr = parse_quote!(#operation(#arguments));
            return;
        }
        if let Some((method, arity)) = collection_operation(&name).filter(|_| {
            (collection_operation_supported(&name, self.language_version)
                || (self.archived_copy_storage && name == SLICE_LEN))
                && !self.calls.contains_key(&name)
        }) {
            if call.args.len() != arity {
                self.reject(format!("{name} requires {arity} operand(s)"));
                return;
            }
            if name == SLICE_LEN {
                let sequence = &call.args[0];
                *expr = parse_quote!(<[_]>::len(&(#sequence)[..]));
            } else if name == "slice::as_c_str" {
                let bytes = &call.args[0];
                *expr = parse_quote!(core::ffi::CStr::from_bytes_with_nul(#bytes).ok());
            } else if name == ITERATOR_FROM_FN {
                let pull = &call.args[0];
                *expr = parse_quote!(core::iter::from_fn(#pull));
            } else if name == OPTION_TAKE {
                let slot = &call.args[0];
                *expr = parse_quote!(core::option::Option::take(#slot));
            } else if name == ITERATOR_INTO_ITER {
                let value = &call.args[0];
                *expr = parse_quote!(core::iter::IntoIterator::into_iter(#value));
            } else if name == VALUE_CLONE {
                let value = &call.args[0];
                *expr = parse_quote!(core::clone::Clone::clone(#value));
            } else if name == FD_WRITE {
                let args = &call.args;
                self.requirements.builtins.insert(builtin::SYSCALL.into());
                *expr = parse_quote!(llmlang_write_fd(#args));
            } else if matches!(name.as_str(), VECTOR_NEW | VECTOR_RESERVE | VECTOR_PUSH) {
                self.requirements.requires_std = true;
                let operation = format_ident!("{method}");
                let args = &call.args;
                *expr = parse_quote!(Vec::#operation(#args));
            } else {
                let method = format_ident!("{method}");
                let args = &call.args;
                *expr = parse_quote!(<[_]>::#method(#args));
            }
            return;
        }
        if let Some(lowered) = builtin::lower_simd(&name, call, self.language_version) {
            match lowered {
                Ok(lowered) => *expr = lowered,
                Err(error) => { self.error.get_or_insert(error); }
            }
            return;
        }
        if self.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
            if builtin::region_intrinsic(&name) {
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
            if let Some(lowered) = builtin::lower_bound_method(&name, call) {
                *expr = lowered;
                return;
            }
            if let Some(lowered) = builtin::lower_c_pointer(&name, call) {
                *expr = lowered;
                return;
            }
        }
        if let Some(Call::Errno(operation)) = self.calls.get(&name) {
            self.used.insert(name);
            self.requirements.libc_errno = true;
            *expr = operation.lower();
            return;
        }
        if let Some(Call::HostThread(operation)) = self.calls.get(&name) {
            self.used.insert(name);
            self.requirements.host_threads |= !operation.is_local_task();
            self.requirements.local_tasks |= operation.is_local_task();
            self.requirements.stackful |= operation.is_stackful();
            self.requirements.libc_errno |= operation.uses_libc_errno();
            if let Some(scalar) = host_thread::fiber_local_key_type(operation.name) {
                let checked = host_thread::constant_local_seed(self.package, call.args.first(), scalar)
                    .and_then(|(hash, seed)| {
                        let callback = call.args.iter().nth(1)
                            .ok_or_else(|| validation("task-local key requires a scoped callback"))?;
                        Ok(parse_quote!(__llmlang_local_tasks::task_local_with_constant(#hash, #seed, #callback)))
                    });
                match checked {
                    Ok(lowered) => *expr = lowered,
                    Err(error) => { self.error.get_or_insert(error); }
                }
            } else {
                *expr = operation.lower(&call.args);
            }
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
                            let borrowed = borrowed_parameters(&signature.typed);
                            let arguments = adapt_arguments(call.args.iter().skip(2), &borrowed);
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
            borrowed_arguments,
            suspending,
        }) = self.calls.get(&name)
        {
            if call.args.len() != *arity {
                self.reject(format!("{name}: wrong native argument count"));
                return;
            }
            self.used.insert(name);
            let symbol = source_symbol(implementation);
            let args = adapt_arguments(call.args.iter(), borrowed_arguments);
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
            let mut retain_c_string = false;
            let mut operands = Vec::new();
            let mut parameters = Vec::new();
            let mut words = Vec::new();
            for (index, (kind, arg)) in native.types.iter().zip(&call.args).enumerate() {
                let parameter = format_ident!("__llmlang_syscall_arg_{index}");
                parameters.push(parameter.clone());
                // Keep a checked C-string operand borrowed while later operands
                // are evaluated. Convert the borrow to an address at the call.
                if Self::syscall_c_string_borrow(kind, arg) {
                    retain_c_string = true;
                    operands.push(parse_quote!(&(#arg)));
                    words.push(quote! {
                        core::convert::AsRef::<core::ffi::CStr>::as_ref(#parameter).as_ptr() as usize
                    });
                } else {
                    operands.push(self.word(kind, arg));
                    words.push(quote!(#parameter));
                }
            }
            let func = native.symbol();
            *expr = if retain_c_string {
                parse_quote! {
                    match (#(#operands,)*) {
                        (#(#parameters,)*) => unsafe { #func(#(#words),*) }
                    }
                }
            } else {
                parse_quote!(unsafe { #func(#(#operands),*) })
            };
            return;
        }
        if let Some(operation) = name.strip_prefix(builtin::PREFIX).and_then(source_operation) {
            if call.args.len() != operation.arity {
                self.reject(format!("{name}: wrong primitive argument count"));
                return;
            }
            self.requirements.requires_std |= operation.needs_std;
            *expr = operation.lower(&call.args);
            return;
        }
        if builtin::retired_io(&name) {
            self.error.get_or_insert_with(|| ServerError::new(
                "MissingImplementation", format!("{name} has been retired. Use stdlib.io"),
            ));
            return;
        }
        if name == builtin::RETIRED_LEN {
            self.error.get_or_insert_with(|| ServerError::new(
                "MissingImplementation", "builtin__len has been retired. Use slice::len",
            ));
            return;
        }
        if name.starts_with(builtin::PREFIX) {
            self.requirements.builtins.insert(name.clone());
            if let Some(lowered) = builtin::lower_core(&name, &call.args) {
                *expr = lowered;
                return;
            }
        }
        match name.as_str() {
            "Some" | "Ok" | "Err" if call.args.len() == 1 => {}
            _ if self.callable_parameters.contains(&name) && call.args.len() == 1 => {}
            _ if native_record::variant_arity(self.package, &callee.path) == Some(call.args.len()) => {}
            _ if llmlang_spg::constant::supports(self.language_version)
                && super::native_constant::variant_arity(self.package, &callee.path) == Some(call.args.len()) => {}
            _ => self.reject(format!(
                "call is outside the native profile or has no pin: {name}"
            )),
        }
    }
}

pub(super) struct Output {
    pub managed_protocol_checks: BTreeMap<String, Vec<Value>>,
    pub words: BTreeMap<String, llmlang_spg::target_word::WordReceipt>,
    pub record_cleanups: BTreeMap<String, String>,
    pub scalar_runtime_free: bool,
    pub source: String,
    pub executable: bool,
    freestanding: bool,
    pub exports: Value,
    pub calls: CallsByCaller,
    pub file_closes: BTreeMap<String, Value>,
    pub file_opens: BTreeMap<String, Value>,
    pub file_seeks: BTreeMap<String, Value>,
    pub stdio_forwards: BTreeMap<String, Value>,
    pub ordinary_validator: super::frame_validator::ordinary_output::CheckedOutput,
    pub reserved_renderers: super::frame_validator::ordinary_output::CheckedOutput,
    pub ordinary_frames: super::frame_validator::ordinary_output::CheckedOutput,
    pub ordinary_helpers: super::frame_validator::ordinary_output::CheckedOutput,
    pub ordinary_launchers: super::frame_validator::ordinary_output::CheckedOutput,
    pub bootstrap_package_entry: Option<super::bootstrap_package_entry::Attachment>,
    pub imports: BTreeMap<String, llmlang_spg::CImport>,
    // Keep the declared slots independently of resolved artifacts. Only
    // historical C imports may use archive lookup without a receipt.
    pub native_slots: BTreeMap<String, llmlang_spg::unified_imports::ImportType>,
    /// The resolved unified native imports of the reachable foreign
    /// declarations (plan item 054): the production resolution records the
    /// build receipt takes, keyed by implementation identity.
    pub native_resolutions: BTreeMap<String, super::unified_native::ResolvedNativeImport>,
    pub local_tasks: bool,
    pub stackful: bool,
    pinned_heavy_policy: bool,
    pub requires_state_verification: bool,
    hosted_errno: bool,
    host_threads: bool,
}

impl Output {
    pub(super) fn require_stage0_executable(&self, freestanding: bool) -> Result<()> {
        if self.executable
            && self.freestanding == freestanding
            && self.imports.is_empty()
            && !self.hosted_errno
            && !self.host_threads
            && !self.local_tasks
            && !self.stackful
        {
            return Ok(());
        }
        Err(ServerError::new(
            "UnsupportedProfile",
            if freestanding {
                "Stage 0 requires a freestanding executable with no additional native link inputs"
            } else {
                "Stage 0 requires a hosted executable with no additional native link inputs"
            },
        ))
    }

    pub(super) fn require_independent_runtime(&self) -> Result<()> {
        if self.freestanding {
            return Ok(());
        }
        let message = if self.host_threads {
            "independent Linux runtime profile does not support reachable hosted OS thread adapters"
        } else {
            "selected snapshot does not produce an independent Linux executable"
        };
        Err(ServerError::new("UnsupportedProfile", message))
    }
}

/// Resolve package calls only in the transient emission IR. The canonical
/// caller and its exact required contract remain unchanged in storage.
fn link_package_calls(ir: &mut Value, caller: &str, bindings: &CallBindings) -> Result<()> {
    match ir {
        Value::Object(node) => {
            if let Some(reference) = node.remove("package_call") {
                let call: llmlang_spg::canonical_ast::PackageCall = serde_json::from_value(reference)?;
                let key = (caller.to_owned(), call);
                let implementation = bindings.package_links.get(&key)
                    .ok_or_else(|| validation("unresolved package call in target build"))?;
                node.insert("callee_impl_hash".into(), Value::String(implementation.clone()));
                node.insert("required_contract_hash".into(), Value::String(key.1.required_contract_hash));
            }
            for value in node.values_mut() {
                link_package_calls(value, caller, bindings)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                link_package_calls(item, caller, bindings)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn bootstrap_vector_providers(
    package: &Package, row: &Value, references: impl IntoIterator<Item = llmlang_spg::canonical_ast::PackageCall>,
    bindings: &CallBindings, target: Target<'_>, pending: &mut BTreeSet<String>,
) -> Result<Vec<ResolvedCall>> {
    let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing bootstrap vector caller"))?;
    references.into_iter().map(|reference| {
        let interface = reference.qualified_interface.clone();
        let signature = reference.function_signature_hash.clone();
        let contract = reference.required_contract_hash.clone();
        let pin = bindings.package_links.get(&(caller.to_owned(), reference))
            .ok_or_else(|| validation("missing selected bootstrap byte-vector implementation"))?;
        let provider = package.tables["functions"].get(pin)
            .ok_or_else(|| validation("missing selected byte-vector row"))?;
        require_function_target(provider, target)?;
        let checked = match interface.as_str() {
            "stdlib.to_vec" => super::unified_source::is_vector_clone(provider),
            "stdlib.extend_from_slice" => super::unified_source::is_vector_extend(provider),
            "stdlib.push_value" => super::unified_source::is_vector_push(provider),
            _ => false,
        };
        if !checked || provider["function_signature_hash"] != signature
            || provider["provided_contract_hash"] != contract
        {
            return Err(validation("bootstrap rewrite requires exact verified vector requirements"));
        }
        pending.insert(pin.clone());
        Ok(ResolvedCall { callee_impl_hash: pin.clone(), required_contract_hash: contract, binding: None })
    }).collect()
}

fn lower_body(
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
    target: Target<'_>,
    syscalls: &mut BTreeMap<syn::Ident, Syscall>,
    pending: &mut BTreeSet<String>,
    requirements: &mut RuntimeRequirements,
    exact_graph: Option<&llmlang_spg::Graph>,
    cleanup_owners: &BTreeMap<String, Option<String>>,
) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    #[cfg(test)]
    if let Some(replay) = super::named_catalog::lowering_input(row) {
        let (original, edges) = lower_body_inner(
            package, row, bindings, target, &mut syscalls.clone(), &mut pending.clone(),
            &mut requirements.clone(), exact_graph, cleanup_owners,
        )?;
        let (mut body, resolved) = lower_body_inner(
            package, &replay, bindings, target, syscalls, pending,
            requirements, exact_graph, cleanup_owners,
        )?;
        assert_eq!(edges, resolved);
        super::named_catalog::match_emitted_format(original, &mut body);
        return Ok((body, resolved));
    }
    lower_body_inner(
        package, row, bindings, target, syscalls, pending, requirements, exact_graph, cleanup_owners,
    )
}

fn lower_body_inner(
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
    target: Target<'_>,
    syscalls: &mut BTreeMap<syn::Ident, Syscall>,
    pending: &mut BTreeSet<String>,
    requirements: &mut RuntimeRequirements,
    exact_graph: Option<&llmlang_spg::Graph>,
    cleanup_owners: &BTreeMap<String, Option<String>>,
) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    require_function_target(row, target)?;
    let mut projected;
    let row = if super::hosted::covers(row) {
        projected = super::hosted::projected(row)?;
        &projected
    } else if let Some(source) = super::unified_simd::source(row) {
        super::unified_simd::selected("", package, row, bindings)?;
        projected = row.clone();
        projected["canonical_body"] = json!(super::unified_simd::runtime_source(source));
        &projected
    } else if let Some(source) = super::unified_float::source(row) {
        super::unified_float::references(package, row)?;
        projected = row.clone();
        projected["canonical_body"] = json!(source);
        &projected
    } else { row };
    #[cfg(test)]
    if let Some(edge) = row["impl_hash"].as_str().and_then(|id| bindings.byte_transfer_comparisons.get(id)) {
        let body = dependent_tail::lower_transfer_comparison(package, row, edge, target)?;
        pending.insert(edge.callee_impl_hash.clone());
        return Ok((body, BTreeSet::from([edge.clone()])));
    }
    #[cfg(test)]
    if let Some(input) = row["impl_hash"].as_str().and_then(|id| bindings.ordinary_validator_comparisons.get(id)) {
        let (body, calls) = super::frame_validator::active_native_comparison::ordinary_body_comparison::ordinary_native_assembly::lower(package, row, input, target)?;
        pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
        return Ok((body, calls));
    }
    if super::errno_adapter::covers(row) {
        let id = row["impl_hash"].as_str().ok_or_else(|| validation("missing errno adapter"))?;
        let plan = bindings.errno_adapters.get(id).ok_or_else(|| validation("unreplayed errno adapter"))?;
        let body = plan.lower(id, bindings, target)?;
        pending.extend(plan.calls.iter().map(|call| call.callee_impl_hash.clone()));
        requirements.requires_std = true;
        return Ok((body, plan.calls.iter().cloned().collect()));
    }
    if super::frame_validator::ordinary_covers(row) {
        let (body, calls) = super::frame_validator::ordinary_output::lower(package, row, target)?;
        pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
        return Ok((body, calls));
    }
    if super::startup_frame::reserved_output::covers(row) {
        let (body, call) = super::startup_frame::reserved_output::lower(package, row, bindings, target)?;
        pending.insert(call.callee_impl_hash.clone());
        return Ok((body, BTreeSet::from([call])));
    }
    if super::stream_dispatch::covers(row) {
        let (body, calls) = super::stream_dispatch::lower(package, row, bindings, target)?;
        requirements.requires_std = true;
        pending.extend(calls.iter().map(|c|c.callee_impl_hash.clone()));
        return Ok((body, calls));
    }
    if llmlang_spg::named_function_text::scoped_read::covers(&row["canonical_body"]) {
        let (body, calls) = super::memory_read::lowering::lower(row, bindings, target)?;
        requirements.requires_std = true;
        pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
        return Ok((body, calls));
    }
    if super::file_buffer::covers(row) {
        let (body, calls) = super::file_buffer::lower(package, row, bindings, target)?;
        requirements.requires_std = true;
        pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
        return Ok((body, calls));
    }
    if super::startup_frame::ordinary_output::covers(row) {
        let (body, calls) = super::startup_frame::ordinary_output::lower(package, row, bindings, target)?;
        requirements.requires_std = true;
        pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
        return Ok((body, calls));
    }
    if super::startup_frame::ordinary_launcher::covers(row) {
        let (body, calls) = super::startup_frame::ordinary_launcher::lower(package, row, bindings, target)?;
        requirements.requires_std = true;
        pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
        return Ok((body, calls));
    }
    if super::startup_frame::project_helper::covers(row) {
        let (body, calls) = super::startup_frame::project_helper::lower(package, row, bindings, target)?;
        requirements.requires_std = true;
        pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
        return Ok((body, calls));
    }
    if let Some(graph) = exact_graph {
        if let Some(body) = super::native_region::lower_exact_static(package, graph, row)? {
            requirements.requires_std = true;
            requirements.managed_regions = true;
            return Ok((body, BTreeSet::new()));
        }
        if let Some(body) = super::native_region::lower_exact_runtime(package, graph, row, false)? {
            requirements.requires_std = true;
            requirements.managed_regions = true;
            return Ok((body, BTreeSet::new()));
        }
        let signature = package.function_signature(row).map_err(validation)?;
        let source = row["canonical_body"].as_str()
            .ok_or_else(|| validation("exact-layout functions require a source body"))?;
        let implementation = row["impl_hash"].as_str().expect("admitted implementation");
        let catalog = bindings.interfaces.get(implementation)
            .ok_or_else(|| validation("missing exact-layout interface catalog"))?;
        let (body, resolved) = super::native_exact_body::lower(graph, package, catalog, &signature.typed, source, false)?;
        pending.extend(resolved.iter().map(|call| call.callee_impl_hash.clone()));
        return Ok((body, resolved));
    }

    // Only closed, reprojected portable sequence functions can enter
    // the existing typed iterator lowerer through the named representation.
    let sequence_row;
    let sequence_profile = super::unified_source::SequenceProfile::decode(&row["canonical_body"]);
    let row = if let Some(profile) = sequence_profile {
        let source = super::unified_source::sequence_source(package, row, profile)?;
        if profile.name == "stdlib.position_iter" {
            // The checked named source consumes the first absent event. Its
            // cursor is a language USize even on a narrower host (ADR-045).
            return Ok((parse_quote!({
                let mut index = 0u64;
                for item in value {
                    if predicate(item) { return Some(index); }
                    index = index.checked_add(1).expect("iterator position overflow");
                }
                None
            }), BTreeSet::new()));
        }
        sequence_row = {
            let mut typed = row.clone();
            typed["canonical_body"] = Value::String(source);
            typed
        };
        &sequence_row
    } else { row };
    if super::unified_source::is_empty_sequence(row) {
        super::unified_source::reference_ir(package, row)?;
        if !row["impl_hash"].as_str().and_then(|id| bindings.interfaces.get(id)).is_some_and(|catalog| {
            slice_len_is_intrinsic(&package.manifest.language_version, catalog)
        }) {
            return Err(validation("sequence observation requires intrinsic slice length"));
        }
        return Ok((parse_quote!({ <[_]>::len(value) == 0 }), BTreeSet::new()));
    }
    if super::generic_arithmetic::unified(row) {
        let body = super::scalar_source::compile(&super::generic_arithmetic::checked_ir(package, row)?)?;
        return Ok((parse_quote!({
            let value = LlmlangChecked::read_value(value);
            core::result::Result::ok((|| -> Result<_, LlmlangError> #body)())
        }), BTreeSet::new()));
    }
    if super::unified_source::is_unified_row(package, row) {
        if super::foreign_tail::covers(row) {
            let (body, edges) = super::foreign_tail::lower(package, row, bindings, target)?;
            pending.extend(edges.iter().map(|edge| edge.callee_impl_hash.clone()));
            return Ok((body, edges));
        }
        if let Some((body, edges)) = checked_callback::lower(package, row, bindings, target)? {
            pending.extend(edges.iter().map(|edge| edge.callee_impl_hash.clone()));
            return Ok((body, edges));
        }
        if super::layout_size::covers(row) {
            let implementation = row["impl_hash"].as_str().ok_or_else(|| validation("missing native layout size identity"))?;
            let plan = bindings.layout_sizes.get(implementation)
                .ok_or_else(|| validation("missing native layout size owning selection"))?;
            return Ok((plan.lower(row, target)?, BTreeSet::new()));
        }
        if let Some(name) = super::unified_source::primitive_name(row)? {
            // The registration fixes the arguments in declaration order.
            // Only these exact wrapper bodies may bypass scalar lowering.
            if target != LINUX_X86_64 {
                return Err(validation(format!("no registered primitive {name} for target {target:?}")));
            }
            let call = if let Some(operation) = errno::primitive(package, row, target)? {
                requirements.libc_errno = true;
                operation.lower()
            } else {
                let signature = package.function_signature(row).map_err(validation)?;
                let args = signature.typed["parameters"].as_array()
                    .ok_or_else(|| validation("missing primitive wrapper parameters"))?
                    .iter().map(|param| {
                        let name = param["name"].as_str()
                            .ok_or_else(|| validation("missing primitive parameter name"))?;
                        let ident: syn::Ident = syn::parse_str(name).map_err(validation)?;
                        Ok::<Expr, ServerError>(parse_quote!(#ident))
                    }).collect::<Result<_>>()?;
                requirements.builtins.insert(name.to_owned());
                builtin::lower_core(name, &args)
                    .ok_or_else(|| validation(format!("no native lowering for primitive {name}")))?
            };
            let body = if name == builtin::SYSCALL {
                // The supported kernel returns a signed machine word in
                // RAX. The LLMLang wrapper exposes a fixed-width I64.
                parse_quote!({ (#call) as i64 })
            } else {
                parse_quote!({ #call })
            };
            return Ok((body, BTreeSet::new()));
        }
        // A unified-profile body comes from the canonical AST: the exact
        // converter output is compiled, never source text (plan item 037).
        // The pins replay the same callee target checks the scalar path
        // applies, so the exact-call admission stays profile-independent.
        if let Some([clone, append]) = super::unified_source::prefix_rewrite(package, row)? {
            let selected = bootstrap_vector_providers(package, row, [clone, append], bindings, target, pending)?;
            requirements.requires_std = true;
            if requirements.checked_bootstrap_prefix {
                return Ok((parse_quote!({
                    let prefix = b"pub fn scalar";
                    if source.len() <= prefix.len() || &source[..prefix.len()] != prefix {
                        return Ok(Vec::new());
                    }
                    let suffix = &source[prefix.len()..];
                    let header = b"fn pinned_";
                    let separator = b"_";
                    let size = header.len().checked_add(implementation.len())
                        .and_then(|size| size.checked_add(separator.len()))
                        .and_then(|size| size.checked_add(contract.len()))
                        .and_then(|size| size.checked_add(suffix.len()))
                        .ok_or(LlmlangError::ArithmeticOverflow)?;
                    let mut output = Vec::new();
                    output.try_reserve_exact(size).map_err(|_| LlmlangError::InvalidInput)?;
                    output.extend_from_slice(header);
                    output.extend_from_slice(implementation);
                    output.extend_from_slice(separator);
                    output.extend_from_slice(contract);
                    output.extend_from_slice(suffix);
                    Ok(output)
                }), selected.into_iter().collect()));
            }
            let clone = source_symbol(&selected[0].callee_impl_hash);
            let append = source_symbol(&selected[1].callee_impl_hash);
            return Ok((parse_quote!({
                let prefix = b"pub fn scalar";
                let width = prefix.len();
                if source.len() <= width || &source[..width] != prefix {
                    return #clone::<u8>(b"");
                }
                let mut output = #clone::<u8>(b"fn pinned_");
                #append::<u8>(&mut output, implementation);
                #append::<u8>(&mut output, b"_");
                #append::<u8>(&mut output, contract);
                #append::<u8>(&mut output, &source[width..]);
                output
            }), selected.into_iter().collect()));
        }
        if super::unified_source::is_vector_clone(row) {
            let signature = package.function_signature(row).map_err(validation)?.typed;
            let source = llmlang_spg::named_function_text::vector_clone_parameter(&signature)
                .ok_or_else(|| validation("invalid generic vector clone signature"))?;
            let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing vector clone contract"))?;
            super::unified_source::check_vector_contract(package, contract, &signature, true)?;
            let implementation = row["impl_hash"].as_str().expect("admitted implementation");
            if !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                super::unified_source::vector_clone_intrinsics(&package.manifest.language_version, catalog)
            }) {
                return Err(validation("generic vector clone requires the exact intrinsic operations"));
            }
            let trap = super::unified_source::vector_clone_trap(row)?;
            let pin = bindings.package_links.get(&(implementation.to_owned(), trap.clone()))
                .ok_or_else(|| validation("missing selected vector clone trap"))?;
            let callee = &package.tables["functions"][pin];
            require_function_target(callee, target)?;
            if super::unified_source::primitive_name(callee)? != Some("builtin__trap")
                || callee["function_signature_hash"] != trap.function_signature_hash
                || callee["provided_contract_hash"] != trap.required_contract_hash
            {
                return Err(validation("vector clone requires the exact registered trap"));
            }
            let trap_symbol = source_symbol(pin);
            let owner = if source == "__llmlang_owner" { format_ident!("__llmlang_output") } else { format_ident!("__llmlang_owner") };
            let source: syn::Ident = syn::parse_str(source).map_err(validation)?;
            requirements.requires_std = true;
            pending.insert(pin.clone());
            return Ok((parse_quote!({
                let mut #owner = llmlang_allocate_values_or_abort(<[_]>::len(#source));
                for __llmlang_item in #source {
                    if let core::result::Result::Err(_) = llmlang_allocation_push(&mut #owner, core::clone::Clone::clone(__llmlang_item)) {
                        #trap_symbol();
                    }
                }
                llmlang_allocation_into_values(#owner)
            }), BTreeSet::from([ResolvedCall {
                callee_impl_hash: pin.clone(),
                required_contract_hash: trap.required_contract_hash,
                binding: None,
            }])));
        }
        if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parametric_move::KIND {
            return Ok((super::parent_record::checked_move(package, row)?, Default::default()));
        }
        if super::unified_source::is_vector_push(row) {
            let signature = package.function_signature(row).map_err(validation)?.typed;
            let (output, value) = llmlang_spg::named_function_text::vector_push_parameters(&signature)
                .ok_or_else(|| validation("invalid generic vector push signature"))?;
            let contract = row["provided_contract_hash"].as_str()
                .ok_or_else(|| validation("missing vector push contract"))?;
            super::unified_source::check_vector_push_contract(package, contract, &signature)?;
            let implementation = row["impl_hash"].as_str().expect("admitted implementation");
            if !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                super::unified_source::vector_push_intrinsics(&package.manifest.language_version, catalog)
            }) {
                return Err(validation("generic vector push requires the exact intrinsic operations"));
            }
            let output: syn::Ident = syn::parse_str(output).map_err(validation)?;
            let value: syn::Ident = syn::parse_str(value).map_err(validation)?;
            return Ok((parse_quote!({
                Vec::reserve(#output, 1);
                Vec::push(#output, #value);
            }), BTreeSet::new()));
        }
        if super::unified_source::is_vector_extend(row) {
            let signature = package.function_signature(row).map_err(validation)?.typed;
            let (output, source) = llmlang_spg::named_function_text::vector_extend_parameters(&signature)
                .ok_or_else(|| validation("invalid generic vector append signature"))?;
            let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing vector append contract"))?;
            super::unified_source::check_vector_contract(package, contract, &signature, false)?;
            let implementation = row["impl_hash"].as_str().expect("admitted implementation");
            if !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                super::unified_source::vector_extend_intrinsics(&package.manifest.language_version, catalog)
            }) {
                return Err(validation("generic vector append requires the exact intrinsic operations"));
            }
            let output: syn::Ident = syn::parse_str(output).map_err(validation)?;
            let source: syn::Ident = syn::parse_str(source).map_err(validation)?;
            // Keep the reservation and individual clone effects in source order.
            // A successful reservation also bounds every subsequent push.
            let element = ["__llmlang_item", "__llmlang_value", "__llmlang_element"]
                .into_iter().find(|name| output != *name && source != *name)
                .map(|name| format_ident!("{name}")).expect("two parameter names");
            return Ok((parse_quote!({
                Vec::reserve(#output, <[_]>::len(#source));
                for #element in #source {
                    Vec::push(#output, core::clone::Clone::clone(#element));
                }
            }), BTreeSet::new()));
        }
        let declaration = package.function_signature(row).map_err(validation)?;
        if let Some(op) = super::byte_output::Operation::decode(&row["canonical_body"]) {
            super::byte_output::check(package, row, op)?;
            let catalog = row["impl_hash"].as_str().and_then(|id| bindings.interfaces.get(id))
                .ok_or_else(|| validation("missing bounded output catalog"))?;
            super::byte_output::intrinsics(package, catalog, op)?;
            requirements.requires_std = true;
            return Ok((super::byte_output::lower(op), BTreeSet::new()));
        }
        if llmlang_spg::named_function_text::owned_cursor::signature(&declaration) {
            let implementation = row["impl_hash"].as_str().ok_or_else(|| validation("missing byte cursor implementation"))?;
            let catalog = bindings.interfaces.get(implementation)
                .ok_or_else(|| validation("missing byte cursor binding catalog"))?;
            let body = super::owned_cursor::lower(package, row, &declaration, catalog)?;
            requirements.requires_std = true;
            return Ok((body, BTreeSet::new()));
        }
        if let Some(call) = super::fallible_copy::checked_row(package, row)? {
            let implementation = row["impl_hash"].as_str().ok_or_else(|| validation("missing byte copy implementation"))?;
            let catalog = bindings.interfaces.get(implementation)
                .ok_or_else(|| validation("missing byte copy binding catalog"))?;
            super::fallible_copy::check_intrinsics(package, catalog)?;
            pending.insert(call.callee_impl_hash.clone());
            requirements.requires_std = true;
            let body = super::fallible_copy::lower(&declaration.typed, &call)?;
            return Ok((body, BTreeSet::from([call])));
        }
        if llmlang_spg::named_function_text::byte_reservation_signature(&declaration) {
            let implementation = row["impl_hash"].as_str().ok_or_else(|| validation("missing byte reservation implementation"))?;
            let catalog = bindings.interfaces.get(implementation)
                .ok_or_else(|| validation("missing byte reservation binding catalog"))?;
            let body = super::byte_reservation::lower(package, row, &declaration, catalog)?;
            return Ok((body, BTreeSet::new()));
        }
        if llmlang_spg::canonical_ast::utf8_transfer::signature(&declaration) {
            let body = super::utf8_transfer::lower(package, row, bindings)?;
            requirements.requires_std = true;
            return Ok((body, BTreeSet::new()));
        }
        if super::owned_c_string::covers(row) {
            let (body, resolved) = super::owned_c_string::lower(package, row, bindings)?;
            pending.extend(resolved.iter().map(|call| call.callee_impl_hash.clone()));
            requirements.requires_std = true;
            return Ok((body, resolved.into_iter().collect()));
        }
        if super::owned_text::form(row).is_some() {
            let (body, resolved) = super::owned_text::lower(package, row, bindings)?;
            pending.extend(resolved.iter().map(|call| call.callee_impl_hash.clone()));
            requirements.requires_std = true;
            return Ok((body, resolved.into_iter().collect()));
        }
        // Exact Unit vector calls must precede the scalar Unit store decoder.
        if super::vector_call::covers(row) {
            let implementation = row["impl_hash"].as_str().ok_or_else(|| validation("missing vector caller identity"))?;
            let (body, calls) = super::vector_call::lower(package, row, bindings.interfaces.get(implementation).map(std::sync::Arc::as_ref))?;
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            requirements.requires_std = true;
            return Ok((body, calls));
        }
        if let Some([destination, value]) = super::unit_simd_store::checked_row(package, row)? {
            return Ok((parse_quote!({ *#destination = #value.to_array(); Ok(()) }), BTreeSet::new()));
        }
        if let Some(call) = super::token_guard::quoted_call(package, row)? {
            let signature = package.function_signature(row).map_err(validation)?.typed;
            return Ok((super::token_guard::lower_quoted(&signature, &call)?, BTreeSet::from([call])));
        }
        if let Some(calls) = super::token_guard::checked_binary(package, row)? {
            let signature = package.function_signature(row).map_err(validation)?.typed;
            let implementation = row["impl_hash"].as_str().expect("admitted binary helper");
            if !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                slice_len_is_intrinsic(&package.manifest.language_version, catalog)
            }) {
                return Err(validation("binary helper requires intrinsic slice length in its exact call catalog"));
            }
            let body = super::token_guard::lower_binary(&signature, &calls)?;
            return Ok((body, calls.references().collect()));
        }
        if let Some(calls) = super::token_guard::checked_call_operands(package, row)? {
            let implementation = row["impl_hash"].as_str().expect("admitted operand writer");
            if !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                slice_len_is_intrinsic(&package.manifest.language_version, catalog)
            }) {
                return Err(validation("call operand writer requires intrinsic slice length in its exact call catalog"));
            }
            let body = super::token_guard::lower_call_operands(&declaration.typed, &calls)?;
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            return Ok((body, calls.into_iter().collect()));
        }
        if let Some(call) = super::shared_byte_order::checked_row(package, row)? {
            let signature = package.function_signature(row).map_err(validation)?.typed;
            let implementation = row["impl_hash"].as_str().expect("admitted shared-byte comparison");
            if !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                slice_len_is_intrinsic(&package.manifest.language_version, catalog)
            }) {
                return Err(validation("shared-byte comparison requires intrinsic slice length in its exact call catalog"));
            }
            let body = super::shared_byte_order::lower(&signature, call.as_ref())?;
            return Ok((body, call.into_iter().collect()));
        }
        if super::launch_arguments::checked_row(package, row)?.is_some() {
            return Err(validation("LaunchArgs dispatch requires the selected ordinary main binding"));
        }
        if super::decimal_text::applies(row) {
            let (body, resolved) = super::decimal_text::lower(package, row, bindings)?;
            pending.extend(resolved.iter().map(|call| call.callee_impl_hash.clone()));
            requirements.requires_std = true;
            return Ok((body, resolved.into_iter().collect()));
        }
        let projected = super::parent_record::scalar_calls(row)?;
        if !projected.is_empty() {
            pending.extend(projected.iter().map(|c| c.callee_impl_hash.clone()));
            return Ok((super::parent_record::checked(package, row)?.0.body, projected.into_iter().collect()));
        }
        if let Some(factory) = super::parent_record::factory(row)? {
            let catalog = bindings.interfaces.get(row["impl_hash"].as_str().unwrap_or_default())
                .ok_or_else(|| validation("missing parent initializer binding catalog"))?;
            let calls = factory.select(package, catalog)?;
            pending.extend(calls.iter().map(|c| c.callee_impl_hash.clone()));
            return Ok((super::parent_record::checked(package, row)?.0.body, calls.into_iter().collect()));
        }
        if super::observation_call::covers(row) {
            let (body, calls) = super::observation_call::lower(package, row)?;
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            requirements.requires_std = true;
            return Ok((body, calls));
        }
        if super::zip_consumer::covers(row) {
            let (body, calls) = super::zip_consumer::lower(package, row)?;
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            requirements.requires_std = true;
            return Ok((body, calls));
        }
        if super::owned_event::covers(row) {
            let (body, calls) = super::owned_event::lower(package, row)?;
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            requirements.requires_std = true;
            return Ok((body, calls));
        }
        if super::iterator_chain::covers(row) {
            let (body, calls) = super::iterator_chain::lower(package, row)?;
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            return Ok((body, calls));
        }
        if super::record_call::tail(row) {
            if super::record_call::external(row)?.is_some() {
                let call = super::record_call::lower(package, row, bindings, target)?;
                pending.insert(call.call.callee_impl_hash.clone());
                return Ok((call.outcome.body, [call.call].into_iter().collect()));
            }
            let call = super::record_call::checked(package, row)?;
            let catalog = bindings.interfaces.get(row["impl_hash"].as_str().unwrap_or_default())
                .ok_or_else(|| validation("missing record caller binding catalog"))?;
            let calls = call.select(package, catalog)?;
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            return Ok((call.outcome.body, calls.into_iter().collect()));
        }
        if let Some(calls) = super::decimal_write::checked_calls(package, row)? {
            let implementation = row["impl_hash"].as_str().ok_or_else(|| validation("missing decimal caller pin"))?;
            let catalog = bindings.interfaces.get(implementation)
                .ok_or_else(|| validation("missing decimal caller binding catalog"))?;
            let calls = super::decimal_write::select_bindings(package, catalog, calls)?;
            let writer = source_symbol(&calls[0].callee_impl_hash);
            let constructor = source_symbol(&calls[1].callee_impl_hash);
            let declaration = package.function_signature(row).map_err(validation)?;
            let dst: syn::Ident = syn::parse_str(declaration.typed["parameters"][0]["name"].as_str()
                .ok_or_else(|| validation("missing decimal destination"))?).map_err(validation)?;
            let value: syn::Ident = syn::parse_str(declaration.typed["parameters"][1]["name"].as_str()
                .ok_or_else(|| validation("missing decimal argument"))?).map_err(validation)?;
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            return Ok((parse_quote!({ Ok(#writer(#dst, #constructor(#value))) }), calls.into_iter().collect()));
        }
        if let Some(outcome) = super::structural_result::checked_row(package, row)? {
            let signature = package.function_signature(row).map_err(validation)?;
            if llmlang_spg::named_function_text::record_suffix_parameters(&signature.typed).is_some() {
                let implementation = row["impl_hash"].as_str().expect("admitted implementation");
                if !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                    slice_len_is_intrinsic(&package.manifest.language_version, catalog)
                }) {
                    return Err(validation("record suffix requires the intrinsic slice::len"));
                }
            }
            if super::structural_result::covers_sum_try(&signature.typed) && super::structural_result::calls::present(row) {
                let (body, calls) = super::structural_result::calls::link(package, row, bindings, target, outcome.body)?;
                pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
                return Ok((body, calls));
            }
            let calls = super::structural_result::selected_calls(package, row, bindings, target)?;
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            return Ok((outcome.body, calls));
        }
        if let Some(calls) = super::frame_layout::checked_row(package, row)? {
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            let signature = package.function_signature(row).map_err(validation)?;
            let body = super::frame_layout::lower(&signature.typed, &calls)?;
            return Ok((body, BTreeSet::from(calls)));
        }
        if row["canonical_body"]["body"]["kind"] == llmlang_spg::canonical_ast::byte_program::KIND {
            let catalog = row["impl_hash"].as_str()
                .and_then(|id| bindings.interfaces.get(id))
                .ok_or_else(|| validation("missing byte program catalog"))?;
            if !slice_len_is_intrinsic(&package.manifest.language_version, catalog) {
                return Err(validation("byte program requires intrinsic slice length"));
            }
            let calls = super::unified_source::byte_program_calls(package, &row["canonical_body"])?;
            let calls = if row["canonical_body"]["body"]["program"]["record"].is_object() {
                super::bootstrap_row_projector::select_bindings(package, catalog, calls)?.into_iter().collect()
            } else { calls };
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            let refs = llmlang_spg::canonical_ast::byte_program::vectors(&row["canonical_body"]).map_err(validation)?;
            let selected = bootstrap_vector_providers(package, row, refs, bindings, target, pending)?;
            requirements.requires_std |= !selected.is_empty();
            let symbols = selected.iter().map(|call| source_symbol(&call.callee_impl_hash)).collect::<Vec<_>>();
            let body = super::unified_source::lower_program(package, row, &symbols)?;
            return Ok((body, calls.into_iter().chain(selected).collect()));
        }
        if let Some(body) = super::unified_source::checked_byte_read(package, row)? {
            if row["canonical_body"]["body"]["statements"][1]["value"]["kind"] == "shared_c_str_match" {
                let id = row["impl_hash"].as_str().ok_or_else(|| validation("missing guarded caller"))?;
                if !bindings.interfaces.get(id).is_some_and(|catalog| {
                    slice_len_is_intrinsic(&package.manifest.language_version, catalog)
                        && collection_operation_is_intrinsic("slice::as_c_str", &package.manifest.language_version, catalog)
                }) {
                    return Err(validation("expected intrinsic guard and shared C-string test"));
                }
            }
            return Ok((body, BTreeSet::new()));
        }
        let declaration = package.function_signature(row).map_err(validation)?;
        if let Some(calls) = super::bootstrap_byte_emitter::row_calls(package, row, &declaration)? {
            let vectors = bootstrap_vector_providers(package, row, calls.vectors, bindings, target, pending)?;
            let body = super::bootstrap_byte_emitter::lower(&declaration, &calls.emitter, &vectors)?;
            requirements.requires_std = true;
            let direct = if matches!(calls.emitter, super::bootstrap_byte_emitter::Emitter::RowProjector { .. } | super::bootstrap_byte_emitter::Emitter::GuardDispatch(_) | super::bootstrap_byte_emitter::Emitter::CommandDispatch { .. } | super::bootstrap_byte_emitter::Emitter::ScopedCommandProjector { .. }) {
                let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing row projector identity"))?;
                let catalog = bindings.interfaces.get(caller)
                    .ok_or_else(|| validation("missing row projector binding catalog"))?;
                super::bootstrap_row_projector::select_bindings(package, catalog, calls.emitter.direct().iter().cloned())?
            } else {
                calls.emitter.direct().to_vec()
            };
            return Ok((body, direct.into_iter().chain(vectors).collect()));
        }
        if let Some(call) = super::owned_byte_update::checked_row(package, row)? {
            let signature = package.function_signature(row).map_err(validation)?;
            pending.insert(call.callee_impl_hash.clone());
            requirements.requires_std = true;
            let body = super::owned_byte_update::lower(&signature.typed, &call)?;
            return Ok((body, BTreeSet::from([call])));
        }
        if let Some(body) = super::unified_source::checked_owned_byte_vec(package, row)? {
            let signature = package.function_signature(row).map_err(validation)?;
            if signature.typed["parameters"][0]["type"] == "Allocation<U8>" {
                let implementation = row["impl_hash"].as_str().expect("admitted implementation");
                if target != LINUX_X86_64 || row["named_text"].is_null()
                    || !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                        collection_operation_is_intrinsic("allocation::into_values", &package.manifest.language_version, catalog)
                    })
                {
                    return Err(validation("allocation-to-vector requires its named Linux source and unshadowed intrinsic"));
                }
            }
            if signature.typed["parameters"][0]["type"] == "ByteSlice" {
                let implementation = row["impl_hash"].as_str().expect("admitted implementation");
                if !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                    super::owned_byte_vec::copy_operations_are_intrinsic(&package.manifest.language_version, catalog)
                }) {
                    return Err(validation("ByteVec copy requires the intrinsic allocation operations in its exact call catalog"));
                }
            }
            return Ok((body, BTreeSet::new()));
        }
        let signature = package.function_signature(row).map_err(validation)?.typed;
        if super::token_guard::covers(&signature) {
            let call = super::token_guard::row_call(package, row)?;
            let body = super::token_guard::lower(&signature, &call, row)?;
            return Ok((body, BTreeSet::from([call])));
        }
        let byte_search = super::byte_search::covers(&signature);
        if byte_search || super::byte_update::covers(&signature) {
            let implementation = row["impl_hash"].as_str().expect("admitted implementation");
            if !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                slice_len_is_intrinsic(&package.manifest.language_version, catalog)
            }) {
                return Err(validation("the byte operation requires intrinsic slice length in its exact call catalog"));
            }
            let body = if byte_search {
                super::byte_search::check_row(package, row, &signature)?;
                super::byte_search::lower(&signature)?
            } else {
                let provider = super::byte_update::check_row(package, row, &signature)?;
                pending.extend(provider.iter().map(|call| call.callee_impl_hash.clone()));
                let body = super::byte_update::lower(&signature, provider.as_ref())?;
                return Ok((body, provider.into_iter().collect()));
            };
            return Ok((body, BTreeSet::new()));
        }
        if super::bounded_byte_append::covers(&signature) {
            let implementation = row["impl_hash"].as_str().expect("admitted implementation");
            if !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                super::bounded_byte_append::operations_are_intrinsic(&package.manifest.language_version, catalog)
            }) {
                return Err(validation("bounded byte append requires intrinsic allocation operations in its exact call catalog"));
            }
            let byte = super::bounded_byte_append::row_byte(package, row, &signature)?;
            requirements.requires_std = true;
            return Ok((super::bounded_byte_append::lower(&signature, byte)?, BTreeSet::new()));
        }
        if dependent_tail::is_body(&row["canonical_body"]) {
            let (body, calls) = dependent_tail::lower(package, row, bindings, target)?;
            pending.extend(calls.iter().map(|call| call.callee_impl_hash.clone()));
            return Ok((body, calls));
        }
        let mut ir = super::unified_source::lower_scalar_ir(package, row, true)?;
        if row["canonical_body"]["body"]["statements"][0]["value"]["kind"] == "literal_c_str_match" {
            let id = row["impl_hash"].as_str().ok_or_else(|| validation("missing C-string caller"))?;
            if !bindings.interfaces.get(id).is_some_and(|catalog| collection_operation_is_intrinsic(
                "slice::as_c_str", &package.manifest.language_version, catalog)) {
                return Err(validation("C-string match must select the intrinsic"));
            }
            // Execute the checked borrowed conversion independently of the
            // verifier's constant discriminant reduction. No view escapes.
            let envelope = super::unified_source::decode_row(package, row)?;
            use llmlang_spg::canonical_ast::{Statement, Expression};
            let [Statement::Return { value: Expression::LiteralCStrMatch { bytes, .. } }]
                = envelope.body.statements.as_slice()
            else { return Err(validation("expected the closed C-string match")); };
            let literal = syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
            return Ok((parse_quote!({
                Ok(core::ffi::CStr::from_bytes_with_nul(#literal).is_ok())
            }), BTreeSet::new()));
        }
        let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing caller identity"))?;
        if llmlang_spg::target_word::uses_words(&row["canonical_body"]) {
            let profile = llmlang_spg::structure_layout::TargetAbiProfile::for_word_target(target).map_err(validation)?;
            let receipt = llmlang_spg::target_word::WordReceipt::derive(caller, &row["canonical_body"], &profile)
                .map_err(validation)?;
            receipt.specialize_ir(&mut ir).map_err(validation)?;
            requirements.words.insert(caller.to_owned(), receipt);
        }
        let mut resolved = BTreeSet::new();
        super::obligations::collect_pins(&ir, &mut resolved);
        for call in &resolved {
            let callee = package.tables["functions"].get(&call.callee_impl_hash)
                .ok_or_else(|| validation("unresolved direct implementation"))?;
            check_direct_target(callee)?;
        }
        // A selected package binding can be target-specific. The portable
        // direct-pin rule above applies only to original direct references.
        link_package_calls(&mut ir, caller, bindings)?;
        super::obligations::collect_pins(&ir, &mut resolved);
        for call in &resolved {
            let callee = package.tables["functions"].get(&call.callee_impl_hash)
                .ok_or_else(|| validation("unresolved selected implementation"))?;
            require_function_target(callee, target)?;
            if super::unified_source::primitive_name(callee)? == Some(builtin::SYSCALL) {
                return Err(validation("the Linux syscall primitive requires a registered adapter"));
            }
        }
        pending.extend(resolved.iter().map(|call| call.callee_impl_hash.clone()));
        let signature = package.function_signature(row).map_err(validation)?;
        let body = if signature.callable_kind() == llmlang_spg::CallableKind::Async {
            let mut envelope = super::unified_source::decode_row(package, row)?;
            let polls = super::unified_computation::project(package, row, &mut envelope)?;
            super::scalar_source::compile_with_polls(&ir, polls)?
        } else {
            super::scalar_source::compile(&ir)?
        };
        let body = if signature.callable_kind() == llmlang_spg::CallableKind::Suspending {
            super::scalar_source::proof_signature(package, row).map_err(validation)?;
            if resolved.len() != 1 {
                return Err(validation("missing exact stackful package tail target"));
            }
            // No cancellation checkpoint or owned capture. Both ordinary
            // outcomes complete the invocation. None is reserved for cancellation.
            parse_quote!({ core::option::Option::Some((|| -> Result<_, LlmlangError> #body)()) })
        } else if super::unified_source::is_total_row(package, row)? {
            // Total scalar entry points return the value directly. The
            // ordinary scalar emitter internally carries LlmlangError, as
            // it does for the historical total form below.
            parse_quote!({ (|| -> Result<_, LlmlangError> #body)().unwrap() })
        } else if signature.typed["result"] == "ExitStatus" {
            // The unified hosted main is an ordinary scalar body whose
            // fixed-width integer result is the exit status (ADR-032 maps
            // the numeric status to the platform exit code); a scalar
            // error in this increment aborts through the unwrap.
            parse_quote!({ (|| -> Result<_, LlmlangError> #body)().unwrap() })
        } else {
            body
        };
        return Ok((body, resolved));
    }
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
        let body = super::scalar_source::compile(&body)?;
        let body = if super::scalar_source::is_total_source(package, row) {
            parse_quote!({ (|| -> Result<_, LlmlangError> #body)().unwrap() })
        } else if super::scalar_source::is_overflow_option(package, row) {
            parse_quote!({
                core::result::Result::ok((|| -> Result<_, LlmlangError> #body)())
            })
        } else {
            body
        };
        return Ok((body, resolved));
    }
    let signature = package.function_signature(row).map_err(validation)?;
    if generic_arithmetic(package, row, &signature.typed).is_some() {
        // Read after evaluating both arguments, while the caller's shared borrow is live.
        let value: syn::Ident = syn::parse_str(signature.typed["parameters"][0]["name"]
            .as_str().ok_or_else(|| invalid("missing FixedInteger parameter name"))?)
            .map_err(validation)?;
        let source = row["canonical_body"].as_str().expect("generic arithmetic source");
        let body = super::scalar_source::compile(&super::scalar_source::lower_overflow_option(source)?)?;
        return Ok((parse_quote!({
            let #value = LlmlangChecked::read_value(#value);
            core::result::Result::ok((|| -> Result<_, LlmlangError> #body)())
        }), BTreeSet::new()));
    }
    let SourceResolution { calls, resolved, direct_await, .. } =
        resolve_source("", package, row, bindings, target, Some(cleanup_owners))?;
    let caller = row["impl_hash"].as_str().unwrap();
    let catalog = &bindings.interfaces[caller];
    let mut body = prepared_body(package, row, catalog)?;
    if let Some(occurrence) = direct_await {
        let pins = llmlang_spg::scheduling::direct_await_wrapper(&body.to_token_stream().to_string());
        if !occurrence.matches(caller, target, pins.as_ref()) {
            return Err(validation("prepared body does not match its resolved direct await occurrence"));
        }
    }
    let source = row["canonical_body"].as_str().expect("native implementation requires plain source");
    let suspending = signature.callable_kind() == llmlang_spg::CallableKind::Suspending;
    let mut lower = Lower {
        calls: &calls,
        archived_copy_storage: archived_copy_storage(&package.manifest.language_version, source, catalog),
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
            Call::Operation(_) | Call::Atomic(_) | Call::HostThread(_) | Call::Errno(_) => {}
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
    if sequence_profile.is_some_and(|profile| profile.name == "stdlib.position") {
        // Native slice offsets fit the fixed USize result on both selected targets.
        body = parse_quote!({ (|| -> Option<usize> #body)().map(|index| index as u64) });
    }
    if suspending {
        // The extra option carries cooperative cancellation independently of
        // the provider's source return type.
        body = parse_quote!({ core::option::Option::Some(#body) });
    }
    Ok((body, resolved))
}

pub(super) fn callable_parameters(signature: &Value) -> BTreeSet<String> {
    signature["parameters"].as_array().into_iter().flatten()
        .filter(|parameter| parameter["type"].as_str().is_some_and(|kind| {
            kind.starts_with("Callable<") || mutable_callable_type(kind)
        }))
        .filter_map(|parameter| parameter["name"].as_str().map(str::to_owned))
        .collect()
}

fn mutable_callable_type(kind: &str) -> bool {
    kind.starts_with("CallableMut<")
}

#[derive(Clone, Copy)]
enum ArgumentBorrow {
    Slice,
    MutableSlice,
    Exclusive,
    Shared,
}

fn borrowed_parameters(signature: &Value) -> BTreeMap<usize, ArgumentBorrow> {
    signature["parameters"].as_array().into_iter().flatten().enumerate()
        .filter_map(|(index, parameter)| {
            let kind = parameter["type"].as_str()?;
            let borrow = if ["Sequence<", "CopySequence<", "CloneSequence<"].into_iter().any(|prefix| kind.starts_with(prefix)) {
                ArgumentBorrow::Slice
            } else if kind.starts_with("MutSequence<") {
                ArgumentBorrow::MutableSlice
            } else if kind.starts_with("MutIterator<") || kind.starts_with("MutVector<") {
                ArgumentBorrow::Exclusive
            } else if kind.starts_with("FixedInteger<") {
                ArgumentBorrow::Shared
            } else {
                return None;
            };
            Some((index, borrow))
        })
        .collect()
}

fn adapt_arguments<'a>(
    arguments: impl Iterator<Item = &'a Expr> + 'a,
    borrowed_arguments: &'a BTreeMap<usize, ArgumentBorrow>,
) -> impl Iterator<Item = TokenStream> + 'a {
    arguments.enumerate().map(|(index, argument)| match borrowed_arguments.get(&index) {
        Some(ArgumentBorrow::Slice) => quote!(&(#argument)[..]),
        Some(ArgumentBorrow::MutableSlice) => quote!(&mut (#argument)[..]),
        Some(ArgumentBorrow::Exclusive) => quote!(&mut (#argument)),
        Some(ArgumentBorrow::Shared) => quote!(&(#argument)),
        None => quote!(#argument),
    })
}

fn generic_arithmetic_parameter(signature: &Value) -> Option<&str> {
    if !signature["callable_kind"].is_null() || !signature["safety"].is_null() {
        return None;
    }
    let [parameter] = signature["type_parameters"].as_array()?.as_slice() else {
        return None;
    };
    let [receiver, other] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let parameter = parameter.as_str()?;
    (receiver["type"] == format!("FixedInteger<{parameter}>")
        && other["type"] == parameter
        && signature["result"] == format!("Option<{parameter}>"))
        .then_some(parameter)
}

pub(super) fn generic_arithmetic<'a>(package: &Package, row: &Value, signature: &'a Value) -> Option<&'a str> {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || !(super::generic_arithmetic::unified(row) || row["canonical_body"].as_str().is_some_and(|source| {
            source.contains("try_arithmetic") && !uses_source_primitive(source)
        }))
    {
        return None;
    }
    generic_arithmetic_parameter(signature)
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
        .enumerate()
        .map(|(index, argument)| match argument {
            syn::GenericArgument::Type(kind) => generic_library_type(
                version, kind, variables, parameter && segment.ident == "CallableMut" && index == 0
                    && matches!(kind, Type::Path(path) if path.path.segments.len() == 1
                        && path.path.segments[0].ident == "Shared"),
            ),
            _ => Err(bad_type()),
        })
        .collect::<Result<Vec<_>>>()?;
    match (segment.ident.to_string().as_str(), args.as_slice()) {
        ("Option", [value]) => Ok(parse_quote!(Option<#value>)),
        ("Allocation", [element]) if version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION => {
            Ok(parse_quote!(Allocation<#element>))
        }
        ("Result", [value, error]) => Ok(parse_quote!(Result<#value, #error>)),
        ("Pair", [left, right]) if version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION => {
            Ok(parse_quote!((#left, #right)))
        }
        ("Sequence", [element]) if parameter => Ok(parse_quote!(&[#element])),
        ("CopySequence" | "CloneSequence", [element])
            if parameter && version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION =>
        {
            Ok(parse_quote!(&[#element]))
        }
        ("Vector", [element])
            if version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION =>
        {
            Ok(parse_quote!(Vec<#element>))
        }
        ("MutVector", [element])
            if parameter && version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION =>
        {
            Ok(parse_quote!(&mut Vec<#element>))
        }
        ("MutSequence", [element])
            if parameter && version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION =>
        {
            Ok(parse_quote!(&mut [#element]))
        }
        ("MutIterator", [element]) if parameter => {
            Ok(parse_quote!(&mut impl core::iter::Iterator<Item = #element>))
        }
        ("Shared", [value]) if parameter => Ok(parse_quote!(&#value)),
        ("FixedInteger", [element]) if parameter
            && version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION =>
            Ok(parse_quote!(&impl LlmlangChecked<Integer = #element>)),
        ("Callable", [input, output]) if parameter => Ok(parse_quote!(impl FnOnce(#input) -> #output)),
        ("CallableMut", [input, output]) if parameter => Ok(parse_quote!(impl FnMut(#input) -> #output)),
        _ => Err(bad_type()),
    }
}

fn borrowed_iterator_item(kind: &Value) -> Option<(&str, bool)> {
    let kind = kind.as_str()?.strip_suffix(">>")?;
    if let Some(item) = kind.strip_prefix("Iterator<Shared<") {
        Some((item, false))
    } else {
        kind.strip_prefix("Iterator<Exclusive<").map(|item| (item, true))
    }
}

fn slice_iterator_item(kind: &Value) -> Option<&str> {
    kind.as_str()?.strip_prefix("Iterator<Sequence<")?.strip_suffix(">>")
}

fn signature_rust_type(
    version: &str, kind: &Value, parameter: bool, variables: &[syn::Ident],
) -> Result<Type> {
    if variables.is_empty() {
        if parameter && version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            && kind.as_str().is_some_and(|kind| kind.starts_with("Sequence<"))
        {
            let kind = syn::parse_str(kind.as_str().expect("concrete sequence spelling"))
                .map_err(validation)?;
            return generic_library_type(version, &kind, variables, true);
        }
        return library_type(version, kind, parameter);
    }
    if !parameter && version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        if let Some(item) = slice_iterator_item(kind) {
            let item = variables.iter().find(|variable| *variable == item)
                .ok_or_else(|| validation("a slice iterator requires a bound element type"))?;
            return Ok(parse_quote!(impl core::iter::Iterator<Item = &'slice [#item]> + 'slice));
        }
        if let Some((item, exclusive)) = borrowed_iterator_item(kind) {
            let item = variables.iter().find(|variable| *variable == item)
                .ok_or_else(|| validation("a borrowed iterator requires a bound element type"))?;
            let mutable = exclusive.then(|| quote!(mut));
            return Ok(parse_quote!(impl core::iter::Iterator<Item = &#mutable #item> + '_));
        }
    }
    let spelling = kind.as_str().ok_or_else(|| invalid("expected native generic signature type"))?;
    if version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        if let Some(item) = spelling.strip_prefix("IntoIterator<").filter(|_| parameter)
            .and_then(|kind| kind.strip_suffix('>'))
        {
            let item = generic_library_type(version, &syn::parse_str(item).map_err(validation)?, variables, false)?;
            return Ok(parse_quote!(impl core::iter::IntoIterator<Item = #item>));
        }
        if let Some(item) = spelling.strip_prefix("Iterator<").and_then(|kind| kind.strip_suffix('>')) {
            let item = generic_library_type(version, &syn::parse_str(item).map_err(validation)?, variables, false)?;
            return Ok(parse_quote!(impl core::iter::Iterator<Item = #item>));
        }
    }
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

// The result of the two named searches is a fixed-width language index.
// Validate and emit it through the same projection. This is deliberately
// narrower than admitting USize at arbitrary generic argument positions.
fn generic_result_type(version: &str, signature: &Value, variables: &[syn::Ident]) -> Result<Type> {
    if version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        && signature["result"] == "Option<USize>"
        && llmlang_spg::function_signature_text(signature).ok()
            .and_then(|sig| super::unified_source::SequenceProfile::recognize(&sig))
            .is_some_and(|profile| matches!(profile.name, "stdlib.position" | "stdlib.position_iter"))
    {
        return Ok(parse_quote!(Option<u64>));
    }
    signature_rust_type(version, &signature["result"], false, variables)
}

pub(super) fn validate_generic_signature(version: &str, signature: &Value) -> Result<()> {
    if signature["parameters"].as_array().into_iter().flatten().any(|parameter| {
        parameter["type"].as_str().is_some_and(|kind| kind.starts_with("FixedInteger<"))
    }) && generic_arithmetic_parameter(signature).is_none() {
        return Err(invalid("FixedInteger<T> requires a matching integer operand and Option<T> result"));
    }
    let variables = generic_variables(signature)?;
    for parameter in signature["parameters"].as_array().into_iter().flatten() {
        signature_rust_type(version, &parameter["type"], true, &variables)?;
    }
    generic_result_type(version, signature, &variables)?;
    if let Some((element, exclusive)) = borrowed_iterator_item(&signature["result"]) {
        let parameters = signature["parameters"].as_array().expect("typed generic signature");
        let sequence = if exclusive { "MutSequence" } else { "Sequence" };
        if !matches!(parameters.as_slice(), [value] if value["type"] == format!("{sequence}<{element}>")) {
            return Err(validation(format!(
                "a borrowed iterator result requires one {sequence} parameter with the same element type",
            )));
        }
    }
    if let Some(element) = slice_iterator_item(&signature["result"]) {
        let parameters = signature["parameters"].as_array().expect("typed generic signature");
        if !matches!(parameters.as_slice(), [value, predicate]
            if value["type"] == format!("Sequence<{element}>")
                && predicate["type"] == format!("CallableMut<Shared<{element}>,Bool>"))
        {
            return Err(validation("a slice iterator result requires a matching Sequence and a mutable Boolean predicate"));
        }
    }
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
    let exact_layouts = version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION;
    if exact_layouts || version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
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
        let record = if exact_layouts {
            native_record::exact_signature_type(kind, parameter)?
        } else {
            native_record::signature_type(kind, parameter)?
        };
        if let Some(record) = record {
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
    if kind == "Unit" && !parameter && (exact_layouts || llmlang_spg::supports_simd(version)) {
        return Ok(parse_quote!(()));
    }
    if kind == "I32" {
        return Ok(parse_quote!(I32));
    }
    if let Some(spelling) = kind.as_str() {
        if let Some(allocation) = hosted_collection_type(version, spelling)? {
            return Ok(allocation);
        }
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
    match (kind.as_str(), parameter) {
        (Some("Bool"), _) => Ok(parse_quote!(bool)),
        (Some("Usize"), _) => Ok(parse_quote!(Usize)),
        (Some("Option<Usize>"), false) if version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION => {
            Ok(parse_quote!(Option<Usize>))
        }
        (Some("AbiResult"), _) => Ok(parse_quote!(AbiResult)),
        (Some("ByteSlice"), true) => Ok(parse_quote!(&[u8])),
        (Some("ByteVec"), false) => Ok(parse_quote!(Vec<u8>)),
        (Some("CStringResult"), false) => {
            Ok(parse_quote!(std::result::Result<CString, std::ffi::NulError>))
        }
        (Some("Never"), false) => Ok(parse_quote!(!)),
        (Some("Utf8"), true) => Ok(parse_quote!(Utf8<'_>)),
        (Some("IoResult"), false) => Ok(parse_quote!(IoResult)),
        (Some("&mut [U8]"), true) => Ok(parse_quote!(&mut [u8])),
        (Some("&[U8]"), true) => Ok(parse_quote!(&[u8])),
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
    let SourceResolution { calls, resolved, .. } =
        resolve_source(owner, package, row, bindings, target, None)?;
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

#[derive(Clone, Copy)]
enum CleanupBindingForm {
    LegacyAssociated,
    // The ordinary binding experiment is available only to unit tests.
    #[cfg(test)]
    Ordinary,
}

impl CleanupBindingForm {
    fn select<'a>(
        self,
        bindings: &'a CallBindings,
        functions: &llmlang_spg::Rows,
        name: &str,
        target: Target<'_>,
    ) -> Result<(&'a InterfaceBinding, &'a str)> {
        let associated = match self {
            Self::LegacyAssociated => true,
            #[cfg(test)]
            Self::Ordinary => false,
        };
        let binding = bindings.interfaces.values().find_map(|catalog| catalog.get(name))
            .filter(|binding| binding.associated == associated)
            .ok_or_else(|| validation(format!("no selected structure cleanup {name}")))?;
        let (_, implementation) = binding.select(target, functions)?;
        Ok((binding, implementation))
    }

    fn matches_signature(self, signature: &Value, owning_pin: &str) -> bool {
        use llmlang_spg::structure::{receiver_type, ReceiverMode};

        let parameters = signature["parameters"].as_array().expect("parsed signature");
        let [parameter] = parameters.as_slice() else { return false };
        let expected = Some((owning_pin, ReceiverMode::Exclusive));
        let matches_parameter = match self {
            Self::LegacyAssociated => {
                parameter["name"] == "self" && receiver_type(&parameter["type"]) == expected
            }
            #[cfg(test)]
            Self::Ordinary => {
                parameter["name"].as_str().is_some()
                    && llmlang_spg::structure::exact_receiver_type(&parameter["type"]) == expected
            }
        };
        matches_parameter && signature["result"] == "Unit" && signature.get("type_parameters").is_none()
    }
}

pub(super) fn cleanup_provider(
    package: &Package,
    bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>,
    hash: &str,
    target: Target<'_>,
) -> Result<String> {
    let declaration = native_record::declaration(package, hash)?;
    let owner = declaration.name.rsplit_once('.').expect("qualified record").0;
    let operation = declaration.cleanup.as_deref().expect("cleanup record");
    let name = format!("{}.{operation}", declaration.name);
    let form = CleanupBindingForm::LegacyAssociated;
    let (binding, implementation) = form.select(bindings, &package.tables["functions"], &name, target)?;
    let row = &package.tables["functions"][implementation];
    let signature = package.function_signature(row).map_err(validation)?;
    if owners.get(implementation).and_then(|owner| owner.as_deref()) != Some(owner)
        || !form.matches_signature(&signature.typed, hash)
        || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || llmlang_spg::is_c_import(row)
        || requires_unsafe_call(&package.manifest.language_version, &signature.typed, row)
    {
        return Err(validation(format!(
            "structure cleanup {name} requires an owner-defined safe synchronous (self: &mut exact record) -> Unit implementation"
        )));
    }
    if row["canonical_body"]["body"]["kind"] == "file_release" {
        let plan = bindings.file_cleanups.get(implementation)
            .ok_or_else(|| validation("native File cleanup has no replayed evidence"))?;
        if plan.layout.declaration_hash() != hash || target != LINUX_X86_64 {
            return Err(validation("native File cleanup differs from its selected record or target"));
        }
    } else if declaration.resource.is_some() {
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

// A record destroyed in this interval owns its initialized parents and fields.
// Use the same cleanup providers that will be selected during emission.
fn local_cleanup_calls(
    package: &Package,
    bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>,
    target: Target<'_>,
    records: &BTreeSet<String>,
) -> Result<Vec<(String, String)>> {
    let mut pending = records.clone();
    let mut visited = BTreeSet::new();
    let mut calls = Vec::new();
    while let Some(hash) = pending.pop_first() {
        if !visited.insert(hash.clone()) {
            continue;
        }
        let record = native_record::declaration(package, &hash)?;
        if let Some(operation) = &record.cleanup {
            let implementation = cleanup_provider(package, bindings, owners, &hash, target)?;
            calls.push((format!("cleanup {}.{operation}", record.name), implementation));
        }
        pending.extend(record.dependencies().map(str::to_owned));
    }
    Ok(calls)
}

/// Arguments following the syscall number at the raw six-word boundary.
pub(super) fn syscall_slots(params: &[syn::Ident]) -> impl Iterator<Item = TokenStream> + '_ {
    (0..6).map(|index| {
        params
            .get(index)
            .map_or_else(|| quote!(0), |id| quote!(#id))
    })
}

fn emit_syscall_wrapper(
    name: &syn::Ident, target: &syn::Ident, number: u16, arity: usize, result: syn::Type,
) -> String {
    let params: Vec<_> = (0..arity).map(|index| format_ident!("word_{index}")).collect();
    let words = syscall_slots(&params);
    quote! {
        pub unsafe fn #name(#(#params: usize),*) -> #result {
            unsafe { #target(#number as usize, #(#words),*) }
        }
    }.to_string()
}

/// Run the native caller lowering on symbolic non-borrowing arguments.
/// The test checks the actual word casts without executing a system call.
#[cfg(test)]
pub(super) fn probe_syscall_operands(
    parameters: &[(String, String)], arguments: &[Expr],
) -> Result<Vec<Expr>> {
    let package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    });
    let call = Syscall {
        name: "probe".into(),
        owner: "syscalls".into(),
        implementation: "probe".into(),
        number: 0,
        types: parameters.iter().map(|(_, kind)| kind.clone()).collect(),
    };
    let symbol = call.symbol();
    let calls = BTreeMap::from([("syscalls::probe".into(), Call::Syscall(call))]);
    let mut lower = Lower {
        calls: &calls,
        used: BTreeSet::new(),
        requirements: &mut RuntimeRequirements::default(),
        archived_copy_storage: false,
        language_version: &package.manifest.language_version,
        package: &package,
        receiver: None,
        callable_parameters: BTreeSet::new(),
        suspending: false,
        closure_depth: 0,
        error: None,
    };
    let mut expr: Expr = parse_quote!(syscalls::probe(#(#arguments),*));
    lower.visit_expr_mut(&mut expr);
    if let Some(error) = lower.error {
        return Err(error);
    }
    if let Expr::Unsafe(block) = expr {
        if let [syn::Stmt::Expr(Expr::Call(call), None)] = block.block.stmts.as_slice() {
            if matches!(call.func.as_ref(), Expr::Path(path) if path.path.is_ident(&symbol)) {
                return Ok(call.args.iter().cloned().collect());
            }
        }
    }
    Err(invalid("unexpected syscall operand lowering"))
}

pub(super) fn lower(
    package_name: &str,
    package: &Package,
    exports: &BTreeMap<String, String>,
    bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>,
    target: Target<'_>,
    pinned_heavy_loop: Option<PinnedHeavyLoop<'_>>,
    state_root: Option<&Path>,
    #[cfg(test)] pinned_probe: Option<PinnedProbe<'_>>,
) -> Result<Output> {
    if exports.is_empty() {
        return Err(invalid("package has no public bindings"));
    }
    let main_name = format!("{package_name}.main");
    let main = exports.get(&main_name);
    let mut source = String::new();
    let mut imports = BTreeMap::new();
    let mut native_slots = BTreeMap::new();
    let mut import_signatures = BTreeMap::new();
    let mut resolutions = BTreeMap::<String, super::unified_native::ResolvedNativeImport>::new();
    let mut main_wrapper = TokenStream::new();
    let mut requirements = RuntimeRequirements::default();
    let mut records = native_record::Reachable::default();
    let exact_layouts = package.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION;
    let exact_graph = if exact_layouts {
        let mut combined = package.clone();
        combined.manifest.dependencies.clear();
        let graph = llmlang_spg::Graph::from_package(&combined).map_err(validation)?;
        super::native_exact_body::check_reachable_layouts(&graph, package, bindings,
            exports.iter().map(|(name, implementation)| (name.as_str(), implementation.as_str())),
        )?;
        Some(graph)
    } else {
        None
    };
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
            if row["canonical_body"]["body"]["kind"] == "file_release" {
                let plan = bindings.file_cleanups.get(implementation)
                    .ok_or_else(|| validation("native File cleanup has no replayed evidence"))?;
                records.add_checked_release(&plan.layout)?;
            }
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
            || errno::primitive(package, row, target)?.is_some()
        {
            continue;
        }
        if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parametric_move::KIND {
            if export == &main_name {
                return Err(validation("a generic move cannot be a native entry point"));
            }
            // ADR-046 admits concrete instantiations reached from checked
            // callers. A generic declaration has no native ABI export.
            super::parent_record::checked_move(package, row)?;
            continue;
        }
        if super::primitive_contracts::operation(row, target)?.is_some_and(|model| !model.floating)
        {
            // Source operations are instantiated in LLMLang callers. The
            // native library export table describes ABI-ready symbols.
            continue;
        }
        if export == &main_name {
            let unified = super::unified_source::is_unified_row(package, row) && !super::hosted::covers(row);
            let launch = if unified { super::launch_arguments::checked_row(package, row)? } else { None };
            if unified && super::startup_frame::ordinary_launcher::covers(row) {
                requirements.checked_bootstrap_prefix =
                    llmlang_spg::canonical_ast::ordinary_launcher::uses_hosted_abi(&row["canonical_body"])
                        .map_err(validation)?;
            }
            let (body, resolved) = if row["canonical_body"]["body"]["kind"] == "literal_write_loop" {
                let plan = bindings.literal_writes.get(implementation)
                    .ok_or_else(|| validation("missing literal write evidence"))?;
                let site = (implementation.clone(), plan.entry.write.clone());
                if target != LINUX_X86_64 || bindings.package_links.get(&site) != Some(&plan.call.callee_impl_hash)
                    || bindings.dependent_bindings.get(&site) != plan.call.binding.as_ref()
                {
                    return Err(validation("literal write changed its target or selected provider"));
                }
                pending.insert(plan.call.callee_impl_hash.clone());
                requirements.requires_std = true;
                (plan.body.clone(), BTreeSet::from([plan.call.clone()]))
            } else if row["canonical_body"]["body"]["kind"] == "stdio_entry" {
                let plan = bindings.stdio_entries.get(implementation)
                    .ok_or_else(|| validation("hosted stdio entry has no replayed evidence"))?;
                if target != LINUX_X86_64 {
                    return Err(validation("hosted stdio entry requires Linux x86-64"));
                }
                for (reference, call) in [&plan.entry.stdout, &plan.entry.write].into_iter().chain(plan.entry.join.iter())
                    .chain(plan.entry.numeric.iter().flat_map(|profile| &profile.extra)).zip(&plan.calls) {
                    let site = (implementation.clone(), reference.clone());
                    if bindings.package_links.get(&site) != Some(&call.callee_impl_hash)
                        || bindings.dependent_bindings.get(&site) != call.binding.as_ref()
                    {
                        return Err(validation("hosted stdio entry differs from its replayed native selection"));
                    }
                    pending.insert(call.callee_impl_hash.clone());
                }
                requirements.requires_std = true;
                (plan.body(), plan.calls.iter().cloned().collect::<BTreeSet<_>>())
            } else if let Some((parameter, dispatch)) = launch {
                if target != LINUX_X86_64 || !bindings.interfaces.get(implementation).is_some_and(|catalog| {
                    slice_len_is_intrinsic(&package.manifest.language_version, catalog)
                }) {
                    return Err(validation("LaunchArgs dispatch requires the Linux x86-64 intrinsic slice length"));
                }
                let frame = super::launch_arguments::frame_ref(&dispatch, package)?;
                let mut frame_total = false;
                let mut called = BTreeSet::new();
                if let Some(call) = frame {
                    let catalog = bindings.interfaces.get(implementation)
                        .ok_or_else(|| validation("missing exact startup frame binding catalog"))?;
                    let call = super::launch_arguments::select_frame(package, catalog, call)?;
                    let provider = &package.tables["functions"][&call.callee_impl_hash];
                    frame_total = super::unified_source::is_total_row(package, provider)?;
                    pending.insert(call.callee_impl_hash.clone());
                    called.insert(call);
                }
                (super::launch_arguments::lower(&parameter, &dispatch, frame_total), called)
            } else {
                lower_body(
                    package,
                    row,
                    bindings,
                    target,
                    &mut reachable,
                    &mut pending,
                    &mut requirements,
                    exact_graph.as_ref(),
                    owners,
                )?
            };
            resolved_calls.insert(implementation.clone(), resolved);
            let source = if unified {
                None
            } else {
                Some(row["canonical_body"].as_str().or_else(||super::hosted::source(row)).expect("native main source"))
            };
            if !exact_layouts && unified {
                // The unified hosted main unwraps the checked-error closure
                // of `lower_body`, so it names `LlmlangError` itself; the
                // declaration must not depend on a reachable checked callee.
                checked_arithmetic = true;
            }
            if exact_layouts {
                records.add_exact_signature(&signature, export);
                records.add_exact_source(source.expect("native main source"), export)?;
            } else if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
                if let Some(source) = source {
                    records.add_source(source)?;
                }
            }
            if let Some(source) = source {
                records.add_constant_source(source)?;
            }
            let (function, wrapper, requires_std) = hosted_main::emit(
                &signature, body, owners.get(implementation).cloned().flatten(),
            )?;
            functions.push(function);
            main_wrapper = if super::startup_frame::ordinary_launcher::covers(row)
                && llmlang_spg::canonical_ast::ordinary_launcher::callable(&row["canonical_body"])
                    .map_err(validation)?
            {
                super::startup_frame::ordinary_launcher::native_main(true).into_token_stream()
            } else {
                wrapper
            };
            requirements.requires_std |= requires_std;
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
            source.push_str(&emit_syscall_wrapper(&name, &target, call.number, call.types.len(), parse_quote!(isize)));
            continue;
        }
        let implementation = pending.pop_first().unwrap();
        if !emitted.insert(implementation.clone()) {
            continue;
        }
        let row = &package.tables["functions"][&implementation];
        if row["canonical_body"]["body"]["kind"] == "file_open" {
            use llmlang_spg::canonical_ast::file_open_active as open;
            let plan = bindings.file_opens.get(&implementation)
                .ok_or_else(|| validation("missing File open plan"))?;
            let cleanup = bindings.file_cleanups.get(&plan.cleanup)
                .ok_or_else(|| validation("missing File open cleanup"))?;
            if target != LINUX_X86_64 || cleanup.raw != plan.raw
                || cleanup_provider(package, bindings, owners, open::FILE, target)? != plan.cleanup
                || owners.get(&implementation) != owners.get(open::PATH)
                || owners.get(&implementation) != owners.get(&plan.cleanup)
            {
                return Err(validation("File open resource selection changed"));
            }
            for (reference, call) in &plan.providers {
                let key = (implementation.clone(), reference.clone());
                if bindings.package_links.get(&key) != Some(&call.callee_impl_hash)
                    || bindings.dependent_bindings.get(&key) != call.binding.as_ref()
                { return Err(validation("File open syscall selection changed")); }
            }
            records.add_signature(&package.function_signature(row).map_err(validation)?.typed);
            records.add_checked_release(&cleanup.layout)?;
            records.add_foreign_layouts(&BTreeMap::from([(open::OPTIONS.into(), plan.options.clone())]))?;
            checked_arithmetic = true;
            requirements.requires_std = true;
            functions.push(native_record::Function {
                owner: owners.get(&implementation).cloned().flatten(), name: plan.item.sig.ident.clone(),
                public: public_sources.contains(&implementation), item: plan.item.clone(),
            });
            pending.extend(plan.calls.iter().map(|c| c.callee_impl_hash.clone()));
            resolved_calls.insert(implementation, plan.calls.clone());
            continue;
        }
        if let Some(reference) =
            llmlang_spg::canonical_ast::file_seek_active::requirement(&row["canonical_body"])
                .map_err(validation)?
        {
            let admission = bindings.file_seeks.get(&implementation)
                .ok_or_else(|| validation("native File seek has no replayed evidence"))?;
            let plan = admission.native_plan();
            let record = plan.layout.declaration_hash();
            let key = (implementation.clone(), reference);
            let selected_cleanup = bindings.file_cleanups.get(&plan.cleanup)
                .ok_or_else(|| validation("native File seek has no replayed cleanup"))?;
            if target != LINUX_X86_64
                || cleanup_provider(package, bindings, owners, record, target)? != plan.cleanup
                || selected_cleanup.layout.layout_hash() != plan.layout.layout_hash()
                || selected_cleanup.raw != plan.primitive
                || bindings.package_links.get(&key) != Some(&plan.call.callee_impl_hash)
                || bindings.dependent_bindings.get(&key) != plan.call.binding.as_ref()
                || owners.get(&implementation) != owners.get(&plan.cleanup)
                || plan.item.sig.ident != source_symbol(&implementation)
            {
                return Err(validation("native File seek differs from its replayed selection"));
            }
            records.add_signature(&package.function_signature(row).map_err(validation)?.typed);
            records.add_checked_release(&plan.layout)?;
            checked_arithmetic = true;
            requirements.requires_std = true;
            functions.push(native_record::Function {
                owner: owners.get(&implementation).cloned().flatten(),
                name: plan.item.sig.ident.clone(),
                public: public_sources.contains(&implementation),
                item: plan.item.clone(),
            });
            pending.insert(plan.call.callee_impl_hash.clone());
            resolved_calls.insert(implementation, BTreeSet::from([plan.call.clone()]));
            continue;
        }
        if llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&row["canonical_body"]).is_some() {
            let plan = bindings.stdio_forwards.get(&implementation)
                .ok_or_else(|| validation("bootstrap stdio has no replayed caller plan"))?;
            let forward = llmlang_spg::canonical_ast::bootstrap_stdio_forward::Forward::from_body(&row["canonical_body"])
                .map_err(validation)?;
            let provider = &plan.call.callee_impl_hash;
            let key = (implementation.clone(), forward.call);
            if target != LINUX_X86_64 || plan.item().sig.ident != source_symbol(&implementation)
                || bindings.package_links.get(&key) != Some(provider)
                || bindings.dependent_bindings.get(&key) != plan.call.binding.as_ref()
            {
                return Err(validation("native bootstrap stdio differs from the exact selected call"));
            }
            use llmlang_spg::canonical_ast::bootstrap_stdio_forward::Operation;
            match forward.operation {
                Operation::Read => {
                    let selected = bindings.file_transfers.get(provider)
                        .ok_or_else(|| validation("bootstrap read is missing its selected reader"))?;
                    plan.check_read_provider(selected)?;
                }
                Operation::WriteAll => {
                    let selected = bindings.file_write_loops.get(provider)
                        .ok_or_else(|| validation("bootstrap write_all is missing its selected loop"))?;
                    plan.check_write_provider(selected)?;
                    let proof = plan.write_proof()?;
                    let cleanup = bindings.file_cleanups.get(&proof.cleanup)
                        .ok_or_else(|| validation("bootstrap write_all is missing its selected cleanup"))?;
                    if cleanup_provider(package, bindings, owners, &forward.file, target)? != proof.cleanup
                        || owners.get(provider) != owners.get(&proof.cleanup)
                        || cleanup.close != proof.close || cleanup.raw != proof.primitive
                        || cleanup.close_return_hash != proof.cleanup_return_hash
                    {
                        return Err(validation("bootstrap write_all differs from its selected File cleanup"));
                    }
                }
                Operation::Stdin | Operation::Stdout => {
                    let proof = plan.acquisition_proof()?;
                    let acquisition = bindings.file_acquisitions.get(provider)
                        .ok_or_else(|| validation("bootstrap stdio forward is missing the selected acquisition"))?;
                    let release = bindings.file_cleanups.get(&proof.cleanup)
                        .ok_or_else(|| validation("bootstrap stdio forward is missing the selected cleanup"))?;
                    if acquisition.cleanup != proof.cleanup || release.layout.declaration_hash() != proof.record
                        || proof.evidence["acquisition_ownership_query_hash"] != acquisition.ownership_query_hash
                        || proof.evidence["cleanup"] != acquisition.cleanup_evidence
                        || owners.get(provider) != owners.get(&proof.cleanup)
                        || cleanup_provider(package, bindings, owners, &proof.record, target)? != proof.cleanup
                    {
                        return Err(validation("native bootstrap acquisition differs from its selected provider or cleanup"));
                    }
                }
            }
            records.add_signature(&package.function_signature(row).map_err(validation)?.typed);
            checked_arithmetic = true;
            requirements.requires_std = true;
            functions.push(native_record::Function {
                owner: owners.get(&implementation).cloned().flatten(), name: plan.item().sig.ident.clone(),
                public: public_sources.contains(&implementation), item: plan.item().clone(),
            });
            pending.insert(provider.clone());
            resolved_calls.insert(implementation, BTreeSet::from([plan.call.clone()]));
            continue;
        }
        if llmlang_spg::canonical_ast::file_write_all::FileWriteAll::covers(row) {
            let plan = bindings.file_write_loops.get(&implementation)
                .ok_or_else(|| validation("native File write_all has no replayed evidence"))?;
            let writer = &plan.call.callee_impl_hash;
            if target != LINUX_X86_64 || !bindings.file_transfers.contains_key(writer)
                || owners.get(&implementation) != owners.get(writer)
            {
                return Err(validation("native File write_all differs from its replayed writer"));
            }
            records.add_signature(&package.function_signature(row).map_err(validation)?.typed);
            records.add_foreign_layouts(&BTreeMap::from([(plan.operation.error.clone(), plan.error_layout.clone())]))?;
            checked_arithmetic = true;
            requirements.requires_std = true;
            let name = source_symbol(&implementation);
            let mut item = plan.item.clone();
            item.sig.ident = name.clone();
            functions.push(native_record::Function {
                owner: owners.get(&implementation).cloned().flatten(), name,
                public: public_sources.contains(&implementation), item,
            });
            pending.insert(writer.clone());
            resolved_calls.insert(implementation, BTreeSet::from([plan.call.clone()]));
            continue;
        }
        if llmlang_spg::canonical_ast::file_transfer::Mode::from_body(&row["canonical_body"]).is_some() {
            let plan = bindings.file_transfers.get(&implementation)
                .ok_or_else(|| validation("native File transfer has no replayed evidence"))?;
            let operation = llmlang_spg::canonical_ast::file_transfer::FileTransfer::from_body(&row["canonical_body"])
                .map_err(validation)?;
            let cleanup_id = cleanup_provider(package, bindings, owners, &operation.record_impl_hash, target)?;
            let cleanup = bindings.file_cleanups.get(&cleanup_id)
                .ok_or_else(|| validation("native File transfer cleanup has no replayed evidence"))?;
            let key = (implementation.clone(), operation.call);
            if target != LINUX_X86_64 || cleanup.layout.declaration_hash() != operation.record_impl_hash
                || bindings.package_links.get(&key) != Some(&plan.call.callee_impl_hash)
                || bindings.dependent_bindings.get(&key) != plan.call.binding.as_ref()
                || owners.get(&implementation) != owners.get(&cleanup_id)
            {
                return Err(validation("native File transfer differs from its replayed selection"));
            }
            records.add_signature(&package.function_signature(row).map_err(validation)?.typed);
            records.add_checked_release(&cleanup.layout)?;
            checked_arithmetic = true;
            requirements.requires_std = true;
            let name = source_symbol(&implementation);
            let mut item = plan.item.clone();
            item.sig.ident = name.clone();
            functions.push(native_record::Function {
                owner: owners.get(&implementation).cloned().flatten(), name,
                public: public_sources.contains(&implementation), item,
            });
            pending.insert(plan.call.callee_impl_hash.clone());
            resolved_calls.insert(implementation, BTreeSet::from([plan.call.clone()]));
            continue;
        }
        if let Some(reference) = llmlang_spg::canonical_ast::owned_file_close_requirement(&row["canonical_body"])
            .map_err(validation)?
        {
            let plan = bindings.file_closes.get(&implementation)
                .ok_or_else(|| validation("native owned close has no replayed evidence"))?;
            let record = plan.release.layout.declaration_hash();
            let key = (implementation.clone(), reference);
            if target != LINUX_X86_64
                || cleanup_provider(package, bindings, owners, record, target)? != plan.cleanup
                || bindings.package_links.get(&key) != Some(&plan.call.callee_impl_hash)
                || bindings.dependent_bindings.get(&key) != plan.call.binding.as_ref()
                || owners.get(&implementation) != owners.get(&plan.cleanup)
            {
                return Err(validation("native owned close differs from its replayed selection"));
            }
            records.add_signature(&package.function_signature(row).map_err(validation)?.typed);
            records.add_checked_release(&plan.release.layout)?;
            checked_arithmetic = true;
            requirements.requires_std = true;
            let item = plan.item()?;
            functions.push(native_record::Function {
                owner: owners.get(&implementation).cloned().flatten(), name: item.sig.ident.clone(),
                public: public_sources.contains(&implementation), item,
            });
            pending.insert(plan.call.callee_impl_hash.clone());
            resolved_calls.insert(implementation, BTreeSet::from([plan.call.clone()]));
            continue;
        }
        if row["canonical_body"]["body"]["kind"] == "file_acquisition" {
            let plan = bindings.file_acquisitions.get(&implementation)
                .ok_or_else(|| validation("native File acquisition has no replayed evidence"))?;
            let operation = llmlang_spg::canonical_ast::file_acquisition::FileAcquisition::from_body(&row["canonical_body"])
                .map_err(validation)?;
            let cleanup = bindings.file_cleanups.get(&plan.cleanup)
                .ok_or_else(|| validation("native File acquisition has no selected cleanup"))?;
            let key = (implementation.clone(), operation.fcntl);
            if target != LINUX_X86_64 || cleanup.layout.declaration_hash() != operation.record_impl_hash
                || bindings.package_links.get(&key) != Some(&plan.call.callee_impl_hash)
                || bindings.dependent_bindings.get(&key) != plan.call.binding.as_ref()
                || owners.get(&implementation) != owners.get(&plan.cleanup)
            {
                return Err(validation("native File acquisition differs from its replayed selection"));
            }
            records.add_signature(&package.function_signature(row).map_err(validation)?.typed);
            records.add_checked_release(&cleanup.layout)?;
            checked_arithmetic = true;
            requirements.requires_std = true;
            let name = source_symbol(&implementation);
            let mut item = plan.item.clone();
            item.sig.ident = name.clone();
            functions.push(native_record::Function {
                owner: owners.get(&implementation).cloned().flatten(), name,
                public: public_sources.contains(&implementation), item,
            });
            pending.insert(plan.call.callee_impl_hash.clone());
            resolved_calls.insert(implementation, BTreeSet::from([plan.call.clone()]));
            continue;
        }
        if row["canonical_body"]["body"]["kind"] == "file_release" {
            let plan = bindings.file_cleanups.get(&implementation)
                .ok_or_else(|| validation("native File cleanup has no replayed evidence"))?;
            let operation = llmlang_spg::canonical_ast::file_release::FileRelease::from_body(&row["canonical_body"])
                .map_err(validation)?;
            let key = (implementation.clone(), operation.close);
            if target != LINUX_X86_64 || plan.layout.declaration_hash() != operation.record_impl_hash
                || bindings.package_links.get(&key) != Some(&plan.close.callee_impl_hash)
                || bindings.dependent_bindings.get(&key) != plan.close.binding.as_ref()
                || cleanups.get(&operation.record_impl_hash) != Some(&implementation)
            {
                return Err(validation("native File cleanup differs from its replayed selection"));
            }
            records.add_checked_release(&plan.layout)?;
            checked_arithmetic = true;
            requirements.requires_std = true;
            let record = native_record::symbol(&operation.record_impl_hash);
            let name = source_symbol(&implementation);
            let body = super::native_resource::affine::checked_release::call_body(&parse_quote!(owner), &plan.close);
            let item = parse_quote! {
                fn #name(owner: &mut #record) {
                    if #body.is_err() {
                        std::process::abort();
                    }
                }
            };
            functions.push(native_record::Function {
                owner: owners.get(&implementation).cloned().flatten(), name, public: false, item,
            });
            pending.insert(plan.close.callee_impl_hash.clone());
            resolved_calls.insert(implementation, BTreeSet::from([plan.close.clone()]));
            continue;
        }
        // A unified-profile foreign declaration resolves its own
        // `(library, type)` import slot through the production resolver
        // (plan item 053): discovery, eligibility, linkage selection and the
        // deterministic artifact choice run before the historical C-import
        // emission, so the resolved artifact is the only one the staging
        // machinery sees. The resolution is target-scoped by construction:
        // only the declarations this target's selected implementations
        // reach are resolved.
        if super::unified_source::is_foreign_row(package, row) {
            require_function_target(row, target)?;
            let scoped = bindings.foreign.as_ref().map(|slots| {
                slots.get(&implementation).ok_or_else(|| validation(format!(
                    "missing owner selection for foreign declaration {implementation}"
                )))
            }).transpose()?;
            let (import, resolution) = super::unified_native::resolve_scoped_declaration(
                package, row, target, state_root, scoped,
            )?;
            let signature = package.function_signature(row).map_err(validation)?;
            resolution.check_callbacks(&import, &package.manifest.language_version, &signature)?;
            let typed = signature.typed;
            records.add_signature(&typed);
            records.add_foreign_layouts(&resolution.layouts)?;
            // The same import prototype the historical C-import branch
            // records: the fixed prefix ends at the recorded variadic tail
            // and the explicit call ABI options ride into the conflict key,
            // so the emitted call of a ruled declaration conflicts exactly
            // like the historical one.
            let abi = import.call_abi.as_ref();
            let fixed = typed["parameters"].as_array().expect("parsed signature")
                .iter()
                .take(abi.and_then(|abi| abi.variadic_after).unwrap_or(usize::MAX))
                .map(|parameter| &parameter["type"]).collect::<Vec<_>>();
            let prototype = json!([fixed, typed["result"], abi]);
            let scope = (target != MACOS_AARCH64).then(|| (
                import.library.clone(), import.linkage == llmlang_spg::CImportLinkage::StagedShared,
            ));
            let declaration = ((import.linkage, import.library.clone()), prototype);
            if import_signatures.insert((scope, import.symbol.clone()), declaration.clone())
                .is_some_and(|prior| prior != declaration)
            {
                return Err(validation(format!("conflicting C import signatures for {}", import.symbol)));
            }
            source.push_str(&c_abi::emit_import(package, row, &import, public_sources.contains(&implementation))?.to_string());
            imports.insert(implementation.clone(), import);
            let slot = llmlang_spg::unified_imports::ForeignDeclaration::from_body(
                &row["canonical_body"]).map_err(validation)?;
            native_slots.insert(implementation.clone(), slot.kind);
            resolutions.insert(implementation.clone(), resolution);
            resolved_calls.insert(implementation, BTreeSet::new());
            requirements.requires_std = true;
            continue;
        }
        if let Some(import) = c_abi::import_declaration(package, row)? {
            require_function_target(row, target)?;
            let typed = package.function_signature(row).map_err(validation)?.typed;
            if exact_layouts {
                records.add_exact_signature(&typed, &implementation);
            } else {
                records.add_signature(&typed);
            }
            let abi = import.call_abi.as_ref();
            let fixed = typed["parameters"].as_array().expect("parsed signature").iter()
                .take(abi.and_then(|abi| abi.variadic_after).unwrap_or(usize::MAX))
                .map(|parameter| &parameter["type"]).collect::<Vec<_>>();
            let prototype = json!([fixed, typed["result"], abi]);
            let scope = (target != MACOS_AARCH64).then(|| (
                import.library.clone(), import.linkage == llmlang_spg::CImportLinkage::StagedShared,
            ));
            let provider = (import.linkage, import.library.clone());
            let key = (scope, import.symbol.clone());
            let declaration = (provider, prototype);
            if import_signatures.insert(key, declaration.clone()).is_some_and(|prior| prior != declaration) {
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
            exact_graph.as_ref(),
            owners,
        )?;
        let signature = package.function_signature(row).map_err(validation)?;
        let async_prefix = (signature.callable_kind() == llmlang_spg::CallableKind::Async)
            .then(|| quote!(async));
        let suspending = signature.callable_kind() == llmlang_spg::CallableKind::Suspending;
        let utf8_transfer = llmlang_spg::canonical_ast::utf8_transfer::signature(&signature);
        let signature = signature.typed;
        // Named floating bodies reuse the native floating lowerer after
        // cross-checking the source against the stored AST and call pins.
        let source = if super::unified_source::is_unified_row(package, row) {
            super::unified_float::source(row).or_else(|| super::unified_simd::source(row)).or_else(||super::hosted::source(row))
        } else {
            Some(row["canonical_body"].as_str().expect("native function source"))
        };
        if let Some(plan) = bindings.layout_sizes.get(&implementation) {
            records.add_layout_size(&plan.layout)?;
        }
        if super::native_region::transaction::matches(row) || super::native_region::unified(row) {
            requirements.managed_regions = true;
            records.add_source(row["named_text"]["text"].as_str().ok_or_else(|| validation("missing region text"))?)?;
        }
        if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::scoped_read::HELPER {
            let layout = &bindings.scoped_read.as_ref().ok_or_else(|| validation("missing scoped TransferError layout"))?.layout;
            records.add_foreign_layouts(&BTreeMap::from([(llmlang_spg::canonical_ast::memory_read::TRANSFER.into(), layout.clone())]))?;
        }
        let outcome = super::structural_result::checked_row(package, row)?;
        if let Some(outcome) = &outcome {
            if outcome.layouts.keys().any(|pin| super::parent_record::word_fields(&package.tables["structures"][pin])) {
                let abi = llmlang_spg::structure_layout::TargetAbiProfile::for_native_target(target).map_err(validation)?;
                if outcome.layouts.values().any(|layout| layout.target_abi_profile() != &abi) {
                    return Err(validation("record ABI differs from native target"));
                }
                let pins = outcome.layouts.iter().map(|(pin,layout)| (pin.clone(),layout.layout_hash().into())).collect();
                let receipt = llmlang_spg::target_word::WordReceipt::record(
                    &implementation,&row["canonical_body"],&abi,pins).map_err(validation)?;
                requirements.words.insert(implementation.clone(),receipt);
            }
            records.add_foreign_layouts(&outcome.layouts)?;
        }
        if exact_layouts {
            records.add_exact_signature(&signature, &implementation);
            if super::native_region::static_admission(package, row)?.is_some() {
                // Successful exact static lowering has checked the complete
                // candidate shape. Native build separately requires its proofs.
                records.add_exact_managed_source(source.expect("native function source"), &implementation)?;
            } else {
                records.add_exact_source(source.expect("native function source"), &implementation)?;
            }
        } else {
            records.add_signature(&signature);
            if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
                if let Some(source) = source {
                    records.add_source(source)?;
                }
            }
        }
        if let Some(source) = source {
            records.add_constant_source(source)?;
        }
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
        let slice_item = slice_iterator_item(&signature["result"])
            .and_then(|item| variables.iter().find(|variable| *variable == item));
        let generic_parameters = variables.iter().map(|variable| {
            let sequence_requires = |capability| {
                version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                    && parameters.iter().any(|parameter| {
                        parameter["type"] == format!("{capability}Sequence<{variable}>")
                    })
            };
            if sequence_requires("Copy") {
                quote!(#variable: Copy)
            } else if sequence_requires("Clone") {
                quote!(#variable: Clone)
            } else {
                quote!(#variable)
            }
        });
        let generics = if slice_item.is_some() {
            Some(quote!(<'slice, #(#generic_parameters),*>))
        } else if let Some(variable) = generic_arithmetic(package, row, &signature) {
            checked_arithmetic = true;
            let name = format_ident!("{variable}");
            Some(quote!(<#name: LlmlangChecked<Integer = #name> + Copy>))
        } else {
            (!variables.is_empty()).then(|| quote!(<#(#generic_parameters),*>))
        };
        for kind in parameters.iter().map(|parameter| &parameter["type"]).chain([&signature["result"]]) {
            requirements.managed_regions |= kind.get("managed_region").is_some();
            requirements.requires_std |= uses_hosted_collection(kind);
        }
        requirements.requires_std |= requirements.managed_regions;
        let primitive = super::unified_source::primitive_name(row)?;
        let wrapper = primitive.is_some();
        let unified = !wrapper && !super::hosted::covers(row) && super::unified_source::is_unified_row(package, row) && super::unified_float::source(row).is_none() && super::unified_simd::source(row).is_none();
        #[cfg(test)]
        let transfer_comparison = bindings.byte_transfer_comparisons.contains_key(&implementation);
        #[cfg(not(test))]
        let transfer_comparison = false;
        let dependent_prototype = if unified && (transfer_comparison || dependent_tail::is_body(&row["canonical_body"])) {
            llmlang_spg::canonical_ast::dependent_call::scoped_abi_prototype(&llmlang_spg::FunctionSignature {
                typed: signature.clone(),
            }).map_err(validation)?
        } else {
            None
        };
        let generic_sum_call = super::sum_call::covers(row);
        if generic_sum_call && variables.is_empty() {
            requirements.requires_std |= row["canonical_body"]["body"]["call"]["type_arguments"]
                .as_array().is_some_and(|args| args.iter().any(|t| t.as_str().is_some_and(|s| s.contains("ByteVec"))));
        }
        let owned_cursor = unified && signature["result"] == "Iterator<U8>"
            && llmlang_spg::named_function_text::owned_cursor::signature(
                &llmlang_spg::FunctionSignature { typed: signature.clone() });
        let native_type = |kind: &Value, parameter: bool| {
            if !parameter && super::vector_call::covers(row) {
                return super::vector_call::native_type(row, None);
            }
            if !parameter && super::zip_consumer::covers(row) {
                return super::zip_consumer::native_type(row, None);
            }
            if !parameter && super::observation_call::covers(row) {
                return super::observation_call::result(row);
            }
            if super::owned_event::covers(row) {
                return if parameter {
                    Ok(parse_quote!(&mut impl core::iter::Iterator<Item = Vec<u8>>))
                } else { Ok(parse_quote!(Option<Vec<u8>>)) };
            }
            if super::iterator_chain::covers(row) {
                let t = super::sum_call::native_type(row["canonical_body"]["body"]["element"].as_str().unwrap_or_default())?;
                if parameter && kind.as_str().is_some_and(|s| s.starts_with("Sequence<")) {
                    return Ok(parse_quote!(&[#t]));
                }
                return Ok(parse_quote!(Option<#t>));
            }
            if generic_sum_call && variables.is_empty() {
                let spelling = kind.as_str().unwrap_or_default();
                if let Some(inner) = spelling.strip_prefix("Shared<").and_then(|s| s.strip_suffix('>')).filter(|_| parameter) {
                    let inner = super::sum_call::native_type(inner)?;
                    return Ok(parse_quote!(&#inner));
                }
                return super::sum_call::native_type(spelling);
            }
            if owned_cursor && !parameter {
                return Ok(parse_quote!(impl ::core::iter::Iterator<Item = u8>));
            }
            if owned_cursor && parameter && kind == "ByteVec" {
                return Ok(parse_quote!(Vec<u8>));
            }
            if outcome.is_some() && super::structural_result::covers_sum_try(&signature) {
                return match kind.as_str() {
                    Some("ByteVec") => Ok(parse_quote!(Vec<u8>)),
                    Some("Bool") => Ok(parse_quote!(bool)),
                    Some("I32") => Ok(parse_quote!(i32)),
                    Some("Option<Bool>") => Ok(parse_quote!(Option<bool>)),
                    Some("Result<Bool, I32>") => Ok(parse_quote!(Result<bool, i32>)),
                    _ => Err(invalid("unsupported exact sum propagation type")),
                };
            }
            if unified && (kind == "IWord" || kind == "UWord") {
                let receipt = requirements.words.get(&implementation)
                    .ok_or_else(|| validation("missing word layout"))?;
                return syn::parse_str(receipt.rust_type(kind == "IWord").map_err(validation)?).map_err(validation);
            }
            if unified && kind == "USize" {
                // The source size type has a fixed width independent of the host.
                return Ok(parse_quote!(u64));
            }
            if unified && !parameter && kind == "Option<USize>" {
                if !variables.is_empty() {
                    return generic_result_type(version, &signature, &variables);
                }
                return Ok(parse_quote!(Option<u64>));
            }
            signature_rust_type(version, kind, parameter, &variables)
        };
        let parameters = parameters
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                let kind = match (slice_item, index) {
                    _ if unified && super::vector_call::covers(row) => super::vector_call::native_type(row, Some(index))?,
                    _ if unified && super::zip_consumer::covers(row) => super::zip_consumer::native_type(row, Some(index))?,
                    _ if unified && super::observation_call::covers(row) => super::observation_call::parameter(row, index)?,
                    (_, 1) if unified && llmlang_spg::checked_callback::invokes_callback(&row["canonical_body"]) =>
                        checked_callback::parameter(version, &signature)?,
                    _ if dependent_prototype.is_some() => {
                        let prototype = dependent_prototype.as_ref().expect("checked dependent prototype");
                        dependent_tail::parameter_type(&prototype.parameters[index])?
                    }
                    (Some(item), 0) => parse_quote!(&'slice [#item]),
                    (Some(item), 1) => parse_quote!(impl FnMut(&#item) -> bool + 'slice),
                    _ if unified && super::bounded_byte_append::covers(&signature)
                        && parameter["type"] == "Sequence<U8>" => parse_quote!(&[u8]),
                    _ if unified && (super::owned_byte_vec::covers(&signature) || super::owned_byte_update::covers(&signature))
                        && parameter["type"] == "ByteVec" => parse_quote!(Vec<u8>),
                    _ if primitive == Some(builtin::SYSCALL) && parameter["type"] == "USize" => {
                        // The fixed 64-bit source type maps to the native
                        // word of this exact Linux x86-64 registration.
                        parse_quote!(Usize)
                    }
                    _ => native_type(&parameter["type"], true)?,
                };
                let name = parameter["name"].as_str().unwrap_or("");
                if name == "self" {
                    if let Some((binding, mode)) = &receiver {
                        let mutable = (*mode == llmlang_spg::structure::ReceiverMode::Owned)
                            .then(|| quote!(mut));
                        return Ok(quote!(#mutable #binding: #kind));
                    }
                }
                let name: syn::Ident = syn::parse_str(name).map_err(validation)?;
                let owned_update = row["canonical_body"]["body"]["kind"]
                    == llmlang_spg::named_function_text::record_mutation::KIND
                    && parameter["type"]["struct_impl_hash"].is_string();
                let mutable = (owned_update || parameter["type"].as_str().is_some_and(mutable_callable_type))
                    .then(|| quote!(mut));
                Ok(quote!(#mutable #name: #kind))
            })
            .collect::<Result<Vec<_>>>()?;
        let mut result = native_type(&signature["result"], false)?;
        let scalar = !wrapper && !unified && super::scalar_source::supported_signature(package, row);
        // Every scalar-profile body and every unified body is compiled
        // inside the checked-error closure of `lower_body`, so the lowered
        // body names `LlmlangError` even when the callable's own result type
        // stays unwrapped: a total or overflow-option scalar body unwraps
        // the closure result instead of returning it. The translation unit
        // therefore declares the error type as soon as one such body is
        // reachable, with or without an ordinary checked body.
        if !exact_layouts && (unified || scalar) {
            checked_arithmetic = true;
        }
        // Only an ordinary checked body returns the error to its caller.
        let checked_result = if unified {
            // A unified total body admits no scalar error, and a unified
            // hosted main (the ExitStatus result) returns its status
            // directly. Ordinary unified bodies compile with the same
            // checked-error channel as the scalar profile. Overflow-option
            // generic integer bodies return an Option directly.
            signature["result"] != "ExitStatus"
                && !super::foreign_tail::covers(row)
                && !super::generic_arithmetic::unified(row)
                && !super::iterator_chain::covers(row)
                && !super::vector_call::covers(row)
                && !super::zip_consumer::covers(row)
                && !super::owned_event::covers(row)
                && !super::observation_call::covers(row)
                && super::unified_source::SequenceProfile::decode(&row["canonical_body"]).is_none()
                && !super::unified_source::is_empty_sequence(row)
                && !utf8_transfer
                && (outcome.is_none() || (super::structural_result::covers_sum_try(&signature)
                    && super::structural_result::calls::present(row)))
                && !super::unified_source::is_vector_extend(row)
                && row["canonical_body"]["body"]["kind"] != llmlang_spg::named_function_text::parametric_move::KIND
                && !super::unified_source::is_vector_push(row)
                && !super::unified_source::is_vector_clone(row)
                && (requirements.checked_bootstrap_prefix
                    || super::unified_source::prefix_rewrite(package, row)?.is_none())
                && (transfer_comparison || !super::unified_source::is_total_row(package, row)?)
        } else if scalar {
            !super::scalar_source::is_total_source(package, row)
                && !super::scalar_source::is_overflow_option(package, row)
        } else {
            false
        };
        if !exact_layouts && checked_result {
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
        let safety = (unsafe_call || signature["result"] == "AbiResult"
            || primitive == Some(builtin::SYSCALL)).then(|| quote!(unsafe));
        let unsafe_lint = unsafe_call.then(|| quote!(#[deny(unsafe_op_in_unsafe_fn)]));
        let symbol = source_symbol(&implementation);
        let inline = (row["canonical_body"].as_str().or_else(|| super::unified_simd::source(row)).is_some_and(|source| {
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
    if let Some(profile) = pinned_heavy_loop {
        if target != LINUX_X86_64 || main.is_none() || !requirements.stackful
            || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        {
            return Err(validation("pinned heavy loop requires a Linux x86-64 executable with a pinned launch"));
        }
        pinned_heavy_loop::apply(package, exports, profile, &mut functions)?;
    }
    #[cfg(test)]
    let lifecycle_probe = if let Some(probe) = pinned_probe {
        if target != LINUX_X86_64 || pinned_heavy_loop.is_some()
            || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        {
            return Err(validation("pinned probe requires callable-effects Linux x86-64 lowering without a hosted heavy launch"));
        }
        let entries = match &probe {
            PinnedProbe::Pair(pair) => pair.entries,
            PinnedProbe::Lifecycle(lifecycle) => [lifecycle.wrapper, lifecycle.scalar],
        };
        for (export, expected) in entries {
            if exports.get(export).map(String::as_str) != Some(expected) {
                return Err(validation(format!("pinned probe implementation pin mismatch for {export}")));
            }
        }
        match probe {
            PinnedProbe::Pair(pair) => {
                let names = pair.entries.map(|(export, _)| export);
                *pair.prepared = Some(pinned_heavy_loop::prepare_experimental_pair(package, exports, names, &functions)?);
                None
            }
            PinnedProbe::Lifecycle(lifecycle) => Some(lifecycle),
        }
    } else {
        None
    };
    let pinned_heavy_policy = pinned_heavy_loop.is_some_and(|profile| profile.policy.is_some());
    let freestanding = target == LINUX_X86_64 && main.is_some() && requirements.freestanding();
    let mut translation_unit = String::new();
    if freestanding {
        translation_unit.push_str("#![no_std]\n#![no_main]\n");
    }
    translation_unit.push_str(include_str!("native_runtime.rs"));
    if pinned_heavy_policy {
        translation_unit.push_str("\n#[allow(dead_code)]\nmod heavy_policy {\n");
        translation_unit.push_str(include_str!("heavy_policy.rs"));
        translation_unit.push_str("}\n");
    }
    if target == LINUX_X86_64 && llmlang_spg::supports_simd(&package.manifest.language_version) {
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
    if target == LINUX_X86_64 && llmlang_spg::float_kind(&package.manifest.language_version, "F80").is_some() {
        translation_unit.push_str(include_str!("native_f80.rs"));
    }
    if package.manifest.language_version == llmlang_spg::INITIAL_SMALL_FLOAT_LANGUAGE_VERSION {
        translation_unit.push_str("pub use self::{F8E4M3FN as E4M3FN, F8E5M2 as E5M2};\n");
    }
    translation_unit.push_str(&bindings.statics.definitions(main.is_some())?);
    if freestanding {
        if requirements.libc_errno {
            translation_unit.push_str(include_str!("native_errno_start.rs"));
        } else {
            translation_unit.push_str("fn llmlang_initialize_runtime() {}");
        }
        translation_unit.push_str(&bindings.statics.startup(include_str!("native_start.rs"), "llmlang_entry")?);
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
        let wrapper = main_wrapper.to_string();
        if main.is_some() {
            translation_unit.push_str(&bindings.statics.startup(&wrapper, "main")?);
        } else {
            translation_unit.push_str(&wrapper);
        }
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
    translation_unit.push_str(&source);
    if exact_layouts {
        records.resolve_exact_paths(exports, &resolved_calls);
    }
    cleanup_edge::lower_returns(package, bindings, owners, target, &resolved_calls, &cleanups, &mut functions);
    #[cfg(test)]
    let (record_source, requires_state_verification) = match lifecycle_probe {
        Some(probe) => {
            let proved = probe.prove_scalar(package, &functions)?;
            native_record::emit_with_lifecycle(package, records, functions, &cleanups, proved)?
        }
        None => native_record::emit(package, records, functions, &cleanups)?,
    };
    #[cfg(not(test))]
    let (record_source, requires_state_verification) = native_record::emit(package, records, functions, &cleanups)?;
    let mut buffers: Vec<_> = emitted.iter().filter(|id|
        super::file_buffer::covers(&package.tables["functions"][*id])).collect();
    // A hosted entry is resolved directly and is absent from the pending queue.
    let streams: Vec<_> = resolved_calls.keys().filter(|id|
        super::stream_dispatch::covers(&package.tables["functions"][*id])).collect();
    let record_source = if streams.is_empty() {
        record_source
    } else {
        buffers.extend(streams);
        super::stream_dispatch::diagnostic_lines(&record_source)?
    };
    if !buffers.is_empty() {
        let cleanup = cleanups.get(llmlang_spg::canonical_ast::ordinary_run_frame::FILE)
            .ok_or_else(|| validation("missing selected File buffer cleanup"))?;
        let file = syn::parse_file(&record_source).map_err(validation)?;
        super::startup_frame::ordinary_output::check_drop(&file, cleanup)?;
        for id in buffers {
            let row = &package.tables["functions"][id];
            let symbol = if llmlang_spg::canonical_ast::dispatch::launch(&row["canonical_body"]) {
                format_ident!("llmlang_main")
            } else {
                source_symbol(id)
            };
            let item = super::startup_frame::reserved_output::linked_item(&file, &symbol)?;
            let (expected, calls) = if super::stream_dispatch::covers(row) {
                super::stream_dispatch::lower(package, row, bindings, target)?
            } else {
                super::file_buffer::lower(package, row, bindings, target)?
            };
            if item.block.to_token_stream().to_string() != expected.to_token_stream().to_string()
                || resolved_calls.get(id) != Some(&calls)
                || !calls.iter().all(|call| emitted.contains(&call.callee_impl_hash))
            {
                return Err(validation("assembled File buffer body or resolved calls changed"));
            }
        }
    }
    if !bindings.layout_sizes.is_empty() {
        let file = syn::parse_file(&record_source).map_err(validation)?;
        for (implementation, plan) in &bindings.layout_sizes {
            if emitted.contains(implementation) {
                plan.check_assembled(&file, public_sources.contains(implementation))?;
            }
        }
    }
    let mut emitted_file_cleanups = bindings.file_cleanups.iter()
        .filter(|(implementation, _)| emitted.contains(*implementation)).peekable();
    let mut emitted_acquisitions = bindings.file_acquisitions.iter()
        .filter(|(implementation, _)| emitted.contains(*implementation)).peekable();
    let mut emitted_closes = bindings.file_closes.iter()
        .filter(|(implementation, _)| emitted.contains(*implementation)).peekable();
    let mut file_closes = BTreeMap::new();
    let mut emitted_seeks = bindings.file_seeks.iter()
        .filter(|(implementation, _)| emitted.contains(*implementation)).peekable();
    let mut file_opens = BTreeMap::new();
    let mut file_seeks = BTreeMap::new();
    let mut stdio_forwards = BTreeMap::new();
    let mut emitted_stdio_forwards = bindings.stdio_forwards.iter().filter(|(id, _)| emitted.contains(*id)).peekable();
    let mut emitted_transfers = bindings.file_transfers.iter().filter(|(implementation, _)| emitted.contains(*implementation)).peekable();
    let mut emitted_write_loops = bindings.file_write_loops.iter()
        .filter(|(implementation, _)| emitted.contains(*implementation)).peekable();
    let literal_write = main.and_then(|implementation| bindings.literal_writes.get(implementation));
    let stdio_entry = main.and_then(|implementation| bindings.stdio_entries.get(implementation));
    if emitted_file_cleanups.peek().is_some() || emitted_acquisitions.peek().is_some() || emitted_transfers.peek().is_some()
        || emitted_write_loops.peek().is_some() || emitted_closes.peek().is_some()
        || emitted_seeks.peek().is_some() || emitted_stdio_forwards.peek().is_some() || stdio_entry.is_some() || literal_write.is_some() || !bindings.errno_adapters.is_empty()
    {
        use super::native_resource::affine::checked_release;

        let file = syn::parse_file(&record_source).map_err(validation)?;
        for (id, plan) in &bindings.errno_adapters {
            if emitted.contains(id) { plan.check_assembled(id, &file)?; }
        }
        for (implementation, plan) in emitted_file_cleanups {
            let row = &package.tables["functions"][implementation];
            let operation = llmlang_spg::canonical_ast::file_release::FileRelease::from_body(&row["canonical_body"])
                .map_err(validation)?;
            checked_release::check_native(&file, implementation, &operation, &plan.close)?;
            let close_return_hash = checked_release::check_native_close(
                &file, &plan.close.callee_impl_hash, &plan.raw.callee_impl_hash,
            )?;
            if close_return_hash != plan.close_return_hash
                || resolved_calls.get(&plan.close.callee_impl_hash) != Some(&BTreeSet::from([plan.raw.clone()]))
            {
                return Err(validation("native File cleanup close differs from its replayed return path"));
            }
        }
        for (implementation, plan) in emitted_acquisitions {
            let record = plan.source["record_impl_hash"].as_str().ok_or_else(|| validation("missing acquisition record"))?;
            if cleanups.get(record) != Some(&plan.cleanup)
                || resolved_calls.get(&plan.call.callee_impl_hash) != Some(&BTreeSet::from([plan.raw.clone()]))
            {
                return Err(validation("native File acquisition differs from its replayed cleanup or primitive"));
            }
            super::native_resource::affine::stdio_rust::check_assembled(&file, implementation, plan)?;
        }
        for (implementation, plan) in emitted_closes {
            if cleanups.get(plan.release.layout.declaration_hash()) != Some(&plan.cleanup)
                || resolved_calls.get(&plan.call.callee_impl_hash) != Some(&BTreeSet::from([plan.release.raw.clone()]))
            {
                return Err(validation("assembled owned close differs from its cleanup or primitive call"));
            }
            file_closes.insert(implementation.clone(), plan.check_assembled(&file, public_sources.contains(implementation))?);
        }
        for (id, plan) in bindings.file_opens.iter().filter(|(id, _)| emitted.contains(*id)) {
            if cleanups.get(llmlang_spg::canonical_ast::file_open_active::FILE) != Some(&plan.cleanup)
                || resolved_calls.get(id) != Some(&plan.calls)
                || plan.providers.iter().any(|(_, call)| resolved_calls.get(&call.callee_impl_hash)
                    != Some(&BTreeSet::from([plan.raw.clone()])))
            { return Err(validation("assembled File open changed primitive or cleanup")); }
            file_opens.insert(id.clone(), plan.check_assembled(&file)?);
        }
        for (implementation, admission) in emitted_seeks {
            let plan = admission.native_plan();
            if cleanups.get(plan.layout.declaration_hash()) != Some(&plan.cleanup)
                || resolved_calls.get(implementation) != Some(&BTreeSet::from([plan.call.clone()]))
                || resolved_calls.get(&plan.call.callee_impl_hash) != Some(&BTreeSet::from([plan.primitive.clone()]))
            {
                return Err(validation("assembled File seek differs from its cleanup or lseek primitive call"));
            }
            file_seeks.insert(implementation.clone(), admission.check_assembled(&file)?);
        }
        for (implementation, plan) in emitted_stdio_forwards {
            let assembled = plan.check_assembled(&file, &resolved_calls, public_sources.contains(implementation))?;
            let row = &package.tables["functions"][implementation];
            use llmlang_spg::canonical_ast::bootstrap_stdio_forward::{ordinary, Operation};
            let evidence = match ordinary(&row["canonical_body"]) {
                Some(Operation::Read) => {
                    let proof = plan.read_proof()?;
                    let selected = bindings.file_transfers.get(&plan.call.callee_impl_hash)
                        .ok_or_else(|| validation("assembled bootstrap read lost its selected reader"))?;
                    plan.check_read_provider(selected)?;
                    if !emitted.contains(&plan.call.callee_impl_hash)
                        || resolved_calls.get(&selected.call.callee_impl_hash) != Some(&BTreeSet::from([selected.primitive.clone()]))
                    {
                        return Err(validation("assembled bootstrap read lost its selected syscall chain"));
                    }
                    json!({"status":"CHECKED_CONDITIONAL", "native":assembled, "borrowed_transfer":proof})
                }
                Some(Operation::WriteAll) => {
                    let proof = plan.write_proof()?;
                    let provider = &plan.call.callee_impl_hash;
                    let selected = bindings.file_write_loops.get(provider)
                        .ok_or_else(|| validation("assembled bootstrap writer lost its selected loop"))?;
                    plan.check_write_provider(selected)?;
                    let exact_edge = |from: &str, to: &ResolvedCall| {
                        emitted.contains(from)
                            && resolved_calls.get(from) == Some(&BTreeSet::from([to.clone()]))
                    };
                    if !exact_edge(&selected.call.callee_impl_hash, &proof.writer)
                        || !exact_edge(&proof.writer.callee_impl_hash, &proof.primitive)
                        || !exact_edge(&proof.cleanup, &proof.close)
                        || !exact_edge(&proof.close.callee_impl_hash, &proof.primitive)
                        || cleanups.get(&selected.operation.file) != Some(&proof.cleanup)
                    {
                        return Err(validation("assembled bootstrap write_all lost its syscall or selected cleanup chain"));
                    }
                    json!({"status":"CHECKED_CONDITIONAL", "native":assembled, "borrowed_transfer":proof.evidence})
                }
                Some(Operation::Stdin | Operation::Stdout) => {
                    let proof = plan.acquisition_proof()?;
                    if cleanups.get(&proof.record) != Some(&proof.cleanup) || !emitted.contains(&proof.cleanup) {
                        return Err(validation("assembled bootstrap acquisition lost its selected provider-owned cleanup"));
                    }
                    json!({"status":"CHECKED_CONDITIONAL", "native":assembled, "ownership":proof.evidence})
                }
                None => return Err(validation("assembled bootstrap stdio has no ordinary operation")),
            };
            stdio_forwards.insert(implementation.clone(), evidence);
        }
        for (implementation, plan) in emitted_transfers {
            let row = &package.tables["functions"][implementation];
            let operation = llmlang_spg::canonical_ast::file_transfer::FileTransfer::from_body(&row["canonical_body"])
                .map_err(validation)?;
            if !cleanups.contains_key(&operation.record_impl_hash)
                || resolved_calls.get(&plan.call.callee_impl_hash) != Some(&BTreeSet::from([plan.primitive.clone()]))
            {
                return Err(validation("native File transfer differs from its replayed primitive call"));
            }
            super::read_prefix::native_transfer::check_assembled(&file, implementation, &operation, plan)?;
        }
        for (implementation, plan) in emitted_write_loops {
            super::write_all::native_loop::check_assembled(&file, implementation, plan)?;
        }
        if let Some(plan) = literal_write {
            plan.check_assembled(&file, &main_wrapper)?;
        }
        if let Some(plan) = stdio_entry {
            if plan.calls.iter().any(|call| !emitted.contains(&call.callee_impl_hash))
            {
                return Err(validation("hosted stdio entry is missing its selected providers"));
            }
            plan.check_assembled(&file, &main_wrapper)?;
        }
    }
    super::foreign_tail::bind_native_reads(package, &resolved_calls, &mut resolutions, target)?;
    translation_unit.push_str(&record_source);
    let ordinary_validator = super::frame_validator::ordinary_output::check(
        package, &translation_unit, &resolved_calls, exports, &symbols, target,
    )?;
    let reserved_renderers = super::startup_frame::reserved_output::check(
        package, &translation_unit, &resolved_calls, exports, &symbols, bindings, target,
    )?;
    Ok(Output {
        managed_protocol_checks: BTreeMap::new(),
        record_cleanups: cleanups,
        scalar_runtime_free: requirements.builtins.is_empty()
            && !requirements.requires_std && !requirements.host_threads && !requirements.host_pthreads
            && !requirements.local_tasks && !requirements.stackful && !requirements.managed_regions
            && !requirements.libc_errno && !requirements.checked_bootstrap_prefix,
        source: translation_unit,
        executable: main.is_some(),
        freestanding,
        exports: json!(symbols),
        calls: resolved_calls,
        file_closes,
        file_opens,
        file_seeks,
        stdio_forwards,
        ordinary_validator,
        reserved_renderers,
        ordinary_frames: Default::default(),
        ordinary_helpers: Default::default(),
        ordinary_launchers: Default::default(),
        bootstrap_package_entry: None,
        words: requirements.words,
        native_slots,
        native_resolutions: resolutions,
        imports,
        local_tasks: requirements.local_tasks,
        stackful: requirements.stackful,
        pinned_heavy_policy,
        requires_state_verification,
        hosted_errno: requirements.libc_errno && !freestanding,
        host_threads: requirements.host_threads,
    })
}

#[cfg(test)]
pub(super) struct CheckedMovableLaunch {
    pins: movable_handoff::Pins,
    launcher_symbol: syn::Ident,
    entry_symbol: syn::Ident,
    emitted_source: String,
}

#[cfg(test)]
impl CheckedMovableLaunch {
    pub(super) fn pins(&self) -> &movable_handoff::Pins {
        &self.pins
    }

    pub(super) fn symbols(&self) -> (&syn::Ident, &syn::Ident) {
        (&self.launcher_symbol, &self.entry_symbol)
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub(super) fn run_linked_two_executor_test(self) {
        const TEST: &str = "generated_private_movable_handoff";
        let Self { pins, launcher_symbol: _, entry_symbol, mut emitted_source } = self;

        // The compiler supplies only a typed reference to the bound symbol.
        // All authored code stays in the original verified translation unit.
        let driver = quote! {
            #[test]
            fn generated_private_movable_handoff() {
                // The private binding proved this exact emitted entry and its
                // launch occurrence using the normal native admission checks.
                unsafe { __llmlang_local_tasks::run_checked_movable_handoff_test(#entry_symbol, true) }
            }
        };
        emitted_source.push('\n');
        emitted_source.push_str(&driver.to_string());
        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("movable_handoff.rs");
        let output = directory.path().join("movable-handoff");
        fs::write(&input, emitted_source).unwrap();
        let stdin_path = directory.path().join("owned-stdin-probe");
        fs::write(&stdin_path, b"fixture\n").unwrap();
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
        for level in ["opt-level=0", "opt-level=3"] {
            let compiled = Command::new(&rustc).args([
                "--edition=2021", "--test", "--target", "x86_64-unknown-linux-gnu",
                "--cfg", "llmlang_stackful", "-C", "target-cpu=x86-64",
                "-C", "overflow-checks=yes", "-C", level,
            ]).arg(&input).arg("-o").arg(&output).output().unwrap();
            assert!(compiled.status.success(), "snapshot {} ({level}): {}",
                pins.snapshot, String::from_utf8_lossy(&compiled.stderr));
            let run = Command::new(&output).args(["--exact", TEST])
                .stdin(fs::File::open(&stdin_path).unwrap()).output().unwrap();
            let stdout = String::from_utf8_lossy(&run.stdout);
            assert!(run.status.success() && stdout.contains("1 passed"),
                "snapshot {} ({level}): {stdout}\n{}", pins.snapshot, String::from_utf8_lossy(&run.stderr));
        }
    }
}

#[cfg(test)]
pub(super) fn bind_checked_movable_launch(
    package: &Package,
    output: Output,
    bindings: &CallBindings,
    launcher: &InterfaceBinding,
    snapshot: String,
    target: Target<'_>,
    request: movable_handoff::Request<'_>,
) -> Result<CheckedMovableLaunch> {
    use movable_handoff::{Pins, ProviderPin, BUILTIN_SOURCE};

    if target != LINUX_X86_64 || !output.stackful || output.freestanding
        || output.executable || !output.imports.is_empty() || output.pinned_heavy_policy
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(validation("private movable handoff requires checked hosted Linux x86-64 stackful lowering"));
    }

    let functions = &package.tables["functions"];
    let provider = |binding: &InterfaceBinding| -> Result<ProviderPin> {
        let (_, implementation) = binding.select(target, functions)?;
        let provided_contract = functions[implementation]["provided_contract_hash"].as_str()
            .ok_or_else(|| validation("private movable handoff requires a provided function contract"))?;
        Ok(ProviderPin {
            implementation: implementation.into(),
            required_contract: binding.pin.required_contract_hash.clone(),
            provided_contract: provided_contract.into(),
        })
    };

    let launch_pin = provider(launcher)?;
    let calls = output.calls.get(&launch_pin.implementation)
        .ok_or_else(|| validation("private movable handoff launcher was not emitted"))?;
    let launcher_symbol = source_symbol(&launch_pin.implementation);
    if output.exports[request.launcher_export].as_str() != Some(launcher_symbol.to_string().as_str()) {
        return Err(validation("private movable handoff launcher export mismatch"));
    }
    let catalog = bindings.interfaces.get(&launch_pin.implementation)
        .ok_or_else(|| validation("private movable handoff launcher has no checked interface catalog"))?;
    let mut body = prepared_body(package, &functions[&launch_pin.implementation], catalog)?;
    if !movable_handoff::has_unique_occurrence(&mut body, request.entry_source) {
        return Err(validation("private movable handoff requires one exact movable launch occurrence"));
    }

    let resolved_provider = |source: &str| -> Result<ProviderPin> {
        let binding = interface_call(source, catalog)?;
        let pin = provider(binding)?;
        if !calls.iter().any(|call| call.callee_impl_hash == pin.implementation
            && call.required_contract_hash == pin.required_contract
            && call.binding.as_ref().is_some_and(|selected| {
                selected.interface == binding.pin
                    && (selected.target_arch.as_str(), selected.target_os.as_str()) == target
            }))
        {
            return Err(validation("private movable handoff call does not match an emitted obligation"));
        }
        Ok(pin)
    };

    let primitive = resolved_provider(BUILTIN_SOURCE)?;
    let entry = resolved_provider(request.entry_source)?;
    let signature = package.function_signature(&functions[&entry.implementation]).map_err(validation)?;
    if !signature.is_movable_fiber() || !output.calls.contains_key(&entry.implementation) {
        return Err(validation("private movable handoff requires an emitted movable provider"));
    }
    let entry_symbol = source_symbol(&entry.implementation);
    let pins = Pins { snapshot, target: (target.0.into(), target.1.into()), launcher: launch_pin, primitive, entry };
    movable_handoff::check_pins(request.expected, &pins).map_err(validation)?;
    Ok(CheckedMovableLaunch { pins, launcher_symbol, entry_symbol, emitted_source: output.source })
}

pub(super) fn compile(
    output: &Output, artifact: &Path, target: Target<'_>, c_shared: bool, optimize: bool,
    state_root: Option<&Path>,
) -> Result<Option<PathBuf>> {
    let directory = tempfile::tempdir()?;
    let link_inputs = c_abi::stage_archives(output, state_root, directory.path(), target)?;
    let source = directory.path().join("package.rs");
    let ordinary;
    let checked_source = if let Some(adapter) = &output.bootstrap_package_entry {
        ordinary = adapter.ordinary_input(&output.source)?;
        &ordinary
    } else {
        &output.source
    };
    output.ordinary_validator.check_input(checked_source.as_bytes(), target)?;
    output.reserved_renderers.check_input(checked_source.as_bytes(), target)
        .map_err(|_| validation("Rust compiler input changed after reserved renderer linkage check"))?;
    output.ordinary_frames.check_input(checked_source.as_bytes(), target)
        .map_err(|_| validation("Rust compiler input changed after ordinary frame linkage check"))?;
    output.ordinary_helpers.check_input(checked_source.as_bytes(), target)
        .map_err(|_| validation("Rust compiler input changed after project_helper linkage check"))?;
    output.ordinary_launchers.check_input(checked_source.as_bytes(), target)
        .map_err(|_| validation("Rust compiler input changed after ordinary launcher linkage check"))?;
    fs::write(&source, &output.source)?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut compiler = Command::new(&rustc);
    compiler.current_dir(directory.path()).envs(&link_inputs.environment).args([
        "--edition=2021",
        "--target",
        match target {
            LINUX_X86_64 => "x86_64-unknown-linux-gnu",
            LINUX_I686 => "i686-unknown-linux-musl",
            MACOS_AARCH64 => "aarch64-apple-darwin",
            _ => return Err(invalid("unsupported native compiler target")),
        },
        "--crate-name",
        "llmlang_native",
        "--crate-type",
        if c_shared { "cdylib" } else if output.executable { "bin" } else { "rlib" },
        "-C",
        "overflow-checks=yes",
    ]);
    if target == LINUX_X86_64 {
        compiler.args(["-C", "target-cpu=x86-64"]);
    } else if target == LINUX_I686 {
        compiler.args(["-C", "linker=rust-lld"]);
    }
    if !link_inputs.static_libraries.is_empty() {
        compiler.arg("-L").arg(directory.path());
        for archive in &link_inputs.static_libraries {
            compiler.arg("-l").arg(format!("static={archive}"));
        }
        if c_shared {
            compiler.args(["-C", "link-arg=-Wl,-z,defs"]);
        }
    }
    if output.executable && target == LINUX_X86_64 {
        compiler.args(["-C", "debuginfo=2"]);
    }
    if output.stackful {
        compiler.args(["--cfg", "llmlang_stackful"]);
    }
    if output.pinned_heavy_policy {
        compiler.args(["--cfg", "llmlang_pinned_heavy_policy"]);
    }
    if c_shared {
        compiler.args(["-C", "panic=abort", "-C", "relocation-model=pic"]);
    }
    if optimize {
        compiler.args(["-C", "opt-level=3"]);
    }
    if output.freestanding {
        compiler.args([
            "-C",
            "panic=abort",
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
    // Always lower and resolve imports before considering a backend hit.
    if c_shared && target == LINUX_X86_64 && provider.is_none()
        && !output.executable && !output.freestanding && state_root.is_some()
        && std::env::var_os("LLMLANG_FIXED_TOOLCHAIN_CACHE").as_deref()
            == Some(std::ffi::OsStr::new("1"))
    {
        shared_action::compile(
            &mut compiler, directory.path(), &link_inputs.static_libraries,
            state_root.unwrap(), &source, artifact,
        )?;
    } else {
        run_build_tool(compiler.arg("-o").arg(artifact).arg(&source))?;
    }
    Ok(provider)
}

pub(super) fn check_exact_managed_types(
    package: &Package,
    signature: &Value,
    source: &str,
    body: &syn::Block,
) -> Result<()> {
    check_exact_types(package, signature, source, body, true)
}

pub(super) fn check_exact_types(
    package: &Package,
    signature: &Value,
    source: &str,
    body: &syn::Block,
    managed: bool,
) -> Result<()> {
    let mut records = native_record::Reachable::default();
    records.add_exact_signature(signature, "exact function signature");
    records.add_exact_source(source, "exact function body")?;
    let (definitions, _) = native_record::emit(package, records, Vec::new(), &BTreeMap::new())?;
    let parameters = signature["parameters"].as_array().expect("canonical parameters")
        .iter().map(|parameter| {
            let name = native_record::field_ident(parameter["name"].as_str().expect("parameter name"))?;
            let ty = library_type(llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION, &parameter["type"], true)?;
            Ok(quote!(#name: #ty))
        }).collect::<Result<Vec<_>>>()?;
    let result = library_type(llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION, &signature["result"], false)?;
    let function = quote!(pub fn check_exact_body(#(#parameters),*) -> #result #body);
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("check_exact_body.rs");
    let runtime = include_str!("native_runtime.rs");
    let hosted = if managed { include_str!("native_runtime_std.rs") } else { "" };
    let regions = if managed { include_str!("native_region_runtime.rs") } else { "" };
    fs::write(&source, format!("{runtime}\n{hosted}\n{regions}\n{definitions}\n{function}"))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    run_build_tool(Command::new(rustc).current_dir(directory.path())
        .args(["--edition=2021", "--target", "x86_64-unknown-linux-gnu", "--crate-type=lib",
            "--emit=metadata", "-C", "target-cpu=x86-64", "-C", "overflow-checks=yes"])
        .arg(&source))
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

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod exact_layout_tests;

#[cfg(test)]
mod ordinary_cleanup_admission;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_cleanup_model_selects_pinned_targets_without_method_classification() {
        let form = CleanupBindingForm::Ordinary;
        let name = "example.Owner.dispose";
        let ordinary = InterfaceBinding {
            associated: false,
            pin: InterfacePin {
                name: name.into(),
                version_hash: "binding-version".into(),
                interface_hash: "interface".into(),
                required_contract_hash: "contract".into(),
            },
            version: "1".into(),
            implementations: BTreeMap::from([
                ("".into(), BTreeMap::from([("".into(), "portable".into())])),
                ("x86_64".into(), BTreeMap::from([("linux".into(), "exact".into())])),
            ]),
        };
        let functions = llmlang_spg::Rows::from([
            ("portable".into(), json!({"arch": "", "os": ""})),
            ("exact".into(), json!({"arch": "x86_64", "os": "linux"})),
        ]);
        let mut bindings = CallBindings::default();
        bindings.interfaces.insert("caller".into(), std::sync::Arc::new(BTreeMap::from([
            (name.into(), ordinary),
        ])));
        let (binding, implementation) = form.select(&bindings, &functions, name, LINUX_X86_64).unwrap();
        assert_eq!(implementation, "exact");
        assert_eq!(binding.pin.version_hash, "binding-version");
        assert_eq!(binding.pin.required_contract_hash, "contract");
        assert_eq!(form.select(&bindings, &functions, name, MACOS_AARCH64).unwrap().1, "portable");
        assert!(form.select(&bindings, &functions, "other.Owner.dispose", LINUX_X86_64).is_err());
        let legacy = CleanupBindingForm::LegacyAssociated;
        assert!(legacy.select(&bindings, &functions, name, LINUX_X86_64).is_err());

        let mut catalog = (*bindings.interfaces["caller"]).clone();
        catalog.get_mut(name).unwrap().associated = true;
        bindings.interfaces.insert("caller".into(), std::sync::Arc::new(catalog));
        assert_eq!(legacy.select(&bindings, &functions, name, LINUX_X86_64).unwrap().1, "exact");
        assert!(form.select(&bindings, &functions, name, LINUX_X86_64).is_err());
    }

    #[test]
    fn ordinary_cleanup_model_checks_exact_exclusive_type_without_a_special_name() {
        let signature = |name, key: &str, pin, borrow, result| {
            json!({"parameters": [{"name": name, "type": {"borrow": borrow, "type": {(key): pin}}}],
                   "result": result})
        };
        let ordinary = CleanupBindingForm::Ordinary;
        let legacy = CleanupBindingForm::LegacyAssociated;
        let exact = signature("owner", "type_hash", "owner-type", "exclusive", "Unit");
        assert!(ordinary.matches_signature(&exact, "owner-type"));
        assert!(!ordinary.matches_signature(&exact, "different-type"));
        assert!(!legacy.matches_signature(&exact, "owner-type"));
        assert!(!ordinary.matches_signature(
            &signature("owner", "type_hash", "owner-type", "shared", "Unit"), "owner-type",
        ));
        assert!(!ordinary.matches_signature(
            &signature("owner", "type_hash", "owner-type", "exclusive", "I64"), "owner-type",
        ));
        let mut extra = exact.clone();
        extra["parameters"].as_array_mut().unwrap().push(exact["parameters"][0].clone());
        assert!(!ordinary.matches_signature(&extra, "owner-type"));

        let associated = signature("self", "struct_impl_hash", "owner-revision", "exclusive", "Unit");
        assert!(legacy.matches_signature(&associated, "owner-revision"));
        assert!(!ordinary.matches_signature(&associated, "owner-revision"));
        assert!(!legacy.matches_signature(
            &signature("owner", "struct_impl_hash", "owner-revision", "exclusive", "Unit"), "owner-revision",
        ));
    }

    #[test]
    fn explicit_exclusion_admits_only_the_proven_scalar_identity() {
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let signature = package.stage_function_signature(&json!({
            "safety": "safe",
            "parameters": [{"name": "value", "type": "I64"}],
            "result": "I64",
        })).unwrap();
        let mut provider = json!({
            "function_signature_hash": signature,
            "canonical_body": "{ return value; }",
        });
        let signature = package.function_signature(&provider).unwrap();
        require_nonparking_scalar_identity("provider", &provider, &signature).unwrap();

        provider["canonical_body"] = json!("{ return helper(value); }");
        let rejected = require_nonparking_scalar_identity("provider", &provider, &signature).unwrap_err();
        assert!(rejected.message.contains("cannot establish the effect bound"));
        assert!(rejected.message.ends_with(": provider"));
    }

    #[test]
    fn explicit_exclusion_uses_transitive_exact_provider_evidence() {
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let signature = package.stage_function_signature(&json!({
            "parameters": [], "result": "I64",
        })).unwrap();
        let outer = "a".repeat(64);
        let inner = "b".repeat(64);
        let leaf = "c".repeat(64);
        let contract = "d".repeat(64);
        let functions = package.tables.get_mut("functions").unwrap();
        for (name, target) in [(&outer, &inner), (&inner, &leaf)] {
            functions.insert(name.clone(), json!({
                "function_signature_hash": signature,
                "canonical_body": format!(r#"{{ return call("{target}", "{contract}"); }}"#),
            }));
        }
        let scalar_leaf = json!({
            "function_signature_hash": signature,
            "canonical_body": "{ return 17i64; }",
        });
        functions.insert(leaf.clone(), scalar_leaf.clone());
        let root = SourceResolution {
            submitted_callback_count: 0, cold: Vec::new(), offloaded: Vec::new(),
            effects: Default::default(),
            direct_await: None,
            calls: BTreeMap::new(),
            resolved: BTreeSet::new(),
            inline: Vec::new(),
            thread_block: ThreadBlockSummary::Excludes,
            local_cleanup_records: BTreeSet::new(),
            submitted_tasks: Vec::new(),
            activated_callbacks: vec![("submitted callback".into(), outer)],
        };
        let bindings = CallBindings::default();
        let summarize = |package: &Package| {
            summarize_inline_thread_block(package, &bindings, LINUX_X86_64, None, &root, false)
                .unwrap()
                .require_exclusion("callback")
        };
        summarize(&package).unwrap();

        let mut foreign_leaf = scalar_leaf;
        foreign_leaf["c_import"] = json!({
            "abi": "linux-x86_64-sysv",
            "linkage": "static_archive",
            "symbol": "exact_foreign_leaf",
            "library": "exact_foreign",
        });
        package.tables.get_mut("functions").unwrap().insert(leaf.clone(), foreign_leaf);
        let rejected = summarize(&package).unwrap_err();
        assert!(rejected.message.contains("cannot establish the effect bound"), "{rejected:?}");
        assert!(rejected.message.ends_with(&format!("submitted callback -> {inner} -> {leaf}")),
            "{rejected:?}");
    }

    #[test]
    fn unresolved_invocations_keep_unknown_thread_block_evidence() {
        let cases: [(&str, syn::Block); 2] = [
            ("callback", parse_quote!({ callback(0i64); })),
            ("c_invoke", parse_quote!({ unsafe { c_invoke(pointer); } })),
        ];
        for (boundary, mut body) in cases {
            let mut calls = SourceCalls {
                language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                callable_parameters: BTreeSet::from(["callback".into()]),
                ..SourceCalls::default()
            };
            calls.visit_block_mut(&mut body);
            assert!(calls.error.is_none());
            calls.thread_block.include(ThreadBlockSummary::Excludes);
            let path = ["helper".into()];
            let unknown = calls.thread_block.clone().under(&path);
            let rejected = unknown.require_exclusion("provider").unwrap_err();
            assert!(rejected.message.contains("cannot establish the effect bound"));
            assert!(rejected.message.ends_with(&format!("helper -> {boundary}")));
            let exact = ThreadBlockSummary::MayBlock(vec!["builtin::thread_join_i64".into()]);
            calls.thread_block.include(exact.under(&path));
            let rejected = calls.thread_block.require_exclusion("provider").unwrap_err();
            assert!(rejected.message.contains("can block the OS thread"));
            assert!(rejected.message.ends_with("helper -> builtin::thread_join_i64"));
        }
    }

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
            builtin::referenced_builtin(r#"{ /* builtin__trap() */ let name = "builtin__trap"; }"#).unwrap(),
            None,
        );
        assert_eq!(
            builtin::referenced_builtin("{ wrapper::<u32>(qualified::r#builtin__trap()); }")
                .unwrap()
                .as_deref(),
            Some("builtin__trap"),
        );
    }

    #[test]
    fn archived_storage_requires_the_exact_body_and_unshadowed_operations() {
        let version = llmlang_spg::LANGUAGE_VERSION;
        let source = include_str!("upgrade/syscall_copy.llm").trim_end();
        let mut catalog = Catalog::new();
        assert!(archived_copy_storage(version, source, &catalog));
        assert!(!archived_copy_storage(version, &source.replace("0u8)", "1u8)"), &catalog));
        assert!(!archived_copy_storage(llmlang_spg::F80_LANGUAGE_VERSION, source, &catalog));
        catalog.insert("shadowed".into(), InterfaceBinding {
            associated: false,
            pin: InterfacePin {
                name: "allocation.push".into(),
                version_hash: String::new(),
                interface_hash: String::new(),
                required_contract_hash: String::new(),
            },
            version: String::new(),
            implementations: BTreeMap::new(),
        });
        assert!(!archived_copy_storage(version, source, &catalog));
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
            let calls = source_calls(owner, &package, &row, &catalog, LINUX_X86_64).unwrap();
            assert_eq!(calls.names, BTreeSet::from(["builtin::syscall".into()]));
            assert!(calls.safe_names.is_empty());
        }
        let calls = source_calls("other", &package, &row, &catalog, LINUX_X86_64).unwrap();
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
        for (arguments, accepted) in [
            ("0u32, 1030u32, 3u64", true),
            ("1u32, 1030u32, 3u64", true),
            ("2u32, 1030u32, 3u64", true),
            ("3u32, 1030u32, 3u64", false),
            ("0u32, 0u32, 3u64", false),
            ("0u32, 1030u32, 0u64", false),
            ("fd, 1030u32, 3u64", false),
        ] {
            let acquire = syn::parse_str::<syn::ExprCall>(&format!(
                "resource::acquire(Record {{ data: 0 }}, unsafe {{ syscalls::fcntl({arguments}) }})"
            )).unwrap();
            assert_eq!(Operation::Acquire.validate(&acquire).is_ok(), accepted, "{arguments}");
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
        assert!(Operation::Acquire.validate(&foreign).is_ok());
        let foreign_release = syn::parse_str::<syn::ExprCall>(
            "resource::release(resource, |fd| unsafe { other::close(fd) })",
        )
        .unwrap();
        assert!(Operation::Release.validate(&foreign_release).is_ok());
    }
}

/// Re-lower one authenticated source under its original signature, target
/// and dependency selections. The alternate spelling is never installed
/// under the archived identity. Compare all per-body lowering outputs.
#[cfg(test)]
pub(super) fn replay_named_body(
    package: &Package, row: &Value, rendered: &str, bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>, target: Target<'_>,
) -> Result<()> {
    let project = |input: &Value| {
        let mut syscalls = BTreeMap::new();
        let mut pending = BTreeSet::new();
        let mut requirements = RuntimeRequirements::default();
        let (body, edges) = lower_body(
            package, input, bindings, target, &mut syscalls, &mut pending,
            &mut requirements, None, owners,
        )?;
        Ok::<_, super::ServerError>((super::named_catalog::normalized(body), edges, syscalls,
            pending, requirements))
    };
    let expected = project(row)?;
    let mut replay = row.clone();
    replay["canonical_body"] = rendered.into();
    let actual = project(&replay).map_err(|e| validation(format!("replay: {e}")))?;
    if actual != expected {
        return Err(validation("changed native lowering"));
    }
    Ok(())
}
