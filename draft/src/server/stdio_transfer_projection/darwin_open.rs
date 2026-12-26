//! Compare the full archived Darwin File-open caller and its target-resolved foreign edges.

use super::{
    acquisition, native, obligations, owner_function, require_edge_contract, validation, Package,
    Result, Server, ACCESS, AST_ENCODING_VERSION, CONTRACT, ERROR, STDLIB,
};
use llmlang_spg::{
    canonical_ast::{darwin_file_open, DirectCall},
    semantic_identity::{body_hash, SemanticFunction},
    CImportEffect, CImportLinkage, MACOS_AARCH64_C_ABI,
};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{parse_quote, ItemFn, Stmt};

pub(super) const IMPLEMENTATION: &str =
    "cc0f94e28babd20ff7c880267fccfd2025525aa4755def6497e9b72ffbe5201e";
const NAME: &str = "stdlib.io.open";
const SIGNATURE: &str = "14dc1bdcaee6461231e2b38c83ae20f6106c59d4cd30eeaa7e6e6edb0378f4ad";
const FILE: &str = "41142a7528b9ef231d508978e271a0bfb8eb2f63e6e3c4ca2d84bae0099cabfb";
const OPTIONS: &str = "febd06e3ed1a6f90e91dd2c36e5cb035894a6dcd87f4d1c3e514c607379267d1";
const CREATION: &str = "62b29fe74322e8e1c75efe95e0a318ce30f47e23fdf1b5c3fd91433506903f5b";
const DARWIN_IO: &str = "ac4c18045c2193d6b5c91ae20c185424366a75f65809edc398011fcc0147e8a7";
const DARWIN_IMPORT: &str = "4871ea7f8c1947fcce8a5c9845f3cbaf84aeb7a9dbab0d2ce74eff310201f5ad";
const CLOSE: &str = "d6c5773a7cca17eb39305f3f0b1d499536cd74d728726c27e701a0492c09fcb4";
const CLOSE_CONTRACT: &str = "a1f5ae672fc23062b8f4fa05074d8b2d983160fca0c8214647e5e33433ef1842";
const TARGET: native::Target<'static> = native::MACOS_AARCH64;

struct Foreign {
    name: &'static str,
    symbol: &'static str,
    implementation: &'static str,
    signature: &'static str,
    prototype: &'static str,
    contract: &'static str,
    pointer_only: &'static [usize],
    variadic_after: Option<usize>,
    effect: Option<CImportEffect>,
}

const OPEN: Foreign = Foreign {
    name: "darwin_io.open",
    symbol: "open",
    implementation: "5d834c6bcb066348f4990f89dee9c35733f00448b6ca27aad878c7b630c1ee69",
    signature: "162353b6fd94cb35e5a6bde9dbd0256f699878ac61cd0d143540513de35cb890",
    prototype: "unsafe (path: ByteSlice, flags: I32, mode: I32) -> I32",
    contract: "d79b5c2f906a5a6dc1c87e09a01a6f9a4e6202faf2dacd09acaae371e8d3f0b1",
    pointer_only: &[0],
    variadic_after: Some(2),
    effect: Some(CImportEffect::AcquireDescriptor),
};
const STAT: Foreign = Foreign {
    name: "darwin_io.stat",
    symbol: "stat",
    implementation: "af3ddeaa6dcd0cc7fc6c7b7a7ca75f3e45f21f64b1c84b17cdefb091da1f3f5a",
    signature: "388057c5a9fa6f4b81b79137ea13e2a69d7aa34df908af6d3c3fe3d141cd01b3",
    prototype: "unsafe (path: ByteSlice, result: MutSequence<U64>) -> I32",
    contract: "3be144eb56e0f2cf55febebdce22fad4c12d1d768cbef903818051a55096515d",
    pointer_only: &[0, 1],
    variadic_after: None,
    effect: None,
};
const FSTAT: Foreign = Foreign {
    name: "darwin_io.fstat",
    symbol: "fstat",
    implementation: "ba3af4a9f75a3121adce9b3c0feca9413894683571ae489ee6cdbc27bd6c365d",
    signature: "b41a753659eb019bc5112e2cb85477584b86273b74d7806c7030a06daaf9ee31",
    prototype: "unsafe (fd: I32, result: MutSequence<U64>) -> I32",
    contract: "71ed2106ae621ec71ff89b1f8a4629a8f737864e1dba2f674f074fe7e008c937",
    pointer_only: &[1],
    variadic_after: None,
    effect: None,
};
const ERRNO: Foreign = Foreign {
    name: "darwin_io.errno_location",
    symbol: "__error",
    implementation: "528a48fd142f1c26ebf81358ad82aa3b6292b1a2189613c5a721fa0beb9c90a1",
    signature: "b2a5499e444501335bfd86bb925a3d260e8f1c0d4efd818eda689f5580e4c8f9",
    prototype: "unsafe () -> CMutPtr<I32>",
    contract: CONTRACT,
    pointer_only: &[],
    variadic_after: None,
    effect: None,
};

