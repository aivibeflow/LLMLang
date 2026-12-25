//! Retain the entire named Linux File open operation and ordered calls.
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{file_acquisition, file_open_active as open, PackageCall},
    invalid, FunctionSignature, Result,
};
use quote::ToTokens;
use serde_json::Value;

impl NamedFunctionText {
    pub fn from_file_open(
        source: &str,
        signature: &FunctionSignature,
        calls: Vec<PackageCall>,
    ) -> Result<(Self, Value)> {
        let body = open::project(source, signature, &calls)?;
        let text = syn::parse_str::<syn::Block>(source)
            .map_err(|_| invalid("invalid Linux open body"))?
            .into_token_stream()
            .to_string();
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: calls,
                scalar_signature: Some(open::signature()),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            body,
        ))
    }

    pub(super) fn file_open_body(&self) -> Result<Option<Value>> {
        if self.scalar_signature.as_deref() != Some(open::signature().as_str()) {
            return Ok(None);
        }
        let signature =
            crate::parse_function_signature(&file_acquisition::manifest(), &open::signature())?;
        let (named, body) =
            Self::from_file_open(&self.text, &signature, self.package_references.clone())?;
        if named != *self {
            return Err(invalid("noncanonical File open text"));
        }
        Ok(Some(body))
    }
}
