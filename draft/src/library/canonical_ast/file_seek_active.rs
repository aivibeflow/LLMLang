//! Exact Linux File seek caller with its ordinary lseek package requirement.

use super::{file_acquisition, file_seek, DirectCall, PackageCall};
use crate::{
    invalid,
    semantic_identity::interface_hash,
    structure::{receiver_type, ReceiverMode},
    FunctionSignature, Result,
};
use serde_json::{json, Value};

pub const KIND: &str = "file_seek";
const FILE_ARCHIVE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const SEEK_FROM: &str = "588c24721a1c1577df8dd71a2d227cbb0db45b07af1ed09f2e10cbd8f5f7c64a";
const IO_ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const LSEEK_ARCHIVE: &str = "56adfcfbc610b734123b587eb3fb78282a89952f48e0f524e094be86da5e8263";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const LSEEK: &str = "syscalls.lseek";
const LSEEK_SIGNATURE: &str = "(fd: U32, offset: I64, whence: U32) -> I64";

/// The exact borrowed record and retained active provider requirement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSeek {
    pub record_impl_hash: String,
    pub lseek: PackageCall,
}

/// Read the exclusive receiver of the closed File.seek prototype.
fn receiver(signature: &FunctionSignature) -> Result<&str> {
    let typed = &signature.typed;
    let Some([file, from]) = typed["parameters"].as_array().map(Vec::as_slice) else {
        return Err(invalid("File seek requires the exact File and SeekFrom parameters"));
    };
    let Some((record, ReceiverMode::Exclusive)) = receiver_type(&file["type"]) else {
        return Err(invalid("File seek requires the exact exclusive File receiver"));
    };
    if typed["safety"] != "safe" || typed.get("callable_kind").is_some()
        || typed.get("type_parameters").is_some() || file["name"] != "file" || from["name"] != "from"
        || from["type"] != json!({"constant_hash": SEEK_FROM})
        || typed["result"] != json!({"result": ["U64", {"constant_hash": IO_ERROR}]})
    {
        return Err(invalid("File seek requires its exact SeekFrom, U64 and IoError types"));
    }
    crate::check_hash(record)?;
    Ok(record)
}

fn check_lseek(call: &PackageCall) -> Result<()> {
    call.validate()?;
    if call.package_slot != "syscalls" || call.qualified_interface != LSEEK || call.required_contract_hash != CONTRACT
        || call.required_interface_hash != interface_hash(LSEEK, CONTRACT, &call.function_signature_hash)?
    {
        return Err(invalid("File seek requires the exact retained syscalls.lseek interface and contract"));
    }
    crate::resolve_function_signature(&file_acquisition::manifest(), &call.function_signature_hash, LSEEK_SIGNATURE)?;
    Ok(())
}

fn historical_call() -> DirectCall {
    DirectCall { impl_hash: LSEEK_ARCHIVE.into(), required_contract_hash: CONTRACT.into() }
}

/// Move only the receiver and call from the checked Linux archive to the active body.
fn attach(mut baseline: Value, operation: &FileSeek) -> Result<Value> {
    let body = baseline["body"].as_object_mut().ok_or_else(|| invalid("missing checked File seek body"))?;
    body.remove("file");
    body.insert("kind".into(), json!(KIND));
    body.insert("receiver".into(), json!({"parameter": 0, "mode": "exclusive",
        "record_impl_hash": operation.record_impl_hash, "descriptor_field": "fd"}));
    body.insert("seek".into(), json!({"kind": "package_call", "reference": operation.lseek}));
    Ok(baseline)
}

/// Validate the complete source using the archived Linux branch checker, with an active typed receiver and call.
pub fn project(source: &str, signature: &FunctionSignature, lseek: PackageCall, target: (&str, &str)) -> Result<Value> {
    if target != ("x86_64", "linux") {
        return Err(invalid("typed File seek comparison requires Linux x86-64"));
    }
    let record_impl_hash = receiver(signature)?.to_owned();
    check_lseek(&lseek)?;
    let operation = FileSeek { record_impl_hash, lseek };
    attach(file_seek::project(source, &historical_call())?, &operation)
}

impl FileSeek {
    /// Read the operation only after checking all receiver, branch, result and provider fields.
    pub fn from_body(ast: &Value) -> Result<Self> {
        decode(ast).map(|(operation, _)| operation)
    }

    /// Bind the decoded receiver to the exact supplied prototype.
    pub fn check_signature(&self, signature: &FunctionSignature) -> Result<()> {
        if receiver(signature)? != self.record_impl_hash {
            return Err(invalid("File seek body differs from its exclusive receiver prototype"));
        }
        check_lseek(&self.lseek)
    }
}

