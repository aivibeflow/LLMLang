//! Compare the complete archived File seek wrappers and their exact provider edges.

use super::{
    native, obligations, owner_function, require_edge, three_word_wrapper, validation, Package,
    Result, AST_ENCODING_VERSION, CONTRACT, ERROR, FILE, RAW,
};
use llmlang_spg::{
    canonical_ast::{file_seek, DirectCall},
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{parse_quote, ItemFn};

#[path = "seek/darwin.rs"]
mod darwin;

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod active_caller;

pub(super) const NAME: &str = "stdlib.io.seek";
pub(super) const IMPLEMENTATION: &str =
    "c729fde85a2014c8083955aa860635cf91685dfdb42578f348a30796bae0e174";
pub(super) const DARWIN_IMPLEMENTATION: &str =
    "54d97aaf4e143a48cb88a0b112a1ebffd56816801b9221da06f8386a9e067403";
const SIGNATURE: &str = "63029b466d496cf8f09bb9e719524379dddc06f58fbb789e18fa5899e365793f";
const LSEEK: &str = "56adfcfbc610b734123b587eb3fb78282a89952f48e0f524e094be86da5e8263";
const LSEEK_SIGNATURE: &str = "8e4970d1718fadac3b1a3e37e899e56a226816c1d3aa5d655853e6601ebb275a";
const FROM: &str = "588c24721a1c1577df8dd71a2d227cbb0db45b07af1ed09f2e10cbd8f5f7c64a";

/// Check the complete Rust function, including the signed offset word and the result branch.
fn project_emitted(file: &syn::File, syscall: &DirectCall) -> Result<Value> {
    let symbol = native::source_symbol(IMPLEMENTATION);
    let wrapper = three_word_wrapper(file, "lseek", LSEEK, 8)?;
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
                    (offset as i64, 0u32)
                },
                #from::Current(offset) => (offset, 1u32),
                #from::End(offset) => (offset, 2u32),
            };
            let position = unsafe { unsafe {
                #wrapper(((file).__llmlang_resource_get() as u32) as usize,
                    (offset) as usize, (origin) as usize)
            } } as i64;
            if position < 0i64 {
                return Err(match position {
                    -22i64 | -75i64 => #error::InvalidInput,
                    -29i64 => #error::Unsupported,
                    -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                    -4i64 => #error::Interrupted,
                    -28i64 | -122i64 => #error::StorageFull,
                    -38i64 | -95i64 => #error::Unsupported,
                    _ => #error::Other,
                });
            }
            Ok(position as u64)
        }
    };
    let actual = owner_function(file, &symbol)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived File seek Rust: {actual}")));
    }
    // Encode the independently recognized native behavior for BodyHash comparison.
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "file_seek_comparison",
            "file": {"struct_impl_hash": FILE},
            "from": {"constant_hash": FROM},
            "error": {"constant_hash": ERROR},
            "seek": {"kind": "direct_call", "reference": syscall},
            "origins": [
                {"from": "Start", "word": 0, "offset": "u64_to_i64", "maximum": 9223372036854775807i64,
                 "above_maximum": "InvalidInput"},
                {"from": "Current", "word": 1, "offset": "signed_identity"},
                {"from": "End", "word": 2, "offset": "signed_identity"}
            ],
            "operands": [
                {"descriptor_parameter": 0, "receiver": "exclusive", "type": "u32"},
                {"offset": "i64"},
                {"origin": "u32"}
            ],
            "result": {"negative": "map_errno", "nonnegative": "convert_i64_to_u64"},
            "errno": [
                {"values": [-22, -75], "variant": "InvalidInput"},
                {"values": [-29], "variant": "Unsupported"},
                {"values": [-1, -13, -30], "variant": "PermissionDenied"},
                {"values": [-4], "variant": "Interrupted"},
                {"values": [-28, -122], "variant": "StorageFull"},
                {"values": [-38, -95], "variant": "Unsupported"}
            ],
            "otherwise": "Other"
        }
    }))
}