/// Lower the archived Darwin entry and compare the complete caller without selecting a native artifact.
pub(super) fn compare(package: &Package, server: &Server) -> Result<(String, String)> {
    let stdlib = &server.state.snapshots[STDLIB];
    let darwin = &server.state.snapshots[DARWIN_IO];
    let provider = darwin.package();
    let linked = server.validate(stdlib)?;
    let catalog = Server::native_catalog(stdlib)?;
    let imports = Server::native_catalog(darwin)?;
    let row = &package.tables["functions"][IMPLEMENTATION];
    if stdlib.manifest != package.manifest
        || stdlib.tables != package.tables
        || catalog[NAME].select(TARGET, &package.tables["functions"])? != (TARGET, IMPLEMENTATION)
        || llmlang_spg::target_scope(row).map_err(validation)? != TARGET
        || catalog[NAME].pin.required_contract_hash != CONTRACT
        || row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || !native::collection_operation_is_intrinsic(
            native::SLICE_LEN,
            &package.manifest.language_version,
            &catalog,
        )
    {
        return Err(validation(
            "changed archived Darwin File open binding or signature",
        ));
    }
    let output = native::lower(
        "stdlib",
        &linked,
        &BTreeMap::from([(NAME.into(), IMPLEMENTATION.into())]),
        &server.native_catalogs(stdlib)?,
        &server.native_owners(stdlib, &linked)?,
        TARGET,
        None,
        None,
        None,
    )?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let calls = check_edges(package, &linked, &provider, &imports, &output)?;
    check_adapters(&file)?;
    acquisition::check_darwin_owner(&file)?;
    require_edge_contract(
        package,
        &linked,
        &output,
        acquisition::DARWIN_DISPOSE,
        CLOSE,
        &imports["darwin_io.close"],
        CLOSE_CONTRACT,
        TARGET,
    )?;
    let close = output
        .imports
        .get(CLOSE)
        .ok_or_else(|| validation("missing Darwin File open cleanup import"))?;
    if close.symbol != "close"
        || close.library != "System"
        || close.abi != MACOS_AARCH64_C_ABI
        || close.linkage != CImportLinkage::SystemLibrary
        || close.effect != Some(CImportEffect::CloseDescriptor)
        || close.call_abi.is_some()
    {
        return Err(validation(
            "changed archived Darwin File open cleanup import",
        ));
    }
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived Darwin File open source"))?;
    let named = project_named(source, &calls)?;
    let historical = project_emitted(&file, &calls)?;
    check_comparison_only(&named)?;
    Ok((
        body_hash(&historical).map_err(validation)?,
        body_hash(&named).map_err(validation)?,
    ))
}

