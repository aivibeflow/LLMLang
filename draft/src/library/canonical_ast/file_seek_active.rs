//! Exact Linux File seek caller with its ordinary lseek package requirement.

use super::{file_transfer::ErrnoArm, scoped_syscall::DescriptorUse, seek_source, PackageCall, AST_ENCODING_VERSION};
use crate::{
    invalid,
    semantic_identity::interface_hash,
    structure::{receiver_type, ReceiverMode},
    FunctionSignature, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const KIND: &str = "file_seek";
fn seek_contract() -> &'static str {
    crate::named_function_text::empty_function_contract()
}

/// The exact borrowed record and retained active provider requirement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSeek {
    pub record_impl_hash: String,
    pub descriptor_field: String,
    pub origin_type: String,
    pub error_type: String,
    pub lseek: PackageCall,
    pub cases: SeekCases,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeekCases {
    pub origins: Vec<SeekOrigin>,
    pub errno: Vec<ErrnoArm>,
    pub otherwise: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeekOrigin {
    pub from: String,
    pub word: u32,
    pub offset: Offset,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximum: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub above_maximum: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Offset {
    SignedIdentity,
    U64ToI64,
}

impl SeekCases {
    fn validate(&self) -> Result<()> {
        let mut origins = BTreeSet::new();
        if self.origins.is_empty() || !self.origins.iter().all(|arm| {
            crate::structure::identifier(&arm.from)
                && origins.insert(&arm.from)
                && match (arm.offset, arm.maximum, &arm.above_maximum) {
                    (Offset::SignedIdentity, None, None) => true,
                    (Offset::U64ToI64, Some(maximum), Some(error)) =>
                        i64::try_from(maximum).is_ok() && crate::structure::identifier(error),
                    _ => false,
                }
        }) {
            return Err(invalid("invalid or overlapping seek origin cases"));
        }
        let mut words = BTreeSet::new();
        if !crate::structure::identifier(&self.otherwise)
            || !self.errno.iter().all(|arm| {
                crate::structure::identifier(&arm.variant) && !arm.values.is_empty()
                    && arm.values.iter().all(|&word| word < 0 && words.insert(word))
            })
        {
            return Err(invalid("invalid or overlapping seek error cases"));
        }
        Ok(())
    }
}


fn nominal(value: &Value) -> Result<&str> {
    let pin = value["constant_hash"].as_str().ok_or_else(|| invalid("missing nominal type"))?;
    crate::check_hash(pin)?;
    Ok(pin)
}

pub(super) fn nominal_types(signature: &Value) -> Result<(&str, &str)> {
    Ok((nominal(&signature["parameters"][1]["type"])?,
        nominal(&signature["result"]["result"][1])?))
}

/// Read the exclusive receiver of the closed File.seek prototype.
fn receiver(typed: &Value) -> Result<&str> {
    let Some([file, from]) = typed["parameters"].as_array().map(Vec::as_slice) else {
        return Err(invalid("File seek requires the exact File and SeekFrom parameters"));
    };
    let Some((record, ReceiverMode::Exclusive)) = receiver_type(&file["type"]) else {
        return Err(invalid("File seek requires the exact exclusive File receiver"));
    };
    let (origin, error) = nominal_types(typed)?;
    if typed["safety"] != "safe" || typed.get("callable_kind").is_some()
        || typed.get("type_parameters").is_some() || file["name"] == from["name"]
        || !file["name"].as_str().is_some_and(crate::structure::identifier)
        || !from["name"].as_str().is_some_and(crate::structure::identifier)
        || from["type"] != json!({"constant_hash": origin})
        || typed["result"] != json!({"result": ["U64", {"constant_hash": error}]})
    {
        return Err(invalid("File seek requires its exact SeekFrom, U64 and IoError types"));
    }
    crate::check_hash(record)?;
    Ok(record)
}

/// Use the same typed receiver and result shape for authoring and record replay.
pub fn matches_signature(typed: &Value) -> bool {
    receiver(typed).is_ok()
}

fn check_lseek(call: &PackageCall) -> Result<()> {
    call.validate()?;
    if !DescriptorUse::SEEK.matches(call) || call.required_contract_hash != seek_contract()
        || call.required_interface_hash != interface_hash(&call.qualified_interface, seek_contract(), &call.function_signature_hash)?
    {
        return Err(invalid("File seek requires the exact retained lseek interface and contract"));
    }
    DescriptorUse::SEEK.check_detached(call)?;
    Ok(())
}

/// Construct the operation directly from the selected receiver and retained requirement.
fn body(operation: &FileSeek) -> Result<Value> {
    if !crate::structure::identifier(&operation.descriptor_field) {
        return Err(invalid("invalid seek descriptor slot"));
    }
    operation.cases.validate()?;
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "receiver": {
                "parameter": 0, "mode": "exclusive",
                "record_impl_hash": operation.record_impl_hash, "descriptor_field": operation.descriptor_field
            },
            "from": {"constant_hash": operation.origin_type},
            "error": {"constant_hash": operation.error_type},
            "seek": {"kind": "package_call", "reference": operation.lseek},
            "origins": operation.cases.origins,
            "operands": [
                {"descriptor_parameter": 0, "receiver": "exclusive", "type": "u32"},
                {"offset": "i64"},
                {"origin": "u32"}
            ],
            "result": {"negative": "map_errno", "nonnegative": "convert_i64_to_u64"},
            "errno": operation.cases.errno,
            "otherwise": operation.cases.otherwise
        }
    }))
}

