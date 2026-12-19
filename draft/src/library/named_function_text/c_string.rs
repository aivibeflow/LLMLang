//! Reconstruct the comparison body of the archived owned C-string conversion.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{c_string, PackageCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

impl NamedFunctionText {
    /// Project the exact named C-string conversion while retaining its call requirements.
    pub fn from_c_string(
        source: &str,
        signature: &FunctionSignature,
        calls: [PackageCall; 3],
    ) -> Result<(Self, Value)> {
        let signature = crate::function_signature_text(&signature.typed)?;
        if signature != c_string::SIGNATURE {
            return Err(invalid("expected the archived C-string signature"));
        }
        let (text, body) = c_string::project(source, &calls)?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: Vec::from(calls),
                scalar_signature: Some(signature),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            body,
        ))
    }

    /// Re-derive the closed comparison form before accepting any carried body identity.
    pub(super) fn c_string_body(&self) -> Result<Option<Value>> {
        if self.scalar_signature.as_deref() != Some(c_string::SIGNATURE) {
            return Ok(None);
        }
        let [scan, append, trap] = self.package_references.as_slice() else {
            return Err(invalid(
                "C-string comparison requires three call references",
            ));
        };
        let signature = crate::parse_function_signature(
            &crate::canonical_ast::file_acquisition::manifest(),
            c_string::SIGNATURE,
        )?;
        let (expected, body) = Self::from_c_string(
            &self.text,
            &signature,
            [scan.clone(), append.clone(), trap.clone()],
        )?;
        if expected != *self {
            return Err(invalid("noncanonical named C-string comparison"));
        }
        Ok(Some(body))
    }
}
