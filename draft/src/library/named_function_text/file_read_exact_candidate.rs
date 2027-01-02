//! Explicit named-text replay for the closed Linux read_exact candidate.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        file_read_exact_candidate::{self, FileReadExactCandidate},
        file_transfer::FileTransfer,
        DirectCall,
    },
    invalid, FunctionSignature, Manifest, Result,
};

/// The candidate uses the current callable-effects profile and registry.
fn check_profile(manifest: &Manifest) -> Result<()> {
    if manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || manifest.language_component_registry_digest
            != crate::language_component_registry_digest()
        || !manifest.dependencies.is_empty()
    {
        return Err(invalid(
            "File read_exact named projection requires the current callable-effects profile",
        ));
    }
    Ok(())
}

impl NamedFunctionText {
    /// Project the authored local reader and exact ordered loop for preflight.
    pub fn project_file_read_exact_candidate(
        manifest: &Manifest,
        source: &str,
        signature: &FunctionSignature,
        selected: Option<(DirectCall, String)>,
    ) -> Result<Self> {
        check_profile(manifest)?;
        Self::from_file_read_exact_candidate(manifest, source, signature, selected)
            .map(|(named, _)| named)
    }

    /// Rebuild the comparison-only typed loop from named text and exact selected declarations.
    pub fn replay_file_read_exact_candidate(
        &self,
        manifest: &Manifest,
        signature: &FunctionSignature,
        selected: &DirectCall,
        transfer: &FileTransfer,
    ) -> Result<serde_json::Value> {
        check_profile(manifest)?;
        let signature_text = crate::function_signature_text(&signature.typed)?;
        if self.scalar_signature.as_deref() != Some(signature_text.as_str()) {
            return Err(invalid(
                "File read_exact named prototype differs from the selected declaration",
            ));
        }
        let operation = self.file_read_exact_candidate(manifest)?;
        operation.check_reader(selected, transfer)?;
        let body = operation.canonical_body()?;
        if FileReadExactCandidate::from_body(&body)? != operation {
            return Err(invalid(
                "File read_exact named loop could not be reconstructed",
            ));
        }
        Ok(body)
    }

    /// Prepare standard named text for the comparison candidate and its local reader.
    fn from_file_read_exact_candidate(
        manifest: &Manifest,
        source: &str,
        signature: &FunctionSignature,
        reader: Option<(DirectCall, String)>,
    ) -> Result<(Self, FileReadExactCandidate)> {
        let signature_text = crate::function_signature_text(&signature.typed)?;
        if crate::parse_function_signature(manifest, &signature_text)? != *signature {
            return Err(invalid(
                "inconsistent named File read_exact candidate signature",
            ));
        }
        let (text, operation) =
            file_read_exact_candidate::project_source(&signature.typed, source, reader)?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: Vec::new(),
                scalar_signature: Some(signature_text),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            operation,
        ))
    }

    /// Reconstruct the candidate from named text and its typed prototype alone.
    fn file_read_exact_candidate(&self, manifest: &Manifest) -> Result<FileReadExactCandidate> {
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
            return Err(invalid("invalid named File read_exact candidate envelope"));
        }
        let prototype = self
            .scalar_signature
            .as_deref()
            .ok_or_else(|| invalid("missing named File read_exact candidate prototype"))?;
        let signature = crate::parse_function_signature(manifest, prototype)?;
        if crate::function_signature_text(&signature.typed)? != prototype {
            return Err(invalid(
                "noncanonical named File read_exact candidate prototype",
            ));
        }
        let (text, operation) =
            file_read_exact_candidate::project_source(&signature.typed, &self.text, None)?;
        if text != self.text {
            return Err(invalid("noncanonical named File read_exact candidate text"));
        }
        Ok(operation)
    }
}
