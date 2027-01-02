use crate::{invalid, Error, Result};
use prost::Message;

mod typed;
pub use typed::{SchedulingEffectEvidence, SchedulingExclusionCheck, StagedFunctionRule};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

#[allow(clippy::enum_variant_names)]
pub(crate) mod wire {
    include!(concat!(env!("OUT_DIR"), "/llmlang.spg.storage.v7.rs"));
}

pub(crate) const SCHEDULING_EFFECTS_RULE: &str = "scheduling_effects";
pub(crate) const SCHEDULING_EFFECTS_PROFILE_REQUIRED: &str =
    "scheduling effects require an adopting repository profile";

fn has_scheduling_rule(kind: Option<&str>, predicate: Option<&Value>) -> bool {
    kind == Some(SCHEDULING_EFFECTS_RULE)
        || predicate.is_some_and(|value| value.get(SCHEDULING_EFFECTS_RULE).is_some())
}

fn check_current_contract_rule(row: &Value, unified: bool) -> Result<()> {
    if unified { return validate_staged_scheduling_rule(row); }
    if has_scheduling_rule(row["kind"].as_str(), row.get("predicate")) {
        return Err(invalid(SCHEDULING_EFFECTS_PROFILE_REQUIRED));
    }
    Ok(())
}

pub(crate) fn validate_staged_scheduling_rule(row: &Value) -> Result<()> {
    let kind = row["kind"].as_str();
    let predicate = row.get("predicate");
    if !has_scheduling_rule(kind, predicate) {
        return Ok(());
    }
    if kind != Some(SCHEDULING_EFFECTS_RULE) {
        return Err(invalid("scheduling effect predicate requires the scheduling_effects rule kind"));
    }
    if row.get("error_label").is_some() || row.get("check_boundary").is_some() {
        return Err(invalid("scheduling effects do not accept an error label or check boundary"));
    }
    let fields = predicate.and_then(Value::as_object)
        .filter(|fields| fields.len() == 1 && fields.contains_key(SCHEDULING_EFFECTS_RULE))
        .ok_or_else(|| invalid("scheduling_effects requires one canonical scheduling effect predicate"))?;
    wire::SchedulingEffectBound::read(fields.get(SCHEDULING_EFFECTS_RULE))?;
    Ok(())
}

// This codec is separate from V17's ImportRecord. The unified profile wires
// it into its own IMPORTS dump (plan item 025); a historical profile never
// decodes a unified row with it, and no reader converts between the two
// record shapes (rules R-3 and R-5).
pub fn encode_unified_import(row: &crate::unified_imports::Import) -> Result<Vec<u8>> {
    crate::unified_imports::validate_imports(std::slice::from_ref(row), false)?;
    Ok(wire::UnifiedImportRecord {
        library: Some(row.library.clone()),
        import_type: Some(row.kind.as_str().into()),
        version: row.version.clone(),
    }.encode_to_vec())
}

pub fn decode_unified_import(raw: &[u8]) -> Result<crate::unified_imports::Import> {
    let record = wire::UnifiedImportRecord::decode(raw).map_err(Error::Protobuf)?;
    let row = crate::unified_imports::Import {
        library: record.library.ok_or_else(|| invalid("missing import library"))?,
        kind: crate::unified_imports::ImportType::parse(
            &record.import_type.ok_or_else(|| invalid("missing import type"))?
        )?,
        version: record.version,
    };
    if encode_unified_import(&row)? != raw {
        return Err(invalid("noncanonical unified import Protobuf record"));
    }
    Ok(row)
}

/// Encode one unified IMPORTS logical row. The logical row is the canonical
/// `Import` JSON (`library`, `type`, optional `version`) keyed by the
/// `(library, type)` storage key, the same form the `unified_imports`
/// helpers produce. Unknown or excluded columns (`importHash`, ABI,
/// calling convention, provider) fail the strict serde deserialization.
pub(crate) fn encode_unified_import_row(key: &str, row: &Value) -> Result<Vec<u8>> {
    let import = crate::unified_imports::Import::from_row(key, row)?;
    encode_unified_import(&import)
}

/// Decode one unified IMPORTS record into its storage key and canonical
/// logical row. The codec rejects missing required fields, unknown type
/// spellings, unknown Protobuf fields and noncanonical bytes.
pub(crate) fn decode_unified_import_row(raw: &[u8]) -> Result<(String, Value)> {
    let import = decode_unified_import(raw)?;
    let key = import.key();
    Ok((key, serde_json::to_value(&import)?))
}

// U-FN-1. Store a single versioned Protobuf tree for each validated body.
// The semantic encoder determines BodyHash independently of wire encoding.
fn wire_ast(ast: &Value) -> Result<wire::SemanticAst> {
    use crate::storage::to_wire;
    use wire::semantic_ast::Implementation;
    let implementation = match ast.get("foreign") {
        Some(declaration) => Implementation::Foreign(to_wire(declaration)?),
        None => Implementation::Body(to_wire(&ast["body"])?),
    };
    Ok(wire::SemanticAst {
        encoding_version: Some(crate::canonical_ast::AST_ENCODING_VERSION),
        implementation: Some(implementation),
    })
}

fn logical_ast(ast: wire::SemanticAst) -> Result<Value> {
    use crate::storage::from_wire;
    use wire::semantic_ast::Implementation;
    let version = ast.encoding_version.ok_or_else(|| invalid("functions: missing AST version"))?;
    crate::canonical_ast::check_encoding_version(version)?;
    let (arm, contents) = match ast.implementation {
        Some(Implementation::Body(value)) => ("body", value),
        Some(Implementation::Foreign(value)) => ("foreign", value),
        None => return Err(invalid("functions: missing AST implementation")),
    };
    Ok(json!({"encoding_version": version, (arm): from_wire(contents)?}))
}

fn wire_package_reference(reference: crate::canonical_ast::PackageCall) -> wire::FunctionPackageReference {
    wire::FunctionPackageReference {
        package_slot: reference.package_slot,
        qualified_interface: reference.qualified_interface,
        required_interface_hash: reference.required_interface_hash,
        required_contract_hash: reference.required_contract_hash,
        function_signature_hash: reference.function_signature_hash,
    }
}

fn logical_package_reference(reference: wire::FunctionPackageReference) -> crate::canonical_ast::PackageCall {
    crate::canonical_ast::PackageCall {
        package_slot: reference.package_slot,
        qualified_interface: reference.qualified_interface,
        required_interface_hash: reference.required_interface_hash,
        required_contract_hash: reference.required_contract_hash,
        function_signature_hash: reference.function_signature_hash,
    }
}

fn wire_scalar_reference(reference: crate::named_function_text::ScalarReference) -> Result<wire::NamedScalarReference> {
    use crate::named_function_text::ScalarReference;
    use wire::named_scalar_reference::Reference;
    let direct = |reference: crate::canonical_ast::DirectCall| Reference::Direct(wire::NamedScalarDirectReference {
        impl_hash: reference.impl_hash, required_contract_hash: reference.required_contract_hash,
    });
    let tag = |ty: &Value| ty.as_str().map(str::to_owned)
        .ok_or_else(|| invalid("functions: expected a named reference type"));
    let tags = |parameters: Value, result: Value| -> Result<_> {
        let parameters = parameters.as_array().ok_or_else(|| invalid("functions: missing reference parameters"))?;
        Ok((parameters.iter().map(tag).collect::<Result<Vec<_>>>()?, tag(&result)?))
    };
    let (reference, (parameters, result)) = match reference {
        ScalarReference::Constant { reference, ty } => {
            reference.validate(ty)?;
            (Reference::ConstantHash(reference.constant_hash), (Vec::new(), tag(&serde_json::to_value(ty)?)?))
        }
        ScalarReference::NominalDirect { reference, parameters, result } =>
            (direct(reference), (parameters, result)),
        ScalarReference::Direct { reference, signature } =>
            (direct(reference), tags(serde_json::to_value(signature.parameters)?, serde_json::to_value(signature.result)?)?),
        ScalarReference::LayoutSize { declaration_hash, reference } => {
            reference.validate()?;
            crate::check_hash(&declaration_hash)?;
            return Ok(wire::NamedScalarReference {
                reference: Some(Reference::LayoutSize(wire::NamedLayoutSizeReference {
                    declaration_hash, type_hash: reference.type_hash,
                })),
                parameters: Vec::new(), result: None,
            });
        }
        ScalarReference::FloatPackage { reference, signature } =>
            (Reference::Package(wire_package_reference(reference)),
             tags(serde_json::to_value(signature.parameters)?, serde_json::to_value(signature.result)?)?),
        ScalarReference::FloatDirect { reference, signature } =>
            (direct(reference), tags(serde_json::to_value(signature.parameters)?, serde_json::to_value(signature.result)?)?),
        ScalarReference::RecordDirect { reference, signature } =>
            (direct(reference), tags(serde_json::to_value(signature.parameters)?, serde_json::to_value(signature.result)?)?),
        ScalarReference::RecordPackage { reference, signature } =>
            (Reference::Package(wire_package_reference(reference)),
             tags(serde_json::to_value(signature.parameters)?, serde_json::to_value(signature.result)?)?),
        ScalarReference::Package { reference, signature } =>
            (Reference::Package(wire_package_reference(reference)),
             tags(serde_json::to_value(signature.parameters)?, serde_json::to_value(signature.result)?)?),
    };
    Ok(wire::NamedScalarReference { reference: Some(reference), parameters, result: Some(result) })
}

fn logical_scalar_reference(record: wire::NamedScalarReference, typed_text: bool) -> Result<crate::named_function_text::ScalarReference> {
    use crate::{canonical_ast::{DirectCall, RecordCallSignature, ScalarCallSignature}, named_function_text::ScalarReference};
    use wire::named_scalar_reference::Reference;
    if let Some(Reference::LayoutSize(reference)) = &record.reference {
        if !record.parameters.is_empty() || record.result.is_some() {
            return Err(invalid("functions: layout size reference cannot carry a call signature"));
        }
        return Ok(ScalarReference::LayoutSize {
            declaration_hash: reference.declaration_hash.clone(),
            reference: crate::canonical_ast::ExactLayoutQuery {
                kind: crate::canonical_ast::LayoutQueryKind::Size, type_hash: reference.type_hash.clone(),
            },
        });
    }
    let result = record.result.ok_or_else(|| invalid("functions: missing named reference result"))?;
    if let Some(Reference::ConstantHash(constant_hash)) = record.reference {
        if !record.parameters.is_empty() {
            return Err(invalid("functions: scalar constant cannot have parameters"));
        }
        let reference = crate::canonical_ast::ScalarConstant { constant_hash };
        let ty = serde_json::from_value(Value::String(result))?;
        reference.validate(ty)?;
        return Ok(ScalarReference::Constant { reference, ty });
    }
    // Nominal tags select the wire representation. The named reader checks
    // the full prototype and the exact call against the projected body.
    if result == "CStringResult" || record.parameters.iter().any(|ty| ty.starts_with("Constant_")) {
        let Some(Reference::Direct(reference)) = record.reference else {
            return Err(invalid("nominal calls require an exact local reference"));
        };
        return Ok(ScalarReference::NominalDirect {
            reference: DirectCall { impl_hash: reference.impl_hash, required_contract_hash: reference.required_contract_hash },
            parameters: record.parameters, result,
        });
    }
    if record.parameters.iter().chain([&result]).any(|ty| matches!(ty.as_str(), "f16" | "f32" | "f64" | "f80" | "f8e4m3fn" | "f8e5m2")) {
        let tag = |tag| -> Result<_> { Ok(serde_json::from_value(Value::String(tag))?) };
        let signature = crate::canonical_ast::FloatCallSignature {
            parameters: record.parameters.into_iter().map(tag).collect::<Result<Vec<_>>>()?,
            result: tag(result)?,
        };
        return match record.reference {
            Some(Reference::Direct(reference)) => Ok(ScalarReference::FloatDirect {
                reference: DirectCall { impl_hash: reference.impl_hash, required_contract_hash: reference.required_contract_hash },
                signature,
            }),
            Some(Reference::Package(reference)) => Ok(ScalarReference::FloatPackage {
                reference: logical_package_reference(reference), signature,
            }),
            _ => Err(invalid("functions: missing floating reference")),
        };
    }
    // The wire shares one reference shape for scalar and typed calls.
    // Decode its exact tags once. A generic call must carry a complete
    // abstract declaration, including every ordered binder and fixed slot.
    let typed = typed_text || result.contains("Record_")
        || record.parameters.iter().any(|ty| ty.contains("Record_") || ty == "Sequence<U8>");
    let tag = crate::named_function_text::record_sum::calls::wire_type;
    let signature = RecordCallSignature {
        parameters: record.parameters.into_iter().map(tag).collect::<Result<Vec<_>>>()?,
        result: tag(result)?,
    };
    if typed || crate::named_function_text::sum_call::arity(&signature).is_ok() {
        return match record.reference {
            Some(Reference::Direct(reference)) => Ok(ScalarReference::RecordDirect {
                reference: DirectCall { impl_hash: reference.impl_hash, required_contract_hash: reference.required_contract_hash },
                signature,
            }),
            Some(Reference::Package(reference)) => Ok(ScalarReference::RecordPackage {
                reference: logical_package_reference(reference), signature,
            }),
            _ => Err(invalid("functions: missing record reference")),
        };
    }
    let scalar = |ty| match ty {
        crate::canonical_ast::BodyType::Scalar(kind) => Ok(kind),
        _ => Err(invalid("functions: expected a scalar reference type")),
    };
    let signature = ScalarCallSignature {
        parameters: signature.parameters.into_iter().map(scalar).collect::<Result<Vec<_>>>()?,
        result: scalar(signature.result)?,
    };
    match record.reference {
        Some(Reference::Direct(reference)) => Ok(ScalarReference::Direct {
            reference: DirectCall { impl_hash: reference.impl_hash, required_contract_hash: reference.required_contract_hash },
            signature,
        }),
        Some(Reference::Package(reference)) => Ok(ScalarReference::Package {
            reference: logical_package_reference(reference), signature,
        }),
        Some(Reference::LayoutSize(_) | Reference::ConstantHash(_)) =>
            Err(invalid("functions: expected a scalar call reference")),
        None => Err(invalid("functions: missing scalar reference")),
    }
}

pub(crate) fn encode_unified_function_row(key: &str, row: &Value) -> Result<Vec<u8>> {
    encode_function_in(key, row, None)
}

// A scoped decode needs the same independently resolved selection on
// re-encoding. It never infers scope from a serialized pin or target.
pub(crate) fn encode_function_in(
    key: &str, row: &Value, selected: Option<&crate::hosted_vector::ResolvedDispatcher>,
) -> Result<Vec<u8>> {
    let function = crate::semantic_identity::SemanticFunction::parse_row(key, row)?;
    match selected {
        Some(scope) => scope.check_record(&function)?,
        None => function.validate()?,
    }
    let (canonical_body, canonical_text) = match function.named_text {
        Some(text) => (None, Some(wire::CanonicalFunctionText {
            version: Some(text.version),
            text: Some(text.text),
            primitive_reference: text.primitive_reference,
            adapter_reference: text.adapter_reference.map(wire_package_reference),
            vector_clone_trap: text.vector_clone_trap.map(wire_package_reference),
            package_references: text.package_references.into_iter().map(wire_package_reference).collect(),
            record_field_type: text.record_field_type.map(|field| -> Result<_> {
                let result = serde_json::to_value(field.result)?;
                Ok(wire::NamedRecordFieldType {
                    type_hash: field.type_hash,
                    result: result.as_str().ok_or_else(|| invalid("functions: missing field result tag"))?.into(),
                })
            }).transpose()?,
            record_constructor_type_hash: text.record_constructor_type_hash,
            scalar_signature: text.scalar_signature,
            scalar_references: text.scalar_references.into_iter().map(wire_scalar_reference).collect::<Result<Vec<_>>>()?,
        })),
        None => (Some(wire_ast(&function.canonical_body)?), None),
    };
    Ok(wire::SemanticFunctionRecord {
        impl_hash: Some(function.impl_hash),
        function_signature_hash: Some(function.function_signature_hash),
        canonical_body,
        canonical_text,
        body_hash: Some(function.body_hash),
        provided_contract_hash: Some(function.provided_contract_hash),
        arch: Some(function.arch),
        os: Some(function.os),
    }.encode_to_vec())
}

/// Decode one unified FUNCTIONS record into its storage key and canonical
/// logical row. The codec rejects missing columns, unknown Protobuf fields
/// and noncanonical bytes. Re-encoding rechecks the logical AST, BodyHash
/// and ImplHash (U-FN-2, U-FN-3), including foreign declarations (U-FN-10).
pub(crate) fn decode_unified_function_row(raw: &[u8]) -> Result<(String, Value)> {
    decode_function_in(raw, None)
}

pub(crate) fn decode_function_in(
    raw: &[u8], selected: Option<&crate::hosted_vector::ResolvedDispatcher>,
) -> Result<(String, Value)> {
    decode_function_with_signatures(raw, selected, crate::canonical_ast::ordinary_run_frame::Acquisition::Unresolved)
}

pub(crate) fn decode_function_with_signatures(
    raw: &[u8], selected: Option<&crate::hosted_vector::ResolvedDispatcher>,
    acquisition: crate::canonical_ast::ordinary_run_frame::Acquisition<'_>,
) -> Result<(String, Value)> {
    decode_function_with_lookup(raw, selected, acquisition, || Ok(None))
}

pub(super) fn decode_function_with_lookup(
    raw: &[u8], selected: Option<&crate::hosted_vector::ResolvedDispatcher>,
    acquisition: crate::canonical_ast::ordinary_run_frame::Acquisition<'_>,
    lookup: impl FnOnce() -> Result<Option<crate::Rows>>,
) -> Result<(String, Value)> {
    if selected.is_some() && raw.len() > crate::MAX_RECORD {
        return Err(invalid("oversized scoped function record"));
    }
    let record = wire::SemanticFunctionRecord::decode(raw).map_err(Error::Protobuf)?;
    let provided_contract_hash = record.provided_contract_hash
        .ok_or_else(|| invalid("functions: missing provided_contract_hash"))?;
    let body_hash = record.body_hash.ok_or_else(|| invalid("functions: missing body_hash"))?;
    let (canonical_body, named_text) = match (record.canonical_body, record.canonical_text) {
        (Some(ast), None) if selected.is_none() => (logical_ast(ast)?, None),
        (None, Some(text)) => {
            let typed_text = text.scalar_signature.as_deref().is_some_and(|signature| {
                signature.ends_with(") -> Text")
                    || (!text.scalar_references.is_empty()
                        && (signature.contains("Record_") || signature.contains("struct_impl_hash"))
                        && crate::signature::decode_signature(signature).is_ok_and(|sig|
                            crate::named_function_text::record_sum::candidate(
                                &sig, text.text.as_deref().unwrap_or_default())))
                    || crate::canonical_ast::owned_text::Form::of_prototype(signature).is_some()
                    || crate::canonical_ast::c_string::prototype(signature).is_some()
                    || (matches!(signature, crate::canonical_ast::ordinary_launcher::SIGNATURE
                        | crate::canonical_ast::ordinary_run_frame::SIGNATURE
                        | crate::canonical_ast::ordinary_project_helper::SIGNATURE)
                        && !text.package_references.is_empty())
            });
            let text = crate::named_function_text::NamedFunctionText {
                version: text.version.ok_or_else(|| invalid("functions: missing text version"))?,
                text: text.text.ok_or_else(|| invalid("functions: missing named text"))?,
                primitive_reference: text.primitive_reference,
                adapter_reference: text.adapter_reference.map(logical_package_reference),
                vector_clone_trap: text.vector_clone_trap.map(logical_package_reference),
                package_references: text.package_references.into_iter().map(logical_package_reference).collect(),
                record_field_type: text.record_field_type.map(|field| -> Result<_> {
                    Ok(crate::named_function_text::RecordFieldType {
                        type_hash: field.type_hash,
                        result: serde_json::from_value(Value::String(field.result))?,
                    })
                }).transpose()?,
                record_constructor_type_hash: text.record_constructor_type_hash,
                scalar_signature: text.scalar_signature,
                scalar_references: text.scalar_references.into_iter().map(|reference| logical_scalar_reference(reference, typed_text)).collect::<Result<Vec<_>>>()?,
            };
            let body = match selected {
                Some(scope) => scope.replay(&text)?,
                None => {
                    use crate::canonical_ast::ordinary_run_frame::Acquisition;
                    let rows = if text.package_references.is_empty() { None } else { lookup()? };
                    let source = rows.as_ref().map_or(acquisition, Acquisition::Signatures);
                    text.project_resolved(&provided_contract_hash, &body_hash, source)?
                }
            };
            (body, Some(text))
        }
        _ => return Err(invalid("functions: expected exactly one body encoding")),
    };
    let function = crate::semantic_identity::SemanticFunction {
        impl_hash: record.impl_hash.ok_or_else(|| invalid("functions: missing impl_hash"))?,
        function_signature_hash: record.function_signature_hash
            .ok_or_else(|| invalid("functions: missing function_signature_hash"))?,
        canonical_body,
        named_text,
        body_hash,
        provided_contract_hash,
        arch: record.arch.ok_or_else(|| invalid("functions: missing arch"))?,
        os: record.os.ok_or_else(|| invalid("functions: missing os"))?,
    };
    let row = serde_json::to_value(&function)?;
    if encode_function_in(&function.impl_hash, &row, selected)? != raw {
        return Err(invalid("noncanonical unified function Protobuf record"));
    }
    Ok((function.impl_hash, row))
}

