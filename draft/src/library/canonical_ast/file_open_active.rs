//! Closed Linux open operation. Reuse the complete checked branch tree and
//! re-resolve all four calls, including the local owned C-string conversion.
use super::{file_acquisition, file_open, DirectCall, PackageCall};
use crate::{invalid, semantic_identity::interface_hash, FunctionSignature, Result};
use quote::ToTokens;
use serde_json::{json, Value};

pub const KIND: &str = "file_open";
pub const FILE: &str = "123cf93420a8b078daad5c5c1ef8ee9e8b12ccc231260263a8dc777552d70909";
pub const OPTIONS: &str = "2a72ee77f894887df7b026e17b95d70c14a0e456b1bff0b4c8f8a1b051832f5d";
pub const ACCESS: &str = "04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b";
pub const CREATION: &str = "62b29fe74322e8e1c75efe95e0a318ce30f47e23fdf1b5c3fd91433506903f5b";
pub const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
pub const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
pub const PATH: &str = "7b18c96da9b46d827de4ef40b31042a5843dae91f000d484b95583c597901c0b";
pub const PATH_CONTRACT: &str = "39cf0682270133c09d7e3c11c2317291fe299581c404d75b242bf4fb2bd560f6";
const OLD_FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
pub const ROLES: [&str; 3] = ["openat", "stat", "fstat"];

fn archived() -> [DirectCall; 4] {
    [
        (
            "b4199476d83affc7e4b6f99a177496bdb6113947095c888f1331a40bfc42bcba",
            PATH_CONTRACT,
        ),
        (
            "e72cff0645c9ff149adeb33ddc72038e3613632c52596644c76bbfc0096f4d41",
            EMPTY,
        ),
        (
            "69fbc5a1878bb32d9bd16aab579c45d7c5df6ab95a84b9100ac3cdc43f2d912e",
            EMPTY,
        ),
        (
            "507db3c4e002153baf031401628a6fa66a0e0d43c55492db6bdc7b15111ba93f",
            EMPTY,
        ),
    ]
    .map(|(pin, contract)| DirectCall {
        impl_hash: pin.into(),
        required_contract_hash: contract.into(),
    })
}

pub fn signature() -> String {
    format!(
        r#"safe (path: ByteSlice, options: {{"struct_impl_hash":"{OPTIONS}"}}) -> {{"result":[{{"struct_impl_hash":"{FILE}"}},{{"constant_hash":"{ERROR}"}}]}}"#
    )
}

fn attach(references: &[PackageCall]) -> Result<Value> {
    let mut ast = file_open::comparison_body(&archived())?;
    let body = ast["body"].as_object_mut().unwrap();
    body.remove("calls");
    body.insert("kind".into(), json!(KIND));
    body.get_mut("types").unwrap()["file"] = json!(FILE);
    body.get_mut("types").unwrap()["open_options"] = json!(OPTIONS);
    body.insert(
        "path".into(),
        json!({"kind": "direct_call", "reference": {
            "impl_hash": PATH, "required_contract_hash": PATH_CONTRACT,
        }}),
    );
    let prototypes = [
        "(dfd: I32, path: CString, flags: I32, mode: U16) -> I64",
        "(filename: CString, statbuf: MutPtr<stat>) -> I64",
        "(fd: U32, statbuf: MutPtr<stat>) -> I64",
    ];
    if references.len() != 3 {
        return Err(invalid("File open requires three syscall references"));
    }
    for ((role, prototype), call) in ROLES.into_iter().zip(prototypes).zip(references) {
        call.validate()?;
        let name = format!("syscalls.{role}");
        if call.package_slot != "syscalls"
            || call.qualified_interface != name
            || call.required_contract_hash != EMPTY
            || call.required_interface_hash
                != interface_hash(&name, EMPTY, &call.function_signature_hash)?
        {
            return Err(invalid("incorrect File open syscall requirement"));
        }
        crate::resolve_function_signature(
            &file_acquisition::manifest(),
            &call.function_signature_hash,
            prototype,
        )?;
        body.insert(
            role.into(),
            json!({"kind": "package_call", "reference": call}),
        );
    }
    Ok(ast)
}

/// A full token comparison proves both fresh arrays have no preceding
/// aliases, no intervening use and only whole exclusive call operands.
pub fn project(
    source: &str,
    prototype: &FunctionSignature,
    references: &[PackageCall],
) -> Result<Value> {
    if crate::function_signature_text(&prototype.typed)? != signature()
        || source.len() > crate::MAX_RECORD
    {
        return Err(invalid("File open requires its exact safe Linux prototype"));
    }
    let text = syn::parse_str::<syn::Block>(source)
        .map_err(|_| invalid("invalid File open source"))?
        .to_token_stream()
        .to_string();
    if !text.contains(&format!("Record_{FILE}")) || text.contains(OLD_FILE) {
        return Err(invalid("File open requires the active File declaration"));
    }
    file_open::project(
        &text.replace(&format!("Record_{FILE}"), &format!("Record_{OLD_FILE}")),
        &archived(),
    )?;
    attach(references)
}

