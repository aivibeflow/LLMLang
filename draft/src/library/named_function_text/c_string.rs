//! Reconstruct the owned C-string conversion from its exact calls.

use super::{NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{c_string, DirectCall, PackageCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

impl NamedFunctionText {
    /// Project the hosted conversion with two exact local providers and an abort import.
    pub fn from_checked_c_string(
        source: &str,
        signature: &FunctionSignature,
        scan: DirectCall,
        append: DirectCall,
        trap: PackageCall,
    ) -> Result<(Self, Value)> {
        if !c_string::is_signature(signature) {
            return Err(invalid("expected the checked C-string prototype"));
        }
        let text = c_string::check_source(source, signature)?;
        c_string::match_abort(&syn::parse_str(&text).map_err(|_| invalid("invalid C-string block"))?, &trap)?;
        let body = c_string::active_body(scan.clone(), append.clone(), trap.clone())?;
        let scalar_references = [scan, append]
            .into_iter()
            .zip(c_string::provider_signatures())
            .map(|(reference, signature)| ScalarReference::RecordDirect {
                reference,
                signature,
            })
            .collect();
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: vec![trap],
                scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
                scalar_references,
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            body,
        ))
    }

    pub(super) fn c_string_body(&self) -> Result<Option<Value>> {
        let Some(signature) = self.scalar_signature.as_deref().and_then(c_string::prototype) else {
            return Ok(None);
        };
        if let (
            [ScalarReference::RecordDirect {
                reference: scan, ..
            }, ScalarReference::RecordDirect {
                reference: append, ..
            }],
            [trap],
        ) = (
            self.scalar_references.as_slice(),
            self.package_references.as_slice(),
        ) {
            let (expected, body) = Self::from_checked_c_string(
                &self.text,
                &signature,
                scan.clone(),
                append.clone(),
                trap.clone(),
            )?;
            if expected != *self {
                return Err(invalid("noncanonical named checked C-string"));
            }
            return Ok(Some(body));
        }
        Err(invalid("expected two local C-string providers and one trap import"))
    }
}