/// Preserve every named-text input alongside the derived semantic AST.
pub(crate) fn unified_function_proto_json(row: &Value) -> Result<Value> {
    let function: crate::semantic_identity::SemanticFunction = serde_json::from_value(row.clone())
        .map_err(|error| invalid(format!("functions: {error}")))?;
    let mut output = json!({
        "implHash": function.impl_hash,
        "functionSignatureHash": function.function_signature_hash,
        "canonicalBody": function.canonical_body,
        "bodyHash": function.body_hash,
        "providedContractHash": function.provided_contract_hash,
        "arch": function.arch,
        "os": function.os,
    });
    if let Some(text) = function.named_text {
        output["semanticBody"] = output["canonicalBody"].take();
        output["canonicalBody"] = json!(text.text);
        output["canonicalTextVersion"] = json!(text.version);
        if let Some(reference) = text.vector_clone_trap {
            output["vectorCloneTrap"] = json!(reference);
        }
        if !text.package_references.is_empty() {
            output["packageReferences"] = json!(text.package_references);
        }
        if let Some(signature) = text.scalar_signature {
            output["scalarSignature"] = json!(signature);
        }
        if !text.scalar_references.is_empty() {
            output["scalarReferences"] = json!(text.scalar_references);
        }
        if let Some(field) = text.record_field_type {
            output["recordFieldType"] = json!(field);
        }
        if let Some(hash) = text.record_constructor_type_hash {
            output["recordConstructorTypeHash"] = json!(hash);
        }
        if let Some(reference) = text.adapter_reference {
            output["adapterReference"] = json!(reference);
        }
        if let Some(reference) = text.primitive_reference {
            output["primitiveReference"] = json!(reference);
        }
    }
    Ok(output)
}

/// The logical VERSIONS row carries the version hash and the complete
/// selection. Historical labels and binding hashes are excluded (U-VER-1).
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedVersionRow {
    pub(crate) version_hash: String,
    pub(crate) selected_manifest: Value,
}

/// Validate the carried selected-manifest document and return the parsed
/// manifest with the exact canonical projection bytes (U-VER-3): the document
/// parses under the strict SelectedManifest schema and equals its own
/// canonical projection, and the bytes are its canonical JSON encoding.
pub(crate) fn parse_unified_selected_manifest(
    document: &Value,
) -> Result<(crate::selected_manifest::SelectedManifest, Vec<u8>)> {
    crate::record_checks::measure("parse selected manifest", || parse_projection(document))
}

fn parse_projection(document: &Value) -> Result<(crate::selected_manifest::SelectedManifest, Vec<u8>)> {
    let manifest: crate::selected_manifest::SelectedManifest =
        serde_json::from_value(document.clone())
            .map_err(|error| invalid(format!("versions: {error}")))?;
    if manifest.projection()? != *document {
        return Err(invalid("versions: noncanonical selected manifest projection"));
    }
    let mut bytes = Vec::new();
    canonical_json(document, &mut bytes)?;
    Ok((manifest, bytes))
}

pub(crate) fn encode_unified_version_row(key: &str, row: &Value) -> Result<Vec<u8>> {
    let row: SelectedVersionRow = serde_json::from_value(row.clone())
        .map_err(|error| invalid(format!("versions: {error}")))?;
    if row.version_hash != key {
        return Err(invalid("versions: row key does not match primary key columns"));
    }
    let (_, bytes) = parse_unified_selected_manifest(&row.selected_manifest)?;
    if crate::selected_manifest::version_hash_bytes(&bytes) != row.version_hash {
        return Err(invalid("versions: row version hash does not match the carried manifest"));
    }
    Ok(wire::SelectedVersionRecord {
        version_hash: Some(row.version_hash),
        selected_manifest: Some(wire::SelectedManifestRecord::read(Some(&row.selected_manifest))?),
    }.encode_to_vec())
}

/// Reconstruct the logical projection. Encoding it again checks the schema,
/// canonical ordering, VersionHash and byte-exact Protobuf form (U-VER-2..3).
pub(crate) fn decode_unified_version_row(raw: &[u8]) -> Result<(String, Value)> {
    let record = wire::SelectedVersionRecord::decode(raw).map_err(Error::Protobuf)?;
    let version_hash = record.version_hash
        .ok_or_else(|| invalid("versions: missing version_hash"))?;
    let document = record.selected_manifest.logical()?
        .ok_or_else(|| invalid("versions: missing selected_manifest"))?;
    let row = json!({"version_hash": version_hash, "selected_manifest": document});
    if encode_unified_version_row(&version_hash, &row)? != raw {
        return Err(invalid("noncanonical unified version Protobuf record"));
    }
    Ok((version_hash, row))
}

/// Inspector view of a unified VERSIONS row. Expose the logical selection.
pub(crate) fn unified_version_proto_json(row: &Value) -> Result<Value> {
    let row: SelectedVersionRow = serde_json::from_value(row.clone())
        .map_err(|error| invalid(format!("versions: {error}")))?;
    Ok(json!({
        "versionHash": row.version_hash,
        "selectedManifest": row.selected_manifest,
    }))
}

/// The three logical columns of a static declaration. The Protobuf owner
/// transports key metadata so the dump alone can reconstruct its index.
/// Admission additionally checks it against the supplied package identity.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaticVariableRow {
    pub(crate) name: String,
    pub(crate) struct_impl_hash: String,
    pub(crate) canonical_initializer: String,
}

/// Validate one unified STATIC_VARIABLES logical row: the strict three-column
/// parse, the primary key, structure pin, the ASCII identifier name and
/// the nonempty ASCII initializer (U-SV-1). The U-SV-2 hash binding over the
/// owning package name runs at graph admission with the explicit package
/// name (U-SV-5).
pub(crate) fn validate_unified_static_variable(key: &str, row: &Value) -> Result<()> {
    let row: StaticVariableRow = serde_json::from_value(row.clone())
        .map_err(|error| invalid(format!("static_variables: {error}")))?;
    crate::check_hash(&row.struct_impl_hash)
        .map_err(|_| invalid("static_variables: invalid struct_impl_hash"))?;
    if !crate::structure::identifier(&row.name) {
        return Err(invalid("static_variables: name must be an ASCII identifier"));
    }
    if row.canonical_initializer.is_empty()
        || !row.canonical_initializer.bytes().all(|byte| byte.is_ascii())
    {
        return Err(invalid(
            "static_variables: canonical_initializer must be nonempty ASCII",
        ));
    }
    let (owner, _) = crate::semantic_identity::static_revision(key)?;
    crate::structure_layout::static_call(&row.canonical_initializer)?;
    if crate::semantic_identity::static_revision_key(&owner, &row.name, &row.struct_impl_hash, &row.canonical_initializer)? != key {
        return Err(invalid("static_variables: revision does not match key and content"));
    }
    Ok(())
}

#[cfg(test)]
mod unified_import_wire_tests {
    use super::*;
    use crate::unified_imports::{Import, ImportType};

    #[test]
    fn canonical_flat_records() {
        for kind in [
            ImportType::NativePackage, ImportType::SharedLibraryOnly,
            ImportType::SharedLibraryFirst, ImportType::StaticLibraryOnly,
            ImportType::StaticLibraryFirst,
        ] {
            let row = Import {
                library: "exact.package".into(), kind,
                version: Some(if kind == ImportType::NativePackage { "ab".repeat(32) } else { "1.2".into() }),
            };
            let raw = encode_unified_import(&row).unwrap();
            assert_eq!(decode_unified_import(&raw).unwrap(), row);
            let mut unknown = raw.clone();
            unknown.extend([0x20, 0x01]); // unknown field 4
            assert!(decode_unified_import(&unknown).is_err());
            let mut duplicate = raw.clone();
            duplicate.extend([0x0a, 0x01, b'x']); // duplicate field 1
            assert!(decode_unified_import(&duplicate).is_err());
            let unresolved = Import { version: None, ..row };
            let bytes = encode_unified_import(&unresolved).unwrap();
            assert_eq!(decode_unified_import(&bytes).unwrap(), unresolved);
            let mut logical = serde_json::to_value(&unresolved).unwrap();
            assert_eq!(encode_unified_import_row(&unresolved.key(), &logical).unwrap(), bytes);
            logical["version"] = Value::Null;
            assert!(encode_unified_import_row(&unresolved.key(), &logical).is_err());
        }
        assert!(decode_unified_import(&[]).is_err());
        let unknown_kind = wire::UnifiedImportRecord {
            library: Some("example".into()), import_type: Some("unknown".into()), version: None,
        }.encode_to_vec();
        assert!(decode_unified_import(&unknown_kind).is_err());
        let missing = wire::UnifiedImportRecord {
            library: Some("example".into()), import_type: None, version: None,
        }.encode_to_vec();
        assert!(decode_unified_import(&missing).is_err());
    }
}

#[cfg(test)]
mod unified_function_wire_tests {
    use super::*;
    use crate::semantic_identity::SemanticFunction;
    use crate::unified_imports::{ForeignDeclaration, ImportType};

