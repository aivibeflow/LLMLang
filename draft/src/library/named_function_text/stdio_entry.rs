//! Recover a hosted stdio entry from its named text and two requirements.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{stdio_entry, PackageCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

impl NamedFunctionText {
    /// Preserve the authored File local, exact byte literal and interface requirements.
    pub fn from_stdio_entry(
        source: &str,
        signature: &FunctionSignature,
        references: [PackageCall; 2],
    ) -> Result<(Self, Value)> {
        let prototype = crate::function_signature_text(&signature.typed)?;
        if prototype != "() -> ExitStatus" {
            return Err(invalid(
                "hosted stdio entry requires its exact ExitStatus signature",
            ));
        }
        let (text, operation) = stdio_entry::project_source(source, references.clone())?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: Vec::from(references),
                scalar_signature: Some(prototype),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            operation.canonical_body()?,
        ))
    }

    /// Recheck source and ordered references before deriving the canonical entry.
    pub(super) fn stdio_entry_body(&self) -> Result<Option<Value>> {
        if self.scalar_signature.as_deref() != Some("() -> ExitStatus")
            || !self.text.contains("stdout")
            || !self.text.contains("write_all")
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
        {
            return Err(invalid("invalid named hosted stdio entry envelope"));
        }
        let [stdout, write] = self.package_references.as_slice() else {
            return Err(invalid(
                "hosted stdio entry requires ordered stdout and write_all pins",
            ));
        };
        let (canonical, entry) =
            stdio_entry::project_source(&self.text, [stdout.clone(), write.clone()])?;
        if canonical != self.text {
            return Err(invalid("noncanonical named hosted stdio entry"));
        }
        entry.canonical_body().map(Some)
    }
}
