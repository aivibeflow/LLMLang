//! Restore a named File loop with an explicit local writer pin from FUNCTIONS text.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{file_acquisition, file_write_all, DirectCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

impl NamedFunctionText {
    /// Resolve the authored writer spelling to its exact immutable local implementation.
    pub fn from_file_write_all(
        source: &str,
        signature: &FunctionSignature,
        writer_name: &str,
        writer: DirectCall,
    ) -> Result<(Self, Value)> {
        let (text, operation) =
            file_write_all::project_source(&signature.typed, source, Some((writer_name, writer)))?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: Vec::new(),
                scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            operation.canonical_body()?,
        ))
    }

    /// Replay the lexical bindings and pinned call without reading a separate AST from wire.
    pub(super) fn file_write_all_body(&self) -> Result<Option<Value>> {
        if !self.text.contains("while")
            || !self.text.contains("transferred")
            || !self.text.contains("Interrupted")
        {
            return Ok(None);
        }
        let Some(prototype) = self.scalar_signature.as_deref() else {
            return Ok(None);
        };
        let signature = crate::parse_function_signature(&file_acquisition::manifest(), prototype)?;
        if file_write_all::prototype(&signature.typed).is_none() {
            return Ok(None);
        }
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || !self.package_references.is_empty()
            || !self.scalar_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid named File write_all envelope"));
        }
        let (text, operation) = file_write_all::project_source(&signature.typed, &self.text, None)?;
        if text != self.text {
            return Err(invalid("noncanonical named File write_all text"));
        }
        operation.canonical_body().map(Some)
    }
}
