//! Retain the entire named Linux File open operation and ordered calls.
use super::{NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{c_string, file_acquisition, file_open_active as open, DirectCall, PackageCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

/// Preserve the checked local conversion alongside the syscall requirements.
/// Reconstruct its type tags from the same declaration as the callee.
fn path_reference(body: &Value) -> Result<ScalarReference> {
    let reference: DirectCall = serde_json::from_value(body["body"]["path"]["reference"].clone())?;
    reference.validate()?;
    Ok(ScalarReference::NominalDirect {
        reference,
        parameters: vec![c_string::ARGUMENT.into()],
        result: c_string::RESULT.into(),
    })
}

impl NamedFunctionText {
    pub fn from_file_open(
        source: &str,
        signature: &FunctionSignature,
        calls: Vec<PackageCall>,
        path: DirectCall,
    ) -> Result<(Self, Value)> {
        let (text, body) = open::project_named(source, signature, &calls, path)?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: calls,
                scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
                scalar_references: vec![path_reference(&body)?],
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            body,
        ))
    }

    pub(super) fn file_open_body(&self) -> Result<Option<Value>> {
        let Some(text) = self.scalar_signature.as_deref() else {
            return Ok(None);
        };
        if !matches!(self.package_references.as_slice(), [first, _, _] if open::SITES[0].1.matches(first)) {
            return Ok(None);
        }
        let signature = crate::parse_function_signature(&file_acquisition::manifest(), text)?;
        if !open::matches_signature(&signature.typed)? {
            return Ok(None);
        }
        let [ScalarReference::NominalDirect { reference, .. }] = self.scalar_references.as_slice() else {
            return Err(invalid("missing direct path conversion"));
        };
        let (named, body) =
            Self::from_file_open(&self.text, &signature, self.package_references.clone(), reference.clone())?;
        if named != *self {
            return Err(invalid("noncanonical File open text or references"));
        }
        Ok(Some(body))
    }
}