/// Validate all source branches and return the typed operation.
pub fn project(
    source: &str,
    signature: &FunctionSignature,
    lseek: PackageCall,
    target: (&str, &str),
    field: &str,
) -> Result<Value> {
    project_named(source, signature, lseek, target, field).map(|(_, body)| body)
}

pub(crate) fn project_named(
    source: &str,
    signature: &FunctionSignature,
    lseek: PackageCall,
    target: (&str, &str),
    field: &str,
) -> Result<(String, Value)> {
    if target != ("x86_64", "linux") {
        return Err(invalid("typed File seek comparison requires Linux x86-64"));
    }
    let record_impl_hash = receiver(&signature.typed)?.to_owned();
    check_lseek(&lseek)?;
    let (origin, error) = nominal_types(&signature.typed)?;
    let (text, cases) = seek_source::project(source, &signature.typed, &lseek, origin, error)?;
    let operation = FileSeek {
        record_impl_hash,
        origin_type: origin.into(),
        error_type: error.into(),
        descriptor_field: field.into(),
        lseek,
        cases,
    };
    Ok((text, body(&operation)?))
}

impl FileSeek {
    /// Read the operation only after checking all receiver, branch, result and provider fields.
    pub fn from_body(ast: &Value) -> Result<Self> {
        decode(ast).map(|(operation, _)| operation)
    }

    /// Check every pattern and constructor against its actual declaration.
    pub fn check_types(&self, package: &crate::Package) -> Result<()> {
        use crate::{constant, structure::CopyPolicy};
        let variants = |hash: &str| {
            let row = package.tables["constants"].get(hash).ok_or_else(|| invalid("missing seek type"))?;
            let name = row["name"].as_str().ok_or_else(|| invalid("missing seek type name"))?;
            constant::validate_row(hash, name, &row["canonical_declaration"])?;
            let constant::Declaration::Enum { variants, copy_policy: CopyPolicy::Copyable } =
                serde_json::from_value(row["canonical_declaration"].clone())? else {
                    return Err(invalid("expected a copyable enum"));
                };
            Ok(variants)
        };
        let origins = variants(&self.origin_type)?;
        let errors = variants(&self.error_type)?;
        if origins.len() != self.cases.origins.len() || !self.cases.origins.iter().all(|branch| {
            let payload = match branch.offset {
                Offset::SignedIdentity => "I64",
                Offset::U64ToI64 => "U64",
            };
            origins.iter().any(|v| v.name == branch.from && v.payload == [payload])
        }) || !self.cases.errno.iter().map(|arm| &arm.variant)
            .chain(self.cases.origins.iter().filter_map(|arm| arm.above_maximum.as_ref()))
            .chain(std::iter::once(&self.cases.otherwise))
            .all(|variant| errors.iter().any(|v| &v.name == variant && v.payload.is_empty()))
        {
            return Err(invalid("seek patterns differ from the selected enum declarations"));
        }
        Ok(())
    }

    /// Bind the decoded receiver to the exact supplied prototype.
    pub fn check_signature(&self, signature: &FunctionSignature) -> Result<()> {
        if receiver(&signature.typed)? != self.record_impl_hash
            || nominal_types(&signature.typed)? != (self.origin_type.as_str(), self.error_type.as_str()) {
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
    let descriptor_field = node["receiver"]["descriptor_field"]
        .as_str()
        .ok_or_else(|| invalid("missing seek descriptor slot"))?
        .to_owned();
    let operation = FileSeek {
        record_impl_hash,
        descriptor_field,
        origin_type: nominal(&node["from"])?.into(),
        error_type: nominal(&node["error"])?.into(),
        lseek,
        cases: SeekCases {
            origins: serde_json::from_value(node["origins"].clone())?,
            errno: serde_json::from_value(node["errno"].clone())?,
            otherwise: node["otherwise"].as_str()
                .ok_or_else(|| invalid("missing seek error fallback"))?.into(),
        },
    };
    let canonical = body(&operation)?;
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
            || function.provided_contract_hash != seek_contract()
            || function.named_text.is_none())
    {
        return Err(invalid("functions: File seek requires its exact named Linux x86-64 source and rule-free contract"));
    }
    Ok(())
}

/// Require the published operation's interface and retained syscall dependency.
pub(crate) fn check_archive(package: &crate::Package, implementation: &str, row: &Value) -> Result<()> {
    let operation = FileSeek::from_body(&row["canonical_body"])?;
    DescriptorUse::SEEK.check_signature(package, &operation.lseek.function_signature_hash)?;
    operation.check_signature(&package.function_signature(row)?)?;
    operation.check_types(package)?;
    let owner = super::file_close::descriptor_owner(
        package,
        &operation.record_impl_hash,
        &operation.descriptor_field,
    )?;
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
                        interface["name"].as_str().is_some_and(|name|
                        crate::unified_imports::slot_prefixes_interface(owner, name).unwrap_or(false))
                            && interface["public_contract_hash"] == row["provided_contract_hash"]
                            && super::file_release::matches_prototype(package, binding, interface, row)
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
