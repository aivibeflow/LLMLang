//! Independently reconstruct the archived macOS AArch64 File seek body.

use super::{
    check_comparison_only, native, obligations, owner_function, validation, Package, Result,
    AST_ENCODING_VERSION, CONTRACT, DARWIN_IMPLEMENTATION, ERROR, FROM, NAME,
};
use crate::{stdio_entry_projection::STDLIB, Server};
use llmlang_spg::{
    canonical_ast::{file_seek, DirectCall},
    semantic_identity::body_hash,
    CImportLinkage,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{parse_quote, ItemFn};

const SIGNATURE: &str = "c7e40e2baad7816aed9e59e6b681d3282fb4f5dc6b69a7f2fe11bba64aa25be2";
const FILE: &str = "41142a7528b9ef231d508978e271a0bfb8eb2f63e6e3c4ca2d84bae0099cabfb";
const SEEK: &str = "0b00818aa3fa7a7a3801d4bc7266d8132c92e2fc15eedf0fca458b1c9089ac08";
const ERRNO: &str = "528a48fd142f1c26ebf81358ad82aa3b6292b1a2189613c5a721fa0beb9c90a1";
const DARWIN_IO: &str = "ac4c18045c2193d6b5c91ae20c185424366a75f65809edc398011fcc0147e8a7";

/// Require the exact System declarations and reproduce both archived foreign obligations.
fn check_edges(
    package: &Package,
    linked: &Package,
    provider: &Package,
    catalog: &native::Catalog,
    output: &native::Output,
) -> Result<[DirectCall; 2]> {
    let target = native::MACOS_AARCH64;
    let edges = output.calls.get(DARWIN_IMPLEMENTATION)
        .ok_or_else(|| validation("missing archived Darwin seek calls"))?;
    let stored = package.tables["verification_obligations"].iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == DARWIN_IMPLEMENTATION)
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if edges.len() != 2
        || obligations::rows(linked, &BTreeMap::from([(DARWIN_IMPLEMENTATION.into(), edges.clone())]))? != stored
    {
        return Err(validation("archived Darwin seek obligations differ"));
    }
    for (name, pin, signature_pin, expected_signature, symbol) in [
        ("darwin_io.lseek", SEEK, "98717f6a9c82fd3186a12a332b599773911a834da59eabff04b2b2d90c6e01ae",
         "unsafe (fd: I32, offset: I64, origin: I32) -> I64", "lseek"),
        ("darwin_io.errno_location", ERRNO, "b2a5499e444501335bfd86bb925a3d260e8f1c0d4efd818eda689f5580e4c8f9",
         "unsafe () -> CMutPtr<I32>", "__error"),
    ] {
        let binding = &catalog[name];
        let row = &provider.tables["functions"][pin];
        let signature = provider.function_signature(row).map_err(validation)?;
        let import = output.imports.get(pin)
            .ok_or_else(|| validation(format!("missing archived Darwin seek import {name}")))?;
        if binding.select(target, &provider.tables["functions"])? != (target, pin)
            || llmlang_spg::target_scope(row).map_err(validation)? != target
            || row["function_signature_hash"] != signature_pin
            || row["provided_contract_hash"] != CONTRACT
            || binding.pin.required_contract_hash != CONTRACT
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != expected_signature
            || import.symbol != symbol
            || import.library != "System"
            || import.linkage != CImportLinkage::SystemLibrary
            || !edges.iter().any(|edge| {
                edge.callee_impl_hash == pin && edge.required_contract_hash == CONTRACT
                    && edge.binding.as_ref().is_some_and(|found| {
                        found.interface == binding.pin
                            && (found.target_arch.as_str(), found.target_os.as_str()) == target
                            && (found.binding_arch.as_str(), found.binding_os.as_str()) == target
                    })
            })
        {
            return Err(validation(format!("archived Darwin seek provider differs: {name}")));
        }
    }
    Ok([SEEK, ERRNO].map(|pin| DirectCall {
        impl_hash: pin.into(),
        required_contract_hash: CONTRACT.into(),
    }))
}

