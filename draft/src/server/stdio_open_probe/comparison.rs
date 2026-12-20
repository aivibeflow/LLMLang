//! Check the complete archived Linux File-open translation before comparison.

use super::{
    emitted_open, load_dependencies, lower_archive, native, validation, File, ItemFn, Result,
    Server, ACCESS, CREATION, C_STRING, ERROR, OPEN, OPTIONS, STDLIB, SYSCALLS, SYSCALL_EDGES,
};
use crate::Package;
use llmlang_spg::{
    canonical_ast::{file_open, DirectCall},
    semantic_identity::body_hash,
};
use quote::{format_ident, quote, ToTokens};
use std::collections::BTreeMap;
use syn::parse_quote;

const NAME: &str = "stdlib.io.open";
const SIGNATURE: &str = "926b7994edaffde61e1241142b389fc7f5a394bad4c6a275fe8c42dea0d83807";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const CLOEXEC: &str = "f1d4d233ce74192f075dcc2fdc04efa025a9a4fa4d12b8903221cc8b26f51819";
const NONBLOCK: &str = "4708f06e9afdf0e5cc9a3e1e9c093855dd1bf39b9feb200213178bb73313e522";
const NOCTTY: &str = "c3e1c8f4e49e408d29f5f58f2a5882581a17b8bac2c1ee7787f5653990b3bc07";
const DIRFD: &str = "a2f8427f76986ec5a67fcf41cb0a3eaf0790d4cad5871ce8b2c8c1bd6c28f01d";
const MODE: &str = "c972c63d3449307ea6ff84f0236ede299037a7bcecb34769ea581c1518c20e6a";

/// Describe the full Rust item, including the three independently matched ABI adapters.
fn expected_open() -> ItemFn {
    let symbol = native::source_symbol(OPEN);
    let cstring = native::source_symbol(C_STRING);
    let openat = format_ident!("llmlang_syscall_openat__{}", SYSCALL_EDGES[0].1);
    let stat = format_ident!("llmlang_syscall_stat__{}", SYSCALL_EDGES[1].1);
    let fstat = format_ident!("llmlang_syscall_fstat__{}", SYSCALL_EDGES[2].1);
    let options = format_ident!("Record_{OPTIONS}");
    let access = format_ident!("Constant_{ACCESS}");
    let creation = format_ident!("Constant_{CREATION}");
    let error = format_ident!("Constant_{ERROR}");
    let file = format_ident!("Record_{FILE}");
    let cloexec = format_ident!("Constant_{CLOEXEC}");
    let nonblocking = format_ident!("Constant_{NONBLOCK}");
    let no_tty = format_ident!("Constant_{NOCTTY}");
    let current_directory = format_ident!("Constant_{DIRFD}");
    let mode = format_ident!("Constant_{MODE}");

    parse_quote! {
        pub fn #symbol(path: &[u8], options: #options) -> core::result::Result<#file, #error> {
            if options.access == #access::ReadOnly
                && (options.creation != #creation::OpenExisting || options.truncate || options.append)
            {
                return Err(#error::InvalidInput);
            }
            let native_path = match #cstring(path) {
                Ok(path) => path,
                Err(_) => return Err(#error::InvalidInput),
            };
            let access_mode = match options.access {
                #access::ReadOnly => 0i32,
                #access::WriteOnly => 1i32,
                #access::ReadWrite => 2i32,
            };
            let creation = match options.creation {
                #creation::OpenExisting => 0i32,
                #creation::OpenOrCreate => 64i32,
                #creation::CreateNew => 192i32,
            };
            let truncate = if options.truncate { 512i32 } else { 0i32 };
            let append = if options.append { 1024i32 } else { 0i32 };
            let flags = #cloexec | #nonblocking | #no_tty | access_mode | creation | truncate | append;
            let file = match #file::__llmlang_resource_acquire(options.access, unsafe {
                match ((#current_directory) as usize, &(native_path), (flags) as usize, (#mode) as usize,) {
                    (__llmlang_syscall_arg_0, __llmlang_syscall_arg_1, __llmlang_syscall_arg_2, __llmlang_syscall_arg_3,) =>
                        unsafe {
                            #openat(
                                __llmlang_syscall_arg_0,
                                core::convert::AsRef::<core::ffi::CStr>::as_ref(__llmlang_syscall_arg_1).as_ptr() as usize,
                                __llmlang_syscall_arg_2,
                                __llmlang_syscall_arg_3
                            )
                        }
                }
            }) {
                Ok(file) => file,
                Err(opened) => return Err(match opened {
                    -2i64 => #error::NotFound,
                    -17i64 if options.creation == #creation::CreateNew => #error::AlreadyExists,
                    -21i64 => #error::NotRegularFile,
                    -36i64 => #error::InvalidInput,
                    -6i64 => {
                        let mut metadata = [0u64; 18];
                        let status = unsafe {
                            match (&(native_path), (&mut metadata) as *mut _ as *mut u8 as usize,) {
                                (__llmlang_syscall_arg_0, __llmlang_syscall_arg_1,) => unsafe {
                                    #stat(
                                        core::convert::AsRef::<core::ffi::CStr>::as_ref(__llmlang_syscall_arg_0).as_ptr() as usize,
                                        __llmlang_syscall_arg_1
                                    )
                                }
                            }
                        };
                        if status == 0 && metadata[3] & 0o170000u64 != 0o100000u64 {
                            #error::NotRegularFile
                        } else {
                            #error::Other
                        }
                    },
                    -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                    -4i64 => #error::Interrupted,
                    -28i64 | -122i64 => #error::StorageFull,
                    -38i64 | -95i64 => #error::Unsupported,
                    _ => #error::Other,
                }),
            };
            let mut metadata = [0u64; 18];
            let status = unsafe {
                unsafe {
                    #fstat(((&file).__llmlang_resource_get() as u32) as usize, (&mut metadata) as *mut _ as *mut u8 as usize)
                }
            } as i64;
            if status < 0i64 {
                return Err(match status {
                    -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                    -4i64 => #error::Interrupted,
                    -28i64 | -122i64 => #error::StorageFull,
                    -38i64 | -95i64 => #error::Unsupported,
                    _ => #error::Other,
                });
            }
            if metadata[3] & 0o170000u64 != 0o100000u64 {
                return Err(#error::NotRegularFile);
            }
            Ok(file)
        }
    }
}

