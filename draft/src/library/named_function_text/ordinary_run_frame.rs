//! Wire reconstruction for the closed typed frame record.

use super::{NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{self as ast, ordinary_run_frame as frame, empty_length_contract},
    invalid,
    semantic_identity::SemanticFunction,
    FunctionSignature, Result,
};
use serde_json::Value;

/// Retain the exact local call and typed prototype together. Use the declared
/// parameter order and preserve both arms of the renderer's owned Result.
pub(super) fn direct_sites<const N: usize>(
    calls: [ast::DirectCall; N],
    prototypes: [&str; N],
) -> Result<Vec<ScalarReference>> {
    let manifest = ast::file_acquisition::manifest();
    let ty = |kind: &Value| {
        let name = kind.as_str().ok_or_else(|| invalid("unsupported bootstrap call type"))?;
        ast::parse_unified_body_type_annotation_in(name, &[])
    };
    calls.into_iter().zip(prototypes).map(|(reference, prototype)| {
        reference.validate()?;
        if reference.required_contract_hash != empty_length_contract() {
            return Err(invalid("incorrect bootstrap direct call contract"));
        }
        let sig = crate::parse_function_signature(&manifest, prototype)?.typed;
        let parameters = sig["parameters"].as_array()
            .ok_or_else(|| invalid("missing bootstrap call parameters"))?
            .iter().map(|p| ty(&p["type"])).collect::<Result<Vec<_>>>()?;
        let result = match sig["result"]["result"].as_array().map(Vec::as_slice) {
            Some([ok, error]) => ast::BodyType::Result(Box::new(ty(ok)?), Box::new(ty(error)?)),
            _ => ty(&sig["result"])?,
        };
        Ok(ScalarReference::RecordDirect {
            reference,
            signature: ast::RecordCallSignature { parameters, result },
        })
    }).collect()
}

pub(super) fn retained<const N: usize>(refs: &[ScalarReference], indexes: [usize; N]) -> Result<[ast::DirectCall; N]> {
    indexes.into_iter().map(|index| match refs.get(index) {
        Some(ScalarReference::RecordDirect { reference, .. }) => Ok(reference.clone()),
        _ => Err(invalid("missing exact local call")),
    }).collect::<Result<Vec<_>>>()?.try_into().map_err(|_| invalid("incorrect direct reference count"))
}

pub(super) fn dispatch(calls: &[ast::DirectCall; 2]) -> Result<Vec<ScalarReference>> {
    direct_sites(calls.clone(), [
        ast::frame_validator::SIGNATURE,
        ast::byte_renderer_source::reserved::SIGNATURE,
    ])
}

// The pair path validates and renders twice, then the single path does each once.
fn sites(calls: &[ast::DirectCall; 2]) -> Result<Vec<ScalarReference>> {
    let refs = dispatch(calls)?;
    Ok([0, 0, 1, 1, 0, 1].map(|index| refs[index].clone()).to_vec())
}

impl NamedFunctionText {
    pub fn reopen_ordinary_run_frame(key: &str, row: &Value) -> Result<SemanticFunction> {
        let encoded = crate::record::encode_unified_function_row(key, row)?;
        let (reopened_key, reopened) = crate::record::decode_function_with_signatures(
            &encoded, None, frame::Acquisition::Body(&row["canonical_body"]),
        )?;
        if reopened_key != key || reopened != *row {
            return Err(invalid("ordinary frame changed during named-record replay"));
        }
        SemanticFunction::from_row(key, &reopened)
    }

    pub fn from_ordinary_run_frame(
        source: &str,
        signature: &FunctionSignature,
        frame: &frame::Frame,
        calls: &[ast::DirectCall; 2],
    ) -> Result<(Self, Value)> {
        let (text, body) = frame::project(source, frame, calls)?;
        let named = Self {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: frame.io.to_vec(),
            scalar_signature: Some(frame::SIGNATURE.into()),
            scalar_references: sites(calls)?,
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        named.check_signature(signature)?;
        Ok((named, body))
    }

    pub(super) fn ordinary_run_frame_body(&self, contract: &str, acquisition: frame::Acquisition<'_>) -> Result<Option<Value>> {
        if self.scalar_signature.as_deref() != Some(frame::SIGNATURE)
            || self.package_references.len() != 4
            || self.text.len() > crate::MAX_RECORD
            || !syn::parse_str::<syn::Block>(&self.text).ok()
                .is_some_and(|block| frame::source_io(&block).is_some())
        {
            return Ok(None);
        }
        if self.version != TEXT_VERSION
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || contract != empty_length_contract()
        {
            return Err(invalid("invalid named ordinary frame metadata"));
        }
        let io = self
            .package_references
            .clone()
            .try_into()
            .map_err(|_| invalid("ordinary frame requires four I/O references"))?;
        let calls = retained(&self.scalar_references, [0, 2])?;
        if self.scalar_references != sites(&calls)? {
            return Err(invalid("invalid named frame dispatch sites"));
        }
        let frame = frame::Frame::resolve(io, acquisition)?;
        let (named, body) = frame::project(&self.text, &frame, &calls)?;
        frame::Frame::from_body(&body)?;
        if named != self.text {
            return Err(invalid("noncanonical named ordinary frame source"));
        }
        Ok(Some(body))
    }
}