    #[test]
    fn active_named_stdlib_wire_binds_versions_identities_and_references() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/stdlib");
        let package = crate::load(
            &path,
            crate::SUPPORTED_LANGUAGE_VERSIONS,
            crate::LoadOptions::default(),
        )
        .unwrap();
        let selected = registered_profiles();
        let stdlib = &selected["packages/stdlib"];
        let dump = std::fs::read(path.join("functions.dump")).unwrap();
        assert_eq!(stdlib["functions_dump"], hex::encode(Sha256::digest(&dump)));
        assert_eq!(stdlib["rows"].as_u64().unwrap(), package.tables["functions"].len() as u64);
        let mut missing = [0; 5];
        for (key, row) in &package.tables["functions"] {
            let bytes = encode_unified_function_row(key, row).unwrap();
            let (pin, decoded) = decode_unified_function_row(&bytes).unwrap();
            assert_eq!(&decoded, row);
            assert_eq!(encode_unified_function_row(&pin, &decoded).unwrap(), bytes);
            let original = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
            assert!(original.canonical_body.is_none());
            let reject = |mutate: &dyn Fn(&mut wire::SemanticFunctionRecord)| {
                let mut changed = original.clone();
                mutate(&mut changed);
                assert!(
                    decode_unified_function_row(&changed.encode_to_vec()).is_err(),
                    "{key}"
                );
            };
            for version in [None, Some(2)] {
                reject(&|r| r.canonical_text.as_mut().unwrap().version = version);
            }
            reject(&|r| r.body_hash = Some("fa".repeat(32)));
            reject(&|r| r.impl_hash = Some("fa".repeat(32)));
            reject(&|r| r.function_signature_hash = Some("fa".repeat(32)));
            reject(&|r| r.provided_contract_hash = Some("fa".repeat(32)));
            // Trivia is normalized on input. Durable text must already be canonical.
            reject(&|r| {
                r.canonical_text
                    .as_mut()
                    .unwrap()
                    .text
                    .as_mut()
                    .unwrap()
                    .push(' ')
            });
            for (index, count) in missing.iter_mut().enumerate() {
                let mut changed = original.clone();
                let text = changed.canonical_text.as_mut().unwrap();
                match index {
                    0 => text.package_references.clear(),
                    1 => text.scalar_references.clear(),
                    2 => text.record_constructor_type_hash = None,
                    3 => text.record_field_type = None,
                    _ => text.vector_clone_trap = None,
                }
                if changed != original {
                    assert!(
                        decode_unified_function_row(&changed.encode_to_vec()).is_err(),
                        "{key} {index}"
                    );
                    *count += 1;
                }
            }
        }
        assert!(missing.into_iter().all(|count| count > 0));
    }

    /// Mutate the actual selected FUNCTIONS envelopes before admission. Rebuilding
    /// a corrupt dump without repairing its index would only test archive seals.
    #[test]
    fn profile_named_wire_rejects_stale_identity_and_missing_references() {
        // Match the authoring stack for nested numerical bodies.
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(check_named_wire)
            .unwrap()
            .join()
            .unwrap();
    }

    fn check_named_wire() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (path, selected) in registered_profiles() {
            let dump = std::fs::read(root.join(&path).join("functions.dump")).unwrap();
            assert_eq!(selected["functions_dump"], hex::encode(Sha256::digest(&dump)), "{path}");
            let package = crate::load(
                &root.join(&path),
                crate::SUPPORTED_LANGUAGE_VERSIONS,
                crate::LoadOptions::default(),
            )
            .unwrap();
            let version = selected["version"].as_str().unwrap();
            assert_eq!(package.tables["versions"].len(), 1, "{path}");
            assert!(package.tables["versions"].contains_key(version), "{path}");
            let rows = &package.tables["functions"];
            assert_eq!(rows.len() as u64, selected["rows"].as_u64().unwrap(), "{path}");
            for (key, row) in rows {
                let bytes = encode_unified_function_row(key, row).unwrap();
                let wire = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
                assert!(wire.canonical_body.is_none());
                let view = unified_function_proto_json(row).unwrap();
                for (field, column) in [
                    ("scalar_signature", "scalarSignature"),
                    ("record_field_type", "recordFieldType"),
                    ("record_constructor_type_hash", "recordConstructorTypeHash"),
                ] {
                    assert_eq!(view.get(column), row["named_text"].get(field), "{path} {key} {column}");
                }
                let text = wire.canonical_text.as_ref().unwrap();
                let reject = |field: &str, mutate: &dyn Fn(&mut wire::SemanticFunctionRecord)| {
                    let mut bad = wire.clone();
                    mutate(&mut bad);
                    assert!(
                        decode_unified_function_row(&bad.encode_to_vec()).is_err(),
                        "{path} {key} {field}"
                    );
                };
                reject("version", &|r| {
                    r.canonical_text.as_mut().unwrap().version = Some(99)
                });
                reject("identity", &|r| r.impl_hash = Some("ab".repeat(32)));
                reject("body hash", &|r| r.body_hash = Some("ab".repeat(32)));
                reject("noncanonical text", &|r| {
                    let text = r.canonical_text.as_mut().unwrap();
                    text.text.as_mut().unwrap().push(' ');
                });
                if text.adapter_reference.is_some() {
                    reject("adapter", &|r| {
                        r.canonical_text.as_mut().unwrap().adapter_reference = None;
                    });
                }
                if text.vector_clone_trap.is_some() {
                    reject("clone trap", &|r| {
                        r.canonical_text.as_mut().unwrap().vector_clone_trap = None;
                    });
                }
                if !text.package_references.is_empty() {
                    reject("package", &|r| {
                        r.canonical_text.as_mut().unwrap().package_references.pop();
                    });
                    reject("contract", &|r| {
                        r.canonical_text.as_mut().unwrap().package_references[0]
                            .required_contract_hash = "ab".repeat(32)
                    });
                }
                if !text.scalar_references.is_empty() {
                    reject("scalar", &|r| {
                        r.canonical_text.as_mut().unwrap().scalar_references.pop();
                    });
                }
                if text
                    .scalar_signature
                    .as_deref()
                    .is_some_and(|s| s.contains("Callable"))
                {
                    reject("callback", &|r| {
                        r.canonical_text.as_mut().unwrap().scalar_signature = None
                    });
                }
            }
        }
    }

    fn scalar_envelope(value: i64) -> Value {
        json!({"encoding_version":1,"body":{"parameters":[],"result":"i64",
            "statements":[{"kind":"return","value":{"kind":"i64","value":value}}]}})
    }

    #[test]
    fn named_pointer_identity_replays_only_the_bound_argument() {
        use crate::{checked_callback, named_function_text::NamedFunctionText, FunctionSignature};
        let contract = crate::canonical_ast::bootstrap_stdio_forward::stdio_contract();
        let body = checked_callback::pointer_body(false);
        for kind in ["CConstPtr<U8>", "CMutPtr<I32>", "CMutPtr<CMutPtr<Void>>"] {
            let signature = FunctionSignature { typed: json!({
                "parameters":[{"name":"address","type":kind}], "result":kind, "safety":"unsafe"
            }) };
            let render = |src: &str| NamedFunctionText::from_checked_forward(src, &signature, &body);
            let named = render("{ /* unchanged */ address }").unwrap();
            assert_eq!(named, render("{ return address; }").unwrap());
            assert_eq!(named.text, "{ return address; }");
            for src in ["{ return other; }", "{ *address }", "{ unsafe { address } }"] {
                assert!(render(src).is_err(), "{src}");
            }
            let mut function = new_function(&"ab".repeat(32), &body, contract, "", "");
            let original = function.to_row().unwrap();
            let archived = encode_unified_function_row(&function.impl_hash, &original).unwrap();
            function = with_text(&function, named.clone());
            let row = function.to_row().unwrap();
            let bytes = encode_unified_function_row(&function.impl_hash, &row).unwrap();
            let record = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
            assert!(record.canonical_body.is_none());
            assert_ne!(bytes, archived);
            for (payload, expected) in [(&bytes, &row), (&archived, &original)] {
                let (id, restored) = decode_unified_function_row(payload).unwrap();
                assert_eq!(id, expected["impl_hash"]);
                assert_eq!(&restored, expected);
                assert_eq!(&encode_unified_function_row(&id, &restored).unwrap(), payload);
            }
            for source in ["{ address }", "{ return other; }", "{ return *address; }"] {
                let mut invalid = record.clone();
                invalid.canonical_text.as_mut().unwrap().text = Some(source.into());
                assert!(decode_unified_function_row(&invalid.encode_to_vec()).is_err());
            }
            let mut wrong = signature.clone();
            wrong.typed["parameters"][0]["type"] = json!("CMutPtr<U16>");
            assert!(named.check_signature(&wrong).is_err());
            assert!(named.project(&"ef".repeat(32)).is_err());
        }
    }

    #[test]
    fn named_checked_forward_replays_operands_and_exact_pins() {
        use crate::canonical_ast::DirectCall;
        use crate::checked_callback::{Application, Target};
        use crate::{named_function_text::NamedFunctionText, FunctionSignature};
        let signature = FunctionSignature { typed: json!({
            "parameters":[{"name":"amount","type":"I32"}], "result":"I32"
        }) };
        let contract = "cd".repeat(32);
        let pin = |byte: &str| DirectCall {
            impl_hash: byte.repeat(32), required_contract_hash: contract.clone(),
        };
        let ast = Application {
            consumer: pin("ab"), target: Target::DirectCall(pin("ef")),
        }.canonical_body().unwrap();
        let source = format!(r#"{{ call("{}", "{contract}", amount, |price| call("{}", "{contract}", price)) }}"#,
            pin("ab").impl_hash, pin("ef").impl_hash);
        let render = |text: &str| NamedFunctionText::from_checked_forward(text, &signature, &ast);
        let named = render(&source).unwrap();
        assert_eq!(named.text, source);
        let grouped = source.replace("amount,", " ((amount)) , ").replace("price))", "(price)))");
        assert_eq!(named, render(&grouped).unwrap());
        assert!(render(&source.replace("amount,", "#[tag] (amount),")).is_err());
        assert!(render(&source.replace("price))", "amount))")).is_err());
        let mut function = new_function(&"ac".repeat(32), &ast, &contract, "", "");
        function = with_text(&function, named);
        let row = function.to_row().unwrap();
        let bytes = encode_unified_function_row(&function.impl_hash, &row).unwrap();
        assert_eq!(decode_unified_function_row(&bytes).unwrap(), (function.impl_hash.clone(), row));
        let record = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
        assert!(record.canonical_body.is_none());
        for source in [grouped, source.replace("price))", "amount))"), source.replace("amount,", " amount,"),
                       source.replace(&pin("ef").impl_hash, &pin("ab").impl_hash)] {
            let mut invalid = record.clone();
            invalid.canonical_text.as_mut().unwrap().text = Some(source);
            assert!(decode_unified_function_row(&invalid.encode_to_vec()).is_err());
        }
        function = with_text(&function, render(&source.replace("price", "quantity")).unwrap());
        let other = encode_unified_function_row(&function.impl_hash, &function.to_row().unwrap()).unwrap();
        assert_ne!(bytes, other);
        assert_eq!(decode_unified_function_row(&other).unwrap().0, function.impl_hash);
    }

    #[test]
    fn named_ordinary_scalar_wire_replays_the_carried_prototype() {
        use crate::{canonical_ast, named_function_text::NamedFunctionText, FunctionSignature};
        let ir = json!([["let", "total", ["bin", "+", ["var", "left"], ["var", "right"]]],
                        ["return", ["var", "total"]]]);
        let signature = FunctionSignature { typed: json!({
            "parameters": [{"name": "left", "type": "I64"}, {"name": "right", "type": "I64"}],
            "result": "I64",
        }) };
        let body = canonical_ast::project_scalar_ir(
            &[("left".into(), canonical_ast::ScalarType::I64), ("right".into(), canonical_ast::ScalarType::I64)],
            canonical_ast::ScalarType::I64, &ir,
        ).unwrap();
        let ast = serde_json::to_value(canonical_ast::AstEnvelope { encoding_version: 1, body }).unwrap();
        let text = NamedFunctionText::from_ordinary_scalar(&ir, &signature, &ast).unwrap().unwrap();
        assert_eq!(text.text, "{ let total = (left + right); return total; }");
        let mut function = new_function(&"ab".repeat(32), &ast, &"cd".repeat(32), "", "");
        let old = encode_unified_function_row(&function.impl_hash, &function.to_row().unwrap()).unwrap();
        function = with_text(&function, text.clone());
        let row = function.to_row().unwrap();
        let bytes = encode_unified_function_row(&function.impl_hash, &row).unwrap();
        let record = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
        assert!(record.canonical_body.is_none());
        assert_eq!(decode_unified_function_row(&bytes).unwrap(), (function.impl_hash.clone(), row.clone()));
        assert_eq!(decode_unified_function_row(&old).unwrap().1["canonical_body"], row["canonical_body"]);
        assert_ne!(decode_unified_function_row(&old).unwrap().1["impl_hash"], row["impl_hash"]);
        let mut alias = text.clone();
        alias.text = text.text.replace("total", "price");
        let proposed = with_text(&function, alias);
        assert_eq!(function.body_hash, proposed.body_hash);
        assert_ne!(function.impl_hash, proposed.impl_hash);
        let mut index = crate::semantic_identity::FunctionIndex::default();
        index.insert(function.clone()).unwrap();
        let warning = index.insert(proposed.clone()).unwrap().unwrap();
        assert!(!warning.candidates[0].exact_identity);
        assert_eq!(index.candidates(&function.body_hash).count(), 2);
        let repeat = index.insert(function.clone()).unwrap().unwrap();
        assert_eq!(repeat.candidates.iter().filter(|c| c.exact_identity).count(), 1);
        let mut changed = row.clone();
        changed["named_text"]["version"] = json!(999);
        assert!(SemanticFunction::from_row(&function.impl_hash, &changed).is_err());
        let mut changed = row.clone();
        changed["named_text"]["unknown"] = json!(true);
        assert!(SemanticFunction::from_row(&function.impl_hash, &changed).is_err());
        let mut other = proposed.clone();
        other.named_text.as_mut().unwrap().scalar_signature = Some("(first: I64, right: I64) -> I64".into());
        other.named_text.as_mut().unwrap().text = text.text.replace("left", "first");
        assert!(other.validate().is_err());
        let mut unqualified = record.clone();
        unqualified.impl_hash = wire::SemanticFunctionRecord::decode(old.as_slice()).unwrap().impl_hash;
        assert!(decode_unified_function_row(&unqualified.encode_to_vec()).is_err());
        for replacement in ["{ let total = (left - right); return total; }", "{  let total = (left + right); return total; }"] {
            let mut invalid = record.clone();
            invalid.canonical_text.as_mut().unwrap().text = Some(replacement.into());
            // Even a matching v3 key cannot legitimize a changed AST or trivia.
            let mut altered = text.clone();
            altered.text = replacement.into();
            invalid.impl_hash = Some(crate::semantic_identity::record_implementation_hash(
                &function.function_signature_hash, &function.body_hash, &function.provided_contract_hash,
                &function.arch, &function.os, Some(&altered),
            ).unwrap());
            assert!(decode_unified_function_row(&invalid.encode_to_vec()).is_err());
        }
        let mut invalid = record.clone();
        invalid.canonical_text.as_mut().unwrap().scalar_signature = Some("(left: I32, right: I32) -> I32".into());
        assert!(decode_unified_function_row(&invalid.encode_to_vec()).is_err());
        let mut invalid = record.clone();
        invalid.canonical_text.as_mut().unwrap().scalar_signature = None;
        assert!(decode_unified_function_row(&invalid.encode_to_vec()).is_err());

        let mut renamed = signature;
        renamed.typed["parameters"][0]["name"] = json!("first");
        assert!(text.check_signature(&renamed).is_err());
    }

    #[test]
    fn shared_forward_wire_requires_the_exact_prototype_and_operand_order() {
        use crate::{canonical_ast::PackageCall, named_function_text::shared_forward};
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let header = "(bytes: ByteSlice, needle: U8) -> Option<USize>";
        let signature = crate::parse_function_signature(&manifest, header).unwrap();
        let hash = crate::signature::digest(&manifest, header);
        let contract = "23".repeat(32);
        let name = "org.bytes.find";
        let reference = PackageCall {
            package_slot: "org.bytes".into(), qualified_interface: name.into(),
            required_interface_hash: crate::semantic_identity::interface_hash(name, &contract, &hash).unwrap(),
            required_contract_hash: contract.clone(), function_signature_hash: hash.clone(),
        };
        let source = "{ org::bytes::find(bytes, needle) }";
        let project = |text| shared_forward::project(&signature, text, reference.clone(), &contract);
        let (named, ast) = project(source).unwrap();
        assert!(shared_forward::covers(&ast));
        let function = SemanticFunction::from_projection(&hash, ast, &contract, "", "", Some(named)).unwrap();
        let row = function.to_row().unwrap();
        let bytes = encode_unified_function_row(&function.impl_hash, &row).unwrap();
        assert_eq!(decode_unified_function_row(&bytes).unwrap(), (function.impl_hash, row));
        let mut wire = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
        assert!(wire.canonical_body.is_none());
        wire.canonical_text.as_mut().unwrap().package_references.clear();
        assert!(decode_unified_function_row(&wire.encode_to_vec()).is_err());
        assert!(project("{ org::bytes::find(needle, bytes) }").is_err());
        assert!(project("{ org::bytes::find(&bytes[1..], needle) }").is_err());
        assert!(shared_forward::project(&signature, source, reference, &"ab".repeat(32)).is_err());
    }

    #[test]
    fn named_scalar_call_wire_replays_exact_references_and_operand_order() {
        use crate::{canonical_ast::{self, PackageCall, ScalarCallSignature, ScalarType},
                    named_function_text::NamedFunctionText, FunctionSignature};
        use wire::named_scalar_reference::Reference;
        let pin = "12".repeat(32);
        let constant = "bc".repeat(32);
        let contract = "34".repeat(32);
        let required = PackageCall {
            package_slot: "arithmetic".into(), qualified_interface: "arithmetic.subtract".into(),
            required_interface_hash: "56".repeat(32),
            required_contract_hash: contract.clone(), function_signature_hash: "78".repeat(32),
        };
        let signature = FunctionSignature { typed: json!({
            "parameters": [{"name": "left", "type": "I64"}, {"name": "right", "type": "I64"}], "result": "I64",
        }) };
        let prototype = ScalarCallSignature { parameters: vec![ScalarType::I64; 2], result: ScalarType::I64 };
        let direct = std::collections::BTreeMap::from([((pin.clone(), contract.clone()), prototype.clone())]);
        let packages = std::collections::BTreeMap::from([(required.clone(), prototype)]);
        let ir = json!([
            ["let", "difference", {
                "callee_impl_hash": pin, "required_contract_hash": contract,
                "arguments": [["var", "left"], ["var", format!("Constant_{constant}")]]
            }],
            ["return", {"package_call": required, "arguments": [["var", "right"], ["var", "difference"]]}]
        ]);
        let constants = std::collections::BTreeMap::from([(constant.clone(), ScalarType::I64)]);
        let body = canonical_ast::project_scalar_ir_with_constants(
            &[("left".into(), ScalarType::I64), ("right".into(), ScalarType::I64)],
            ScalarType::I64, &ir, &direct, &packages, &Default::default(), &constants,
        ).unwrap();
        let ast = serde_json::to_value(canonical_ast::AstEnvelope { encoding_version: 1, body }).unwrap();
        let text = NamedFunctionText::from_ordinary_scalar(&ir, &signature, &ast).unwrap().unwrap();
        assert!(text.text.contains("arithmetic::subtract(right, difference)"));
        let mut function = new_function(&"ab".repeat(32), &ast, &contract, "", "");
        // Even with a matching hash, an AST-only row loses the named references.
        let unnamed = serde_json::to_value(&function).unwrap();
        assert!(SemanticFunction::from_row(&function.impl_hash, &unnamed).is_err());
        assert!(encode_unified_function_row(&function.impl_hash, &unnamed).is_err());
        function = with_text(&function, text);
        let row = function.to_row().unwrap();
        let bytes = encode_unified_function_row(&function.impl_hash, &row).unwrap();
        let record = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
        assert!(record.canonical_body.is_none());
        assert_eq!(decode_unified_function_row(&bytes).unwrap(), (function.impl_hash.clone(), row));
        let references = &record.canonical_text.as_ref().unwrap().scalar_references;
        let first = &references[0];
        assert_eq!(first.reference, Some(Reference::ConstantHash(constant.clone())));
        assert_eq!(first.result.as_deref(), Some("i64"));
        assert!(first.parameters.is_empty());
        for result in [None, Some("usize".into()), Some("I64".into())] {
            let mut invalid = first.clone();
            invalid.result = result;
            assert!(logical_scalar_reference(invalid, false).is_err());
        }
        let mut invalid = first.clone();
        invalid.reference = Some(Reference::ConstantHash(constant.to_ascii_uppercase()));
        assert!(logical_scalar_reference(invalid, false).is_err());
        let mut invalid = first.clone();
        invalid.parameters.push("i64".into());
        assert!(logical_scalar_reference(invalid, false).is_err());
        // Replay also has to reject stale references independently of ImplHash.
        let named = function.named_text.as_ref().unwrap();
        let mut changed = named.clone();
        changed.scalar_signature.as_mut().unwrap().push_str(" effects(suspends)");
        assert!(changed.project(&contract).is_err());
        let mut changed = named.clone();
        changed.scalar_references.remove(0);
        assert!(changed.project(&contract).is_err());
        let mut changed = named.clone();
        changed.text = named.text.replace(&format!("Constant_{constant}"), "right");
        assert!(changed.project(&contract).is_err());
        let mut changed = named.clone();
        let mut conflict = first.clone();
        conflict.result = Some("u64".into());
        changed.scalar_references.push(logical_scalar_reference(conflict, false).unwrap());
        assert!(changed.project(&contract).is_err());
        let mut proposed = function.clone();
        let text = &mut proposed.named_text.as_mut().unwrap().text;
        *text = text.replace("difference", "balance");
        assert!(proposed.validate().is_err());
        let proposed = with_text(&function, proposed.named_text.unwrap());
        proposed.validate().unwrap();
        assert_eq!(function.body_hash, proposed.body_hash);
        assert_ne!(function.impl_hash, proposed.impl_hash);
        let mut missing = proposed.clone();
        missing.named_text.as_mut().unwrap().scalar_references.pop();
        assert!(missing.validate().is_err());
        let mut forged = proposed;
        let text = &mut forged.named_text.as_mut().unwrap().text;
        *text = text.replace(&pin, &"99".repeat(32));
        assert!(forged.validate().is_err());
        let mut swapped = record.clone();
        let text = swapped.canonical_text.as_mut().unwrap().text.as_mut().unwrap();
        *text = text.replace("subtract(right, difference)", "subtract(difference, right)");
        assert!(decode_unified_function_row(&swapped.encode_to_vec()).is_err());
        let mut missing = record.clone();
        missing.canonical_text.as_mut().unwrap().scalar_references.pop();
        assert!(decode_unified_function_row(&missing.encode_to_vec()).is_err());
        let mut duplicate = record.clone();
        let entries = &mut duplicate.canonical_text.as_mut().unwrap().scalar_references;
        entries.push(entries[0].clone());
        assert!(decode_unified_function_row(&duplicate.encode_to_vec()).is_err());
        let mut reordered = record.clone();
        reordered.canonical_text.as_mut().unwrap().scalar_references.reverse();
        assert!(decode_unified_function_row(&reordered.encode_to_vec()).is_err());
    }

    #[test]
    fn named_body_wire_reconstructs_semantics_without_an_ast_field() {
        use crate::named_function_text::NamedFunctionText;
        let source = "{ let capacity = slice::len(dst); if prefix < capacity { dst[prefix] = byte; prefix + 1 } else { prefix } }";
        let text = NamedFunctionText::from_source_tokens(source.parse().unwrap()).unwrap();
        let mut function = new_function(&"ab".repeat(32), &text.project(&"cd".repeat(32)).unwrap(), &"cd".repeat(32), "", "");
        function = with_text(&function, text);
        let row = function.to_row().unwrap();
        let bytes = encode_unified_function_row(&function.impl_hash, &row).unwrap();
        let record = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
        assert!(record.canonical_body.is_none());
        assert_eq!(decode_unified_function_row(&bytes).unwrap(), (function.impl_hash.clone(), row));
        let mut renamed = record.clone();
        let original = record.canonical_text.as_ref().unwrap().text.as_ref().unwrap();
        renamed.canonical_text.as_mut().unwrap().text = Some(original.replace("capacity", "limit"));
        assert!(decode_unified_function_row(&renamed.encode_to_vec()).is_err());
        let mut alias = function.named_text.clone().unwrap();
        alias.text = original.replace("capacity", "limit");
        renamed.impl_hash = Some(with_text(&function, alias).impl_hash);
        let (_, restored) = decode_unified_function_row(&renamed.encode_to_vec()).unwrap();
        assert_eq!(restored["canonical_body"], function.canonical_body);
        assert_ne!(restored["impl_hash"], function.impl_hash);
        assert_ne!(restored["named_text"], function.to_row().unwrap()["named_text"]);

        let mut wrong = record.clone();
        wrong.canonical_text.as_mut().unwrap().text = Some(original.replace("+ 1", "+ 2"));
        assert!(decode_unified_function_row(&wrong.encode_to_vec()).is_err());
        let mut wrong = record.clone();
        wrong.canonical_text.as_mut().unwrap().version = Some(2);
        assert!(decode_unified_function_row(&wrong.encode_to_vec()).is_err());
        let mut wrong = record.clone();
        wrong.impl_hash = Some("ff".repeat(32));
        assert!(decode_unified_function_row(&wrong.encode_to_vec()).is_err());
        let mut mixed = record;
        mixed.canonical_body = Some(wire_ast(&function.canonical_body).unwrap());
        assert!(decode_unified_function_row(&mixed.encode_to_vec()).is_err());
    }

    #[test]
    fn named_framing_scan_wire_rejects_changed_guard_and_predicate() {
        use crate::named_function_text::{framing_scan_body, NamedFunctionText};
        let source = "{
            if slice::len(key) != 64 { return false; }
            let mut index: USize = 0;
            while index < 64 {
                let byte = key[index];
                if !(byte >= b'0' && byte <= b'9') && !(byte >= b'a' && byte <= b'f') { return false; }
                index += 1;
            }
            true
        }";
        let text = NamedFunctionText::from_source_tokens(source.parse().unwrap()).unwrap();
        assert!(text.is_framing_scan());
        assert!(text.text.contains("key [index]"));
        let signature = crate::FunctionSignature { typed: json!({
            "parameters": [{"name":"key", "type":"ByteSlice"}], "result":"Bool"
        }) };
        text.check_signature(&signature).unwrap();
        let mut renamed = signature.clone();
        renamed.typed["parameters"][0]["name"] = json!("other");
        assert!(text.check_signature(&renamed).is_err());
        let ast = crate::canonical_ast::AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: framing_scan_body(false),
        };
        let mut function = new_function(&"ab".repeat(32), &serde_json::to_value(ast).unwrap(), &"cd".repeat(32), "", "");
        function = with_text(&function, text);
        let row = function.to_row().unwrap();
        let raw = encode_unified_function_row(&function.impl_hash, &row).unwrap();
        let wire = wire::SemanticFunctionRecord::decode(raw.as_slice()).unwrap();
        assert!(wire.canonical_body.is_none());
        assert_eq!(decode_unified_function_row(&raw).unwrap(), (function.impl_hash, row));
        for (before, after) in [("while index < 64", "while index <= 64"), ("b'f'", "b'e'")] {
            let mut changed = wire.clone();
            let text = changed.canonical_text.as_mut().unwrap().text.as_mut().unwrap();
            let altered = text.replace(before, after);
            assert_ne!(&altered, text);
            *text = altered;
            assert!(decode_unified_function_row(&changed.encode_to_vec()).is_err());
        }
    }

    #[test]
    fn named_guarded_scan_wire_checks_the_typed_predicate_and_scaffold() {
        use crate::canonical_ast::{AstEnvelope, Comparison, Expression as E, ScalarType, Statement as S};
        use crate::named_function_text::{framing_scan_body, NamedFunctionText};
        let source = "{
            if slice::len(data) != 64 { return false; }
            let mut at: USize = 0;
            while at < 64 {
                let value = data[at];
                if value < 235 { return false; }
                at += 1;
            }
            true
        }";
        let signature = crate::FunctionSignature { typed: json!({
            "parameters": [{"name":"data", "type":"ByteSlice"}], "result":"Bool"
        }) };
        let mut body = framing_scan_body(false);
        let S::While { body: steps, .. } = &mut body.statements[2] else { panic!("scan loop"); };
        let S::If { condition, .. } = &mut steps[1] else { panic!("scan rejection"); };
        *condition = E::Compare {
            operator: Comparison::Less,
            left: Box::new(E::Binding { id: 2 }),
            right: Box::new(E::Integer { ty: ScalarType::U8, value: "235".into() }),
        };
        let ast = AstEnvelope { encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body };
        let text = NamedFunctionText::from_typed_compound(source, &signature, &ast).unwrap().unwrap();
        assert!(text.is_framing_scan());
        assert!(!text.is_guarded_range());
        text.check_signature(&signature).unwrap();
        let ast = serde_json::to_value(ast).unwrap();
        let mut function = new_function(&"ab".repeat(32), &ast, &"cd".repeat(32), "", "");
        function = with_text(&function, text);
        let row = function.to_row().unwrap();
        let bytes = encode_unified_function_row(&function.impl_hash, &row).unwrap();
        let wire = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
        assert!(wire.canonical_body.is_none());
        assert_eq!(decode_unified_function_row(&bytes).unwrap(), (function.impl_hash, row));
        for (before, after) in [
            ("at < 64", "at <= 64"),
            ("value < 235", "value < 236"),
            ("value < 235", "value < 256"),
            ("value < 235", "data[at] < 235"),
        ] {
            let mut changed = wire.clone();
            let text = changed.canonical_text.as_mut().unwrap().text.as_mut().unwrap();
            assert!(text.contains(before));
            *text = text.replace(before, after);
            assert!(decode_unified_function_row(&changed.encode_to_vec()).is_err());
        }
    }

    #[test]
    fn named_simd_store_requires_its_exact_exclusive_prototype_and_canonical_text() {
        use crate::named_function_text::NamedFunctionText;
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        for shape in ["U8,16", "I16,8", "I32,4"] {
            let prototype = format!("(dst: WriteBlock<{shape}>, lanes: Vector<{shape}>) -> Unit");
            let signature = crate::parse_function_signature(&manifest, &prototype).unwrap();
            let source = "{ /* trivia */ *dst=vector_to_array(lanes); }";
            let (text, ast) = NamedFunctionText::from_unit_simd_store(
                &manifest.language_version, &signature, source,
            ).unwrap();
            assert_eq!(text.text, "{\n    *dst = vector_to_array(lanes);\n}");
            let signature_hash = crate::Package::empty(manifest.clone())
                .stage_function_signature(&signature.typed).unwrap();
            let mut function = new_function(
                &signature_hash, &serde_json::to_value(ast).unwrap(), &"cd".repeat(32), "x86_64", "linux",
            );
            function = with_text(&function, text);
            let row = function.to_row().unwrap();
            let raw = encode_unified_function_row(&function.impl_hash, &row).unwrap();
            let wire = wire::SemanticFunctionRecord::decode(raw.as_slice()).unwrap();
            assert!(wire.canonical_body.is_none());
            assert_eq!(wire.canonical_text.as_ref().unwrap().scalar_signature.as_deref(), Some(prototype.as_str()));
            assert_eq!(decode_unified_function_row(&raw).unwrap(), (function.impl_hash, row));

            let mut swapped = wire.clone();
            swapped.canonical_text.as_mut().unwrap().text = Some("{\n    *lanes = vector_to_array(dst);\n}".into());
            assert!(decode_unified_function_row(&swapped.encode_to_vec()).is_err());
            let mut unformatted = wire.clone();
            unformatted.canonical_text.as_mut().unwrap().text = Some(source.into());
            assert!(decode_unified_function_row(&unformatted.encode_to_vec()).is_err());
            let mut shared = wire;
            shared.canonical_text.as_mut().unwrap().scalar_signature = Some(prototype.replace("WriteBlock", "ReadBlock"));
            assert!(decode_unified_function_row(&shared.encode_to_vec()).is_err());
        }
    }

    #[test]
    fn named_errno_slot_rejects_the_other_slot_reference() {
        use crate::named_function_text::NamedFunctionText;
        let contract = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
        let task = "builtin__libc_task_errno_slot";
        let thread = "builtin__libc_thread_errno_slot";
        let text = NamedFunctionText::from_primitive(
            "{ /* caller trivia */ builtin__libc_task_errno_slot() }".parse().unwrap(), contract,
        ).unwrap();
        assert_eq!(text.text, "{ builtin__libc_task_errno_slot() }");
        let ast = crate::primitive::wrapper_body(task, contract).unwrap();
        let mut function = new_function(&"ab".repeat(32), &ast, contract, "x86_64", "linux");
        function = with_text(&function, text);
        let row = function.to_row().unwrap();
        let raw = encode_unified_function_row(&function.impl_hash, &row).unwrap();
        let mut wire = wire::SemanticFunctionRecord::decode(raw.as_slice()).unwrap();
        assert!(wire.canonical_body.is_none());
        assert_eq!(decode_unified_function_row(&raw).unwrap(), (function.impl_hash, row));
        wire.canonical_text.as_mut().unwrap().primitive_reference =
            Some(crate::primitive::reference(thread, contract).unwrap());
        assert!(decode_unified_function_row(&wire.encode_to_vec()).is_err());
    }

    #[test]
    fn named_ordinary_read_write_wire_preserves_scoped_abi_and_exact_references() {
        use crate::{
            canonical_ast::{file_acquisition, syscall_adapter::SyscallTail, PackageCall},
            named_function_text::NamedFunctionText,
            semantic_identity::{record_implementation_hash, interface_hash},
        };
        let manifest = file_acquisition::manifest();
        let mut package = crate::Package::empty(manifest.clone());
        let primitive = crate::parse_function_signature(&manifest, crate::primitive::SYSCALL_I64_SIGNATURE).unwrap();
        let function_signature_hash = package.stage_function_signature(&primitive.typed).unwrap();
        let contract = crate::canonical_ast::empty_length_contract();
        let reference = PackageCall {
            package_slot: "builtin".into(),
            qualified_interface: "builtin.syscall".into(),
            required_interface_hash: interface_hash("builtin.syscall", contract, &function_signature_hash).unwrap(),
            function_signature_hash,
            required_contract_hash: contract.into(),
        };
        for (number, buffer, role) in [(0, "WriteBuffer", "exclusive"), (1, "ReadBuffer", "shared")] {
            let prototype = format!("(fd: U32, data: {buffer}<count>, count: USize) -> I64");
            let signature = crate::parse_function_signature(&manifest, &prototype).unwrap();
            let signature_hash = package.stage_function_signature(&signature.typed).unwrap();
            let tail: SyscallTail = syn::parse_str(&format!(
                "{{ /* source trivia */ builtin::syscall({number}, fd, data, count) }}"
            )).unwrap();
            let (named, body) = NamedFunctionText::from_ordinary_scoped_syscall(
                &tail, &signature, reference.clone()
            ).unwrap();
            let ast = serde_json::to_value(body).unwrap();
            let call = &ast["body"]["statements"][0]["value"];
            assert_eq!(call["reference"], serde_json::to_value(&reference).unwrap());
            assert_eq!(call["signature"]["abi_operands"], json!([
                {"kind":"word"}, {"kind":"zero_extend_u32"},
                {"kind":"buffer_address","extent_operand":3,"role":role}, {"kind":"word"},
                {"kind":"word"}, {"kind":"word"}, {"kind":"word"},
            ]));
            assert_eq!(call["arguments"], json!([
                {"kind":"integer","ty":"usize","value":number.to_string()},
                {"kind":"binding","id":0}, {"kind":"binding","id":1}, {"kind":"binding","id":2},
                {"kind":"integer","ty":"usize","value":"0"},
                {"kind":"integer","ty":"usize","value":"0"},
                {"kind":"integer","ty":"usize","value":"0"},
            ]));
            let mut function = new_function(&signature_hash, &ast, contract, "x86_64", "linux");
            let old_row = function.to_row().unwrap();
            let old = encode_unified_function_row(&function.impl_hash, &old_row).unwrap();
            function = with_text(&function, named);
            let row = function.to_row().unwrap();
            let bytes = encode_unified_function_row(&function.impl_hash, &row).unwrap();
            let record = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
            assert!(record.canonical_body.is_none());
            let text = record.canonical_text.as_ref().unwrap();
            assert_eq!(text.text.as_deref(), Some(format!("{{ builtin::syscall({number}, fd, data, count) }}").as_str()));
            assert_eq!(text.scalar_signature.as_deref(), Some(prototype.as_str()));
            assert_eq!(decode_unified_function_row(&bytes).unwrap(), (function.impl_hash.clone(), row));
            assert_eq!(decode_unified_function_row(&old).unwrap(), (old_row["impl_hash"].as_str().unwrap().to_owned(), old_row));

            let mut wrong = record.clone();
            wrong.canonical_text.as_mut().unwrap().text = Some(format!("{{ builtin::syscall({number}, fd, count, data) }}"));
            assert!(decode_unified_function_row(&wrong.encode_to_vec()).is_err());

            let mut wrong = record.clone();
            let requirement = wrong.canonical_text.as_mut().unwrap().adapter_reference.as_mut().unwrap();
            requirement.required_contract_hash = "ac".repeat(32);
            requirement.required_interface_hash = interface_hash("builtin.syscall", &requirement.required_contract_hash,
                &requirement.function_signature_hash).unwrap();
            assert!(decode_unified_function_row(&wrong.encode_to_vec()).is_err());

            let mut wrong = record;
            wrong.arch = Some("aarch64".into());
            wrong.os = Some("macos".into());
            wrong.impl_hash = Some(record_implementation_hash(
                &signature_hash, &function.body_hash, contract, "aarch64", "macos", function.named_text.as_ref(),
            ).unwrap());
            assert!(decode_unified_function_row(&wrong.encode_to_vec()).is_err());
        }
    }

    #[test]
    fn named_descriptor_syscalls_keep_the_exact_published_abi_bodies() {
        use crate::{
            canonical_ast::{file_acquisition, syscall_adapter::SyscallTail, PackageCall},
            named_function_text::NamedFunctionText,
            semantic_identity::interface_hash,
        };
        let manifest = file_acquisition::manifest();
        let mut package = crate::Package::empty(manifest.clone());
        let primitive = crate::parse_function_signature(&manifest, crate::primitive::SYSCALL_I64_SIGNATURE).unwrap();
        let function_signature_hash = package.stage_function_signature(&primitive.typed).unwrap();
        let contract = crate::canonical_ast::empty_length_contract();
        let reference = PackageCall {
            package_slot: "builtin".into(),
            qualified_interface: "builtin.syscall".into(),
            required_interface_hash: interface_hash("builtin.syscall", contract, &function_signature_hash).unwrap(),
            function_signature_hash,
            required_contract_hash: contract.into(),
        };
        // Read from the earlier selected syscalls publication with AST-only
        // records. Whole-body and implementation pins cover operand order,
        // promotions, CString address use, signed offsets and padding.
        let cases = [
            (
                2,
                "(path: CString, flags: I32, mode: U16) -> I64",
                "path, flags, mode",
                "61b08210ec5d69f1a8fdaec13e4944727df5bdc9152349cc6076fda30d52e04c",
                "263e4dabc59b40bf192a659fea94e0190ed4a7192fb6bf1e86ba845beae6beb9",
            ),
            (
                3,
                "(fd: U32) -> I64",
                "fd",
                "3ee3f904faed75fed6ed3003924cccec4c8e09e639bc173a4669ab6fbd96abea",
                "7b792bc42d2d36f1c6b0cd4a8e1910ac91f5c740d775c073811dd15d177cbcba",
            ),
            (
                8,
                "(fd: U32, offset: I64, whence: U32) -> I64",
                "fd, offset, whence",
                "59f85c80ec89074f4f1fc83ecef8f890a4285d5714a0f8d659c68f3c45e6a5fc",
                "29329a0a8524261b263cb27e7a73a677df4ca9737f88d02dc1a97ac951e9482f",
            ),
            (
                72,
                "(fd: U32, cmd: U32, arg: U64) -> I64",
                "fd, cmd, arg",
                "e697ed75dd9f955767aaf3e3f7acbdb003d0027ef74f48fc07edbf787cf5525d",
                "1ef3fe38e94a88400ec07c62824f77f35182d66583ab7f0879c646cde5e58efd",
            ),
            (
                257,
                "(dfd: I32, path: CString, flags: I32, mode: U16) -> I64",
                "dfd, path, flags, mode",
                "71bafece990e821a413aef39718faf9e09b4e7fde41664b1fc6b7d71466f6d79",
                "16ed5b5bd490177652aaecbef79ed4815a697e760cc999b8caf381ecff601d06",
            ),
        ];
        for (number, prototype, args, body_hash, impl_hash) in cases {
            let signature = crate::parse_function_signature(&manifest, prototype).unwrap();
            let signature_hash = package.stage_function_signature(&signature.typed).unwrap();
            let tail: SyscallTail = syn::parse_str(&format!(
                "{{ /* trivia */ builtin::syscall({number}, {args}) }}"
            )).unwrap();
            let (named, body) = NamedFunctionText::from_ordinary_scoped_syscall(
                &tail, &signature, reference.clone(),
            ).unwrap();
            let ast = serde_json::to_value(body).unwrap();
            let mut function = new_function(&signature_hash, &ast, contract, "x86_64", "linux");
            assert_eq!(function.body_hash, body_hash);
            assert_eq!(function.impl_hash, impl_hash);
            let old = function.to_row().unwrap();
            let old_bytes = encode_unified_function_row(impl_hash, &old).unwrap();
            function = with_text(&function, named);
            let row = function.to_row().unwrap();
            assert_ne!(function.impl_hash, impl_hash);
            let bytes = encode_unified_function_row(&function.impl_hash, &row).unwrap();
            let record = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
            assert!(record.canonical_body.is_none());
            assert_eq!(decode_unified_function_row(&bytes).unwrap(), (function.impl_hash.clone(), row));
            assert_eq!(decode_unified_function_row(&old_bytes).unwrap(), (impl_hash.into(), old));

            let mut wrong = record.clone();
            wrong.canonical_text.as_mut().unwrap().text = Some(format!("{{ builtin::syscall(5, {args}) }}"));
            assert!(decode_unified_function_row(&wrong.encode_to_vec()).is_err());

            let mut wrong = record;
            wrong.canonical_text.as_mut().unwrap().text = Some(
                format!("{{ builtin::syscall({number}, {args}); builtin::trap() }}"),
            );
            assert!(decode_unified_function_row(&wrong.encode_to_vec()).is_err());
        }
    }

    #[test]
    fn named_read_write_wire_commits_the_adapter_and_exact_requirement() {
        use crate::canonical_ast::{syscall_adapter::SyscallTail, PackageCall};
        use crate::named_function_text::NamedFunctionText;
        use crate::semantic_identity::interface_hash;
        let registry: Value = serde_json::from_str(include_str!("../../spec/primitive-review/primitive_contracts.json")).unwrap();
        let contract = registry["contracts"].as_object().unwrap().values()
            .find(|row| row["primitive"] == "builtin__syscall").unwrap()
            ["provided_contract_hash"].as_str().unwrap();
        let qualified = "builtin.syscall";
        let signature_hash = crate::signature::digest(&crate::canonical_ast::file_acquisition::manifest(), crate::primitive::SYSCALL_I64_SIGNATURE);
        let reference = PackageCall {
            package_slot: "builtin".into(),
            qualified_interface: qualified.into(),
            required_interface_hash: interface_hash(qualified, contract, &signature_hash).unwrap(),
            required_contract_hash: contract.into(),
            function_signature_hash: signature_hash.clone(),
        };
        for (number, buffer) in [(0, "WriteBuffer"), (1, "ReadBuffer")] {
            let tail: SyscallTail = syn::parse_str(&format!(
                "{{ /* comment */ builtin::syscall({number}, handle, data, size) }}"
            )).unwrap();
            let typed = json!({
                "parameters": [
                    {"name":"handle", "type":"U32"},
                    {"name":"data", "type":format!("{buffer}<size>")},
                    {"name":"size", "type":"USize"}
                ],
                "result":"I64"
            });
            let text = NamedFunctionText::from_syscall_adapter(&tail, &typed, reference.clone()).unwrap();
            let ast = text.project(contract).unwrap();
            let mut function = new_function(&signature_hash, &ast, contract, "x86_64", "linux");
            function = with_text(&function, text);
            let row = function.to_row().unwrap();
            let bytes = encode_unified_function_row(&function.impl_hash, &row).unwrap();
            let record = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
            assert!(record.canonical_body.is_none());
            assert_eq!(decode_unified_function_row(&bytes).unwrap(), (function.impl_hash.clone(), row));
            let original = record.canonical_text.as_ref().unwrap().text.as_ref().unwrap();
            assert_eq!(*original, format!("{{ builtin::syscall({number}, handle, data, size) }}"));

            let mut wrong = record.clone();
            wrong.canonical_text.as_mut().unwrap().text =
                Some(original.replace(&number.to_string(), &(1 - number).to_string()));
            assert!(decode_unified_function_row(&wrong.encode_to_vec()).is_err());
            let mut wrong = record.clone();
            let pin = wrong.canonical_text.as_mut().unwrap().adapter_reference.as_mut().unwrap();
            pin.function_signature_hash = "ef".repeat(32);
            pin.required_interface_hash = interface_hash(qualified, contract, &pin.function_signature_hash).unwrap();
            assert!(decode_unified_function_row(&wrong.encode_to_vec()).is_err());
            let mut wrong = record;
            wrong.canonical_text.as_mut().unwrap().primitive_reference = Some("wrong".into());
            assert!(decode_unified_function_row(&wrong.encode_to_vec()).is_err());
        }
    }

    #[test]
    fn named_foreign_wire_reconstructs_the_exact_declaration() {
        let declaration = ForeignDeclaration {
            library: "System".into(),
            kind: ImportType::SharedLibraryOnly,
            symbol: "write".into(),
            calling_convention: "C".into(),
        };
        let ast = declaration.canonical_body().unwrap();
        let mut function = new_function(&"ab".repeat(32), &ast, &"cd".repeat(32), "aarch64", "macos");
        function = with_text(&function, crate::named_function_text::NamedFunctionText::from_foreign(&declaration).unwrap());
        let row = function.to_row().unwrap();
        let bytes = encode_unified_function_row(&function.impl_hash, &row).unwrap();
        let mut wire = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
        assert!(wire.canonical_body.is_none());
        assert_eq!(decode_unified_function_row(&bytes).unwrap(), (function.impl_hash, row));

        let text = wire.canonical_text.as_mut().unwrap().text.as_mut().unwrap();
        *text = text.replace("shared_library_only", "static_library_only");
        assert!(decode_unified_function_row(&wire.encode_to_vec()).is_err());
    }

    #[test]
    fn foreign_text_accepts_trivia_only_before_wire_encoding() {
        use crate::named_function_text::NamedFunctionText;
        let source = r#"/* service */ extern "C" from "a\\b\"z" using
                shared_library_first symbol "dispatch" ;"#;
        let declaration = NamedFunctionText::authored_foreign(source).unwrap().unwrap();
        assert_eq!(declaration.library, "a\\b\"z");
        let named = NamedFunctionText::from_foreign(&declaration).unwrap();
        let mut function = new_function(&"ab".repeat(32), &declaration.canonical_body().unwrap(),
            &"cd".repeat(32), "x86_64", "linux");
        function = with_text(&function, named.clone());
        let bytes = encode_unified_function_row(&function.impl_hash, &function.to_row().unwrap()).unwrap();
        let wire = wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap();
        let (key, row) = decode_unified_function_row(&bytes).unwrap();
        assert_eq!(encode_unified_function_row(&key, &row).unwrap(), bytes);
        for prefix in ["\u{200e}", "\u{200f}", "\u{200f}/* receipt */\n\u{200e}"] {
            let authored = format!("{prefix}{}", named.text);
            let restored = NamedFunctionText::authored_foreign(&authored).unwrap().unwrap();
            assert_eq!(restored, declaration);
            assert_eq!(NamedFunctionText::from_foreign(&restored).unwrap(), named);
            let mut forged = wire.clone();
            forged.canonical_text.as_mut().unwrap().text = Some(authored);
            assert!(decode_unified_function_row(&forged.encode_to_vec()).is_err());
        }
        assert!(NamedFunctionText::authored_foreign("\u{200e}/* extern */ { true }").unwrap().is_none());
        for wrong in [
            named.text.replace("\"C\"", ""),
            named.text.replace("\"C\"", "\"system\""),
            named.text.replace("\"C\"", "\"C\"suffix"),
            named.text.replace("shared_library_first", "native_package"),
            named.text.replace("dispatch", "unbound.name"),
            named.text.replace(";", " version \"1\";"),
            format!("{} {}", named.text, named.text),
        ] {
            assert!(NamedFunctionText::authored_foreign(&wrong).is_err(), "{wrong}");
            let mut forged = wire.clone();
            forged.canonical_text.as_mut().unwrap().text = Some(wrong);
            assert!(decode_unified_function_row(&forged.encode_to_vec()).is_err());
        }
        for index in 0..9 {
            let mut forged = wire.clone();
            let text = forged.canonical_text.as_mut().unwrap();
            match index {
                0 => text.version = None,
                1 => text.version = Some(2),
                2 => text.text = Some(source.into()),
                3 => text.scalar_signature = Some("unsafe () -> I32".into()),
                4 => forged.body_hash = Some("ef".repeat(32)),
                5 => forged.impl_hash = Some("ef".repeat(32)),
                6 => forged.function_signature_hash = Some("ef".repeat(32)),
                7 => forged.canonical_body = Some(wire_ast(&function.canonical_body).unwrap()),
                _ => forged.arch = Some("aarch64".into()),
            }
            assert!(decode_unified_function_row(&forged.encode_to_vec()).is_err(), "{index}");
        }
    }

    fn with_text(f: &SemanticFunction, text: crate::named_function_text::NamedFunctionText) -> SemanticFunction {
        SemanticFunction::from_projection(&f.function_signature_hash, f.canonical_body.clone(),
            &f.provided_contract_hash, &f.arch, &f.os, Some(text)).unwrap()
    }

    fn new_function(signature: &str, ast: &Value, contract: &str, arch: &str, os: &str) -> SemanticFunction {
        SemanticFunction::new(signature, ast.clone(), contract, arch, os).unwrap()
    }

    #[test]
    fn only_a_validated_semantic_body_has_the_extended_depth_budget() {
        let envelope = |depth: usize| {
            let mut value = json!({"kind":"bool","value":true});
            // Five edges from the envelope root to the leaf Boolean.
            for _ in 5..depth {
                value = json!({"kind":"logical_not","operand":value});
            }
            json!({"encoding_version":1,"body":{"parameters":[],"result":"bool",
                "statements":[{"kind":"return","value":value}]}})
        };
        let row = |depth| {
            let function = new_function(&"ab".repeat(32), &envelope(depth), &"cd".repeat(32), "", "");
            let key = function.impl_hash.clone();
            (key, function.to_row().unwrap())
        };
        for depth in [24, 25, 27, 28, 32, 33, 36] {
            let (key, logical) = row(depth);
            let wire = encode_unified_function_row(&key, &logical).unwrap();
            let (decoded_key, decoded) = decode_unified_function_row(&wire).unwrap();
            assert_eq!(decoded_key, key);
            assert_eq!(decoded, logical);
            assert_eq!(content_hash(&key, &logical).unwrap(), content_hash(&key, &decoded).unwrap());
            assert_eq!(content_hash("other", &json!({"entries":envelope(depth)})).is_ok(), depth <= 24);
        }
        let (key, mut forged) = row(33);
        forged["body_hash"] = json!("01".repeat(32));
        assert!(content_hash(&key, &forged).is_err());
        assert!(content_hash("other", &json!({"canonical_body":envelope(25)})).is_err());
        let too_deep = envelope(37);
        assert!(crate::semantic_identity::body_hash(&too_deep).is_err());
        assert!(crate::canonical_ast::decode_body(&serde_json::to_vec(&too_deep).unwrap()).is_err());
    }

    #[test]
    fn canonical_function_records_round_trip_byte_exact() {
        // Pinned canonical bytes were generated with an independent Python
        // Protobuf encoder using the ordered StoredValue tree. The portable
        // row keeps both empty target columns present on the wire.
        let signature = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let function = new_function(&signature, &scalar_envelope(42), &contract, "", "");
        let key = function.impl_hash.clone();
        let logical = function.to_row().unwrap();
        let raw = encode_unified_function_row(&key, &logical).unwrap();
        let wire1 = concat!(
            "0a40633135363561666361616466326262336333353363633530303834396665",
            "6137383835356136383439366165353935326234363361623737663638633062",
            "6631124061626162616261626162616261626162616261626162616261626162",
            "6162616261626162616261626162616261626162616261626162616261626162",
            "616261621a6c080112684801520e0a0a706172616d65746572734001520d0a06",
            "726573756c743a0369363452450a0a73746174656d656e747340015235480152",
            "0e0a046b696e643a0672657475726e52210a0576616c75654801520b0a046b69",
            "6e643a0369363452090a0576616c7565282a2240326330613765663637363362",
            "6562363364666538323763393966323662326232353765356634356135343632",
            "32333231666664363963636138393062316163622a4063646364636463646364",
            "6364636463646364636463646364636463646364636463646364636463646364",
            "6364636463646364636463646364636463646364636432003a00",
        );
        assert_eq!(hex::encode(&raw), wire1);
        assert_eq!(decode_unified_function_row(&raw).unwrap(), (key.clone(), logical.clone()));

        // BodyHash still uses the canonical logical envelope (U-FN-2).
        let body_bytes = crate::canonical_ast::encode_body(&logical["canonical_body"]).unwrap();
        let mut material = b"llmlang-semantic-ast/v1\0".to_vec();
        material.extend_from_slice(&body_bytes);
        assert_eq!(function.body_hash, hex::encode(Sha256::digest(&material)));

        // The physical key must match the revision.
        assert!(encode_unified_function_row(&"12".repeat(32), &logical).is_err());
        assert!(encode_unified_function_row("", &logical).is_err());
    }

    #[test]
    fn foreign_records_carry_the_envelope_as_their_single_encoding() {
        // The foreign declaration stays inside the canonical AST envelope
        // (owner decision, 2026-12-12); the record adds no second encoding
        // and the restricted target scope enters ImplHash only.
        let signature = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let declaration = ForeignDeclaration {
            library: "System".into(),
            kind: ImportType::SharedLibraryOnly,
            symbol: "write".into(),
            calling_convention: "C".into(),
        };
        let function = new_function(&signature, &declaration.canonical_body().unwrap(),
            &contract, "x86_64", "linux");
        let logical = function.to_row().unwrap();
        let raw = encode_unified_function_row(&function.impl_hash, &logical).unwrap();
        let wire2 = concat!(
            "0a40363163363137343035373139353038383866323732623861303961316233",
            "6237613462613236323430396530646661386166333235393630306631383536",
            "6630124061626162616261626162616261626162616261626162616261626162",
            "6162616261626162616261626162616261626162616261626162616261626162",
            "616261621a5f08011a5b480152160a1163616c6c696e67436f6e76656e74696f",
            "6e3a014352110a076c6962726172793a0653797374656d520f0a0673796d626f",
            "6c3a057772697465521b0a04747970653a137368617265645f6c696272617279",
            "5f6f6e6c79224064363661323561336433306237353637633465623562333162",
            "3164353736366461326565666134616132313035343036643237323063323830",
            "663338623061652a406364636463646364636463646364636463646364636463",
            "6463646364636463646364636463646364636463646364636463646364636463",
            "64636463646364636432067838365f36343a056c696e7578",
        );
        assert_eq!(hex::encode(&raw), wire2);
        assert_eq!(decode_unified_function_row(&raw).unwrap(),
            (function.impl_hash.clone(), logical.clone()));

        // Strict rejection: an unsupported convention, a missing convention
        // field and a package-slot reference fail with no fallback (U-FN-10).
        // The strict rejection happens inside `encode_body`, before any hash
        // is computed, so no envelope form reaches identity.
        let unsupported = json!({"encoding_version":1,"foreign":{
            "library": "System", "symbol": "write", "type": "shared_library_only",
            "callingConvention": "Pascal"}});
        assert!(SemanticFunction::new(&signature, unsupported, &contract, "x86_64", "linux")
            .is_err());
        let missing = json!({"encoding_version":1,"foreign":{
            "library": "System", "symbol": "write", "type": "shared_library_only"}});
        assert!(SemanticFunction::new(&signature, missing, &contract, "", "").is_err());
        let package_slot = json!({"encoding_version":1,"foreign":{
            "library": "exact.package", "symbol": "write", "type": "native_package",
            "callingConvention": "C"}});
        assert!(SemanticFunction::new(&signature, package_slot, &contract, "", "").is_err());
    }

    #[test]
    fn function_wire_rejects_substituted_identity_and_unknown_fields() {
        let signature = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let function = new_function(&signature, &scalar_envelope(42), &contract, "", "");
        let raw = encode_unified_function_row(&function.impl_hash, &function.to_row().unwrap())
            .unwrap();

        // Unknown and duplicated Protobuf fields break the canonical bytes.
        let mut unknown = raw.clone();
        unknown.extend([0x4a, 0x01, 0x01]); // unknown field 9
        assert!(decode_unified_function_row(&unknown).is_err());
        let mut duplicate = raw.clone();
        duplicate.extend([0x0a, 0x01, b'x']); // duplicate field 1
        assert!(decode_unified_function_row(&duplicate).is_err());
        assert!(decode_unified_function_row(&[]).is_err());

        // Every column is required, including the empty target wildcards.
        let decoded = wire::SemanticFunctionRecord::decode(raw.as_slice()).unwrap();
        for (name, record) in [
            ("impl_hash", wire::SemanticFunctionRecord { impl_hash: None, ..decoded.clone() }),
            ("function_signature_hash", wire::SemanticFunctionRecord {
                function_signature_hash: None, ..decoded.clone() }),
            ("canonical_body", wire::SemanticFunctionRecord {
                canonical_body: None, ..decoded.clone() }),
            ("body_hash", wire::SemanticFunctionRecord { body_hash: None, ..decoded.clone() }),
            ("provided_contract_hash", wire::SemanticFunctionRecord {
                provided_contract_hash: None, ..decoded.clone() }),
            ("arch", wire::SemanticFunctionRecord { arch: None, ..decoded.clone() }),
            ("os", wire::SemanticFunctionRecord { os: None, ..decoded.clone() }),
        ] {
            assert!(decode_unified_function_row(&record.encode_to_vec()).is_err(), "{name}");
        }

        // A substituted BodyHash or ImplHash fails the re-derivation.
        let tampered_body_hash = wire::SemanticFunctionRecord {
            body_hash: Some("12".repeat(32)), ..decoded.clone()
        };
        assert!(decode_unified_function_row(&tampered_body_hash.encode_to_vec()).is_err());
        let tampered_impl_hash = wire::SemanticFunctionRecord {
            impl_hash: Some("12".repeat(32)), ..decoded.clone()
        };
        assert!(decode_unified_function_row(&tampered_impl_hash.encode_to_vec()).is_err());

        // A different body under the carried hashes fails both re-derivations.
        let other_body = wire_ast(&scalar_envelope(43)).unwrap();
        let substituted_body = wire::SemanticFunctionRecord {
            canonical_body: Some(other_body.clone()), ..decoded.clone()
        };
        assert!(decode_unified_function_row(&substituted_body.encode_to_vec()).is_err());
        let substituted_with_hash = wire::SemanticFunctionRecord {
            canonical_body: Some(other_body),
            body_hash: Some(new_function(&signature, &scalar_envelope(43), &contract, "", "")
                .body_hash),
            ..decoded.clone()
        };
        assert!(decode_unified_function_row(&substituted_with_hash.encode_to_vec()).is_err());

        let mut reversed = decoded.clone();
        let Some(wire::semantic_ast::Implementation::Body(tree)) =
            &mut reversed.canonical_body.as_mut().unwrap().implementation else { panic!() };
        tree.children.reverse();
        assert!(decode_unified_function_row(&reversed.encode_to_vec()).is_err());

        let mut missing = decoded.clone();
        missing.canonical_body.as_mut().unwrap().encoding_version = None;
        assert!(decode_unified_function_row(&missing.encode_to_vec()).is_err());

        let mut unsupported = decoded.clone();
        unsupported.canonical_body.as_mut().unwrap().encoding_version = Some(2);
        assert!(decode_unified_function_row(&unsupported.encode_to_vec()).is_err());

        // In development the former length-delimited field carried JSON.
        // A matching BodyHash must never allow that form into storage.
        let mut old = decoded;
        old.canonical_body = None;
        let mut legacy = old.encode_to_vec();
        let bytes = crate::canonical_ast::encode_body(&scalar_envelope(42)).unwrap();
        prost::encoding::bytes::encode(3, &bytes, &mut legacy);
        assert!(decode_unified_function_row(&legacy).is_err());
    }

    #[test]
    fn function_wire_preserves_signed_integer_extremes() {
        for value in [i64::MIN, -1, 0, i64::MAX] {
            let function = new_function(&"ab".repeat(32), &scalar_envelope(value), &"cd".repeat(32), "", "");
            let row = function.to_row().unwrap();
            let raw = encode_unified_function_row(&function.impl_hash, &row).unwrap();
            assert_eq!(decode_unified_function_row(&raw).unwrap(), (function.impl_hash, row));
        }
    }

    #[test]
    fn historical_function_records_keep_their_exact_bytes() {
        // The V15 and V16 FUNCTIONS dumps keep the source-text FunctionRecord
        // and V17 keeps the CanonicalFunctionBody message; the pinned bytes
        // were generated with an independent Python Protobuf encoder and
        // protect the historical encodings from the unified increments.
        let signature = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let impl_hash = "11".repeat(32);
        let source_row = json!({
            "impl_hash": impl_hash.clone(), "function_signature_hash": signature.clone(),
            "canonical_body": "{ 2 }", "provided_contract_hash": contract.clone(),
            "arch": "", "os": "",
        });
        let pinned_source = concat!(
            "1240313131313131313131313131313131313131313131313131313131313131",
            "3131313131313131313131313131313131313131313131313131313131313131",
            "313122057b2032207d2a40636463646364636463646364636463646364636463",
            "6463646364636463646364636463646364636463646364636463646364636463",
            "6463646364636463646364324061626162616261626162616261626162616261",
            "6261626162616261626162616261626162616261626162616261626162616261",
            "626162616261626162616261623a004200",
        );
        for profile in [WireProfile::V15, WireProfile::V16] {
            let record = TableRecord::new_for(profile, "functions", &impl_hash, &source_row)
                .unwrap();
            assert_eq!(hex::encode(record.encode_to_vec()), pinned_source, "{profile:?}");
            let (_, key, decoded) =
                TableRecord::parse_for(profile, "functions", &record.encode_to_vec()).unwrap();
            assert_eq!((key, decoded), (impl_hash.clone(), source_row.clone()), "{profile:?}");
        }

        // V17 keeps the message-based source and foreign envelopes.
        let record = TableRecord::new_for(WireProfile::V17, "functions", &impl_hash, &source_row)
            .unwrap();
        let pinned_v17_source = concat!(
            "1240313131313131313131313131313131313131313131313131313131313131",
            "3131313131313131313131313131313131313131313131313131313131313131",
            "313122070a057b2032207d2a4063646364636463646364636463646364636463",
            "6463646364636463646364636463646364636463646364636463646364636463",
            "6463646364636463646364636432406162616261626162616261626162616261",
            "6261626162616261626162616261626162616261626162616261626162616261",
            "6261626162616261626162616261623a004200",
        );
        assert_eq!(hex::encode(record.encode_to_vec()), pinned_v17_source);
        let foreign_row = json!({
            "impl_hash": impl_hash.clone(), "function_signature_hash": signature.clone(),
            "canonical_body": {"foreign": {"import_hash": "ef".repeat(32), "symbol": "write"}},
            "provided_contract_hash": contract.clone(), "arch": "x86_64", "os": "linux",
        });
        let record = TableRecord::new_for(WireProfile::V17, "functions", &impl_hash, &foreign_row)
            .unwrap();
        let pinned_v17_foreign = concat!(
            "1240313131313131313131313131313131313131313131313131313131313131",
            "3131313131313131313131313131313131313131313131313131313131313131",
            "3131224b12490a40656665666566656665666566656665666566656665666566",
            "6566656665666566656665666566656665666566656665666566656665666566",
            "6566656665666566120577726974652a40636463646364636463646364636463",
            "6463646364636463646364636463646364636463646364636463646364636463",
            "6463646364636463646364636463646364324061626162616261626162616261",
            "6261626162616261626162616261626162616261626162616261626162616261",
            "626162616261626162616261626162616261623a067838365f363442056c696e",
            "7578",
        );
        assert_eq!(hex::encode(record.encode_to_vec()), pinned_v17_foreign);

        // The unified row codec rejects every historical shape (rules R-3
        // and R-5), and the historical records never admit a unified row.
        let unified_row = new_function(&signature, &scalar_envelope(42), &contract, "", "")
            .to_row().unwrap();
        assert!(encode_unified_function_row(&impl_hash, &source_row).is_err());
        assert!(encode_unified_function_row(&impl_hash, &foreign_row).is_err());
        assert!(decode_unified_function_row(&hex::decode(pinned_source).unwrap()).is_err());
        let unified_key = unified_row["impl_hash"].as_str().unwrap().to_owned();
        assert!(TableRecord::new_for(WireProfile::Unified, "functions", &unified_key, &unified_row)
            .is_err());
        let source_key = source_row["impl_hash"].as_str().unwrap().to_owned();
        assert!(TableRecord::new_for(WireProfile::Unified, "functions", &source_key, &source_row)
            .is_err());
    }
}

