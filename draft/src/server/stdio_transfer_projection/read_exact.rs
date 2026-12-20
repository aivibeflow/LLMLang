//! Compare the archived Linux read loop with its emitted Rust translation.

use super::{
    native, owner_function, require_edge_contract, validation, Package, Result,
    AST_ENCODING_VERSION, CONTRACT, ERROR, FILE, READ,
};
use llmlang_spg::{
    canonical_ast::{file_read_exact, DirectCall},
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, ItemFn};

pub(super) const NAME: &str = "stdlib.io.read_exact";
pub(super) const IMPLEMENTATION: &str =
    "f6b04326d0dd27a4d97620f5e6db2e840b4063a1eea3e97f685f10afb3a10496";
const SIGNATURE: &str = "104a3a35517645651a349cb51651445c26a874144e984de4abf5bbc916e40113";
const READ_SIGNATURE: &str =
    "9e9610983589e01ffab5f14095d7a77cfc12f8c5f4c6f55c6069898ecf0d13d6";
const READ_CONTRACT: &str = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";
const OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
const TRANSFER_ERROR: &str = "8d4877a2a761915f823c768bbc0aec04b211a6fb56f1257baec5ca1f6b39eb8f";

/// Independently encode the behavior recognized in the emitted Rust item.
fn projection(reader: &DirectCall) -> Value {
    json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "file_read_exact_comparison",
            "file": {"struct_impl_hash": FILE},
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
fn project_emitted(file: &syn::File, reader: &DirectCall) -> Result<Value> {
    let symbol = native::source_symbol(IMPLEMENTATION);
    let call = native::source_symbol(&reader.impl_hash);
    let file_type = format_ident!("Record_{FILE}");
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
    Ok(projection(reader))
}

/// Resolve the archived read edge and compare the two independently recognized bodies.
pub(super) fn compare(
    package: &Package,
    linked: &Package,
    catalog: &native::Catalog,
    output: &native::Output,
    file: &syn::File,
) -> Result<(String, String)> {
    let functions = &package.tables["functions"];
    let row = &functions[IMPLEMENTATION];
    let read = &functions[READ];
    if row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || read["function_signature_hash"] != READ_SIGNATURE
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
        IMPLEMENTATION,
        READ,
        &catalog["stdlib.io.read"],
        READ_CONTRACT,
    )?;
    let reader = DirectCall {
        impl_hash: READ.into(),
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
    let historical = project_emitted(file, &reader)?;
    let named = file_read_exact::project(source, &reader).map_err(validation)?;
    check_comparison_only(&named)?;
    Ok((
        body_hash(&historical).map_err(validation)?,
        body_hash(&named).map_err(validation)?,
    ))
}

/// Verify that an exact comparison body cannot authorize storage or graph admission.
fn check_comparison_only(body: &Value) -> Result<()> {
    let mut wrong_branches = body.clone();
    wrong_branches["body"]["branches"]
        .as_array_mut()
        .expect("projected branch list")
        .swap(1, 2);
    let mut wrong_count = body.clone();
    wrong_count["body"]["initial_transferred"]["value"] = json!(1);
    let mut wrong_requirement = body.clone();
    wrong_requirement["body"]["reader"]["reference"]["required_contract_hash"] = json!(CONTRACT);
    if [wrong_branches, wrong_count, wrong_requirement]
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
    let function = SemanticFunction::new(SIGNATURE, body.clone(), CONTRACT, "x86_64", "linux")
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