fn decode(ast: &Value) -> Result<(FileSeek, Value)> {
    let node = &ast["body"];
    let record_impl_hash = node["receiver"]["record_impl_hash"].as_str()
        .ok_or_else(|| invalid("missing File seek receiver revision"))?.to_owned();
    crate::check_hash(&record_impl_hash)?;
    let lseek = serde_json::from_value(node["seek"]["reference"].clone())?;
    check_lseek(&lseek)?;
    let operation = FileSeek { record_impl_hash, lseek };

    // The reverse mapping changes only the fields that differ between profiles.
    // The archive decoder rejects any changed origins, signed arms, bounds or fallback.
    let mut baseline = ast.clone();
    let body = baseline["body"].as_object_mut().ok_or_else(|| invalid("missing typed File seek body"))?;
    body.remove("receiver");
    body.insert("kind".into(), json!(file_seek::KIND));
    body.insert("file".into(), json!({"struct_impl_hash": FILE_ARCHIVE}));
    body.insert("seek".into(), json!({"kind": "direct_call", "reference": historical_call()}));
    let canonical = attach(file_seek::canonical_body(&baseline)?, &operation)?;
    if *ast != canonical {
        return Err(invalid("noncanonical typed File seek caller"));
    }
    Ok((operation, canonical))
}

/// Reconstruct the typed comparison from checked nominal pins and the immutable Linux branches.
pub(crate) fn canonical_body(ast: &Value) -> Result<Value> {
    decode(ast).map(|(_, canonical)| canonical)
}

/// Extract the retained package requirement only from a complete typed seek comparison.
pub fn requirement(ast: &Value) -> Result<Option<PackageCall>> {
    (ast["body"]["kind"] == KIND).then(|| FileSeek::from_body(ast).map(|operation| operation.lseek)).transpose()
}

/// Admit only the exact authored caller form to the callable-effects graph.
pub(crate) fn check_admission(
    manifest: &crate::Manifest,
    function: &crate::semantic_identity::SemanticFunction,
) -> Result<()> {
    if function.canonical_body["body"]["kind"] == KIND
        && (manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
            || function.provided_contract_hash != CONTRACT
            || function.named_text.is_none())
    {
        return Err(invalid("functions: File seek requires its exact named Linux x86-64 source and rule-free contract"));
    }
    Ok(())
}

