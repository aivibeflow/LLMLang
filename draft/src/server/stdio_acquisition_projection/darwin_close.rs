//! Compare the archived consuming Darwin File close with its entire emitted Rust function.

use super::{
    check_darwin_owner, check_darwin_system_adapter, native, owner_function, validation, Package,
    Result, Server, CONTRACT, DARWIN_CLOSE, DARWIN_CONTRACT, DARWIN_IMPORT, DARWIN_PROVIDER, ERROR,
    EXPLICIT_CLOSE, STDLIB,
};
use crate::obligations;
use llmlang_spg::{
    canonical_ast::{darwin_file_close, file_release::ARCHIVED_DARWIN_RECORD, DirectCall},
    semantic_identity::body_hash,
    CImportEffect, CImportLinkage, MACOS_AARCH64_C_ABI,
};
use quote::{format_ident, ToTokens};
use serde_json::json;
use std::collections::BTreeMap;
use syn::{parse_quote, File, ItemFn};

pub(crate) const IMPLEMENTATION: &str =
    "13dec51aab3e26273ab8b4e41cc503a6655686dd1f6591b2b5ffc4a3f8013874";
const SIGNATURE: &str = "bfe862f8c71e533d8a903cf85dabba0d7c6fc8d14bc6e542c0287f03d4c3eeed";
const ERRNO: &str = "528a48fd142f1c26ebf81358ad82aa3b6292b1a2189613c5a721fa0beb9c90a1";
const CLOSE_OBLIGATION: &str = "593e4b74552b4769e85f63014be05faab1520877ac77330aa71e469cdf5901e2";
const ERRNO_OBLIGATION: &str = "bc7c330932bdc27ad56cee31d3e295d3529f24771577cec90e28504c72920124";

/// Reproduce both archived call obligations and their original target and System pins.
fn check_edges(
    package: &Package,
    linked: &Package,
    provider: &Package,
    catalog: &native::Catalog,
    output: &native::Output,
) -> Result<[DirectCall; 2]> {
    let target = native::MACOS_AARCH64;
    let edges = output
        .calls
        .get(IMPLEMENTATION)
        .ok_or_else(|| validation("missing archived Darwin explicit close calls"))?;
    let stored: BTreeMap<_, _> = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility" && row["caller_impl_hash"] == IMPLEMENTATION
        })
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    if edges.len() != 2
        || !stored.contains_key(CLOSE_OBLIGATION)
        || !stored.contains_key(ERRNO_OBLIGATION)
        || obligations::rows(
            linked,
            &BTreeMap::from([(IMPLEMENTATION.into(), edges.clone())]),
        )? != stored
    {
        return Err(validation(
            "changed archived Darwin explicit close obligations",
        ));
    }
    for (name, implementation, signature, contract, symbol, effect) in [
        (
            "darwin_io.close",
            DARWIN_CLOSE,
            "28256ef8eefb87be436c57e7744cde3b01b76c54d8974228dbcd4c4bc2841275",
            DARWIN_CONTRACT,
            "close",
            Some(CImportEffect::CloseDescriptor),
        ),
        (
            "darwin_io.errno_location",
            ERRNO,
            "b2a5499e444501335bfd86bb925a3d260e8f1c0d4efd818eda689f5580e4c8f9",
            CONTRACT,
            "__error",
            None,
        ),
    ] {
        let binding = &catalog[name];
        let row = &provider.tables["functions"][implementation];
        let import = output
            .imports
            .get(implementation)
            .ok_or_else(|| validation(format!("missing archived Darwin close import {name}")))?;
        if binding.select(target, &provider.tables["functions"])? != (target, implementation)
            || llmlang_spg::target_scope(row).map_err(validation)? != target
            || row["function_signature_hash"] != signature
            || row["provided_contract_hash"] != contract
            || row["canonical_body"]["foreign"]
                != json!({"import_hash": DARWIN_IMPORT, "symbol": symbol})
            || binding.pin.required_contract_hash != contract
            || import.abi != MACOS_AARCH64_C_ABI
            || import.linkage != CImportLinkage::SystemLibrary
            || import.library != "System"
            || import.symbol != symbol
            || import.effect != effect
            || import.call_abi.is_some()
            || !edges.iter().any(|edge| {
                edge.callee_impl_hash == implementation
                    && edge.required_contract_hash == contract
                    && edge.binding.as_ref().is_some_and(|bound| {
                        bound.interface == binding.pin
                            && (bound.target_arch.as_str(), bound.target_os.as_str()) == target
                            && (bound.binding_arch.as_str(), bound.binding_os.as_str()) == target
                    })
            })
        {
            return Err(validation(format!(
                "changed archived Darwin explicit close provider {name}"
            )));
        }
    }
    Ok(
        [(DARWIN_CLOSE, DARWIN_CONTRACT), (ERRNO, CONTRACT)].map(|(implementation, contract)| {
            DirectCall {
                impl_hash: implementation.into(),
                required_contract_hash: contract.into(),
            }
        }),
    )
}

