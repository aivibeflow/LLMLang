//! Compare archived macOS AArch64 File transfers against complete target-resolved Rust.

use super::{
    native, obligations, owner_function, validation, Package, Result, Server, ACCESS,
    AST_ENCODING_VERSION, CONTRACT, ERROR, STDLIB,
};
use llmlang_spg::{
    canonical_ast::{darwin_file_transfer::Mode, DirectCall},
    semantic_identity::{body_hash, SemanticFunction},
    CImportLinkage, MACOS_AARCH64_C_ABI,
};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{parse_quote, Expr, ItemFn, Stmt, Type};

const FILE: &str = "41142a7528b9ef231d508978e271a0bfb8eb2f63e6e3c4ca2d84bae0099cabfb";
const OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
const DARWIN_IO: &str = "ac4c18045c2193d6b5c91ae20c185424366a75f65809edc398011fcc0147e8a7";
const TARGET: native::Target<'static> = native::MACOS_AARCH64;

struct Foreign {
    name: &'static str,
    symbol: &'static str,
    implementation: &'static str,
    signature: &'static str,
    prototype: &'static str,
    contract: &'static str,
}

struct Archive {
    mode: Mode,
    name: &'static str,
    operation: &'static str,
    implementation: &'static str,
    signature: &'static str,
    contract: &'static str,
    transfer: Foreign,
}

const ARCHIVES: [Archive; 2] = [
    Archive {
        mode: Mode::Read,
        name: "stdlib.io.read",
        operation: "read",
        implementation: "c17397ab528dd38776db63e32695db5c4b4f41dc87c84cad5a4bc4426b419ebe",
        signature: "b696d57a64ddb02cbfaea6f2a692ce104d362893f1e03fa2bf910ec75b61ab74",
        contract: "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907",
        transfer: Foreign {
            name: "darwin_io.read",
            symbol: "read",
            implementation: "51daa8c2aa95d672aeeb9414ffc80c1ccdcea9f181c710265066085aa7cddaad",
            signature: "3d0bcfeff821116f59ea45add5bdbd91f2c94355d8f45ab9b008889bdb4cf0e5",
            prototype: r#"unsafe (fd: I32, dst: "&mut [U8]") -> I64"#,
            contract: "6f0c9513e66ad8a179e93c4c6360654c341f6d483db1f31dacfe615e42f115fc",
        },
    },
    Archive {
        mode: Mode::Write,
        name: "stdlib.io.write",
        operation: "write",
        implementation: "5ae4ba06b89d4e3c67999ed7fed94f092963c28cbba3ac0b65c6715a4c17b2b1",
        signature: "d2ab843750a133ffc94dca9e422de0a958d8e6d55a2160a249a7d678c4a55086",
        contract: CONTRACT,
        transfer: Foreign {
            name: "darwin_io.write",
            symbol: "write",
            implementation: "728a8e54a66bf27d7213843e36bf52c367ced39fc7c497084a14c13599630c47",
            signature: "373679ad66c7d9ac89062ded2cd8259a060bdb8190fd1c32582219b81615eb92",
            prototype: r#"unsafe (fd: I32, src: "&[U8]") -> I64"#,
            contract: CONTRACT,
        },
    },
];

const ERRNO: Foreign = Foreign {
    name: "darwin_io.errno_location",
    symbol: "__error",
    implementation: "528a48fd142f1c26ebf81358ad82aa3b6292b1a2189613c5a721fa0beb9c90a1",
    signature: "b2a5499e444501335bfd86bb925a3d260e8f1c0d4efd818eda689f5580e4c8f9",
    prototype: "unsafe () -> CMutPtr<I32>",
    contract: CONTRACT,
};

