//! Restore the checked File transfer from named text and its retained syscall requirement.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{file_acquisition, file_transfer, PackageCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

impl NamedFunctionText {
    /// Encode canonical named tokens and recover the File transfer's typed body.
    pub fn from_file_transfer(
        source: &str,
        signature: &FunctionSignature,
        reference: PackageCall,
    ) -> Result<(Self, Value)> {
        let (text, read) = file_transfer::project_source(&signature.typed, source, reference.clone())?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: vec![reference],
                scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            read.canonical_body()?,
        ))
    }

    /// Recover the exact body on wire, leaving scalar transfer wrappers on their existing path.
    pub(super) fn file_transfer_body(&self) -> Result<Option<Value>> {
        if !self.package_references.iter().any(|reference| {
            [file_transfer::Mode::Read, file_transfer::Mode::Write]
                .into_iter().any(|mode| mode.descriptor_use().matches(reference))
        }) {
            return Ok(None);
        }
        let Some(signature) = self.scalar_signature.as_deref() else {
            return Ok(None);
        };
        let signature = crate::parse_function_signature(&file_acquisition::manifest(), signature)?;
        if file_transfer::prototype(&signature.typed).is_none() {
            return Ok(None);
        }
        let [reference] = self.package_references.as_slice() else {
            return Err(invalid("File transfer requires exactly one syscall requirement"));
        };
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || !self.scalar_references.is_empty()
        {
            return Err(invalid("invalid named File transfer envelope"));
        }
        let (text, read) = file_transfer::project_source(&signature.typed, &self.text, reference.clone())?;
        if text != self.text {
            return Err(invalid("noncanonical named File transfer text"));
        }
        read.canonical_body().map(Some)
    }
}
