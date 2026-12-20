//! Check the archived macOS AArch64 standard streams and their scoped ownership exits.

use super::{
    acquisition, native, obligations, owner_function, require_edge_contract, validation, Package,
    Result, Server, ACCESS, AST_ENCODING_VERSION, CONTRACT, ERROR, STDLIB,
};
use llmlang_spg::{
    canonical_ast::{darwin_stdio_acquisition::Stream, DirectCall},
    semantic_identity::{body_hash, SemanticFunction},
    CImportEffect, CImportLinkage, MACOS_AARCH64_C_ABI,
};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{parse_quote, ItemFn, Stmt};

const FILE: &str = "41142a7528b9ef231d508978e271a0bfb8eb2f63e6e3c4ca2d84bae0099cabfb";
const SIGNATURE: &str = "001e3d6984b705e4fbf8301ece209eaeb3d8b31bd5bfe3acec6853fc3e6c4745";
const DARWIN_IO: &str = "ac4c18045c2193d6b5c91ae20c185424366a75f65809edc398011fcc0147e8a7";
const DARWIN_IMPORT: &str = "4871ea7f8c1947fcce8a5c9845f3cbaf84aeb7a9dbab0d2ce74eff310201f5ad";
const TARGET: native::Target<'static> = native::MACOS_AARCH64;
const CLOSE: &str = "d6c5773a7cca17eb39305f3f0b1d499536cd74d728726c27e701a0492c09fcb4";
const CLOSE_CONTRACT: &str = "a1f5ae672fc23062b8f4fa05074d8b2d983160fca0c8214647e5e33433ef1842";

struct Archive {
    name: &'static str,
    implementation: &'static str,
    stream: Stream,
    descriptor: i32,
    access: &'static str,
    mode: i32,
}

const STREAMS: [Archive; 3] = [
    Archive {
        name: "stdlib.io.stdin",
        implementation: "3928f62feed57c3a564b3027fbec76c8d0db913ef89dba6f0f380ea1188a710d",
        stream: Stream::Stdin,
        descriptor: 0,
        access: "ReadOnly",
        mode: 0,
    },
    Archive {
        name: "stdlib.io.stdout",
        implementation: "fcee542464d84c5f77c71a6f40c1f30b4bfbcd1c469befbcf50f18b8413fa9f1",
        stream: Stream::Stdout,
        descriptor: 1,
        access: "WriteOnly",
        mode: 1,
    },
    Archive {
        name: "stdlib.io.stderr",
        implementation: "b41c11d049834faa6edd18c2fe1fc5f10e1b798e632a60da72820d85eafb293b",
        stream: Stream::Stderr,
        descriptor: 2,
        access: "WriteOnly",
        mode: 1,
    },
];

struct Foreign {
    name: &'static str,
    implementation: &'static str,
    symbol: &'static str,
    signature: &'static str,
    prototype: &'static str,
    contract: &'static str,
    variadic_after: Option<usize>,
    effect: Option<CImportEffect>,
}

const DUPLICATE: Foreign = Foreign {
    name: "darwin_io.duplicate",
    implementation: "5ec4fa30be5fa99ab4c89538ba2f036118a7c20ddb99aff188f9a809ccfc5384",
    symbol: "fcntl",
    signature: "70fcafb278340055b19b1ba664c04f3c431f020d1fafa95bcc8958a3d7873242",
    prototype: "unsafe (fd: I32, command: I32, minimum: I32) -> I32",
    contract: "86ddd46ccdfb9b115299400d1c536dd43c4828011c4ea8d14f87880aeb9eb7ac",
    variadic_after: Some(2),
    effect: Some(CImportEffect::AcquireDescriptor),
};
const FLAGS: Foreign = Foreign {
    name: "darwin_io.get_flags",
    implementation: "3d6bfe66bac5b1a5aa7df0c8c9043110f767740d9ca1d9ee7f821fc46562ca78",
    symbol: "fcntl",
    signature: "de2af7425bbf669cdbc660fa1a5f2dca8db7a4e0396df68a8de7c4b3995e2327",
    prototype: "unsafe (fd: I32, command: I32) -> I32",
    contract: "0f16a63fbd5b9bc2179579af2ecedf2e785e734cb9a62fbc27080bb70c14a101",
    variadic_after: Some(2),
    effect: None,
};
const ERRNO: Foreign = Foreign {
    name: "darwin_io.errno_location",
    implementation: "528a48fd142f1c26ebf81358ad82aa3b6292b1a2189613c5a721fa0beb9c90a1",
    symbol: "__error",
    signature: "b2a5499e444501335bfd86bb925a3d260e8f1c0d4efd818eda689f5580e4c8f9",
    prototype: "unsafe () -> CMutPtr<I32>",
    contract: CONTRACT,
    variadic_after: None,
    effect: None,
};