/// Reproduce the wrapper's archived native call obligation to the syscall primitive.
fn check_primitive_edge(provider: &Package, linked: &Package, output: &native::Output) -> Result<()> {
    let calls = output.calls.get(LSEEK)
        .ok_or_else(|| validation("missing archived lseek primitive edge"))?;
    let stored = provider.tables["verification_obligations"].iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == LSEEK)
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if calls.len() != 1
        || !calls.iter().any(|call| call.callee_impl_hash == RAW
            && call.required_contract_hash == CONTRACT
            && call.binding.as_ref().is_some_and(|binding| binding.interface.name == "builtin.syscall"))
        || obligations::rows(linked, &BTreeMap::from([(LSEEK.into(), calls.clone())]))? != stored
    {
        return Err(validation("archived lseek primitive obligation differs"));
    }
    Ok(())
}

/// Compare the actual archived Linux function to the separately recognized named body.
pub(super) fn compare(
    package: &Package,
    linked: &Package,
    provider: &Package,
    providers: &native::Catalog,
    output: &native::Output,
    file: &syn::File,
) -> Result<(String, String)> {
    let row = &package.tables["functions"][IMPLEMENTATION];
    let lseek = &provider.tables["functions"][LSEEK];
    let signature = provider.function_signature(lseek).map_err(validation)?;
    if row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || lseek["function_signature_hash"] != LSEEK_SIGNATURE
        || lseek["provided_contract_hash"] != CONTRACT
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
            != "(fd: U32, offset: I64, whence: U32) -> AbiResult"
    {
        return Err(validation("archived File seek or lseek prototype changed"));
    }
    require_edge(package, linked, output, IMPLEMENTATION, LSEEK, &providers["syscalls.lseek"])?;
    check_primitive_edge(provider, linked, output)?;
    let syscall = DirectCall { impl_hash: LSEEK.into(), required_contract_hash: CONTRACT.into() };
    let source = row["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived File seek source"))?;
    for (original, replacement) in [
        ("offset > 9223372036854775807u64", "offset >= 9223372036854775807u64"),
        ("(offset , 1u32)", "(offset , 2u32)"),
        ("as U32 , offset , origin", "as U32 , origin , offset"),
        ("position < 0i64", "position <= 0i64"),
        ("- 29i64", "- 28i64"),
        ("Ok (position as U64)", "Ok (0u64)"),
    ] {
        let changed = source.replace(original, replacement);
        if changed == source || file_seek::project(&changed, &syscall).is_ok() {
            return Err(validation(format!("File seek accepted a changed source operation: {original}")));
        }
    }
    let named = file_seek::project(source, &syscall).map_err(validation)?;
    let historical = project_emitted(file, &syscall)?;
    check_comparison_only(&named, SIGNATURE, native::LINUX_X86_64)?;
    Ok((body_hash(&historical).map_err(validation)?, body_hash(&named).map_err(validation)?))
}

/// Lower and compare the exact archived Darwin seek without native linkage.
pub(super) fn compare_darwin(package: &Package, server: &super::Server) -> Result<(String, String)> {
    darwin::compare(package, server)
}

/// Check exact comparison admission and mutations to branch order, result and provider.
fn check_comparison_only(body: &Value, signature: &str, target: native::Target<'_>) -> Result<()> {
    let mut origins = body.clone();
    origins["body"]["origins"].as_array_mut().expect("seek origins").swap(1, 2);
    let mut wrong_result = body.clone();
    wrong_result["body"]["result"]["nonnegative"] = json!("return_zero");
    let mut wrong_provider = body.clone();
    wrong_provider["body"]["seek"]["reference"]["impl_hash"] = json!(RAW);
    if [origins, wrong_result, wrong_provider].iter().any(|changed| body_hash(changed).is_ok()) {
        return Err(validation("File seek accepted a malformed comparison body"));
    }
    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let mut candidate = Package::empty(manifest).as_unified_profile().map_err(validation)?;
    let function = SemanticFunction::new(signature, body.clone(), CONTRACT, target.0, target.1)
        .map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    let storage = llmlang_spg::unified_record_proto_json(
        &candidate.manifest, "functions", &function.impl_hash, &row,
    );
    candidate.tables.get_mut("functions").expect("unified function table")
        .insert(function.impl_hash, row);
    for result in [
        storage.map(|_| ()),
        llmlang_spg::Graph::from_named_package(&candidate, Some("stdlib")).map(|_| ()),
        llmlang_spg::Graph::from_linked_package(&candidate, Some("stdlib")).map(|_| ()),
    ] {
        if !result.is_err_and(|error| {
            error.to_string().contains("archived File seek is available only for comparison")
        }) {
            return Err(validation("File seek comparison reached storage or graph admission"));
        }
    }
    Ok(())
}