/// Pin the historical System declarations and reproduce all original compatibility rows.
fn check_edges(
    package: &Package,
    linked: &Package,
    provider: &Package,
    imports: &native::Catalog,
    output: &native::Output,
) -> Result<[DirectCall; 4]> {
    let calls = output
        .calls
        .get(IMPLEMENTATION)
        .ok_or_else(|| validation("missing archived Darwin File open edges"))?;
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility" && row["caller_impl_hash"] == IMPLEMENTATION
        })
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    if calls.len() != 4
        || obligations::rows(
            linked,
            &BTreeMap::from([(IMPLEMENTATION.into(), calls.clone())]),
        )? != stored
    {
        return Err(validation("archived Darwin File open obligations differ"));
    }
    let providers = [&OPEN, &STAT, &FSTAT, &ERRNO];
    for foreign in providers {
        let binding = &imports[foreign.name];
        let row = &provider.tables["functions"][foreign.implementation];
        let signature = provider.function_signature(row).map_err(validation)?;
        let import = output.imports.get(foreign.implementation).ok_or_else(|| {
            validation(format!(
                "missing archived Darwin File open import {}",
                foreign.name
            ))
        })?;
        if binding.select(TARGET, &provider.tables["functions"])?
            != (TARGET, foreign.implementation)
            || llmlang_spg::target_scope(row).map_err(validation)? != TARGET
            || row["function_signature_hash"] != foreign.signature
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
                != foreign.prototype
            || row["provided_contract_hash"] != foreign.contract
            || binding.pin.required_contract_hash != foreign.contract
            || row["canonical_body"]["foreign"]
                != json!({"import_hash": DARWIN_IMPORT, "symbol": foreign.symbol})
            || import.symbol != foreign.symbol
            || import.library != "System"
            || import.abi != MACOS_AARCH64_C_ABI
            || import.linkage != CImportLinkage::SystemLibrary
            || import.effect != foreign.effect
            || import.call_abi.as_ref().and_then(|abi| abi.variadic_after) != foreign.variadic_after
            || import
                .call_abi
                .as_ref()
                .map_or(&[][..], |abi| abi.pointer_only.as_slice())
                != foreign.pointer_only
            || !calls.iter().any(|call| {
                call.callee_impl_hash == foreign.implementation
                    && call.required_contract_hash == foreign.contract
                    && call.binding.as_ref().is_some_and(|bound| {
                        bound.interface == binding.pin
                            && (bound.target_arch.as_str(), bound.target_os.as_str()) == TARGET
                            && (bound.binding_arch.as_str(), bound.binding_os.as_str()) == TARGET
                    })
            })
        {
            return Err(validation(format!(
                "changed archived Darwin File open provider {}",
                foreign.name
            )));
        }
    }
    Ok(providers.map(|foreign| DirectCall {
        impl_hash: foreign.implementation.into(),
        required_contract_hash: foreign.contract.into(),
    }))
}