/// Check complete emitted ownership and the negative-only read of signed Darwin thread-local errno.
fn check_emitted(file: &File, close: &DirectCall, errno: &DirectCall) -> Result<()> {
    check_darwin_owner(file)?;
    check_darwin_system_adapter(
        file,
        &errno.impl_hash,
        "__error",
        &[],
        parse_quote!(*mut I32),
    )?;
    let symbol = native::source_symbol(IMPLEMENTATION);
    let close = native::source_symbol(&close.impl_hash);
    let errno = native::source_symbol(&errno.impl_hash);
    let owner = format_ident!("Record_{ARCHIVED_DARWIN_RECORD}");
    let error = format_ident!("Constant_{ERROR}");
    let expected: ItemFn = parse_quote! {
        pub fn #symbol(file: #owner) -> core::result::Result<(), #error> {
            let mut file = file;
            let status = (&mut file).__llmlang_resource_release(|fd| (unsafe { #close(fd) }) as AbiResult);
            if status < 0i64 {
                return Err(match unsafe { *#errno() } as i64 {
                    1i64 | 13i64 | 30i64 => #error::PermissionDenied,
                    4i64 => #error::Interrupted,
                    28i64 | 69i64 => #error::StorageFull,
                    45i64 | 78i64 | 102i64 => #error::Unsupported,
                    _ => #error::Other,
                });
            }
            Ok(())
        }
    };
    let actual = owner_function(file, &symbol)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed archived Darwin explicit close Rust: {actual}"
        )));
    }
    Ok(())
}

/// Compare the exact archived target and providers without selecting an SDK artifact.
pub(crate) fn compare(package: &Package, server: &Server) -> Result<(String, String)> {
    let owner = &server.state.snapshots[STDLIB];
    let provider = &server.state.snapshots[DARWIN_PROVIDER];
    let catalog = Server::native_catalog(owner)?;
    let target = native::MACOS_AARCH64;
    let name = EXPLICIT_CLOSE.0;
    let row = &package.tables["functions"][IMPLEMENTATION];
    if package.manifest != owner.manifest
        || package.tables != owner.tables
        || catalog[name].associated
        || catalog[name].select(target, &package.tables["functions"])? != (target, IMPLEMENTATION)
        || llmlang_spg::target_scope(row).map_err(validation)? != target
        || row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || catalog[name].pin.required_contract_hash != CONTRACT
    {
        return Err(validation("changed Darwin explicit close archive pins"));
    }
    let linked = server.validate(owner)?;
    let output = native::lower(
        "stdlib",
        &linked,
        &BTreeMap::from([(name.into(), IMPLEMENTATION.into())]),
        &server.native_catalogs(owner)?,
        &server.native_owners(owner, &linked)?,
        target,
        None,
        None,
        None,
    )?;
    let [close, errno] = check_edges(
        package,
        &linked,
        &provider.package(),
        &Server::native_catalog(provider)?,
        &output,
    )?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    check_emitted(&file, &close, &errno)?;

    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived Darwin explicit close source"))?;
    for (original, changed) in [
        ("& mut file", "& file"),
        ("close (fd)", "close (0i32)"),
        ("status < 0i64", "status <= 0i64"),
        ("* darwin_io :: errno_location ()", "status"),
        ("28i64 | 69i64", "28i64 | 122i64"),
    ] {
        let altered = source.replacen(original, changed, 1);
        if altered == source
            || darwin_file_close::project(&altered, &signature, &close, &errno).is_ok()
        {
            return Err(validation(format!(
                "Darwin explicit close accepted changed source: {original}"
            )));
        }
    }
    let named =
        darwin_file_close::project(source, &signature, &close, &errno).map_err(validation)?;
    let historical = darwin_file_close::comparison_body(&close, &errno).map_err(validation)?;
    Ok((
        body_hash(&historical).map_err(validation)?,
        body_hash(&named).map_err(validation)?,
    ))
}