/// Lower the archived Darwin roots and compare their complete bodies and reachable cleanup.
pub(super) fn compare(
    package: &Package,
    server: &Server,
) -> Result<BTreeMap<String, (String, String)>> {
    let stdlib = &server.state.snapshots[STDLIB];
    let darwin = &server.state.snapshots[DARWIN_IO];
    if stdlib.manifest != package.manifest || stdlib.tables != package.tables {
        return Err(validation("expected the shipped Darwin stdio archive"));
    }
    let provider = darwin.package();
    let linked = server.validate(stdlib)?;
    let catalog = Server::native_catalog(stdlib)?;
    let imports = Server::native_catalog(darwin)?;
    let output = native::lower(
        "stdlib",
        &linked,
        &STREAMS
            .iter()
            .map(|entry| (entry.name.into(), entry.implementation.into()))
            .collect(),
        &server.native_catalogs(stdlib)?,
        &server.native_owners(stdlib, &linked)?,
        TARGET,
        None,
        None,
        None,
    )?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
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
        .ok_or_else(|| validation("missing Darwin stdio close import"))?;
    if close.symbol != "close"
        || close.library != "System"
        || close.abi != MACOS_AARCH64_C_ABI
        || close.linkage != CImportLinkage::SystemLibrary
        || close.effect != Some(CImportEffect::CloseDescriptor)
        || close.call_abi.is_some()
    {
        return Err(validation("changed archived Darwin stdio cleanup import"));
    }
    let calls = check_imports(&provider, &imports, &output, &file)?;
    STREAMS
        .iter()
        .map(|archive| {
            let row = &package.tables["functions"][archive.implementation];
            if catalog[archive.name].select(TARGET, &package.tables["functions"])?
                != (TARGET, archive.implementation)
                || llmlang_spg::target_scope(row).map_err(validation)? != TARGET
                || catalog[archive.name].pin.required_contract_hash != CONTRACT
                || row["function_signature_hash"] != SIGNATURE
                || row["provided_contract_hash"] != CONTRACT
            {
                return Err(validation(format!(
                    "archived Darwin stream binding changed: {}",
                    archive.name
                )));
            }
            check_edges(package, &linked, &imports, &output, archive)?;
            let source = row["canonical_body"]
                .as_str()
                .ok_or_else(|| validation("missing archived Darwin standard stream source"))?;
            let named = project_named(source, archive, &calls)?;
            let historical = project_emitted(&file, archive, &calls)?;
            check_comparison_only(&named)?;
            Ok((
                archive.implementation.into(),
                (
                    body_hash(&historical).map_err(validation)?,
                    body_hash(&named).map_err(validation)?,
                ),
            ))
        })
        .collect()
}

