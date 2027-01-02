//! Named text for the exact typed Linux File.seek comparison.

use super::{
    file_release::{split_field, with_field, LEGACY_FIELD},
    NamedFunctionText, TEXT_VERSION,
};
use crate::{
    canonical_ast::{
        file_acquisition,
        file_seek_active, scoped_syscall::DescriptorUse,
        PackageCall,
    },
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

impl NamedFunctionText {
    /// Preserve the checked source, typed prototype and one ordinary lseek requirement.
    pub fn from_file_seek(
        source: &str,
        signature: &FunctionSignature,
        lseek: PackageCall,
    ) -> Result<(Self, Value)> {
        let (field, _) = split_field(source)?;
        Self::from_file_seek_field(source, signature, lseek, field.unwrap_or(LEGACY_FIELD))
    }

    /// Bind source to the exact descriptor slot of the receiver declaration.
    pub fn from_file_seek_field(
        source: &str,
        signature: &FunctionSignature,
        lseek: PackageCall,
        field: &str,
    ) -> Result<(Self, Value)> {
        let (stored, source) = split_field(source)?;
        if stored.is_some_and(|slot| slot != field) {
            return Err(invalid(
                "named descriptor slot differs from the declared resource",
            ));
        }
        let (text, body) = file_seek_active::project_named(
            source,
            signature,
            lseek.clone(),
            ("x86_64", "linux"),
            field,
        )?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text: with_field(field, &text)?,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: vec![lseek],
                scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            body,
        ))
    }

    /// Rebuild the same canonical File.seek body from the retained text and prototype.
    pub(super) fn file_seek_body(&self) -> Result<Option<Value>> {
        let Some(prototype) = self.scalar_signature.as_deref() else {
            return Ok(None);
        };
        if !matches!(self.package_references.as_slice(), [call] if DescriptorUse::SEEK.matches(call)) {
            return Ok(None);
        }
        let signature = crate::parse_function_signature(&file_acquisition::manifest(), prototype)?;
        if !file_seek_active::matches_signature(&signature.typed) {
            return Ok(None);
        }
        let [lseek] = self.package_references.as_slice() else {
            return Err(invalid("named File seek requires one lseek reference"));
        };
        let (canonical, body) = Self::from_file_seek(&self.text, &signature, lseek.clone())?;
        if canonical != *self {
            return Err(invalid("noncanonical named File seek"));
        }
        Ok(Some(body))
    }
}
