use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{ordinary_launcher as launcher, PackageCall, BOOTSTRAP_LENGTH_CONTRACT},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

impl NamedFunctionText {
    pub fn from_ordinary_launcher(
        source: &str,
        signature: &FunctionSignature,
        io: [PackageCall; 4],
    ) -> Result<(Self, Value)> {
        let (text, body) = launcher::project(source, &io)?;
        let named = Self {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: io.to_vec(),
            scalar_signature: Some(launcher::SIGNATURE.into()),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        named.check_signature(signature)?;
        Ok((named, body))
    }

    pub(super) fn ordinary_launcher_body(&self, contract: &str) -> Result<Option<Value>> {
        if self.scalar_signature.as_deref() != Some(launcher::SIGNATURE)
            || self.package_references.is_empty()
        {
            return Ok(None);
        }
        let Ok(io) = <&[PackageCall; 4]>::try_from(self.package_references.as_slice()) else {
            return Err(invalid(
                "ordinary launcher requires the four File providers",
            ));
        };
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || !self.scalar_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || contract != BOOTSTRAP_LENGTH_CONTRACT
        {
            return Err(invalid("invalid named ordinary launcher metadata"));
        }
        let (named, body) = launcher::project(&self.text, io)?;
        if named != self.text {
            return Err(invalid("noncanonical ordinary launcher source"));
        }
        Ok(Some(body))
    }
}
