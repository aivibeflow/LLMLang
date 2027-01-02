use super::{ordinary_run_frame::{dispatch, retained}, NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{ordinary_project_helper as helper, DirectCall, PackageCall, empty_length_contract},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

impl NamedFunctionText {
    pub fn from_ordinary_project_helper(
        source: &str,
        signature: &FunctionSignature,
        append: PackageCall,
        calls: &[DirectCall; 2],
    ) -> Result<(Self, Value)> {
        let (text, body) = helper::project(source, &append, calls)?;
        let named = Self {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![append],
            scalar_signature: Some(helper::SIGNATURE.into()),
            scalar_references: dispatch(calls)?,
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        named.check_signature(signature)?;
        Ok((named, body))
    }

    pub(super) fn ordinary_project_helper_body(&self, contract: &str) -> Result<Option<Value>> {
        if self.scalar_signature.as_deref() != Some(helper::SIGNATURE) {
            return Ok(None);
        }
        let [append] = self.package_references.as_slice() else {
            return Err(invalid(
                "ordinary project_helper requires one bounded append",
            ));
        };
        let calls = retained(&self.scalar_references, [0, 1])?;
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || self.scalar_references != dispatch(&calls)?
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || contract != empty_length_contract()
        {
            return Err(invalid("invalid named ordinary project_helper metadata"));
        }
        let (named, body) = helper::project(&self.text, append, &calls)?;
        if named != self.text {
            return Err(invalid("noncanonical named ordinary project_helper source"));
        }
        Ok(Some(body))
    }
}
