//! Named comparison of explicit File close before executable admission.

use crate::canonical_ast::scoped_syscall::DescriptorUse;
use super::{
    file_release::{split_field, with_field, LEGACY_FIELD},
    NamedFunctionText, TEXT_VERSION,
};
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
        let (field, _) = split_field(source)?;
        Self::from_file_close_field(source, signature, close, field.unwrap_or(LEGACY_FIELD))
    }

    /// Bind source to the exact descriptor slot of the receiver declaration.
    pub fn from_file_close_field(
        source: &str,
        signature: &FunctionSignature,
        close: PackageCall,
        field: &str,
    ) -> Result<(Self, Value)> {
        let (stored, source) = split_field(source)?;
        if stored.is_some_and(|slot| slot != field) {
            return Err(invalid(
                "named descriptor slot differs from the declared resource",
            ));
        }
        let (text, body) = file_close::project_source(&signature.typed, source, &close, field)?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text: with_field(field, &text)?,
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
        if !self.resource_candidate(DescriptorUse::RELEASE, "resource::release") {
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
