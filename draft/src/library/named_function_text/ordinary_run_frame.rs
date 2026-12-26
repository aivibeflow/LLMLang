//! Wire reconstruction for the closed typed frame record.

use super::{NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{ordinary_run_frame as frame, BOOTSTRAP_LENGTH_CONTRACT},
    invalid,
    semantic_identity::SemanticFunction,
    FunctionSignature, Result,
};
use serde_json::Value;

/// The new edition records both local dispatch subjects, in source order.
/// Empty references remain the earlier publication's exact representation.
fn dispatch() -> Result<Vec<ScalarReference>> {
    use crate::canonical_ast::{parse_body_type_annotation as ty, RecordCallSignature};
    let [validator, renderer] = frame::Frame::direct_calls();
    Ok(vec![
        ScalarReference::RecordDirect {
            reference: validator,
            signature: RecordCallSignature {
                parameters: vec![ty("ByteSlice")?, ty("U8")?],
                result: ty("Bool")?,
            },
        },
        ScalarReference::RecordDirect {
            reference: renderer,
            signature: RecordCallSignature {
                parameters: vec![
                    ty("ByteSlice")?,
                    ty("Bool")?,
                    ty("U8")?,
                    ty("Allocation<U8>")?,
                ],
                result: ty("Result<Allocation<U8>, U8>")?,
            },
        },
    ])
}

// The numeric edition retains each actual call site in source order:
// the pair path validates twice and renders twice, then the single path
// validates and renders once. Do not infer a catalog from length alone.
fn sites(catalog: frame::Catalog) -> Result<Vec<ScalarReference>> {
    match catalog {
        frame::Catalog::Original => Ok(Vec::new()),
        frame::Catalog::FileOpen => dispatch(),
        frame::Catalog::Numeric | frame::Catalog::Reserved | frame::Catalog::Descriptor => {
            let refs = dispatch()?;
            Ok([0, 0, 1, 1, 0, 1].map(|index| refs[index].clone()).to_vec())
        }
    }
}

// The dispatch in both editions is identical. Retain the exact version
// and closure in the named record, regenerated from the selected import.
// The semantic AST independently binds both hashes. The header cannot
// select a different provider or substitute for dependency admission.
fn receipt(catalog: frame::Catalog) -> String {
    if matches!(catalog, frame::Catalog::Reserved | frame::Catalog::Descriptor) {
        catalog.header()
    } else {
        String::new()
    }
}

impl NamedFunctionText {
    pub fn reopen_ordinary_run_frame(key: &str, row: &Value) -> Result<SemanticFunction> {
        let encoded = crate::record::encode_unified_function_row(key, row)?;
        let (reopened_key, reopened) = crate::record::decode_unified_function_row(&encoded)?;
        if reopened_key != key || reopened != *row {
            return Err(invalid("ordinary frame changed during named-record replay"));
        }
        SemanticFunction::from_row(key, &reopened)
    }

    pub fn from_ordinary_run_frame(
        source: &str,
        signature: &FunctionSignature,
        frame: &frame::Frame,
    ) -> Result<(Self, Value)> {
        let (text, body) = frame::project(source, frame)?;
        let named = Self {
            version: TEXT_VERSION,
            text: receipt(frame.catalog) + &text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: frame.io.to_vec(),
            scalar_signature: Some(frame::SIGNATURE.into()),
            scalar_references: sites(frame.catalog)?,
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        named.check_signature(signature)?;
        Ok((named, body))
    }

    pub(super) fn ordinary_run_frame_body(&self, contract: &str) -> Result<Option<Value>> {
        if self.scalar_signature.as_deref() != Some(frame::SIGNATURE)
            || !self
                .package_references
                .iter()
                .any(|reference| reference.qualified_interface == frame::IO[0])
        {
            return Ok(None);
        }
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || contract != BOOTSTRAP_LENGTH_CONTRACT
        {
            return Err(invalid("invalid named ordinary frame metadata"));
        }
        let io = self
            .package_references
            .clone()
            .try_into()
            .map_err(|_| invalid("ordinary frame requires four I/O references"))?;
        let reserved = receipt(frame::Catalog::Reserved);
        let (named, body) = frame::project(
            &self.text,
            &frame::Frame {
                io,
                catalog: if self.scalar_references.is_empty() {
                    frame::Catalog::Original
                } else if self.scalar_references == dispatch()? {
                    frame::Catalog::FileOpen
                } else if self.scalar_references == sites(frame::Catalog::Numeric)? {
                    if frame::Catalog::descriptor_source(&self.text) {
                        frame::Catalog::Descriptor
                    } else if self.text.starts_with(&reserved) {
                        frame::Catalog::Reserved
                    } else {
                        frame::Catalog::Numeric
                    }
                } else {
                    return Err(invalid("invalid named frame dispatch sites"));
                },
            },
        )?;
        let decoded = frame::Frame::from_body(&body)?;
        if receipt(decoded.catalog) + &named != self.text {
            return Err(invalid("noncanonical named ordinary frame source"));
        }
        Ok(Some(body))
    }
}