/// Exercise the emitted caller and adapter with independently scripted raw outputs.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_linux_seek_observes_origin_and_signed_result_at_o0_o3() -> Result<()> {
    use quote::quote;
    use std::{fs, process::Command};

    let work = crate::tests::private_state_directory();
    let mut server = super::Server::open(work.path())?;
    super::load_dependencies(&mut server)?;
    let stdlib = &server.state.snapshots[super::STDLIB];
    let linked = server.validate(stdlib)?;
    let output = native::lower(
        "stdlib", &linked, &BTreeMap::from([(NAME.into(), IMPLEMENTATION.into())]),
        &server.native_catalogs(stdlib)?, &server.native_owners(stdlib, &linked)?,
        native::LINUX_X86_64, None, None, None,
    )?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let symbol = native::source_symbol(IMPLEMENTATION);
    let caller = owner_function(&file, &symbol)?;
    let wrapper = three_word_wrapper(&file, "lseek", LSEEK, 8)?;
    let adapter = super::emitted(&file, wrapper)?;
    let raw = native::source_symbol(RAW);
    let owner = format_ident!("Record_{FILE}");
    let from = format_ident!("Constant_{FROM}");
    let error = format_ident!("Constant_{ERROR}");
    let driver = quote! {
        use std::sync::Mutex;
        pub struct #owner(i64);
        impl #owner {
            fn __llmlang_resource_get(&self) -> i64 { self.0 }
        }
        pub enum #from { Start(u64), Current(i64), End(i64) }
        #[derive(Debug, PartialEq, Eq)]
        pub enum #error { InvalidInput, Unsupported, PermissionDenied, Interrupted, StorageFull, Other }
        static OBSERVATIONS: Mutex<(isize, Vec<[usize; 7]>)> = Mutex::new((0, Vec::new()));
        unsafe fn #raw(number: usize, arg0: usize, arg1: usize, arg2: usize,
                       arg3: usize, arg4: usize, arg5: usize) -> isize {
            let mut observation = OBSERVATIONS.lock().unwrap();
            observation.1.push([number, arg0, arg1, arg2, arg3, arg4, arg5]);
            observation.0
        }
        #adapter
        #caller
        fn check(from: #from, raw_result: isize, result: Result<u64, #error>, words: Option<(i64, usize)>) {
            let mut file = #owner(-2);
            OBSERVATIONS.lock().unwrap().0 = raw_result;
            assert_eq!(#symbol(&mut file, from), result);
            let observed = std::mem::take(&mut OBSERVATIONS.lock().unwrap().1);
            let expected = words.map(|(offset, origin)| [8, 0xffff_fffe, offset as usize, origin, 0, 0, 0]);
            assert_eq!(observed, expected.into_iter().collect::<Vec<_>>());
            assert_eq!(file.0, -2);
        }
        fn main() {
            use #error::*;
            use #from::*;
            check(Start(0), 0, Ok(0), Some((0, 0)));
            check(Start(i64::MAX as u64), isize::MAX, Ok(i64::MAX as u64), Some((i64::MAX, 0)));
            check(Start(i64::MAX as u64 + 1), 7, Err(InvalidInput), None);
            check(Start(u64::MAX), 7, Err(InvalidInput), None);
            check(Current(i64::MIN), 9, Ok(9), Some((i64::MIN, 1)));
            check(End(-2), 4, Ok(4), Some((-2, 2)));
            for (status, cause) in [
                (-22, InvalidInput), (-75, InvalidInput), (-29, Unsupported), (-1, PermissionDenied),
                (-13, PermissionDenied), (-30, PermissionDenied), (-4, Interrupted), (-28, StorageFull),
                (-122, StorageFull), (-38, Unsupported), (-95, Unsupported), (-4095, Other),
            ] {
                check(Current(-7), status, Err(cause), Some((-7, 1)));
            }
        }
    };
    let source = work.path().join("seek_witness.rs");
    let executable = work.path().join("seek_witness");
    fs::write(&source, driver.to_string())?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let compiled = Command::new(&rustc).args(["--edition=2021", "-C", optimization])
            .arg(&source).arg("-o").arg(&executable).output()?;
        assert!(compiled.status.success(), "{optimization}: {}", String::from_utf8_lossy(&compiled.stderr));
        let observed = Command::new(&executable).output()?;
        assert!(observed.status.success(), "{optimization}: {}", String::from_utf8_lossy(&observed.stderr));
    }
    Ok(())
}