/// Compare both exact archived roots after separately lowering the selected Darwin closure.
pub(super) fn compare(
    package: &Package,
    server: &Server,
) -> Result<BTreeMap<String, (String, String)>> {
    let stdlib = &server.state.snapshots[STDLIB];
    let darwin = &server.state.snapshots[DARWIN_IO];
    if stdlib.manifest != package.manifest || stdlib.tables != package.tables {
        return Err(validation("expected the shipped Darwin transfer archive"));
    }
    let provider = darwin.package();
    let linked = server.validate(stdlib)?;
    let catalog = Server::native_catalog(stdlib)?;
    let imports = Server::native_catalog(darwin)?;
    let output = native::lower(
        "stdlib",
        &linked,
        &ARCHIVES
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
    if !native::collection_operation_is_intrinsic(
        native::SLICE_LEN,
        &package.manifest.language_version,
        &catalog,
    ) {
        return Err(validation(
            "archived Darwin transfer slice length is not the intrinsic",
        ));
    }
    super::acquisition::check_darwin_system_adapter(
        &file,
        ERRNO.implementation,
        ERRNO.symbol,
        &[],
        parse_quote!(*mut I32),
    )?;
    ARCHIVES
        .iter()
        .map(|entry| {
            let row = &package.tables["functions"][entry.implementation];
            if catalog[entry.name].select(TARGET, &package.tables["functions"])?
                != (TARGET, entry.implementation)
                || llmlang_spg::target_scope(row).map_err(validation)? != TARGET
                || catalog[entry.name].pin.required_contract_hash != entry.contract
                || row["function_signature_hash"] != entry.signature
                || row["provided_contract_hash"] != entry.contract
            {
                return Err(validation(format!(
                    "archived Darwin transfer binding changed: {}",
                    entry.name
                )));
            }
            let [transfer, errno] =
                check_edges(package, &linked, &provider, &imports, &output, entry)?;
            check_wrapper(&file, &entry.transfer, entry.mode)?;
            let source = row["canonical_body"]
                .as_str()
                .ok_or_else(|| validation("missing archived Darwin File transfer source"))?;
            let named = project_named(source, entry.mode, &transfer, &errno)?;
            let historical = project_emitted(&file, entry, &transfer, &errno)?;
            check_comparison_only(&named, entry)?;
            Ok((
                entry.implementation.into(),
                (
                    body_hash(&historical).map_err(validation)?,
                    body_hash(&named).map_err(validation)?,
                ),
            ))
        })
        .collect()
}

/// Pin both emitted foreign edges and reproduce the archived compatibility rows.
fn check_edges(
    package: &Package,
    linked: &Package,
    provider: &Package,
    imports: &native::Catalog,
    output: &native::Output,
    archive: &Archive,
) -> Result<[DirectCall; 2]> {
    let edges = output
        .calls
        .get(archive.implementation)
        .ok_or_else(|| validation("missing archived Darwin transfer calls"))?;
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility" && row["caller_impl_hash"] == archive.implementation
        })
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if edges.len() != 2
        || obligations::rows(
            linked,
            &BTreeMap::from([(archive.implementation.into(), edges.clone())]),
        )? != stored
    {
        return Err(validation("archived Darwin transfer obligations differ"));
    }
    for foreign in [&archive.transfer, &ERRNO] {
        let binding = &imports[foreign.name];
        let row = &provider.tables["functions"][foreign.implementation];
        let signature = provider.function_signature(row).map_err(validation)?;
        let import = output.imports.get(foreign.implementation).ok_or_else(|| {
            validation(format!("missing archived Darwin import {}", foreign.name))
        })?;
        if binding.select(TARGET, &provider.tables["functions"])?
            != (TARGET, foreign.implementation)
            || llmlang_spg::target_scope(row).map_err(validation)? != TARGET
            || row["function_signature_hash"] != foreign.signature
            || row["provided_contract_hash"] != foreign.contract
            || binding.pin.required_contract_hash != foreign.contract
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
                != foreign.prototype
            || import.symbol != foreign.symbol
            || import.library != "System"
            || import.abi != MACOS_AARCH64_C_ABI
            || import.linkage != CImportLinkage::SystemLibrary
            || !edges.iter().any(|edge| {
                edge.callee_impl_hash == foreign.implementation
                    && edge.required_contract_hash == foreign.contract
                    && edge.binding.as_ref().is_some_and(|found| {
                        found.interface == binding.pin
                            && (found.target_arch.as_str(), found.target_os.as_str()) == TARGET
                            && (found.binding_arch.as_str(), found.binding_os.as_str()) == TARGET
                    })
            })
        {
            return Err(validation(format!(
                "archived Darwin transfer provider differs: {}",
                foreign.name
            )));
        }
    }
    Ok([&archive.transfer, &ERRNO].map(|foreign| DirectCall {
        impl_hash: foreign.implementation.into(),
        required_contract_hash: foreign.contract.into(),
    }))
}