#[cfg(test)]
mod unified_version_wire_tests {
    use super::*;
    use crate::selected_manifest::SelectedManifest;

    fn empty_manifest(profile: &str) -> SelectedManifest {
        SelectedManifest {
            profile: profile.into(),
            implementations: vec![], interfaces: vec![], bindings: vec![],
            structure_bindings: vec![], imports: vec![], exports: vec![],
            constants: vec![], structures: vec![], static_variables: vec![],
            contract_requests: vec![], roots: vec![],
        }
    }

    fn version_row(manifest: &SelectedManifest) -> (String, Value) {
        let version_hash = manifest.version_hash().unwrap();
        let row = json!({
            "version_hash": version_hash,
            "selected_manifest": manifest.projection().unwrap(),
        });
        (version_hash, row)
    }

    #[test]
    fn canonical_version_records_round_trip_byte_exact() {
        // Pinned canonical bytes were generated with an independent Python
        // Protobuf encoder. Only the profile is present for an empty selection.
        let manifest = empty_manifest("2.5.8.1.1");
        let (version_hash, row) = version_row(&manifest);
        let raw = encode_unified_version_row(&version_hash, &row).unwrap();
        let pinned = concat!(
            "0a40323236333431373636333637666632623237613861373434396561636164",
            "3631316135373963363666306533313638636266363730643031366466383337",
            "6461120b0a09322e352e382e312e31",
        );
        assert_eq!(hex::encode(&raw), pinned);
        assert_eq!(
            decode_unified_version_row(&raw).unwrap(),
            (version_hash.clone(), row.clone()),
        );

        // The logical VersionHash stays unchanged across storage encodings.
        assert_eq!(version_hash, manifest.version_hash().unwrap());

        // The physical key must match the revision.
        assert!(encode_unified_version_row(&"12".repeat(32), &row).is_err());
        assert!(encode_unified_version_row("", &row).is_err());
    }