/// Check emitted pointer-only adapters and the open wrapper's fixed C prefix and variadic mode argument.
fn check_adapters(file: &syn::File) -> Result<()> {
    let adapters: [(&Foreign, Stmt, Stmt); 3] = [
        (
            &OPEN,
            parse_quote!(
                type Foreign = unsafe extern "C" fn(*const u8, I32, ...) -> I32;
            ),
            parse_quote!(unsafe { function(arg_0.as_ptr(), arg_1, arg_2) }),
        ),
        (
            &STAT,
            parse_quote!(
                type Foreign = unsafe extern "C" fn(*const u8, *mut u64) -> I32;
            ),
            parse_quote!(unsafe { function(arg_0.as_ptr(), arg_1.as_mut_ptr()) }),
        ),
        (
            &FSTAT,
            parse_quote!(
                type Foreign = unsafe extern "C" fn(I32, *mut u64) -> I32;
            ),
            parse_quote!(unsafe { function(arg_0, arg_1.as_mut_ptr()) }),
        ),
    ];
    for (foreign, prototype, tail) in adapters {
        let emitted = owner_function(file, &native::source_symbol(foreign.implementation))?;
        let c_symbol = format!("{}\0", foreign.symbol);
        let body = emitted.block.to_token_stream().to_string();
        if emitted
            .block
            .stmts
            .first()
            .map(|stmt| stmt.to_token_stream().to_string())
            != Some(prototype.to_token_stream().to_string())
            || emitted
                .block
                .stmts
                .last()
                .map(|stmt| stmt.to_token_stream().to_string())
                != Some(tail.to_token_stream().to_string())
            || !body.contains(&quote!(dlsym(handle, #c_symbol.as_ptr().cast())).to_string())
            || !body.contains(&quote!(env!("LLMLANG_DARWIN_LIBRARY_System")).to_string())
        {
            return Err(validation(format!(
                "changed archived Darwin {} Rust adapter: {body}",
                foreign.name
            )));
        }
    }
    acquisition::check_darwin_system_adapter(
        file,
        ERRNO.implementation,
        ERRNO.symbol,
        &[],
        parse_quote!(*mut I32),
    )
}

/// Require the entire emitted Rust item and reconstruct its archive comparison body.
fn project_emitted(file: &syn::File, calls: &[DirectCall; 4]) -> Result<Value> {
    let symbol = native::source_symbol(IMPLEMENTATION);
    let open = native::source_symbol(OPEN.implementation);
    let stat = native::source_symbol(STAT.implementation);
    let fstat = native::source_symbol(FSTAT.implementation);
    let errno = native::source_symbol(ERRNO.implementation);
    let owner = format_ident!("Record_{FILE}");
    let options = format_ident!("Record_{OPTIONS}");
    let access = format_ident!("Constant_{ACCESS}");
    let creation = format_ident!("Constant_{CREATION}");
    let error = format_ident!("Constant_{ERROR}");
    crate::stdlib_projection::require_item(
        &file.items,
        quote!(
            type Usize = usize;
        ),
    )?;
    let common_errno = quote! {
        1i64 | 13i64 | 30i64 => #error::PermissionDenied,
        4i64 => #error::Interrupted,
        28i64 | 69i64 => #error::StorageFull,
        45i64 | 78i64 | 102i64 => #error::Unsupported,
        _ => #error::Other,
    };
    let expected: ItemFn = parse_quote! {
        pub fn #symbol(path: &[u8], options: #options) -> core::result::Result<#owner, #error> {
            if options.access == #access::ReadOnly
                && (options.creation != #creation::OpenExisting || options.truncate || options.append)
            {
                return Err(#error::InvalidInput);
            }
            let length = <[_]>::len(&(path)[..]);
            if length == 0 { return Err(#error::NotFound); }
            if length >= 1024 { return Err(#error::InvalidInput); }
            let mut native_path = [0u8; 1024];
            let mut index: Usize = 0;
            while index < length {
                let byte = path[index];
                if byte == 0 { return Err(#error::InvalidInput); }
                native_path[index] = byte;
                index = index + 1;
            }
            let access = match options.access {
                #access::ReadOnly => 0i32,
                #access::WriteOnly => 1i32,
                #access::ReadWrite => 2i32,
            };
            let creation = match options.creation {
                #creation::OpenExisting => 0i32,
                #creation::OpenOrCreate => 0x0200i32,
                #creation::CreateNew => 0x0a00i32,
            };
            let truncate = if options.truncate { 0x0400i32 } else { 0i32 };
            let append = if options.append { 0x0008i32 } else { 0i32 };
            let flags = 0x01020004i32 | access | creation | truncate | append;
            let file = match #owner::__llmlang_resource_acquire(
                options.access, (unsafe { #open(&native_path, flags, 0o666i32) }) as AbiResult
            ) {
                Ok(file) => file,
                Err(_) => return Err(match unsafe { *#errno() } as i64 {
                    2i64 => #error::NotFound,
                    17i64 if options.creation == #creation::CreateNew => #error::AlreadyExists,
                    21i64 => #error::NotRegularFile,
                    63i64 | 92i64 => #error::InvalidInput,
                    error @ (6i64 | 19i64 | 102i64) => {
                        let mut metadata = [0u64; 18];
                        let status = unsafe { #stat(&native_path, &mut (metadata)[..]) };
                        if status == 0 && ((metadata[0] >> 32) & 0o170000u64) != 0o100000u64 {
                            #error::NotRegularFile
                        } else if error == 102i64 {
                            #error::Unsupported
                        } else {
                            #error::Other
                        }
                    },
                    #common_errno
                }),
            };
            let mut metadata = [0u64; 18];
            let status = unsafe { #fstat((&file).__llmlang_resource_get(), &mut (metadata)[..]) };
            if status < 0i32 {
                return Err(match unsafe { *#errno() } as i64 { #common_errno });
            }
            if ((metadata[0] >> 32) & 0o170000u64) != 0o100000u64 {
                return Err(#error::NotRegularFile);
            }
            Ok(file)
        }
    };
    let emitted = owner_function(file, &symbol)?;
    let actual = emitted.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed complete archived Darwin File open Rust: {actual}"
        )));
    }
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "darwin_file_open_comparison",
            "types": {"file": FILE, "open_options": OPTIONS, "access": ACCESS,
                      "creation": CREATION, "error": ERROR},
            "dispose_impl_hash": acquisition::DARWIN_DISPOSE,
            "calls": calls,
            "preflight": {
                "reject": "readonly_with_nonexisting_creation_mode_truncate_or_append",
                "empty": "NotFound", "maximum_excluded": 1024, "embedded_zero": "InvalidInput",
                "path_copy": {"element": "u8", "count": 1024, "initial": 0, "order": "checked_byte_prefix"}
            },
            "flags": {
                "fixed": 0x01020004,
                "access": [["ReadOnly", 0], ["WriteOnly", 1], ["ReadWrite", 2]],
                "creation": [["OpenExisting", 0], ["OpenOrCreate", 0x0200], ["CreateNew", 0x0a00]],
                "truncate": 0x0400, "append": 0x0008, "combine": "bitwise_or"
            },
            "open": {
                "arguments": ["shared_nul_path", "flags", 0o666u32],
                "abi": {"pointer_only": [0], "variadic_after": 2},
                "acquire": {"resource": "file", "access": "options_access"},
                "specific_errors": [
                    {"errno": 2, "error": "NotFound"},
                    {"errno": 17, "when": "CreateNew", "error": "AlreadyExists"},
                    {"errno": 21, "error": "NotRegularFile"},
                    {"errno": [63, 92], "error": "InvalidInput"},
                    {"errno": [6, 19, 102], "branch": "stat_path"}
                ]
            },
            "metadata": {
                "allocation": {"element": "u64", "count": 18, "initial": 0, "borrow": "exclusive",
                               "distinct_allocation_per_call": true},
                "mode_expression": {"index": 0, "shift_right": 32, "mask": 0o170000u64, "regular": 0o100000u64},
                "stat": {"arguments": ["shared_nul_path", "metadata"], "pointer_only": [0, 1],
                         "inspect_only_on": "zero", "nonregular": "NotRegularFile",
                         "otherwise_on_errno_102": "Unsupported", "otherwise": "Other"},
                "fstat": {"arguments": ["shared_file_descriptor_i32", "metadata"], "pointer_only": [1],
                          "negative": "read_errno_then_dispose", "inspect_only_on": "nonnegative",
                          "nonregular": "dispose_and_return_NotRegularFile", "success": "return_owned_file"}
            },
            "errno_load": {"type": "i32", "convert": "i64", "guards": ["open_acquisition_error", "negative_fstat"]},
            "errno": [
                {"values": [1, 13, 30], "error": "PermissionDenied"},
                {"values": [4], "error": "Interrupted"},
                {"values": [28, 69], "error": "StorageFull"},
                {"values": [45, 78, 102], "error": "Unsupported"}
            ],
            "otherwise": "Other"
        }
    }))
}

/// Require the checked copy, both distinct metadata sites, and complete error and owner exits.
fn project_named(source: &str, calls: &[DirectCall; 4]) -> Result<Value> {
    for (original, replacement) in [
        ("length >= 1024", "length > 1024"),
        ("if byte == 0", "if byte == 1"),
        ("native_path [index] = byte", "native_path [0] = byte"),
        ("0x01020004i32", "0x01020000i32"),
        ("0o666i32", "0o600i32"),
        ("[0u64 ; 18]", "[0u64 ; 17]"),
        ("status == 0 &&", "status >= 0 &&"),
        ("metadata [0] >> 32", "metadata [1] >> 32"),
        ("status < 0i32", "status <= 0i32"),
        ("Ok (file) }", "Ok (other) }"),
    ] {
        let changed = source.replace(original, replacement);
        if changed == source || darwin_file_open::project(&changed, calls).is_ok() {
            return Err(validation(format!(
                "Darwin File open accepted a changed operation: {original}"
            )));
        }
    }
    darwin_file_open::project(source, calls).map_err(validation)
}

/// Refuse malformed comparison bodies and any attempted workspace or graph admission.
fn check_comparison_only(body: &Value) -> Result<()> {
    let mut wrong_extent = body.clone();
    wrong_extent["body"]["metadata"]["allocation"]["count"] = json!(17);
    let mut wrong_guard = body.clone();
    wrong_guard["body"]["metadata"]["fstat"]["inspect_only_on"] = json!("always");
    let mut wrong_abi = body.clone();
    wrong_abi["body"]["open"]["abi"]["variadic_after"] = json!(3);
    let mut wrong_calls = body.clone();
    wrong_calls["body"]["calls"]
        .as_array_mut()
        .expect("archived calls")
        .swap(1, 2);
    if [wrong_extent, wrong_guard, wrong_abi, wrong_calls]
        .iter()
        .any(|changed| body_hash(changed).is_ok())
    {
        return Err(validation(
            "Darwin open accepted a malformed comparison body",
        ));
    }
    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let mut candidate = Package::empty(manifest)
        .as_unified_profile()
        .map_err(validation)?;
    let function = SemanticFunction::new(SIGNATURE, body.clone(), CONTRACT, TARGET.0, TARGET.1)
        .map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    let storage = llmlang_spg::unified_record_proto_json(
        &candidate.manifest,
        "functions",
        &function.impl_hash,
        &row,
    );
    candidate
        .tables
        .get_mut("functions")
        .expect("unified function table")
        .insert(function.impl_hash, row);
    for result in [
        storage.map(|_| ()),
        llmlang_spg::Graph::from_named_package(&candidate, Some("stdlib")).map(|_| ()),
        llmlang_spg::Graph::from_linked_package(&candidate, Some("stdlib")).map(|_| ()),
    ] {
        if !result.is_err_and(|error| {
            error
                .to_string()
                .contains("archived Darwin File open is available only for comparison")
        }) {
            return Err(validation(
                "Darwin File open comparison reached storage or graph admission",
            ));
        }
    }
    Ok(())
}
