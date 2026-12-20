//! Compare each archived File read loop with its target-resolved Rust translation.

use super::{
    native, owner_function, require_edge_contract, validation, Package, Result, Server,
    AST_ENCODING_VERSION, CONTRACT, ERROR, FILE, READ, STDLIB,
};
use llmlang_spg::{
    canonical_ast::{file_read_exact, DirectCall},
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{parse_quote, ItemFn};

pub(super) const NAME: &str = "stdlib.io.read_exact";
pub(super) const IMPLEMENTATION: &str =
    "f6b04326d0dd27a4d97620f5e6db2e840b4063a1eea3e97f685f10afb3a10496";
pub(super) const DARWIN_IMPLEMENTATION: &str =
    "fbd4c5f8bbd548636e89d7ed34167f1359a4891bf123365707f12be0a2e6570f";
const READ_CONTRACT: &str = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";
const OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
const TRANSFER_ERROR: &str = "8d4877a2a761915f823c768bbc0aec04b211a6fb56f1257baec5ca1f6b39eb8f";

struct Archive {
    implementation: &'static str,
    signature: &'static str,
    reader: &'static str,
    reader_signature: &'static str,
    file: &'static str,
    target: native::Target<'static>,
}

const LINUX: Archive = Archive {
    implementation: IMPLEMENTATION,
    signature: "104a3a35517645651a349cb51651445c26a874144e984de4abf5bbc916e40113",
    reader: READ,
    reader_signature: "9e9610983589e01ffab5f14095d7a77cfc12f8c5f4c6f55c6069898ecf0d13d6",
    file: FILE,
    target: native::LINUX_X86_64,
};
const DARWIN: Archive = Archive {
    implementation: DARWIN_IMPLEMENTATION,
    signature: "171b04c12a35c96b2e9975e23e0385d472554a0d749772e0b421030f89882930",
    reader: "c17397ab528dd38776db63e32695db5c4b4f41dc87c84cad5a4bc4426b419ebe",
    reader_signature: "b696d57a64ddb02cbfaea6f2a692ce104d362893f1e03fa2bf910ec75b61ab74",
    file: "41142a7528b9ef231d508978e271a0bfb8eb2f63e6e3c4ca2d84bae0099cabfb",
    target: native::MACOS_AARCH64,
};

/// Independently encode the behavior recognized in the emitted Rust item.
fn projection(owner: &str, reader: &DirectCall) -> Value {
    json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "file_read_exact_comparison",
            "file": {"struct_impl_hash": owner},
            "transfer_error": {"struct_impl_hash": TRANSFER_ERROR},
            "read_outcome": {"constant_hash": OUTCOME},
            "io_error": {"constant_hash": ERROR},
            "reader": {"kind": "direct_call", "reference": reader},
            "initial_transferred": {"type": "u64", "value": 0},
            "length": {"intrinsic": "slice::len", "parameter": 1, "type": "u64"},
            "guard": "transferred_lt_length",
            "operands": [
                {"exclusive_file_parameter": 0},
                {"exclusive_suffix_parameter": 1, "start": "transferred", "index_type": "usize"}
            ],
            "branches": [
                {"bytes": "advance_by_count"},
                {"eof_or_empty_request": {"cause": "UnexpectedEof", "transferred": "preserve"}},
                {"interrupted": "retry_without_advance"},
                {"other_error": {"cause": "propagate", "transferred": "preserve"}}
            ],
            "normal_completion": "ok_unit"
        }
    })
}

