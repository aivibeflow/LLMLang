//! Named comparison of explicit File close before executable admission.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{file_acquisition, file_close, PackageCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

/// Identify the exact owned close signature eligible for a verification preview.
pub fn file_close_signature(signature: &FunctionSignature) -> bool {
    file_close::prototype(&signature.typed).is_some()
}

impl NamedFunctionText {
    /// Project the owned close body using its retained Linux interface.
    pub fn from_file_close(
        source: &str,
        signature: &FunctionSignature,
        close: PackageCall,
    ) -> Result<(Self, Value)> {
        let (text, body) = file_close::project_source(&signature.typed, source, &close)?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: vec![close],
                scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            body,
        ))
    }

    /// Rebuild comparison text at the owned close prototype, leaving Drop cleanup on its own route.
    pub(super) fn file_close_body(&self) -> Result<Option<Value>> {
        if !self
            .package_references
            .iter()
            .any(|reference| reference.qualified_interface == "syscalls.close")
        {
            return Ok(None);
        }
        let Some(prototype) = self.scalar_signature.as_deref() else {
            return Ok(None);
        };
        let signature = crate::parse_function_signature(&file_acquisition::manifest(), prototype)?;
        if file_close::prototype(&signature.typed).is_none() {
            return Ok(None);
        }
        let [close] = self.package_references.as_slice() else {
            return Err(invalid("explicit File close requires one close reference"));
        };
        let (canonical, body) = Self::from_file_close(&self.text, &signature, close.clone())?;
        if canonical != *self {
            return Err(invalid("noncanonical named explicit File close"));
        }
        Ok(Some(body))
    }
}