/// Verify the archived foreign declarations and their emitted System adapter prototypes.
fn check_imports(
    provider: &Package,
    imports: &native::Catalog,
    output: &native::Output,
    file: &syn::File,
) -> Result<[DirectCall; 3]> {
    let declarations = [&DUPLICATE, &FLAGS, &ERRNO];
    for foreign in declarations {
        let binding = &imports[foreign.name];
        let row = &provider.tables["functions"][foreign.implementation];
        let signature = provider.function_signature(row).map_err(validation)?;
        let import = output.imports.get(foreign.implementation).ok_or_else(|| {
            validation(format!(
                "missing archived Darwin stdio import {}",
                foreign.name
            ))
        })?;
        if binding.select(TARGET, &provider.tables["functions"])?
            != (TARGET, foreign.implementation)
            || llmlang_spg::target_scope(row).map_err(validation)? != TARGET
            || row["function_signature_hash"] != foreign.signature
            || row["provided_contract_hash"] != foreign.contract
            || binding.pin.required_contract_hash != foreign.contract
            || row["canonical_body"]["foreign"]
                != json!({"import_hash": DARWIN_IMPORT, "symbol": foreign.symbol})
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
                != foreign.prototype
            || import.symbol != foreign.symbol
            || import.library != "System"
            || import.abi != MACOS_AARCH64_C_ABI
            || import.linkage != CImportLinkage::SystemLibrary
            || import.effect != foreign.effect
            || import.call_abi.as_ref().and_then(|abi| abi.variadic_after) != foreign.variadic_after
            || import
                .call_abi
                .as_ref()
                .is_some_and(|abi| !abi.pointer_only.is_empty())
        {
            return Err(validation(format!(
                "archived Darwin stdio provider differs: {}",
                foreign.name
            )));
        }
    }
    check_fcntl_adapter(
        file,
        &DUPLICATE,
        parse_quote!(unsafe { function(arg_0, arg_1, arg_2) }),
    )?;
    check_fcntl_adapter(
        file,
        &FLAGS,
        parse_quote!(unsafe { function(arg_0, arg_1) }),
    )?;
    acquisition::check_darwin_system_adapter(
        file,
        ERRNO.implementation,
        ERRNO.symbol,
        &[],
        parse_quote!(*mut I32),
    )?;
    Ok(declarations.map(|foreign| DirectCall {
        impl_hash: foreign.implementation.into(),
        required_contract_hash: foreign.contract.into(),
    }))
}

/// Match the fixed C prefix and distinguish an empty tail from one promoted argument.
fn check_fcntl_adapter(file: &syn::File, foreign: &Foreign, tail: Stmt) -> Result<()> {
    let symbol = native::source_symbol(foreign.implementation);
    let emitted = owner_function(file, &symbol)?;
    let prototype: Stmt = parse_quote!(
        type Foreign = unsafe extern "C" fn(I32, I32, ...) -> I32;
    );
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
            "changed archived Darwin fcntl adapter: {body}"
        )));
    }
    Ok(())
}

/// Reproduce the original three compatibility obligations for each stream.
fn check_edges(
    package: &Package,
    linked: &Package,
    imports: &native::Catalog,
    output: &native::Output,
    archive: &Archive,
) -> Result<()> {
    let calls = output
        .calls
        .get(archive.implementation)
        .ok_or_else(|| validation("missing archived Darwin stdio calls"))?;
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility" && row["caller_impl_hash"] == archive.implementation
        })
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if calls.len() != 3
        || ![&DUPLICATE, &FLAGS, &ERRNO].iter().all(|foreign| {
            calls.iter().any(|call| {
                call.callee_impl_hash == foreign.implementation
                    && call.required_contract_hash == foreign.contract
                    && call.binding.as_ref().is_some_and(|found| {
                        found.interface == imports[foreign.name].pin
                            && (found.target_arch.as_str(), found.target_os.as_str()) == TARGET
                            && (found.binding_arch.as_str(), found.binding_os.as_str()) == TARGET
                    })
            })
        })
        || obligations::rows(
            linked,
            &BTreeMap::from([(archive.implementation.into(), calls.clone())]),
        )? != stored
    {
        return Err(validation("changed archived Darwin stdio call obligations"));
    }
    Ok(())
}

/// Compare the complete named source, with a negative control for each major operation.
fn project_named(source: &str, archive: &Archive, calls: &[DirectCall; 3]) -> Result<Value> {
    for (original, replacement) in [
        ("67i32 , 3i32", "67i32 , 4i32"),
        ("resource :: get (& stream)", "resource :: get (& original)"),
        ("flags < 0i32", "flags <= 0i32"),
        ("* darwin_io :: errno_location ()", "0i32"),
        ("flags & 3i32", "flags & 1i32"),
        ("mode != 2i32", "mode != 3i32"),
        ("Ok (stream) }", "Err (stream) }"),
    ] {
        let changed = source.replace(original, replacement);
        if changed == source || archive.stream.project(&changed, calls).is_ok() {
            return Err(validation(format!(
                "Darwin File acquisition accepted a changed operation: {original}"
            )));
        }
    }
    archive.stream.project(source, calls).map_err(validation)
}