/// Recognize the entire emitted Rust item and its distinct lowered call and length operation.
fn project_emitted(file: &syn::File, reader: &DirectCall, archive: &Archive) -> Result<Value> {
    let symbol = native::source_symbol(archive.implementation);
    let call = native::source_symbol(&reader.impl_hash);
    let file_type = format_ident!("Record_{}", archive.file);
    let transfer = format_ident!("Record_{TRANSFER_ERROR}");
    let error = format_ident!("Constant_{ERROR}");
    let outcome = format_ident!("Constant_{OUTCOME}");
    crate::stdlib_projection::require_item(&file.items, quote!(type Usize = usize;))?;
    let expected: ItemFn = parse_quote! {
        pub fn #symbol(file: &mut #file_type, dst: &mut [u8]) -> core::result::Result<(), #transfer> {
            let mut transferred = 0u64;
            let length = <[_]>::len(&(dst)[..]) as u64;
            while transferred < length {
                match #call(file, &mut dst[transferred as Usize..]) {
                    Ok(#outcome::Bytes(count)) => transferred += count,
                    Ok(#outcome::Eof | #outcome::EmptyRequest) =>
                        return Err(#transfer { cause: #error::UnexpectedEof, transferred }),
                    Err(#error::Interrupted) => continue,
                    Err(cause) => return Err(#transfer { cause, transferred }),
                }
            }
            Ok(())
        }
    };
    let actual = owner_function(file, &symbol)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived read_exact Rust: {actual}")));
    }
    Ok(projection(archive.file, reader))
}

/// Compare the Linux read loop in the resolved archived stdlib emission.
pub(super) fn compare(
    package: &Package,
    linked: &Package,
    catalog: &native::Catalog,
    output: &native::Output,
    file: &syn::File,
) -> Result<(String, String)> {
    compare_archive(package, linked, catalog, output, file, &LINUX)
}

/// Resolve and lower the exact Darwin archive to Rust for comparison without linking it.
pub(super) fn compare_darwin(package: &Package, server: &Server) -> Result<(String, String)> {
    let stdlib = &server.state.snapshots[STDLIB];
    let linked = server.validate(stdlib)?;
    let catalog = Server::native_catalog(stdlib)?;
    let output = native::lower(
        "stdlib",
        &linked,
        &BTreeMap::from([(NAME.into(), DARWIN.implementation.into())]),
        &server.native_catalogs(stdlib)?,
        &server.native_owners(stdlib, &linked)?,
        DARWIN.target,
        None,
        None,
        None,
    )?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    compare_archive(package, &linked, &catalog, &output, &file, &DARWIN)
}

/// Check the selected archive target, read edge, and both full body projections.
fn compare_archive(
    package: &Package,
    linked: &Package,
    catalog: &native::Catalog,
    output: &native::Output,
    file: &syn::File,
    archive: &Archive,
) -> Result<(String, String)> {
    let functions = &package.tables["functions"];
    let row = &functions[archive.implementation];
    let read = &functions[archive.reader];
    if catalog[NAME].select(archive.target, functions)? != (archive.target, archive.implementation)
        || llmlang_spg::target_scope(row).map_err(validation)? != archive.target
        || llmlang_spg::target_scope(read).map_err(validation)? != archive.target
        || row["function_signature_hash"] != archive.signature
        || row["provided_contract_hash"] != CONTRACT
        || read["function_signature_hash"] != archive.reader_signature
        || read["provided_contract_hash"] != READ_CONTRACT
        || catalog[NAME].pin.required_contract_hash != CONTRACT
        || catalog["stdlib.io.read"].pin.required_contract_hash != READ_CONTRACT
        || !native::collection_operation_is_intrinsic(
            native::SLICE_LEN,
            &package.manifest.language_version,
            catalog,
        )
    {
        return Err(validation("archived read_exact prototype, provider or intrinsic changed"));
    }
    require_edge_contract(
        package,
        linked,
        output,
        archive.implementation,
        archive.reader,
        &catalog["stdlib.io.read"],
        READ_CONTRACT,
        archive.target,
    )?;
    let reader = DirectCall {
        impl_hash: archive.reader.into(),
        required_contract_hash: READ_CONTRACT.into(),
    };
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived read_exact source"))?;
    for (original, change) in [
        ("transferred as Usize", "0 as Usize"),
        ("& mut dst", "& dst"),
        ("+= count", "+= 1u64"),
        ("UnexpectedEof", "InvalidInput"),
        ("Interrupted) => continue", "Interrupted) => break"),
        ("{ cause , transferred }", "{ cause , transferred: 0u64 }"),
    ] {
        let changed = source.replace(original, change);
        if changed == source || file_read_exact::project(&changed, &reader).is_ok() {
            return Err(validation(format!(
                "read_exact accepted a changed source operation: {original}"
            )));
        }
    }
    let historical = project_emitted(file, &reader, archive)?;
    let named = file_read_exact::project(source, &reader).map_err(validation)?;
    check_comparison_only(&named, archive)?;
    Ok((
        body_hash(&historical).map_err(validation)?,
        body_hash(&named).map_err(validation)?,
    ))
}

/// Verify that an exact comparison body cannot authorize storage or graph admission.
fn check_comparison_only(body: &Value, archive: &Archive) -> Result<()> {
    let mut wrong_branches = body.clone();
    wrong_branches["body"]["branches"]
        .as_array_mut()
        .expect("projected branch list")
        .swap(1, 2);
    let mut wrong_count = body.clone();
    wrong_count["body"]["initial_transferred"]["value"] = json!(1);
    let mut wrong_requirement = body.clone();
    wrong_requirement["body"]["reader"]["reference"]["required_contract_hash"] = json!(CONTRACT);
    let other = if archive.target == LINUX.target { &DARWIN } else { &LINUX };
    let mut wrong_file = body.clone();
    wrong_file["body"]["file"]["struct_impl_hash"] = json!(other.file);
    let mut wrong_reader = body.clone();
    wrong_reader["body"]["reader"]["reference"]["impl_hash"] = json!(other.reader);
    if [wrong_branches, wrong_count, wrong_requirement, wrong_file, wrong_reader]
        .iter()
        .any(|changed| body_hash(changed).is_ok())
    {
        return Err(validation("read_exact accepted a malformed comparison body"));
    }

    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let mut candidate = Package::empty(manifest).as_unified_profile().map_err(validation)?;
    let function = SemanticFunction::new(archive.signature, body.clone(), CONTRACT, archive.target.0, archive.target.1)
        .map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    let storage = llmlang_spg::unified_record_proto_json(
        &candidate.manifest, "functions", &function.impl_hash, &row,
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
            error.to_string().contains("archived read_exact is available only for comparison")
        }) {
            return Err(validation("read_exact comparison reached storage or graph admission"));
        }
    }
    Ok(())
}