/// Check the resolved System wrapper's C prototype and pointer/length argument order.
fn check_wrapper(file: &syn::File, foreign: &Foreign, mode: Mode) -> Result<()> {
    let symbol = native::source_symbol(foreign.implementation);
    let emitted = owner_function(file, &symbol)?;
    let (prototype, tail): (Stmt, Stmt) = match mode {
        Mode::Read => (
            parse_quote!(
                type Foreign = unsafe extern "C" fn(I32, *mut u8, usize) -> i64;
            ),
            parse_quote!(unsafe { function(arg_0, arg_1.as_mut_ptr(), arg_1.len()) }),
        ),
        Mode::Write => (
            parse_quote!(
                type Foreign = unsafe extern "C" fn(I32, *const u8, usize) -> i64;
            ),
            parse_quote!(unsafe { function(arg_0, arg_1.as_ptr(), arg_1.len()) }),
        ),
    };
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
            "changed archived Darwin transfer wrapper: {body}"
        )));
    }
    Ok(())
}

/// Require the entire emitted caller and independently reconstruct its canonical behavior.
fn project_emitted(
    file: &syn::File,
    archive: &Archive,
    transfer: &DirectCall,
    errno: &DirectCall,
) -> Result<Value> {
    let symbol = native::source_symbol(archive.implementation);
    let transfer_call = native::source_symbol(&transfer.impl_hash);
    let errno_call = native::source_symbol(&errno.impl_hash);
    let file_type = format_ident!("Record_{FILE}");
    let access = format_ident!("Constant_{ACCESS}");
    let error = format_ident!("Constant_{ERROR}");
    let outcome = format_ident!("Constant_{OUTCOME}");
    let cap: Expr = parse_quote!(if count > 2147483647 {
        2147483647
    } else {
        count
    });
    let (buffer, buffer_type, result_type, empty, forbidden, slice, zero, positive): (
        _,
        Type,
        Type,
        Expr,
        _,
        Expr,
        Expr,
        Expr,
    ) = match archive.mode {
        Mode::Read => (
            format_ident!("dst"),
            parse_quote!(&mut [u8]),
            parse_quote!(#outcome),
            parse_quote!(Ok(#outcome::EmptyRequest)),
            format_ident!("WriteOnly"),
            parse_quote!(&mut dst[..#cap]),
            parse_quote!(Ok(#outcome::Eof)),
            parse_quote!(Ok(#outcome::Bytes(result as u64))),
        ),
        Mode::Write => (
            format_ident!("src"),
            parse_quote!(&[u8]),
            parse_quote!(u64),
            parse_quote!(Ok(0u64)),
            format_ident!("ReadOnly"),
            parse_quote!(&src[..#cap]),
            parse_quote!(Err(#error::WriteZero)),
            parse_quote!(Ok(result as u64)),
        ),
    };
    let expected: ItemFn = parse_quote! {
        pub fn #symbol(file: &mut #file_type, #buffer: #buffer_type) -> core::result::Result<#result_type, #error> {
            let count = <[_]>::len(&(#buffer)[..]);
            if count == 0 { return #empty; }
            if file.access == #access::#forbidden { return Err(#error::InvalidAccess); }
            let result = unsafe { #transfer_call((file).__llmlang_resource_get(), #slice) } as i64;
            if result < 0i64 {
                return Err(match unsafe { *#errno_call() } as i64 {
                    1i64 | 13i64 | 30i64 => #error::PermissionDenied,
                    4i64 => #error::Interrupted,
                    28i64 | 69i64 => #error::StorageFull,
                    45i64 | 78i64 | 102i64 => #error::Unsupported,
                    _ => #error::Other,
                });
            }
            if result == 0i64 { return #zero; }
            #positive
        }
    };
    let actual = owner_function(file, &symbol)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed archived Darwin File transfer Rust: {actual}"
        )));
    }
    let (borrow, forbidden, empty, zero, positive) = match archive.mode {
        Mode::Read => ("exclusive", "WriteOnly", "EmptyRequest", "Eof", "Bytes"),
        Mode::Write => ("shared", "ReadOnly", "OkZero", "WriteZero", "OkBytes"),
    };
    let mut body = json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "darwin_file_transfer_comparison",
            "operation": archive.operation,
            "file": {"struct_impl_hash": FILE},
            "access": {"constant_hash": ACCESS},
            "error": {"constant_hash": ERROR},
            "transfer": {"kind": "direct_call", "reference": transfer},
            "operands": [
                {"descriptor_parameter": 0, "receiver": "exclusive", "type": "i32"},
                {"buffer_parameter": 1, "borrow": borrow, "prefix": {"maximum": 2147483647, "length": "slice_len"}}
            ],
            "guards": [{"empty_request": empty}, {"invalid_access": forbidden}],
            "results": [
                {"negative": {"errno_location": {"kind": "direct_call", "reference": errno},
                              "read_type": "i32", "converted_type": "i64"}},
                {"zero": zero},
                {"positive": positive, "representation": "u64"}
            ],
            "errno": [
                {"values": [1, 13, 30], "variant": "PermissionDenied"},
                {"values": [4], "variant": "Interrupted"},
                {"values": [28, 69], "variant": "StorageFull"},
                {"values": [45, 78, 102], "variant": "Unsupported"}
            ],
            "otherwise": "Other"
        }
    });
    if matches!(archive.mode, Mode::Read) {
        body["body"]["outcome"] = json!({"constant_hash": OUTCOME});
    }
    Ok(body)
}

/// Reject changed named guards, exclusive/shared borrows, cap and errno access.
fn project_named(
    source: &str,
    mode: Mode,
    transfer: &DirectCall,
    errno: &DirectCall,
) -> Result<Value> {
    let changed_borrow = match mode {
        Mode::Read => ("& mut dst", "& dst"),
        Mode::Write => ("& src", "& mut src"),
    };
    for (original, replacement) in [
        ("count == 0", "count != 0"),
        ("2147483647", "2147483648"),
        changed_borrow,
        ("result < 0i64", "result <= 0i64"),
        ("* darwin_io :: errno_location ()", "result"),
        ("45i64 | 78i64", "45i64 | 79i64"),
    ] {
        let changed = source.replace(original, replacement);
        if changed == source || mode.project(&changed, transfer, errno).is_ok() {
            return Err(validation(format!(
                "Darwin File transfer accepted a changed operation: {original}"
            )));
        }
    }
    mode.project(source, transfer, errno).map_err(validation)
}

/// Verify canonical changes fail and an exact body cannot enter storage or a graph.
fn check_comparison_only(body: &Value, archive: &Archive) -> Result<()> {
    let mut wrong_cap = body.clone();
    wrong_cap["body"]["operands"][1]["prefix"]["maximum"] = json!(2147483648u64);
    let mut wrong_guards = body.clone();
    wrong_guards["body"]["guards"]
        .as_array_mut()
        .expect("transfer guards")
        .swap(0, 1);
    let mut wrong_errno = body.clone();
    wrong_errno["body"]["results"][0]["negative"]["errno_location"]["reference"]["impl_hash"] =
        json!(archive.transfer.implementation);
    if [wrong_cap, wrong_guards, wrong_errno]
        .iter()
        .any(|changed| body_hash(changed).is_ok())
    {
        return Err(validation(
            "Darwin File transfer accepted a malformed comparison body",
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
    let function = SemanticFunction::new(
        archive.signature,
        body.clone(),
        archive.contract,
        TARGET.0,
        TARGET.1,
    )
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
                .contains("archived Darwin File transfer is available only for comparison")
        }) {
            return Err(validation(
                "Darwin File transfer comparison reached storage or graph admission",
            ));
        }
    }
    Ok(())
}