    #[test]
    fn version_wire_preserves_every_root_role_request_text_and_export_slot() {
        use crate::selected_manifest::{ContractRequest, Export, SemanticRoot};

        let mut manifest = empty_manifest("2.5.8.1.1");
        manifest.implementations.push("11".repeat(32));
        manifest.constants.push("22".repeat(32));
        manifest.contract_requests.push(ContractRequest {
            contract_hash: "33".repeat(32),
            user_request_texts: ["".into(), " simple ".into(), "Δ\n".into()].into(),
        });
        manifest.interfaces.push("44".repeat(32));
        manifest.exports.push(Export {
            interface_hash: "44".repeat(32),
            declaration: serde_json::from_value(json!({
                "abi": crate::LINUX_X86_64_C_ABI,
                "symbol": "llmlang_c_example",
                "signature": {
                    "parameters": [null, "int", {"name": "size", "alias": "size_t"}],
                    "result": null,
                }
            })).unwrap(),
        });
        manifest.roots = vec![
            SemanticRoot::EntryPoint { impl_hash: "11".repeat(32) },
            SemanticRoot::Constant { constant_hash: "22".repeat(32) },
            SemanticRoot::ContractRequest { contract_hash: "33".repeat(32) },
            SemanticRoot::StructureType { type_hash: "55".repeat(32) },
            SemanticRoot::StructureLayout { layout_hash: "66".repeat(32) },
        ];
        let (hash, row) = version_row(&manifest);
        let raw = encode_unified_version_row(&hash, &row).unwrap();
        assert_eq!(decode_unified_version_row(&raw).unwrap(), (hash, row));

        // Duplicating a request inside the message cannot be normalized away
        // by the logical BTreeSet before canonical wire comparison.
        let mut decoded = wire::SelectedVersionRecord::decode(raw.as_slice()).unwrap();
        let requests = &mut decoded.selected_manifest.as_mut().unwrap().contract_requests;
        requests[0].user_request_texts.insert(0, String::new());
        assert!(decode_unified_version_row(&decoded.encode_to_vec()).is_err());
    }

