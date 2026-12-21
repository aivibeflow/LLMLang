//! Wire reconstruction for the closed typed frame record.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{ordinary_run_frame as frame, BOOTSTRAP_LENGTH_CONTRACT},
    invalid, semantic_identity::SemanticFunction, FunctionSignature, Result,
};
use serde_json::Value;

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
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: frame.io.to_vec(),
            scalar_signature: Some(frame::SIGNATURE.into()),
            scalar_references: Vec::new(),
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
            || !self.scalar_references.is_empty()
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
        let (named, body) = frame::project(&self.text, &frame::Frame { io })?;
        if named != self.text {
            return Err(invalid("noncanonical named ordinary frame source"));
        }
        Ok(Some(body))
    }
}