/// Check the full emitted owner acquisition and independently encode its guarded behavior.
fn project_emitted(file: &syn::File, archive: &Archive, calls: &[DirectCall; 3]) -> Result<Value> {
    let name = native::source_symbol(archive.implementation);
    let owner = format_ident!("Record_{FILE}");
    let access = format_ident!("Constant_{ACCESS}");
    let access_variant = format_ident!("{}", archive.access);
    let error = format_ident!("Constant_{ERROR}");
    let duplicate = native::source_symbol(DUPLICATE.implementation);
    let flags = native::source_symbol(FLAGS.implementation);
    let errno = native::source_symbol(ERRNO.implementation);
    let descriptor = archive.descriptor;
    let mode = archive.mode;
    let arms = quote! {
        9i64 => #error::InvalidAccess,
        1i64 | 13i64 | 30i64 => #error::PermissionDenied,
        4i64 => #error::Interrupted,
        28i64 | 69i64 => #error::StorageFull,
        45i64 | 78i64 | 102i64 => #error::Unsupported,
        _ => #error::Other,
    };
    let expected: ItemFn = parse_quote! {
        pub fn #name() -> core::result::Result<#owner, #error> {
            let stream = match #owner::__llmlang_resource_acquire(
                #access::#access_variant, (unsafe { #duplicate(#descriptor, 67i32, 3i32) }) as AbiResult
            ) {
                Ok(stream) => stream,
                Err(_) => return Err(match unsafe { *#errno() } as i64 { #arms }),
            };
            let flags = unsafe { #flags((&stream).__llmlang_resource_get(), 3i32) };
            if flags < 0i32 { return Err(match unsafe { *#errno() } as i64 { #arms }); }
            let mode = flags & 3i32;
            if mode != #mode && mode != 2i32 { return Err(#error::InvalidAccess); }
            Ok(stream)
        }
    };
    let actual = owner_function(file, &name)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed archived Darwin stdio Rust: {actual}"
        )));
    }
    let [duplicate, flags, errno] = calls;
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "darwin_stdio_acquisition_comparison",
            "file": {"struct_impl_hash": FILE},
            "access": {"constant_hash": ACCESS, "variant": archive.access},
            "error": {"constant_hash": ERROR},
            "dispose_impl_hash": acquisition::DARWIN_DISPOSE,
            "duplicate": {"reference": duplicate, "descriptor": descriptor, "command": 67, "minimum": 3,
                          "abi_variadic_after": 2, "effect": "acquire_descriptor"},
            "flags": {"reference": flags, "descriptor": "shared_duplicate", "command": 3, "abi_variadic_after": 2},
            "errno_location": {"reference": errno, "read_type": "i32", "converted_type": "i64"},
            "access_mask": 3,
            "allowed_modes": [mode, 2],
            "exits": ["duplicate_errno", "flags_errno_then_drop", "access_rejection_then_drop", "return_owner"],
            "errno": [
                {"values": [9], "variant": "InvalidAccess"},
                {"values": [1, 13, 30], "variant": "PermissionDenied"},
                {"values": [4], "variant": "Interrupted"},
                {"values": [28, 69], "variant": "StorageFull"},
                {"values": [45, 78, 102], "variant": "Unsupported"}
            ],
            "otherwise": "Other"
        }
    }))
}

/// Refuse malformed canonical ownership/ABI edges and any attempted graph or storage admission.
fn check_comparison_only(body: &Value) -> Result<()> {
    let mut wrong_exit = body.clone();
    wrong_exit["body"]["exits"][2] = json!("return_owner");
    let mut wrong_variadic = body.clone();
    wrong_variadic["body"]["duplicate"]["abi_variadic_after"] = json!(3);
    let mut wrong_drop = body.clone();
    wrong_drop["body"]["dispose_impl_hash"] = json!(CLOSE);
    if [wrong_exit, wrong_variadic, wrong_drop]
        .iter()
        .any(|changed| body_hash(changed).is_ok())
    {
        return Err(validation(
            "Darwin stdio acquisition accepted a malformed comparison body",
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
                .contains("archived Darwin stdio acquisition is available only for comparison")
        }) {
            return Err(validation(
                "Darwin stdio acquisition comparison reached storage or graph admission",
            ));
        }
    }
    Ok(())
}