    #[test]
    fn version_wire_rejects_substitution_and_noncanonical_documents() {
        let manifest = empty_manifest("2.5.8.1.1");
        let (version_hash, row) = version_row(&manifest);
        let raw = encode_unified_version_row(&version_hash, &row).unwrap();

        // Unknown and duplicated Protobuf fields break the canonical bytes.
        let mut unknown = raw.clone();
        unknown.extend([0x1a, 0x01, 0x01]); // unknown field 3
        assert!(decode_unified_version_row(&unknown).is_err());
        let mut duplicate = raw.clone();
        duplicate.extend([0x0a, 0x01, b'x']); // duplicate field 1
        assert!(decode_unified_version_row(&duplicate).is_err());
        assert!(decode_unified_version_row(&[]).is_err());

        // Every column is required.
        let decoded = wire::SelectedVersionRecord::decode(raw.as_slice()).unwrap();
        for (name, record) in [
            ("version_hash", wire::SelectedVersionRecord {
                version_hash: None, ..decoded.clone() }),
            ("selected_manifest", wire::SelectedVersionRecord {
                selected_manifest: None, ..decoded.clone() }),
        ] {
            assert!(decode_unified_version_row(&record.encode_to_vec()).is_err(), "{name}");
        }

        // A substituted VersionHash, and tampered manifest bytes under the
        // carried hash, fail the recomputation (U-VER-2).
        let tampered_hash = wire::SelectedVersionRecord {
            version_hash: Some("12".repeat(32)), ..decoded.clone()
        };
        assert!(decode_unified_version_row(&tampered_hash.encode_to_vec()).is_err());
        let mut tampered = decoded.clone();
        tampered.selected_manifest.as_mut().unwrap().profile = Some("2.5.9.1.1".into());
        assert!(decode_unified_version_row(&tampered.encode_to_vec()).is_err());

        let mut missing = decoded.clone();
        missing.selected_manifest.as_mut().unwrap().profile = None;
        assert!(decode_unified_version_row(&missing.encode_to_vec()).is_err());

        let mut unknown_role = decoded.clone();
        unknown_role.selected_manifest.as_mut().unwrap().roots.push(wire::SelectedRoot { role: None });
        assert!(decode_unified_version_row(&unknown_role.encode_to_vec()).is_err());

        // Rehashing an unsorted list or a duplicate cannot turn it into
        // the canonical selection. Validate both directions (U-VER-3).
        for entries in [vec!["ef".repeat(32), "ab".repeat(32)], vec!["ab".repeat(32); 2]] {
            let mut document = row["selected_manifest"].clone();
            document["implementations"] = json!(entries);
            let mut bytes = Vec::new();
            canonical_json(&document, &mut bytes).unwrap();
            let hash = crate::selected_manifest::version_hash_bytes(&bytes);
            let record = wire::SelectedVersionRecord {
                version_hash: Some(hash.clone()),
                selected_manifest: Some(wire::SelectedManifestRecord::read(Some(&document)).unwrap()),
            };
            assert!(decode_unified_version_row(&record.encode_to_vec()).is_err());
            let forged = json!({"version_hash": hash, "selected_manifest": document});
            assert!(encode_unified_version_row(&hash, &forged).is_err());
        }

        let mut extra = row.clone();
        extra["selected_manifest"]["derived"] = json!([]);
        assert!(encode_unified_version_row(&version_hash, &extra).is_err());

        // Reject the old JSON payload even with its correct VersionHash.
        let mut legacy = wire::SelectedVersionRecord {
            version_hash: Some(version_hash.clone()), selected_manifest: None,
        }.encode_to_vec();
        let (_, bytes) = parse_unified_selected_manifest(&row["selected_manifest"]).unwrap();
        prost::encoding::bytes::encode(2, &bytes, &mut legacy);
        assert!(decode_unified_version_row(&legacy).is_err());

        // The logical row has exactly the two unified columns: a historical
        // version label or binding hash fails, and the historical record
        // never admits a unified row (rules R-3 and R-5).
        let historical = json!({
            "version_hash": "33".repeat(32), "version": "v", "binding_hash": "44".repeat(32),
        });
        assert!(encode_unified_version_row(&"33".repeat(32), &historical).is_err());
        let mut extended = row.clone();
        extended["version"] = json!("v");
        assert!(encode_unified_version_row(&version_hash, &extended).is_err());
        let pinned = concat!(
            "1240333333333333333333333333333333333333333333333333333333333333",
            "3333333333333333333333333333333333333333333333333333333333333333",
            "33331a0176224034343434343434343434343434343434343434343434343434",
            "3434343434343434343434343434343434343434343434343434343434343434",
            "34343434343434",
        );
        assert!(decode_unified_version_row(&hex::decode(pinned).unwrap()).is_err());
        let historical_record = TableRecord::new_for(
            WireProfile::V15, "versions", &"33".repeat(32), &historical).unwrap();
        assert_eq!(hex::encode(historical_record.encode_to_vec()), pinned);
        assert!(TableRecord::new_for(WireProfile::Unified, "versions", &"33".repeat(32), &historical)
            .is_err());
        assert!(TableRecord::new_for(WireProfile::Unified, "versions", &version_hash, &row)
            .is_err());
    }
}

#[cfg(test)]
mod unified_interface_wire_tests {
    use super::*;

    #[test]
    fn unified_interface_commits_to_the_prototype_and_preserves_historical_bytes() {
        let name = "org.example.read";
        let contract = "ab".repeat(32);
        let prototype = "cd".repeat(32);
        // Independently computed SHA-256 over domain, NUL and sorted compact JSON.
        let key = "3c0595e6d4dd13e82c1ed0e506a2bc58d8dfa29be8f34fd25f1353237b62c2f4";
        let old_key = "7935cca620d6f9056bff53f4174939e3393aa9e89bcfd31c8982cca28221ea4c";
        assert_eq!(crate::semantic_identity::interface_hash(name, &contract, &prototype).unwrap(), key);
        let row = json!({
            "interface_hash":key, "name":name, "public_contract_hash":contract,
            "function_signature_hash":prototype,
        });
        let record = TableRecord::new_for(WireProfile::Unified, "interfaces", key, &row).unwrap();
        let bytes = record.encode_to_vec();
        // Fields 2, 3, 4 and 5, length-delimited. Field 1 remains reserved.
        let prefix = |hash: &str| format!("\x12@{hash}\x1a\x10{name}\x22@{contract}");
        assert_eq!(bytes, format!("{}\x2a@{prototype}", prefix(key)).into_bytes());
        assert_eq!(record.proto_json()["functionSignatureHash"], prototype);
        let (_, actual_key, actual) = TableRecord::parse_for(WireProfile::Unified, "interfaces", &bytes).unwrap();
        assert_eq!(actual_key, key);
        assert_eq!(actual, row);
        let historical = prefix(old_key).into_bytes();
        for profile in [WireProfile::V15, WireProfile::V16, WireProfile::V17] {
            let (old, _, _) = TableRecord::parse_for(profile, "interfaces", &historical).unwrap();
            assert_eq!(old.encode_to_vec(), historical);
            assert!(TableRecord::parse_for(profile, "interfaces", &bytes).is_err());
            assert!(TableRecord::new_for(profile, "interfaces", key, &row).is_err());
        }
        assert!(TableRecord::parse_for(WireProfile::Unified, "interfaces", &historical).is_err());
    }
}

#[cfg(test)]
mod unified_static_variable_wire_tests {
    use super::*;

    fn static_row() -> (String, Value) {
        let structure = "cd".repeat(32);
        let initializer = r#"call("abababababababababababababababababababababababababababababababab", "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd")"#;
        let key = crate::semantic_identity::static_revision_key(
            "example.pkg", "counter", &structure, initializer,
        ).unwrap();
        (key, json!({
            "name": "counter", "struct_impl_hash": structure, "canonical_initializer": initializer,
        }))
    }

    #[test]
    fn canonical_static_variable_records_round_trip_byte_exact() {
        // Pinned canonical bytes were generated with an independent Python
        // Protobuf encoder over three columns and key metadata in tag order
        // (specification sections 4.6 and 5.8); the table is new in the
        // unified profile and no historical reader admits the message.
        let (key, row) = static_row();
        let record = TableRecord::new_for(WireProfile::Unified, "static_variables", &key, &row)
            .unwrap();
        let pinned = "1207636f756e7465721a4063646364636463646364636463646364636463646364636463646364636463646364636463646364636463646364636463646364636463646364636463646364228c0163616c6c282261626162616261626162616261626162616261626162616261626162616261626162616261626162616261626162616261626162616261626162616261626162222c20226364636463646364636463646364636463646364636463646364636463646364636463646364636463646364636463646364636463646364636463646364636422292a0b6578616d706c652e706b67";
        assert_eq!(hex::encode(record.encode_to_vec()), pinned);
        let (parsed, parsed_key, parsed_row) = TableRecord::parse_for(
            WireProfile::Unified, "static_variables", &record.encode_to_vec(),
        ).unwrap();
        assert_eq!((parsed_key, parsed_row), (key.clone(), row.clone()));
        assert_eq!(parsed.encode_to_vec(), record.encode_to_vec());

        // The Protobuf JSON projection uses the lower camelCase members of
        // specification section 5.9.
        assert_eq!(record.proto_json(), json!({
            "package": "example.pkg",
            "name": "counter",
            "structImplHash": "cd".repeat(32),
            "canonicalInitializer": r#"call("abababababababababababababababababababababababababababababababab", "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd")"#,
        }));

        // The physical key must match the revision (T-2).
        assert!(TableRecord::new_for(
            WireProfile::Unified, "static_variables", &"12".repeat(32), &row,
        ).is_err());
        assert!(TableRecord::new_for(WireProfile::Unified, "static_variables", "", &row).is_err());

        // A historical reader rejects the table by name: no arm carries a
        // historical profile, so the table never decodes under one (rules
        // R-2, R-3 and R-5).
        for profile in [WireProfile::V15, WireProfile::V16, WireProfile::V17] {
            assert!(TableRecord::new_for(profile, "static_variables", &key, &row).is_err());
            assert!(TableRecord::parse_for(profile, "static_variables", &record.encode_to_vec())
                .is_err());
        }
    }

    #[test]
    fn static_variable_wire_rejects_missing_columns_and_unknown_fields() {
        let (key, row) = static_row();
        let raw = TableRecord::new_for(WireProfile::Unified, "static_variables", &key, &row)
            .unwrap()
            .encode_to_vec();

        // Unknown and duplicated Protobuf fields break the canonical bytes
        // (T-6), and the empty record misses every required column (T-3).
        let mut unknown = raw.clone();
        unknown.extend([0x0a, 0x01, 0x01]); // obsolete field 1
        assert!(TableRecord::parse_for(WireProfile::Unified, "static_variables", &unknown).is_err());
        let mut duplicate = raw.clone();
        duplicate.extend([0x12, 0x01, b'x']); // duplicate field 2
        assert!(TableRecord::parse_for(WireProfile::Unified, "static_variables", &duplicate).is_err());
        assert!(TableRecord::parse_for(WireProfile::Unified, "static_variables", &[]).is_err());

        // Every column is required.
        let decoded = wire::StaticVariableRecord::decode(raw.as_slice()).unwrap();
        for (name, record) in [
            ("package", wire::StaticVariableRecord {
                package: None, ..decoded.clone() }),
            ("name", wire::StaticVariableRecord { name: None, ..decoded.clone() }),
            ("struct_impl_hash", wire::StaticVariableRecord {
                struct_impl_hash: None, ..decoded.clone() }),
            ("canonical_initializer", wire::StaticVariableRecord {
                canonical_initializer: None, ..decoded.clone() }),
        ] {
            assert!(
                TableRecord::parse_for(WireProfile::Unified, "static_variables", &record.encode_to_vec())
                    .is_err(),
                "{name}",
            );
        }

        // Both the revision suffix and structure pin require a digest (T-4).
        let mut stale = row.clone();
        stale["canonical_initializer"] = json!("Pair { first: 1, second: 0 }");
        assert!(TableRecord::new_for(WireProfile::Unified, "static_variables", &key, &stale).is_err());
        assert!(TableRecord::new_for(WireProfile::Unified, "static_variables", "bad-key", &row).is_err());
        let mut malformed = row;
        malformed["struct_impl_hash"] = json!("12".repeat(31));
        assert!(TableRecord::new_for(WireProfile::Unified, "static_variables", &key, &malformed).is_err());
    }
}

/// Compute the logical Content Hash independently of the table encoding.
pub fn content_hash(key: &str, row: &Value) -> Result<String> {
    content_hash_in(key, row, None)
}

pub(crate) fn content_hash_in(key: &str, row: &Value, scope: Option<&crate::hosted_vector::SelectedDispatch>) -> Result<String> {
    if key.is_empty() {
        return Err(invalid("record key is empty"));
    }
    let fields = row.as_object().ok_or_else(|| invalid("record content must be an object"))?;
    let mut extended_body = false;
    for (column, value) in fields {
        if let Err(error) = validate_logical_value(value, 0) {
            if column != "canonical_body" || !fields.contains_key("body_hash") {
                return Err(error);
            }
            validate_ast_value(value)?;
            extended_body = true;
        }
    }
    // Only an actual canonical FUNCTIONS record may exceed the ordinary
    // column depth. Check all fields before cloning the row for admission.
    if let Some(selected) = scope {
        selected.encode_staged(key, row)?;
    } else if extended_body {
        crate::semantic_identity::SemanticFunction::from_row(key, row)?;
    }
    Ok(hex::encode(digest(key, row)?))
}

// Keep the existing limit for ordinary logical values. Unified function
// bodies travel in a single byte field, with their own closed AST grammar.
// The deepest measured published libm projection uses 33 edges.
pub(crate) fn validate_ast_value(value: &Value) -> Result<()> {
    validate_bounded_value(value, 0, 36)
}

fn validate_logical_value(value: &Value, depth: usize) -> Result<()> {
    validate_bounded_value(value, depth, 24)
}