/// Accept only the exact Rust item reached by the archived source symbol.
fn check_emitted_open(file: &File) -> Result<()> {
    let actual = emitted_open(file, &native::source_symbol(OPEN))?;
    match_item(actual)?;
    let require = |expected| crate::stdlib_projection::require_item(&file.items, expected);
    let cloexec = format_ident!("Constant_{CLOEXEC}");
    let nonblock = format_ident!("Constant_{NONBLOCK}");
    let noctty = format_ident!("Constant_{NOCTTY}");
    let dirfd = format_ident!("Constant_{DIRFD}");
    let mode = format_ident!("Constant_{MODE}");
    require(quote!(
        type I32 = i32;
    ))?;
    require(quote!(#[allow(non_upper_case_globals)] pub const #cloexec: I32 = 524288;))?;
    require(quote!(#[allow(non_upper_case_globals)] pub const #nonblock: I32 = 2048;))?;
    require(quote!(#[allow(non_upper_case_globals)] pub const #noctty: I32 = 256;))?;
    require(quote!(#[allow(non_upper_case_globals)] pub const #dirfd: I32 = -100;))?;
    require(quote!(#[allow(non_upper_case_globals)] pub const #mode: u16 = 438;))?;
    Ok(())
}

/// Check the full item without accepting additional or reordered operations.
fn match_item(actual: &ItemFn) -> Result<()> {
    if actual.to_token_stream().to_string() != expected_open().to_token_stream().to_string() {
        return Err(validation("changed complete archived File-open Rust item"));
    }
    Ok(())
}

#[test]
fn archived_open_rust_rejects_changed_operations() -> Result<()> {
    let tokens = expected_open().to_token_stream().to_string();
    for (original, changed) in [
        ("512i32", "0i32"),
        ("& (native_path)", "& (path)"),
        ("- 17i64 if", "- 19i64 if"),
        ("status == 0 &&", "status != 0 &&"),
        ("metadata [3]", "metadata [4]"),
        ("Ok (file) }", "Err (Constant_1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7::Other) }"),
    ] {
        let mutated = tokens.replacen(original, changed, 1);
        assert_ne!(mutated, tokens, "missing emitted mutation input {original}");
        assert!(match_item(&syn::parse_str(&mutated).map_err(validation)?).is_err());
    }
    Ok(())
}

/// Pair the independently recognized whole bodies using the archived direct-call requirements.
pub(crate) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let state = crate::tests::private_state_directory();
    let mut server = Server::open(state.path())?;
    load_dependencies(&mut server)?;
    let owner = &server.state.snapshots[STDLIB];
    let provider = &server.state.snapshots[SYSCALLS];
    let row = package.tables["functions"]
        .get(OPEN)
        .ok_or_else(|| validation("missing archived File-open implementation"))?;
    if owner.manifest != package.manifest
        || owner.tables != package.tables
        || row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || Server::native_catalog(owner)?[NAME]
            .pin
            .required_contract_hash
            != CONTRACT
    {
        return Err(validation(
            "changed archived File-open package, signature or contract",
        ));
    }
    let (output, file) = lower_archive(&server)?;
    check_emitted_open(&file)?;
    check_raw_obligations(&provider.package(), &server.validate(provider)?, &output)?;
    let edges = &output.calls[OPEN];
    let mut ordered = Vec::with_capacity(4);
    for implementation in [
        C_STRING,
        SYSCALL_EDGES[0].1,
        SYSCALL_EDGES[1].1,
        SYSCALL_EDGES[2].1,
    ] {
        let mut matching = edges
            .iter()
            .filter(|edge| edge.callee_impl_hash == implementation);
        let (Some(edge), None) = (matching.next(), matching.next()) else {
            return Err(validation(
                "missing or duplicated archived File-open direct call",
            ));
        };
        ordered.push(DirectCall {
            impl_hash: implementation.into(),
            required_contract_hash: edge.required_contract_hash.clone(),
        });
    }
    let calls: [DirectCall; 4] = ordered
        .try_into()
        .map_err(|_| validation("changed archived File-open direct-call count"))?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived File-open source"))?;
    let named = file_open::project(source, &calls).map_err(validation)?;
    let emitted = file_open::comparison_body(&calls).map_err(validation)?;
    Ok(BTreeMap::from([(
        OPEN.into(),
        (
            body_hash(&emitted).map_err(validation)?,
            body_hash(&named).map_err(validation)?,
        ),
    )]))
}

/// Check the exact original raw-syscall obligations selected by the three emitted adapters.
fn check_raw_obligations(
    provider: &Package,
    linked: &Package,
    output: &native::Output,
) -> Result<()> {
    for (implementation, expected) in [
        (
            SYSCALL_EDGES[0].1,
            "f96d82e115363a14fa19c518b87178c6444fedad9c0a552266cd4c9edd618740",
        ),
        (
            SYSCALL_EDGES[1].1,
            "503cead3be10d9889a9a15adbab4a3747c0a967ec39c54b58c5a68a3ff08d979",
        ),
        (
            SYSCALL_EDGES[2].1,
            "ae2d73d5c40c185dcc55d1bdd430d6e0d3851df960351acf14ad83d28fce1760",
        ),
    ] {
        let mut matching = provider.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation
            });
        let (Some((id, row)), None) = (matching.next(), matching.next()) else {
            return Err(validation(
                "missing or duplicated archived raw-syscall obligation",
            ));
        };
        let calls = output
            .calls
            .get(implementation)
            .ok_or_else(|| validation("missing lowered raw-syscall call"))?;
        let mut lowered = calls.iter();
        let (Some(call), None) = (lowered.next(), lowered.next()) else {
            return Err(validation("missing or duplicated lowered raw-syscall call"));
        };
        let recomputed = super::obligations::rows(
            linked,
            &BTreeMap::from([(implementation.into(), calls.clone())]),
        )?;
        if id != expected
            || call.callee_impl_hash != super::RAW
            || call.required_contract_hash != CONTRACT
            || recomputed.len() != 1
            || recomputed.get(id) != Some(row)
        {
            return Err(validation("changed archived raw-syscall obligation"));
        }
    }
    Ok(())
}