/// Check the whole Rust caller, including failure-only positional dereference of Darwin errno.
fn project_emitted(file: &syn::File, seek: &DirectCall, errno: &DirectCall) -> Result<Value> {
    let symbol = native::source_symbol(DARWIN_IMPLEMENTATION);
    let seek_call = native::source_symbol(&seek.impl_hash);
    let errno_call = native::source_symbol(&errno.impl_hash);
    let owner = format_ident!("Record_{FILE}");
    let from = format_ident!("Constant_{FROM}");
    let error = format_ident!("Constant_{ERROR}");
    let expected: ItemFn = parse_quote! {
        pub fn #symbol(file: &mut #owner, from: #from) -> core::result::Result<u64, #error> {
            let (offset, origin) = match from {
                #from::Start(offset) => {
                    if offset > 9223372036854775807u64 {
                        return Err(#error::InvalidInput);
                    }
                    (offset as i64, 0i32)
                },
                #from::Current(offset) => (offset, 1i32),
                #from::End(offset) => (offset, 2i32),
            };
            let position = unsafe { #seek_call((file).__llmlang_resource_get(), offset, origin) } as i64;
            if position < 0i64 {
                return Err(match unsafe { *#errno_call() } as i64 {
                    22i64 | 84i64 => #error::InvalidInput,
                    29i64 => #error::Unsupported,
                    1i64 | 13i64 | 30i64 => #error::PermissionDenied,
                    4i64 => #error::Interrupted,
                    28i64 | 69i64 => #error::StorageFull,
                    45i64 | 78i64 | 102i64 => #error::Unsupported,
                    _ => #error::Other,
                });
            }
            Ok(position as u64)
        }
    };
    let actual = owner_function(file, &symbol)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived Darwin File seek Rust: {actual}")));
    }
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "file_seek_comparison",
            "file": {"struct_impl_hash": FILE},
            "from": {"constant_hash": FROM},
            "error": {"constant_hash": ERROR},
            "seek": {"kind": "direct_call", "reference": seek},
            "origins": [
                {"from": "Start", "word": 0, "offset": "u64_to_i64", "maximum": 9223372036854775807i64,
                 "above_maximum": "InvalidInput"},
                {"from": "Current", "word": 1, "offset": "signed_identity"},
                {"from": "End", "word": 2, "offset": "signed_identity"}
            ],
            "operands": [
                {"descriptor_parameter": 0, "receiver": "exclusive", "type": "i32"},
                {"offset": "i64"},
                {"origin": "i32"}
            ],
            "result": {
                "negative": {
                    "kind": "map_errno",
                    "errno_location": {"kind": "direct_call", "reference": errno},
                    "read_type": "i32",
                    "converted_type": "i64"
                },
                "nonnegative": "convert_i64_to_u64"
            },
            "errno": [
                {"values": [22, 84], "variant": "InvalidInput"},
                {"values": [29], "variant": "Unsupported"},
                {"values": [1, 13, 30], "variant": "PermissionDenied"},
                {"values": [4], "variant": "Interrupted"},
                {"values": [28, 69], "variant": "StorageFull"},
                {"values": [45, 78, 102], "variant": "Unsupported"}
            ],
            "otherwise": "Other"
        }
    }))
}

/// Compare the declared Darwin target without selecting or linking an SDK artifact.
pub(super) fn compare(package: &Package, server: &Server) -> Result<(String, String)> {
    let target = native::MACOS_AARCH64;
    let stdlib = &server.state.snapshots[STDLIB];
    let darwin_io = &server.state.snapshots[DARWIN_IO];
    let provider = darwin_io.package();
    let linked = server.validate(stdlib)?;
    let catalog = Server::native_catalog(stdlib)?;
    let row = &package.tables["functions"][DARWIN_IMPLEMENTATION];
    if stdlib.manifest != package.manifest || stdlib.tables != package.tables
        || catalog[NAME].select(target, &package.tables["functions"])? != (target, DARWIN_IMPLEMENTATION)
        || llmlang_spg::target_scope(row).map_err(validation)? != target
        || row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || catalog[NAME].pin.required_contract_hash != CONTRACT
    {
        return Err(validation("archived Darwin seek binding or signature differs"));
    }
    let output = native::lower(
        "stdlib", &linked, &BTreeMap::from([(NAME.into(), DARWIN_IMPLEMENTATION.into())]),
        &server.native_catalogs(stdlib)?, &server.native_owners(stdlib, &linked)?,
        target, None, None, None,
    )?;
    let [seek, errno] = check_edges(package, &linked, &provider, &Server::native_catalog(darwin_io)?, &output)?;
    let source = row["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived Darwin seek source"))?;
    for (original, replacement) in [
        ("offset > 9223372036854775807u64", "offset >= 9223372036854775807u64"),
        ("(offset , 1i32)", "(offset , 2i32)"),
        ("position < 0i64", "position <= 0i64"),
        ("* darwin_io :: errno_location ()", "position"),
        ("22i64 | 84i64", "22i64 | 75i64"),
        ("Ok (position as U64)", "Ok (0u64)"),
    ] {
        let changed = source.replace(original, replacement);
        if changed == source || file_seek::project_darwin(&changed, &seek, &errno).is_ok() {
            return Err(validation(format!("Darwin File seek accepted a changed source operation: {original}")));
        }
    }
    let named = file_seek::project_darwin(source, &seek, &errno).map_err(validation)?;
    let syntax = syn::parse_file(&output.source).map_err(validation)?;
    let historical = project_emitted(&syntax, &seek, &errno)?;
    let mut wrong_errno = named.clone();
    wrong_errno["body"]["result"]["negative"]["errno_location"]["reference"]["impl_hash"] = json!(SEEK);
    if body_hash(&wrong_errno).is_ok() {
        return Err(validation("Darwin File seek accepted a substituted errno source"));
    }
    check_comparison_only(&named, SIGNATURE, target)?;
    Ok((body_hash(&historical).map_err(validation)?, body_hash(&named).map_err(validation)?))
}