pub fn references(ast: &Value) -> Result<Vec<PackageCall>> {
    let calls = ROLES
        .iter()
        .map(|role| serde_json::from_value(ast["body"][*role]["reference"].clone()))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if attach(&calls)? != *ast {
        return Err(invalid("changed File open branch, layout or call"));
    }
    Ok(calls)
}

pub(crate) fn canonical_body(ast: &Value) -> Result<Value> {
    references(ast)?;
    Ok(ast.clone())
}

/// Published open requires one exact export, the local conversion, three
/// retained interfaces and one compatibility obligation for each call.
pub(crate) fn check_archive(package: &crate::Package, id: &str, row: &Value) -> Result<()> {
    use crate::unified_imports::{from_rows, resolve_import, ImportType};
    let imports = from_rows(&package.tables["imports"], true)?;
    let import = resolve_import(&imports, "syscalls", ImportType::NativePackage)?;
    let mut bindings = package.tables["bindings"]
        .values()
        .filter(|binding| binding["impl_hash"] == id);
    let exact = bindings.next().is_some_and(|binding| {
        binding["arch"] == "x86_64"
            && binding["os"] == "linux"
            && binding["interface_hash"]
                .as_str()
                .and_then(|key| package.tables["interfaces"].get(key))
                .is_some_and(|api| {
                    api["name"] == "stdlib.io.open"
                        && api["function_signature_hash"] == row["function_signature_hash"]
                        && api["public_contract_hash"] == EMPTY
                })
    });
    let calls = references(&row["canonical_body"])?;
    let edges: Vec<_> = package.tables["verification_obligations"]
        .values()
        .filter(|edge| edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == id)
        .collect();
    if !exact
        || bindings.next().is_some()
        || import.version.is_none()
        || calls
            .iter()
            .any(|call| !package.tables["interfaces"].contains_key(&call.required_interface_hash))
        || !package.tables["functions"].contains_key(PATH)
        || edges.len() != 4
        || edges
            .iter()
            .filter(|edge| {
                edge["callee_impl_hash"] == PATH
                    && edge["caller_required_contract_hash"] == PATH_CONTRACT
            })
            .count()
            != 1
        || edges
            .iter()
            .filter(|edge| edge["caller_required_contract_hash"] == EMPTY)
            .count()
            != 3
    {
        return Err(invalid(
            "File open archive requires its public binding, providers and four exact calls",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        canonical_ast::{decode_body, encode_body},
        semantic_identity::{body_hash, SemanticFunction},
    };

    #[test]
    fn metadata_abi_binds_the_output_and_padding_to_the_exact_wrapper() -> Result<()> {
        let packet: Value = serde_json::from_str(include_str!(
            "../../../reports/implementation-073-075-linux-metadata-review.json"
        ))?;
        for role in ["stat", "fstat"] {
            let wrapper = &packet["wrappers"][role];
            let ast = &wrapper["ordinary"]["canonical_ast"];
            assert_eq!(decode_body(&encode_body(ast)?)?, *ast);
            assert_eq!(body_hash(ast)?, wrapper["ordinary"]["body_hash"]);
            let signature = wrapper["signature_hash"].as_str().unwrap();
            let exact = SemanticFunction::new(signature, ast.clone(), EMPTY, "x86_64", "linux")?;
            super::super::dependent_call::check_admission(&exact)?;
            for (pointer, changed) in [
                ("/body/parameters/1", json!("ScopedCString")),
                ("/body/parameters/1", json!("WriteBuffer<2>")),
                ("/body/statements/0/value/arguments/2/id", json!(0)),
                ("/body/statements/0/value/arguments/3/value", json!("144")),
                ("/body/statements/0/value/arguments/6/value", json!("1")),
                (
                    "/body/statements/0/value/signature/abi_operands/2/kind",
                    json!("word"),
                ),
            ] {
                let mut bad = ast.clone();
                *bad.pointer_mut(pointer).unwrap() = changed;
                assert!(
                    body_hash(&bad).is_err(),
                    "accepted {role} mutation at {pointer}"
                );
            }
            let changed =
                SemanticFunction::new(signature, ast.clone(), &"ab".repeat(32), "x86_64", "linux")?;
            assert!(super::super::dependent_call::check_admission(&changed).is_err());
        }
        Ok(())
    }
}