/// Require the published operation's interface and retained syscall dependency.
pub(crate) fn check_archive(package: &crate::Package, implementation: &str, row: &Value) -> Result<()> {
    let operation = FileSeek::from_body(&row["canonical_body"])?;
    operation.check_signature(&package.function_signature(row)?)?;
    let imports = crate::unified_imports::from_rows(&package.tables["imports"], true)?;
    let import = crate::unified_imports::resolve_import(
        &imports, &operation.lseek.package_slot, crate::unified_imports::ImportType::NativePackage,
    )?;
    let mut bindings = package.tables["bindings"].values().filter(|binding| {
        binding["impl_hash"] == implementation
    });
    let mut edges = package.tables["verification_obligations"].values().filter(|edge| {
        edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == implementation
    });
    if import.version.is_none()
        || !bindings.next().is_some_and(|binding| {
            binding["arch"] == "x86_64" && binding["os"] == "linux"
                && binding["interface_hash"].as_str()
                    .and_then(|key| package.tables["interfaces"].get(key))
                    .is_some_and(|interface| {
                        interface["name"] == "stdlib.io.seek"
                            && interface["public_contract_hash"] == row["provided_contract_hash"]
                            && interface["function_signature_hash"] == row["function_signature_hash"]
                    })
        })
        || bindings.next().is_some()
        || !edges.next().is_some_and(|edge| {
            edge["caller_required_contract_hash"] == operation.lseek.required_contract_hash
        })
        || edges.next().is_some()
    {
        return Err(invalid("File seek archive requires the exact Linux binding, syscall import and single call obligation"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        canonical_ast::{decode_body, encode_body},
        semantic_identity::{body_hash, SemanticFunction},
        Package, WireProfile,
    };

    const ACTIVE_FILE: &str = "123cf93420a8b078daad5c5c1ef8ee9e8b12ccc231260263a8dc777552d70909";

    #[test]
    fn typed_file_seek_round_trips_and_refuses_storage() -> Result<()> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib/functions.json");
        let rows: Vec<Value> = serde_json::from_slice(&std::fs::read(path)?)?;
        let source = rows.iter().find(|row| row["implHash"] == "c729fde85a2014c8083955aa860635cf91685dfdb42578f348a30796bae0e174")
            .and_then(|row| row["canonicalBody"].as_str()).expect("archived Linux seek source");
        let historical = file_seek::project(source, &historical_call())?;
        assert_eq!(body_hash(&historical)?, "f5c873ae957c90faa9d5a3bed9842c54bde9c544bfef951a4967e0da9b599951");
        assert!(requirement(&historical)?.is_none());

        let manifest = file_acquisition::manifest();
        let mut package = Package::empty(manifest.clone()).as_unified_profile()?;
        let lseek_signature = crate::parse_function_signature(&manifest, LSEEK_SIGNATURE)?;
        let hash = package.stage_function_signature(&lseek_signature.typed)?;
        let lseek = PackageCall {
            package_slot: "syscalls".into(), qualified_interface: LSEEK.into(),
            required_interface_hash: interface_hash(LSEEK, CONTRACT, &hash)?,
            required_contract_hash: CONTRACT.into(), function_signature_hash: hash,
        };
        assert_eq!(lseek.required_interface_hash, "53da54e9690356d30fc6f8bed593cb996180adc06fc03c24a8395075bc4f8484");
        let signature = FunctionSignature { typed: json!({
            "safety": "safe",
            "parameters": [{"name": "file", "type": {"borrow": "exclusive", "type": {"struct_impl_hash": ACTIVE_FILE}}},
                            {"name": "from", "type": {"constant_hash": SEEK_FROM}}],
            "result": {"result": ["U64", {"constant_hash": IO_ERROR}]},
        }) };
        let pin = package.stage_function_signature(&signature.typed)?;
        let body = project(source, &signature, lseek.clone(), ("x86_64", "linux"))?;
        assert_eq!(decode_body(&encode_body(&body)?)?, body);
        let operation = FileSeek::from_body(&body)?;
        assert_eq!(operation.record_impl_hash, ACTIVE_FILE);
        assert_eq!(requirement(&body)?, Some(lseek.clone()));
        operation.check_signature(&signature)?;
        for field in ["origins", "operands", "result", "errno", "otherwise"] {
            assert_eq!(body["body"][field], historical["body"][field]);
        }

        let mut wrong_selector = lseek.clone();
        wrong_selector.qualified_interface = "syscalls.close".into();
        wrong_selector.required_interface_hash = interface_hash("syscalls.close", CONTRACT, &lseek.function_signature_hash)?;
        assert!(project(source, &signature, wrong_selector, ("x86_64", "linux")).is_err());
        for target in [("x86_64", "windows"), ("aarch64", "linux"), ("", "")] {
            assert!(project(source, &signature, lseek.clone(), target).is_err());
        }
        let mut wrong_signature = signature.clone();
        wrong_signature.typed["parameters"][0]["type"]["type"]["struct_impl_hash"] = json!(FILE_ARCHIVE);
        assert!(operation.check_signature(&wrong_signature).is_err());
        for (pointer, value) in [
            ("/body/receiver/mode", json!("owned")),
            ("/body/receiver/descriptor_field", json!("access")),
            ("/body/from/constant_hash", json!(IO_ERROR)),
            ("/body/error/constant_hash", json!(SEEK_FROM)),
            ("/body/seek/kind", json!("direct_call")),
            ("/body/seek/reference/function_signature_hash", json!("aa".repeat(32))),
            ("/body/origins/0/maximum", json!(i64::MAX - 1)),
            ("/body/origins/1/word", json!(2)),
            ("/body/errno/1/values/0", json!(-28)),
            ("/body/result/nonnegative", json!("return_zero")),
            ("/body/otherwise", json!("Unsupported")),
        ] {
            let mut changed = body.clone();
            *changed.pointer_mut(pointer).expect("existing comparison field") = value;
            assert!(encode_body(&changed).is_err(), "accepted changed {pointer}");
            assert!(requirement(&changed).is_err(), "exposed a call from changed {pointer}");
        }
        let mut extra = body.clone();
        extra["body"]["file"] = historical["body"]["file"].clone();
        assert!(encode_body(&extra).is_err());

        let function = SemanticFunction::new(&pin, body, CONTRACT, "x86_64", "linux")?;
        let row = function.to_row()?;
        for published in [false, true] {
            let rejected = crate::check_semantic_record(WireProfile::Unified, &manifest,
                "functions", &function.impl_hash, &row, published).unwrap_err();
            assert!(rejected.to_string().contains("File seek requires its exact named Linux x86-64 source"));
        }
        Ok(())
    }
}