fn validate_bounded_value(value: &Value, depth: usize, limit: usize) -> Result<()> {
    if depth > limit {
        return Err(invalid("record exceeds nesting limit"));
    }
    match value {
        Value::Number(number) if number.as_i64().is_none() && number.as_u64().is_none() => {
            // Floating-point literal bits legitimately use the full U64
            // range (ADR-047); widening this check admits more values and
            // never rejects a previously accepted record.
            return Err(invalid("record number must be a 64-bit integer"));
        }
        Value::Array(values) => {
            for child in values {
                validate_bounded_value(child, depth + 1, limit)?;
            }
        }
        Value::Object(fields) => {
            for child in fields.values() {
                validate_bounded_value(child, depth + 1, limit)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn canonical_json(value: &Value, output: &mut Vec<u8>) -> Result<()> {
    match value {
        Value::Object(fields) => {
            output.push(b'{');
            let fields: std::collections::BTreeMap<_, _> = fields.iter().collect();
            for (index, (key, value)) in fields.into_iter().enumerate() {
                if index > 0 {
                    output.push(b',');
                }
                serde_json::to_writer(&mut *output, key)?;
                output.push(b':');
                canonical_json(value, output)?;
            }
            output.push(b'}');
        }
        Value::Array(values) => {
            output.push(b'[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    output.push(b',');
                }
                canonical_json(value, output)?;
            }
            output.push(b']');
        }
        _ => serde_json::to_writer(output, value)?,
    }
    Ok(())
}

pub(crate) fn digest(key: &str, row: &Value) -> Result<[u8; 32]> {
    // The immutable physical suffix never enters the T-5 preimage.
    let logical;
    let key = if row.get("canonical_initializer").is_some() && key.starts_with('[') && serde_json::from_str::<[String;3]>(key).is_ok() {
        let (owner, selection) = crate::semantic_identity::static_revision(key)?;
        logical = serde_json::to_string(&(owner, selection.name))?;
        &logical
    } else { key };
    let mut material = b"llmlang-spg-content/v1\0".to_vec();
    // Emit the same sorted envelope without cloning the complete row.
    crate::record_checks::measure("content digest", || {
        material.extend_from_slice(br#"{"content":"#);
        canonical_json(row, &mut material)?;
        material.extend_from_slice(br#","key":"#);
        serde_json::to_writer(&mut material, key)?;
        material.push(b'}');
        Ok(Sha256::digest(material).into())
    })
}

trait Column: Sized {
    fn read(value: Option<&Value>) -> Result<Self>;
    fn logical(&self) -> Result<Option<Value>>;
    fn proto_json(&self) -> Option<Value>;
}

impl<T: Column> Column for Option<T> {
    fn read(value: Option<&Value>) -> Result<Self> {
        value.map(|value| T::read(Some(value))).transpose()
    }

    fn logical(&self) -> Result<Option<Value>> {
        match self {
            Some(value) => value.logical(),
            None => Ok(None),
        }
    }

    fn proto_json(&self) -> Option<Value> {
        self.as_ref().and_then(T::proto_json)
    }
}

impl<T: Column> Column for Vec<T> {
    fn read(value: Option<&Value>) -> Result<Self> {
        value
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("expected array column"))?
            .iter()
            .map(|element| T::read(Some(element)))
            .collect()
    }

    fn logical(&self) -> Result<Option<Value>> {
        let values = self
            .iter()
            .map(|element| {
                element
                    .logical()?
                    .ok_or_else(|| invalid("missing repeated column element"))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(Value::Array(values)))
    }

    fn proto_json(&self) -> Option<Value> {
        (!self.is_empty()).then(|| Value::Array(self.iter().filter_map(T::proto_json).collect()))
    }
}

// The generated repeated fields contain concrete strings or messages, so their
// individual element conversions use the same rules as present singular fields.
impl Column for wire::FeatureNames {
    fn read(value: Option<&Value>) -> Result<Self> {
        Ok(Self { names: Column::read(value)? })
    }
    fn logical(&self) -> Result<Option<Value>> { self.names.logical() }
    fn proto_json(&self) -> Option<Value> {
        Some(if self.names.is_empty() { serde_json::json!({}) }
             else { serde_json::json!({"names": self.names}) })
    }
}

impl Column for String {
    fn read(value: Option<&Value>) -> Result<Self> {
        value
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| invalid("expected string column"))
    }
    fn logical(&self) -> Result<Option<Value>> {
        Ok(self.proto_json())
    }
    fn proto_json(&self) -> Option<Value> {
        Some(json!(self))
    }
}

fn legacy_constant_scalar(scalar: wire::ConstantScalar) -> bool {
    use wire::ConstantScalar::{Bool, I8, I16, I32, I64, U8, U16, U32, U64};
    matches!(scalar, Bool | I8 | I16 | I32 | I64 | U8 | U16 | U32 | U64)
}

fn scalar_name(value: i32) -> Result<&'static str> {
    wire::ConstantScalar::try_from(value)
        .ok()
        .filter(|kind| legacy_constant_scalar(*kind))
        .map(|kind| kind.as_str_name())
        .ok_or_else(|| invalid("invalid constant scalar type"))
}

fn scalar_number(name: &str) -> Result<i32> {
    wire::ConstantScalar::from_str_name(name)
        .filter(|kind| legacy_constant_scalar(*kind))
        .map(|kind| kind as i32)
        .ok_or_else(|| invalid("invalid constant scalar type"))
}

fn native_scalar_token(kind: &str) -> &str {
    if kind == "Bool" { "BOOL" } else { kind }
}

fn semantic_scalar_token(kind: &str) -> &str {
    if kind == "BOOL" { "Bool" } else { kind }
}

/// Constant wire capabilities, independent of edition and manifest registration.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ConstantEncoding {
    Legacy,
    Utf8Literal,
}

impl wire::ConstantDeclaration {
    fn read_with_encoding(value: &Value, encoding: ConstantEncoding) -> Result<Self> {
        use super::{constant::{self, Declaration}, structure::CopyPolicy};
        use wire::{constant_declaration::Kind, constant_literal::Value as Scalar};

        let declaration: Declaration = serde_json::from_value(value.clone())?;
        let kind = match declaration {
            Declaration::Literal { kind, value } if kind == "Utf8" => {
                if encoding != ConstantEncoding::Utf8Literal {
                    return Err(invalid("Utf8 constants require an adopting repository profile"));
                }
                let text = value.as_str().ok_or_else(|| invalid("Utf8 constant requires a string value"))?;
                Kind::Literal(wire::ConstantLiteral {
                    r#type: wire::ConstantScalar::Utf8 as i32,
                    value: Some(Scalar::Utf8Value(text.to_owned())),
                })
            }
            Declaration::Literal { kind, value } => {
                constant::validate_literal(&kind, &value)?;
                let scalar = match kind.as_bytes().first() {
                    Some(b'B') => Scalar::BoolValue(value.as_bool().expect("validated Boolean")),
                    Some(b'I') => Scalar::SignedValue(
                        value.as_str().expect("validated signed integer")
                            .parse().expect("validated signed integer"),
                    ),
                    Some(b'U') => Scalar::UnsignedValue(
                        value.as_str().expect("validated unsigned integer")
                            .parse().expect("validated unsigned integer"),
                    ),
                    _ => return Err(invalid("invalid literal constant type")),
                };
                Kind::Literal(wire::ConstantLiteral {
                    r#type: scalar_number(native_scalar_token(&kind))?,
                    value: Some(scalar),
                })
            }
            Declaration::Enum { variants, copy_policy } => {
                super::structure::validate_variants(&variants)?;
                let variants = variants.into_iter().map(|variant| {
                    let payload = variant.payload.iter()
                        .map(|kind| scalar_number(native_scalar_token(kind)))
                        .collect::<Result<_>>()?;
                    Ok(wire::ConstantVariant { name: variant.name, payload })
                }).collect::<Result<_>>()?;
                Kind::Enumeration(wire::ConstantEnum {
                    copy_forbidden: copy_policy == CopyPolicy::Forbidden,
                    variants,
                })
            }
        };
        Ok(Self { kind: Some(kind) })
    }

    fn logical_with_encoding(&self, encoding: ConstantEncoding) -> Result<Value> {
        use super::{constant::{self, Declaration, Variant}, structure::CopyPolicy};
        use wire::{constant_declaration::Kind, constant_literal::Value as Scalar};

        let declaration = match self.kind.as_ref().ok_or_else(|| invalid("missing constant declaration kind"))? {
            Kind::Literal(literal) if literal.r#type == wire::ConstantScalar::Utf8 as i32 => {
                if encoding != ConstantEncoding::Utf8Literal {
                    return Err(invalid("Utf8 constants require an adopting repository profile"));
                }
                let Some(Scalar::Utf8Value(text)) = &literal.value else {
                    return Err(invalid("literal value does not match its constant scalar type"));
                };
                Declaration::Literal { kind: "Utf8".into(), value: json!(text) }
            }
            Kind::Literal(literal) => {
                let kind = semantic_scalar_token(scalar_name(literal.r#type)?);
                let value = match &literal.value {
                    Some(Scalar::BoolValue(value)) if kind == "Bool" => json!(value),
                    Some(Scalar::SignedValue(value)) if kind.starts_with('I') => json!(value.to_string()),
                    Some(Scalar::UnsignedValue(value)) if kind.starts_with('U') => json!(value.to_string()),
                    _ => return Err(invalid("literal value does not match its constant scalar type")),
                };
                constant::validate_literal(kind, &value)?;
                Declaration::Literal { kind: kind.into(), value }
            }
            Kind::Enumeration(enumeration) => {
                let variants = enumeration.variants.iter().map(|variant| {
                    let payload = variant.payload.iter()
                        .map(|kind| scalar_name(*kind).map(semantic_scalar_token).map(str::to_owned))
                        .collect::<Result<_>>()?;
                    Ok(Variant { name: variant.name.clone(), payload })
                }).collect::<Result<Vec<_>>>()?;
                let copy_policy = if enumeration.copy_forbidden { CopyPolicy::Forbidden } else { CopyPolicy::Copyable };
                super::structure::validate_variants(&variants)?;
                Declaration::Enum { copy_policy, variants }
            }
        };
        Ok(serde_json::to_value(declaration)?)
    }
}

impl Column for wire::ConstantDeclaration {
    fn read(value: Option<&Value>) -> Result<Self> {
        let value = value.ok_or_else(|| invalid("missing constant declaration"))?;
        Self::read_with_encoding(value, ConstantEncoding::Legacy)
    }

    fn logical(&self) -> Result<Option<Value>> {
        self.logical_with_encoding(ConstantEncoding::Legacy).map(Some)
    }

    fn proto_json(&self) -> Option<Value> {
        use wire::{constant_declaration::Kind, constant_literal::Value as Scalar};

        let result = match self.kind.as_ref().expect("validated constant declaration") {
            Kind::Literal(literal) => {
                let (name, value) = match literal.value.as_ref().expect("validated scalar literal") {
                    Scalar::BoolValue(value) => ("boolValue", json!(value)),
                    Scalar::SignedValue(value) => ("signedValue", json!(value.to_string())),
                    Scalar::UnsignedValue(value) => ("unsignedValue", json!(value.to_string())),
                    Scalar::Utf8Value(value) => ("utf8Value", json!(value)),
                };
                json!({"literal": {
                    "type": wire::ConstantScalar::try_from(literal.r#type).expect("validated scalar type").as_str_name(),
                    (name): value,
                }})
            }
            Kind::Enumeration(enumeration) => {
                let variants: Vec<_> = enumeration.variants.iter().map(|variant| {
                    let mut value = json!({"name": variant.name});
                    if !variant.payload.is_empty() {
                        let payload: Vec<_> = variant.payload.iter()
                            .map(|kind| scalar_name(*kind).expect("validated variant payload"))
                            .collect();
                        value["payload"] = json!(payload);
                    }
                    value
                }).collect();
                let mut value = json!({"variants": variants});
                if enumeration.copy_forbidden {
                    value["copyForbidden"] = json!(true);
                }
                json!({"enumeration": value})
            }
        };
        Some(result)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum WireProfile {
    V15,
    V16,
    V17,
    Unified,
}

impl WireProfile {
    pub(crate) fn for_manifest(manifest: &crate::Manifest) -> Self {
        if manifest.language_version == crate::EXACT_LAYOUTS_LANGUAGE_VERSION {
            Self::V16
        } else {
            Self::V15
        }
    }

    /// Only historical JSON manifests carry a profile name. The unified
    /// reader is selected by manifest.pb before decoding any table.
    pub(crate) fn historical(profile: &str, language_version: &str) -> Result<Self> {
        let base = if language_version == crate::EXACT_LAYOUTS_LANGUAGE_VERSION {
            Self::V16
        } else {
            Self::V15
        };
        if profile == base.name() {
            return Ok(base);
        }
        if profile == Self::V17.name()
            && language_version == crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        {
            return Ok(Self::V17);
        }
        Err(invalid(format!("unsupported repository profile {profile}")))
    }

    fn record_profile(self, table: &str) -> Result<Self> {
        match self {
            // V17 stores its imports rows with the historical ImportRecord
            // message, so the historical mapping must keep the V17 profile
            // for that table.
            Self::V17 if table != "functions" && table != "imports" => Ok(Self::V15),
            Self::Unified => match table {
                // The unified IMPORTS and VERSIONS rows are decoded by the
                // dedicated row codecs in spg.rs and never reach the
                // historical match arms below. INTERFACES and STATIC_VARIABLES
                // carry their own unified messages through the match arms.
                "imports" | "versions" | "interfaces" | "static_variables" => Ok(Self::Unified),
                // The exact structure family is reused unchanged
                // (specification section 4.1).
                "structures" | "structure_types" | "structure_layouts"
                | "structure_bindings" => Ok(Self::V16),
                _ => Ok(self),
            },
            _ => Ok(self),
        }
    }

    pub(crate) fn tables(self) -> impl Iterator<Item = &'static str> {
        crate::TABLES
            .into_iter()
            .chain(matches!(self, Self::V17 | Self::Unified).then_some("imports"))
            // The unified STATIC_VARIABLES table is new (specification
            // section 4.1); historical profiles keep the 15-table set.
            .chain(matches!(self, Self::Unified).then_some("static_variables"))
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::V15 => "llmlang.spg.tables.v15",
            Self::V16 => "llmlang.spg.tables.v16",
            Self::V17 => "llmlang.spg.tables.v17",
            // The unified profile has no name string: it is identified by the
            // manifest's `language_version` (owner decision, 2026-12-12).
            // Dispatch and the write path never read this arm; an empty value
            // would be rejected by `historical` if it ever leaked.
            Self::Unified => "",
        }
    }
}

pub(crate) fn validate_function_storage(profile: WireProfile, row: &Value) -> Result<()> {
    if profile == WireProfile::Unified {
        // A unified FUNCTIONS row carries the canonical AST envelope document
        // and is encoded by the dedicated row codec in spg.rs; the historical
        // records never admit it (rules R-3 and R-5).
        return Err(invalid("unified function rows use the unified row codec"));
    }
    match (row.get("canonical_body"), row.get("c_import")) {
        (Some(Value::String(source)), None) => super::signature::validate_block(source),
        (Some(body), None) if profile == WireProfile::V17 => {
            super::c_abi::foreign_body(body)?.ok_or_else(|| invalid("invalid imported function body"))?;
            Ok(())
        }
        (Some(_), None) => Err(invalid("canonical body must be source text")),
        (None, Some(_)) if profile == WireProfile::V15 => Ok(()),
        _ => Err(invalid("function implementation does not match the storage profile")),
    }
}

macro_rules! profile_pattern {
    () => { _ };
    ($profile:ident) => { WireProfile::$profile };
}

/// T-4 applies equally to rows staged in memory and rows read from a frame.
pub(crate) fn validate_hash_columns(
    table: &str,
    fields: &serde_json::Map<String, Value>,
) -> Result<()> {
    for (name, value) in fields {
        if name.ends_with("_hash") || name.ends_with("_digest") {
            super::check_hash(value.as_str().unwrap_or_default())
                .map_err(|_| invalid(format!("{table}: invalid {name}")))?;
        }
    }
    Ok(())
}

pub(crate) fn validate_run_metrics(row: &Value) -> Result<()> {
    for name in ["certificate_size_bytes", "solver_cpu_ns", "certificate_cpu_ns"] {
        let Some(value) = row.get(name) else { continue };
        if !value.as_str().is_some_and(|s| {
            s.parse::<u64>().is_ok_and(|number| number.to_string() == s)
        }) {
            return Err(invalid(format!("verification_runs: expected decimal u64 string for {name}")));
        }
    }
    if row.get("certificate_size_bytes").is_some() || row.get("certificate").is_some_and(Value::is_null) {
        crate::VerificationCertificate::from_run(row)?;
    }
    Ok(())
}

macro_rules! table_records {
    ($($table:literal $(/ $profile:ident)? => $variant:ident($name:ident) [$($primary:ident),+] {
        $($field:ident: ($required:literal, $json_name:literal)),* $(,)?
    }),* $(,)?) => {
        pub(crate) enum TableRecord {
            $($variant(wire::$name)),*
        }

        impl TableRecord {
            fn key(profile: WireProfile, table: &str, row: &Value) -> Result<String> {
                match (table, profile.record_profile(table)?) {
                    $(($table, profile_pattern!($($profile)?)) => {
                        let parts = [$(
                            row[stringify!($primary)].as_str()
                                .filter(|value| match stringify!($primary) {
                                    "arch" | "os" => true,
                                    _ => !value.is_empty(),
                                })
                                .ok_or_else(|| invalid(concat!($table, ": missing or invalid primary key column ", stringify!($primary))))?
                        ),+];
                        let key = parts.join(":");
                        if table == "structure_bindings" {
                            // The exact structure family (the mapped V16
                            // profile, also under the unified profile)
                            // keys by the target ABI profile; the legacy
                            // shape appends the arch and OS scope.
                            if profile.record_profile(table)? == WireProfile::V16 {
                                let target: crate::structure_layout::TargetAbiProfile =
                                    serde_json::from_value(row["target_abi_profile"].clone())?;
                                return target.binding_key(
                                    row["version_hash"].as_str().expect("checked binding version"),
                                    row["structure_name"].as_str().expect("checked structure name"),
                                );
                            }
                            let (arch, os) = super::structure::binding_scope(row)?;
                            if !(arch.is_empty() && os.is_empty()) {
                                return Ok(format!("{key}:{arch}:{os}"));
                            }
                        }
                        Ok(key)
                    }),*
                    _ => Err(invalid(format!("unknown SPG table {table}"))),
                }
            }

            #[cfg(test)]
            pub(crate) fn new(table: &str, key: &str, row: &Value) -> Result<Self> {
                Self::new_for(WireProfile::V15, table, key, row)
            }

            pub(crate) fn new_for(profile: WireProfile, table: &str, key: &str, row: &Value) -> Result<Self> {
                crate::function_case::check_row(table, row, profile == WireProfile::Unified)?;
                if table == "verification_obligations" && row["kind"] == "internal_lemma"
                    && (profile != WireProfile::Unified || ["callee_impl_hash", "struct_impl_hash",
                        "public_contract_hash", "caller_required_contract_hash"].iter().any(|key| row.get(*key).is_some()))
                {
                    return Err(invalid("internal lemma requires a unified caller-only obligation"));
                }
                if key.is_empty() {
                    return Err(invalid("record key is empty"));
                }
                let mut transport;
                let row = if table == "static_variables" {
                    validate_unified_static_variable(key, row)?;
                    transport = row.clone();
                    transport["package"] = json!(crate::semantic_identity::static_revision(key)?.0);
                    &transport
                } else { row };
                let fields = row.as_object().ok_or_else(|| invalid("record content must be an object"))?;
                if table == "verification_runs" {
                    validate_run_metrics(row)?;
                }
                if profile == WireProfile::Unified && table == "contracts" {
                    for review in row["review_records"].as_array().into_iter().flatten() {
                        let columns = review.as_object()
                            .ok_or_else(|| invalid("expected contract review object"))?;
                        validate_hash_columns("contract review", columns)?;
                    }
                }
                for value in fields.values() {
                    validate_logical_value(value, 0)?;
                }
                match (table, profile.record_profile(table)?) {
                    $(($table, profile_pattern!($($profile)?)) => {
                        for field in fields.keys() {
                            if ![$(stringify!($field)),*].contains(&field.as_str()) {
                                return Err(invalid(format!("{table}: unknown column {field}")));
                            }
                        }
                        if matches!(table, "functions" | "bindings") {
                            super::target_scope(row).map_err(|error| invalid(format!("{table}: {error}")))?;
                        }
                        validate_hash_columns(table, fields)?;
                        if table == "functions" {
                            validate_function_storage(profile, row)?;
                        }
                        if table == "versions" && profile == WireProfile::Unified {
                            // A unified VERSIONS row carries the selected-manifest
                            // bytes and uses the dedicated row codec in spg.rs;
                            // the historical records never admit it (rules R-3
                            // and R-5).
                            return Err(invalid("unified version rows use the unified row codec"));
                        }
                        if table == "contract_rules" {
                            super::capabilities::check_rule(row, profile == WireProfile::Unified)?;
                            check_current_contract_rule(row, profile == WireProfile::Unified)?;
                        }
                        if table != "static_variables" && key != Self::key(profile, table, row)? {
                            return Err(invalid(format!("{table}: row key does not match primary key columns")));
                        }
                        Ok(Self::$variant(wire::$name {
                            $($field: {
                                let value = fields.get(stringify!($field));
                                if $required && value.is_none() {
                                    return Err(invalid(concat!($table, ": missing column ", stringify!($field))));
                                }
                                Column::read(value)?
                            }),*
                        }))
                    }),*
                    _ => Err(invalid(format!("unknown SPG table {table}"))),
                }
            }

            #[cfg(test)]
            pub(crate) fn parse(table: &str, raw: &[u8]) -> Result<(Self, String, Value)> {
                Self::parse_for(WireProfile::V15, table, raw)
            }

            pub(crate) fn parse_for(profile: WireProfile, table: &str, raw: &[u8]) -> Result<(Self, String, Value)> {
                match (table, profile.record_profile(table)?) {
                    $(($table, profile_pattern!($($profile)?)) => {
                        let record = wire::$name::decode(raw).map_err(Error::Protobuf)?;
                        let mut fields = Map::new();
                        $(if let Some(value) = Column::logical(&record.$field)? {
                            fields.insert(stringify!($field).into(), value);
                        })*
                        let owner = if table == "static_variables" { fields.remove("package") } else { None };
                        let row = Value::Object(fields);
                        let key = if table == "static_variables" {
                            let typed: StaticVariableRow = serde_json::from_value(row.clone())?;
                            crate::semantic_identity::static_revision_key(
                                owner.as_ref().and_then(Value::as_str).ok_or_else(|| invalid("missing static owner"))?,
                                &typed.name, &typed.struct_impl_hash, &typed.canonical_initializer)?
                        } else { Self::key(profile, table, &row)? };
                        if Self::new_for(profile, table, &key, &row)?.encode_to_vec() != raw {
                            return Err(invalid(format!("{table}: noncanonical Protobuf record")));
                        }
                        Ok((Self::$variant(record), key, row))
                    }),*
                    _ => Err(invalid(format!("unknown SPG table {table}"))),
                }
            }

            pub(crate) fn encode_to_vec(&self) -> Vec<u8> {
                match self {
                    $(Self::$variant(record) => record.encode_to_vec()),*
                }
            }

            pub(crate) fn proto_json(&self) -> Value {
                match self {
                    $(Self::$variant(record) => {
                        let mut result = Map::new();
                        $(if let Some(value) = Column::proto_json(&record.$field) {
                            result.insert($json_name.into(), value);
                        })*
                        Value::Object(result)
                    }),*
                }
            }
        }
    };
}
table_records! {
    "versions" => Version(VersionRecord) [version_hash] {
        version_hash: (true, "versionHash"),
        version: (true, "version"),
        binding_hash: (true, "bindingHash"),
    },
    // Unified profile only (specification sections 4.6 and 5.8); a
    // historical reader rejects the table by name because no arm carries
    // its profile. The semantic rules U-SV-1 and U-SV-2 run in
    // check_semantic_record; the hash columns are checked below by T-4.
    "static_variables" / Unified => StaticVariable(StaticVariableRecord) [name] {
        package: (true, "package"),
        name: (true, "name"),
        struct_impl_hash: (true, "structImplHash"),
        canonical_initializer: (true, "canonicalInitializer"),
    },
    "interfaces" / Unified => UnifiedInterface(UnifiedInterfaceRecord) [interface_hash] {
        interface_hash: (true, "interfaceHash"),
        name: (true, "name"),
        public_contract_hash: (true, "publicContractHash"),
        function_signature_hash: (true, "functionSignatureHash"),
    },
    "interfaces" => Interface(InterfaceRecord) [interface_hash] {
        interface_hash: (true, "interfaceHash"),
        name: (true, "name"),
        public_contract_hash: (true, "publicContractHash"),
    },
    "function_signatures" => FunctionSignature(FunctionSignatureRecord) [function_signature_hash] {
        function_signature_hash: (true, "functionSignatureHash"),
        function_signature_content: (true, "functionSignatureContent"),
    },
    "constants" => Constant(ConstantRecord) [constant_hash] {
        constant_hash: (true, "constantHash"),
        name: (true, "name"),
        canonical_declaration: (true, "canonicalDeclaration"),
    },
    "bindings" => Binding(BindingRecord) [version_hash, interface_hash, arch, os] {
        version_hash: (true, "versionHash"),
        interface_hash: (true, "interfaceHash"),
        impl_hash: (true, "implHash"),
        arch: (true, "arch"),
        os: (true, "os"),
    },
    "structure_bindings" / V15 => StructureBinding(StructureBindingRecord) [version_hash, name] {
        version_hash: (true, "versionHash"),
        name: (true, "name"),
        struct_impl_hash: (true, "structImplHash"),
        arch: (false, "arch"),
        os: (false, "os"),
    },
    "structure_bindings" / V16 => ExactStructureBinding(ExactStructureBindingRecord) [version_hash, structure_name] {
        version_hash: (true, "versionHash"),
        structure_name: (true, "structureName"),
        target_abi_profile: (true, "targetAbiProfile"),
        type_hash: (true, "typeHash"),
    },
    "verification_obligations" => VerificationObligation(VerificationObligationRecord) [obligation_hash] {
        obligation_hash: (true, "obligationHash"),
        kind: (true, "kind"),
        caller_impl_hash: (true, "callerImplHash"),
        callee_impl_hash: (false, "calleeImplHash"),
        struct_impl_hash: (false, "structImplHash"),
        public_contract_hash: (false, "publicContractHash"),
        caller_required_contract_hash: (false, "callerRequiredContractHash"),
        verification_context_hash: (true, "verificationContextHash"),
    },
    "verification_runs" => VerificationRun(VerificationRunRecord) [run_id] {
        run_id: (true, "runId"),
        obligation_hash: (true, "obligationHash"),
        status: (true, "status"),
        toolchain_digest: (true, "toolchainDigest"),
        checked_at: (true, "checkedAt"),
        certificate: (false, "certificate"),
        certificate_size_bytes: (false, "certificateSizeBytes"),
        solver_cpu_ns: (false, "solverCpuNs"),
        certificate_cpu_ns: (false, "certificateCpuNs"),
    },
    "exports" => Export(ExportRecord) [version_hash, interface_hash] {
        version_hash: (true, "versionHash"),
        interface_hash: (true, "interfaceHash"),
        declaration: (true, "declaration"),
    },
    "imports" / V17 => Import(ImportRecord) [import_hash] {
        import_hash: (true, "importHash"),
        provider: (true, "provider"),
    },
    "functions" / V17 => FunctionV17(FunctionRecordV17) [impl_hash] {
        impl_hash: (true, "implHash"),
        function_signature_hash: (true, "functionSignatureHash"),
        canonical_body: (true, "canonicalBody"),
        provided_contract_hash: (true, "providedContractHash"),
        arch: (true, "arch"),
        os: (true, "os"),
    },
    "functions" => Function(FunctionRecord) [impl_hash] {
        impl_hash: (true, "implHash"),
        function_signature_hash: (true, "functionSignatureHash"),
        canonical_body: (false, "canonicalBody"),
        c_import: (false, "cImport"),
        provided_contract_hash: (true, "providedContractHash"),
        arch: (true, "arch"),
        os: (true, "os"),
    },
    "contracts" => Contract(ContractRecord) [contract_hash] {
        contract_hash: (true, "contractHash"),
        contract_kind: (true, "contractKind"),
        state_signature: (false, "stateSignature"),
        user_request_texts: (true, "userRequestTexts"),
        review_records: (true, "reviewRecords"),
    },
    "contract_rules" => ContractRule(ContractRuleRecord) [contract_hash, rule_hash] {
        contract_hash: (true, "contractHash"),
        rule_hash: (true, "ruleHash"),
        kind: (true, "kind"),
        error_label: (false, "errorLabel"),
        predicate: (false, "predicate"),
        check_boundary: (false, "checkBoundary"),
        allowed_features: (false, "allowedFeatures"),
    },
    "structures" / V15 => Structure(StructureRecord) [struct_impl_hash] {
        struct_impl_hash: (true, "structImplHash"),
        type_hash: (true, "typeHash"),
        contract_hash: (false, "contractHash"),
        canonical_declaration: (true, "canonicalDeclaration"),
    },
    "structures" / V16 => ExactStructure(ExactStructureRecord) [struct_impl_hash] {
        struct_impl_hash: (true, "structImplHash"),
        identity_hash: (true, "identityHash"),
        contract_hash: (false, "contractHash"),
        canonical_declaration: (true, "canonicalDeclaration"),
    },
    "structure_types" / V15 => StructureType(StructureTypeRecord) [type_hash] {
        type_hash: (true, "typeHash"),
        identity_hash: (true, "identityHash"),
        aggregate_kind: (true, "aggregateKind"),
        ordered_member_types: (true, "orderedMemberTypes"),
    },
    "structure_types" / V16 => ExactStructureType(ExactStructureTypeRecord) [type_hash] {
        type_hash: (true, "typeHash"),
        layout_hash: (true, "layoutHash"),
    },
    "structure_layouts" / V15 => StructureLayout(StructureLayoutRecord) [layout_hash] {
        layout_hash: (true, "layoutHash"),
        type_hash: (true, "typeHash"),
        target_abi_profile: (true, "targetAbiProfile"),
        layout_descriptor: (true, "layoutDescriptor"),
    },
    "structure_layouts" / V16 => ExactStructureLayout(ExactStructureLayoutRecord) [layout_hash] {
        layout_hash: (true, "layoutHash"),
        struct_impl_hash: (true, "structImplHash"),
        target_abi_profile: (true, "targetAbiProfile"),
        layout_descriptor: (true, "layoutDescriptor"),
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constant::{self, Declaration};

    #[test]
    fn staged_scheduling_effect_bound_preserves_zero_and_validates_masks() {
        use wire::rule_predicate::Kind;

        for mask in 0u32..=31 {
            let logical = json!({"allowed_mask": mask});
            let bound = wire::SchedulingEffectBound::read(Some(&logical));
            if mask & 0b110 == 0b100 {
                assert!(bound.is_err(), "{mask}");
                continue;
            }
            let predicate = wire::RulePredicate {
                kind: Some(Kind::SchedulingEffects(bound.unwrap())),
            };
            let encoded = predicate.encode_to_vec();
            assert_eq!(encoded, [0x3a, 0x02, 0x08, mask as u8]);
            let decoded = wire::RulePredicate::decode(encoded.as_slice()).unwrap();
            let Some(Kind::SchedulingEffects(bound)) = decoded.kind else { panic!("missing effect arm") };
            assert_eq!(bound.logical().unwrap(), Some(logical));
        }

        for malformed in [
            json!({}), json!({"allowed_mask": null}), json!({"allowed_mask": -1}),
            json!({"allowed_mask": 32}), json!({"allowed_mask": 1u64 << 32}),
            json!({"allowed_mask": 0, "extra": true}),
        ] {
            assert!(wire::SchedulingEffectBound::read(Some(&malformed)).is_err(), "{malformed}");
        }
        let missing = wire::RulePredicate::decode(b"\x3a\x00".as_slice()).unwrap();
        let Some(Kind::SchedulingEffects(bound)) = missing.kind else { panic!("missing effect arm") };
        assert!(bound.logical().is_err());
        assert!(wire::RulePredicate::decode(b"".as_slice()).unwrap().kind.is_none());
    }

    #[test]
    fn only_features_presence_order_and_profile() {
        let contract = "a".repeat(64);
        let rule = "b".repeat(64);
        let key = format!("{contract}:{rule}");
        for names in [json!([]), json!(["hw.mmio", "lang.type.i64"])] {
            let mut row = json!({"contract_hash":contract,"rule_hash":rule,"kind":"only_features","allowed_features":names});
            let bytes = TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row)
                .unwrap()
                .encode_to_vec();
            assert_eq!(
                TableRecord::parse_for(WireProfile::Unified, "contract_rules", &bytes)
                    .unwrap()
                    .2,
                row
            );
            for profile in [WireProfile::V15, WireProfile::V16, WireProfile::V17] {
                assert!(TableRecord::parse_for(profile, "contract_rules", &bytes).is_err());
            }
            for invalid in [
                json!(null),
                json!(["os.linux"]),
                json!(["hw.mmio", "hw.mmio"]),
                json!(["lang.type.i64", "hw.mmio"]),
            ] {
                row["allowed_features"] = invalid;
                assert!(
                    TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row)
                        .is_err()
                );
            }
            row.as_object_mut().unwrap().remove("allowed_features");
            assert!(
                TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row).is_err()
            );
        }
    }

    #[test]
    fn scheduling_rules_are_unified_only_and_keep_legacy_rule_bytes() {
        use wire::rule_predicate::Kind;

        let contract_hash = "a".repeat(64);
        let rule_hash = "b".repeat(64);
        let key = format!("{contract_hash}:{rule_hash}");
        let legacy = json!({
            "contract_hash": contract_hash, "rule_hash": rule_hash, "kind": "requires", "predicate": true,
        });
        let mut legacy_bytes = vec![0x12, 0x40];
        legacy_bytes.extend(contract_hash.as_bytes());
        legacy_bytes.extend([0x1a, 0x40]);
        legacy_bytes.extend(rule_hash.as_bytes());
        legacy_bytes.extend(b"\x22\x08requires\x32\x02\x08\x01");

        let mut candidate = legacy.clone();
        candidate["kind"] = json!("scheduling_effects");
        candidate["predicate"] = json!({"scheduling_effects": {"allowed_mask": 0}});
        let wire_candidate = wire::ContractRuleRecord {
            contract_hash: Some(contract_hash),
            rule_hash: Some(rule_hash),
            kind: Some("scheduling_effects".into()),
            predicate: Some(wire::RulePredicate {
                kind: Some(Kind::SchedulingEffects(wire::SchedulingEffectBound { allowed_mask: Some(0) })),
            }),
            ..Default::default()
        }.encode_to_vec();
        let record = TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &candidate).unwrap();
        assert_eq!(record.encode_to_vec(), wire_candidate);
        let (_, _, restored) = TableRecord::parse_for(WireProfile::Unified, "contract_rules", &wire_candidate).unwrap();
        assert_eq!(restored, candidate);
        for mask in 0..=32 {
            let mut row = candidate.clone();
            row["predicate"]["scheduling_effects"]["allowed_mask"] = json!(mask);
            let mut encoded = wire_candidate.clone();
            *encoded.last_mut().unwrap() = mask as u8;
            let decoded = TableRecord::parse_for(WireProfile::Unified, "contract_rules", &encoded);
            if mask == 32 || (mask & 4 != 0 && mask & 2 == 0) {
                assert!(decoded.is_err());
                assert!(TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, &row).is_err());
            } else {
                assert_eq!(decoded.unwrap().2, row);
            }
        }
        // Field 7 present with an empty message must not default to zero.
        let mut missing = wire_candidate.clone();
        assert!(missing.ends_with(&[0x32, 4, 0x3a, 2, 8, 0]));
        missing.truncate(missing.len() - 6);
        missing.extend([0x32, 2, 0x3a, 0]);
        assert!(TableRecord::parse_for(WireProfile::Unified, "contract_rules", &missing).is_err());
        for profile in [WireProfile::V15, WireProfile::V16, WireProfile::V17] {
            let record = TableRecord::new_for(profile, "contract_rules", &key, &legacy).unwrap();
            assert_eq!(record.encode_to_vec(), legacy_bytes);
            let (_, decoded_key, decoded) = TableRecord::parse_for(profile, "contract_rules", &legacy_bytes).unwrap();
            assert_eq!(content_hash(&decoded_key, &decoded).unwrap(),
                "a82608e3e3e7f68e79d386f404406223dd833e8647f53cc0a8203927bdd3ab22");
            assert!(TableRecord::new_for(profile, "contract_rules", &key, &candidate).is_err());
            assert!(TableRecord::parse_for(profile, "contract_rules", &wire_candidate).is_err());
        }

        let mut package = crate::Package::empty(crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        });
        package.tables.get_mut("contracts").unwrap().insert("a".repeat(64), json!({
            "contract_hash": "a".repeat(64), "contract_kind": "function",
            "user_request_texts": [], "review_records": [],
        }));
        crate::Graph::from_package(&package).unwrap();
        package.tables.get_mut("contract_rules").unwrap().insert(key, candidate);
        let rejected = crate::Graph::from_package(&package).unwrap_err();
        assert!(rejected.to_string().contains(SCHEDULING_EFFECTS_PROFILE_REQUIRED), "{rejected}");
    }

    #[test]
    fn staged_scheduling_rules_require_canonical_shape_and_unique_function_placement() {
        let contract_hash = "a".repeat(64);
        let mut package = crate::Package::empty(crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let rule = |rule_hash: String, mask: u32| json!({
            "contract_hash": contract_hash, "rule_hash": rule_hash, "kind": "scheduling_effects",
            "predicate": {"scheduling_effects": {"allowed_mask": mask}},
        });
        let zero = rule("b".repeat(64), 0);
        let key = format!("{contract_hash}:{}", "b".repeat(64));
        let rejection = |package: &crate::Package, message: &str| {
            let error = crate::Graph::from_package(package).unwrap_err();
            assert!(error.to_string().contains(message), "{error}");
        };
        package.tables.get_mut("contract_rules").unwrap().insert(key.clone(), zero.clone());
        rejection(&package, "missing scheduling effect contract");

        package.tables.get_mut("contracts").unwrap().insert(contract_hash.clone(), json!({
            "contract_hash": contract_hash, "contract_kind": "structure",
            "user_request_texts": [], "review_records": [],
        }));
        rejection(&package, "scheduling effects require a function contract");
        package.tables.get_mut("contracts").unwrap().get_mut(&contract_hash).unwrap()["contract_kind"]
            = json!("function");

        for (column, value, message) in [
            ("error_label", json!(null), "error label or check boundary"),
            ("check_boundary", json!("dynamic"), "error label or check boundary"),
            ("kind", json!("requires"), "requires the scheduling_effects rule kind"),
            ("predicate", json!({"scheduling_effects": {"allowed_mask": 0}, "extra": true}),
                "one canonical scheduling effect predicate"),
            ("predicate", json!({"scheduling_effects": {}}), "missing scheduling effect mask"),
            ("predicate", json!({"scheduling_effects": {"allowed_mask": 4}}),
                "coroutine_wait requires coroutine_switch"),
        ] {
            let mut malformed = zero.clone();
            malformed[column] = value;
            package.tables.get_mut("contract_rules").unwrap().insert(key.clone(), malformed);
            rejection(&package, message);
        }
        let rows = package.tables.get_mut("contract_rules").unwrap();
        rows.insert(key, zero);
        let duplicate = "c".repeat(64);
        rows.insert(format!("{contract_hash}:{duplicate}"), rule(duplicate, 0b110));
        rejection(&package, "multiple scheduling effect rules");
    }

    #[test]
    fn typed_constant_codec_rejects_mismatched_values() {
        use wire::{constant_declaration::Kind, constant_literal::Value as Scalar};

        let row = constant::row("wire.Byte", &Declaration::Literal {
            kind: "U8".into(), value: json!("0"),
        }).unwrap();
        let key = row["constant_hash"].as_str().unwrap();
        let record = TableRecord::new("constants", key, &row).unwrap();
        let TableRecord::Constant(mut record) = record else { unreachable!() };
        let Some(Kind::Literal(literal)) = record.canonical_declaration.as_mut().unwrap().kind.as_mut() else {
            unreachable!()
        };
        literal.value = Some(Scalar::SignedValue(0));
        assert!(TableRecord::parse("constants", &record.encode_to_vec()).is_err());
    }

    #[test]
    fn utf8_literal_wire_fixtures_keep_exact_bytes_and_presence() {
        // ConstantDeclaration.literal (field 1), type 10, utf8_value (field 5).
        for (text, bytes) in [
            ("", b"\x0a\x04\x08\x0a\x2a\x00".as_slice()),
            ("ASCII", b"\x0a\x09\x08\x0a\x2a\x05ASCII".as_slice()),
            ("é\u{10000}\0", b"\x0a\x0b\x08\x0a\x2a\x07\xc3\xa9\xf0\x90\x80\x80\x00".as_slice()),
            ("e\u{301}", b"\x0a\x07\x08\x0a\x2a\x03e\xcc\x81".as_slice()),
        ] {
            let row = constant::row("wire.Text", &Declaration::Literal {
                kind: "Utf8".into(),
                value: json!(text),
            }).unwrap();
            let declaration = &row["canonical_declaration"];
            let codec = ConstantEncoding::Utf8Literal;
            let encoded = wire::ConstantDeclaration::read_with_encoding(declaration, codec).unwrap();
            assert_eq!(encoded.encode_to_vec(), bytes);
            assert_eq!(encoded.proto_json(), Some(json!({"literal": {"type": "UTF8", "utf8Value": text}})));

            let decoded = wire::ConstantDeclaration::decode(bytes).unwrap()
                .logical_with_encoding(codec).unwrap();
            assert_eq!(&decoded, declaration);
            let hash = row["constant_hash"].as_str().unwrap();
            constant::validate_row(hash, "wire.Text", &decoded).unwrap();
            let record = wire::ConstantRecord {
                constant_hash: Some(hash.into()),
                name: Some("wire.Text".into()),
                canonical_declaration: Some(encoded),
            };
            for profile in [WireProfile::V15, WireProfile::V16, WireProfile::V17] {
                assert!(TableRecord::new_for(profile, "constants", hash, &row).is_err());
                assert!(TableRecord::parse_for(profile, "constants", &record.encode_to_vec()).is_err());
            }
        }
    }

    #[test]
    fn utf8_wire_rejects_bad_text_arms_and_enum_payloads() {
        let codec = ConstantEncoding::Utf8Literal;
        for bytes in [
            b"\x0a\x05\x08\x0a\x2a\x01\xff".as_slice(), // Invalid UTF-8.
            b"\x0a\x07\x08\x0a\x2a\x03\xed\xa0\x80".as_slice(), // Encoded surrogate.
        ] {
            assert!(wire::ConstantDeclaration::decode(bytes).is_err());
        }
        for bytes in [
            b"\x0a\x02\x08\x0a".as_slice(), // Missing UTF-8 arm.
            b"\x0a\x04\x08\x0a\x10\x00".as_slice(), // UTF8 type with bool_value.
            b"\x0a\x04\x08\x06\x2a\x00".as_slice(), // U8 type with utf8_value.
            b"\x12\x08\x12\x06\x0a\x01X\x12\x01\x0a".as_slice(), // Enum variant with payload 10.
        ] {
            let decoded = wire::ConstantDeclaration::decode(bytes).unwrap();
            assert!(decoded.logical_with_encoding(codec).is_err());
            assert!(decoded.logical().is_err());
        }
        for declaration in [
            json!({"kind": "literal", "type": "Utf8", "value": null}),
            json!({"kind": "enum", "copy_policy": "copyable", "variants": [{"name": "X", "payload": ["Utf8"]}]}),
        ] {
            assert!(wire::ConstantDeclaration::read_with_encoding(&declaration, codec).is_err());
        }
    }

    #[test]
    fn legacy_constant_wire_fixtures_round_trip_under_both_encodings() {
        for (declaration, bytes) in [
            (json!({"kind": "literal", "type": "Bool", "value": false}), b"\x0a\x04\x08\x01\x10\x00".as_slice()),
            (json!({"kind": "literal", "type": "I8", "value": "-128"}), b"\x0a\x05\x08\x02\x18\xff\x01".as_slice()),
            (json!({"kind": "literal", "type": "U8", "value": "255"}), b"\x0a\x05\x08\x06\x20\xff\x01".as_slice()),
            (json!({"kind": "enum", "copy_policy": "forbidden", "variants": [{"name": "X", "payload": ["U64", "Bool"]}]}),
             b"\x12\x0b\x08\x01\x12\x07\x0a\x01X\x12\x02\x09\x01".as_slice()),
        ] {
            for codec in [ConstantEncoding::Legacy, ConstantEncoding::Utf8Literal] {
                let encoded = wire::ConstantDeclaration::read_with_encoding(&declaration, codec).unwrap();
                assert_eq!(encoded.encode_to_vec(), bytes);
                let decoded = wire::ConstantDeclaration::decode(bytes).unwrap()
                    .logical_with_encoding(codec).unwrap();
                assert_eq!(decoded, declaration);
            }
        }
    }

    #[test]
    fn exact_record_rows_round_trip_only_under_the_adopting_profile() {
        use crate::structure_layout::{admit_exact_structure_rows, exact_declaration_row, ExactLayout, TargetAbiProfile};

        let version = "b".repeat(64);
        let declaration = serde_json::from_value(json!({
            "name": "example.Address", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "family", "type": "U16"}, {"name": "port", "type": "U16"}],
        })).unwrap();
        let structure_row = exact_declaration_row(&declaration, |_| unreachable!()).unwrap();
        let structure = structure_row["struct_impl_hash"].as_str().unwrap().to_owned();
        let target_abi_profile = TargetAbiProfile {
            abi: crate::LINUX_X86_64_C_ABI.into(), version: 1,
        };
        let layout = ExactLayout::derive_record(
            &structure, &declaration,
            target_abi_profile.clone(), serde_json::from_value(json!({"port": {"byte_order": "net"}})).unwrap(),
            |_| None,
        ).unwrap();
        let type_hash = layout.type_hash().unwrap();
        let binding_key = format!("{version}:example.Address:linux-x86_64-sysv:1");
        let rows = [
            ("structures", structure.as_str(), structure_row),
            ("structure_layouts", layout.layout_hash(), serde_json::to_value(&layout).unwrap()),
            ("structure_types", type_hash.as_str(), json!({
                "type_hash": type_hash, "layout_hash": layout.layout_hash(),
            })),
            ("structure_bindings", binding_key.as_str(), json!({
                "version_hash": version, "structure_name": "example.Address", "type_hash": type_hash,
                "target_abi_profile": target_abi_profile,
            })),
        ];
        let mut tables: crate::Tables = crate::TABLES.into_iter()
            .map(|table| (table.to_owned(), crate::Rows::new())).collect();
        tables.get_mut("versions").unwrap().insert(version.clone(), json!({
            "version_hash": version, "version": "1", "binding_hash": "f".repeat(64),
        }));
        for (table, key, row) in rows {
            let record = TableRecord::new_for(WireProfile::V16, table, key, &row).unwrap();
            let encoded = record.encode_to_vec();
            let (_, decoded_key, decoded) = TableRecord::parse_for(WireProfile::V16, table, &encoded).unwrap();
            assert_eq!(decoded_key, key);
            assert_eq!(decoded, row);
            assert!(TableRecord::new(table, key, &row).is_err());
            assert!(TableRecord::parse(table, &encoded).is_err());
            tables.get_mut(table).unwrap().insert(decoded_key, decoded);
        }
        assert_eq!(admit_exact_structure_rows(&tables).unwrap()[layout.layout_hash()], layout);

        let layout_key = layout.layout_hash();
        let original = tables["structure_layouts"][layout_key].clone();
        let mut forged = original.clone();
        forged["layout_descriptor"]["size"] = json!(8);
        let record = TableRecord::new_for(WireProfile::V16, "structure_layouts", layout_key, &forged).unwrap();
        let (_, forged_key, forged) = TableRecord::parse_for(
            WireProfile::V16, "structure_layouts", &record.encode_to_vec(),
        ).unwrap();
        tables.get_mut("structure_layouts").unwrap().insert(forged_key, forged);
        let error = admit_exact_structure_rows(&tables).unwrap_err();
        assert!(error.to_string().contains("exact structure layout identity or geometry mismatch"), "{error}");
        tables.get_mut("structure_layouts").unwrap().insert(layout_key.into(), original);

        let binding = tables.get_mut("structure_bindings").unwrap().get_mut(&binding_key).unwrap();
        binding["type_hash"] = json!("c".repeat(64));
        let error = admit_exact_structure_rows(&tables).unwrap_err();
        assert!(error.to_string().contains("missing exact bound type"), "{error}");

        let legacy = json!({
            "layout_hash": "d".repeat(64), "type_hash": "e".repeat(64),
            "target_abi_profile": target_abi_profile,
            "layout_descriptor": {
                "field_offsets":[0, 2], "size":4, "alignment":2, "internal_padding":[],
                "trailing_padding":0, "array_stride":4,
            },
        });
        let key = legacy["layout_hash"].as_str().unwrap();
        let legacy_encoded = TableRecord::new("structure_layouts", key, &legacy).unwrap().encode_to_vec();
        assert_eq!(TableRecord::parse("structure_layouts", &legacy_encoded).unwrap().2, legacy);
        assert!(TableRecord::parse_for(WireProfile::V16, "structure_layouts", &legacy_encoded).is_err());
    }
}

#[cfg(test)]
mod named_cross;
#[cfg(test)]
pub(crate) use named_cross::registered_profiles;
