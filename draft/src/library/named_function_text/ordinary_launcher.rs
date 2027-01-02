use crate::canonical_ast::ordinary_run_frame::Acquisition;
use super::{NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{self as ast, ordinary_launcher as launcher, PackageCall, empty_length_contract},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

/// Keep the typed prototype of every local subject in launcher call order.
fn direct_sites(body: &Value) -> Result<Vec<ScalarReference>> {
    super::ordinary_run_frame::direct_sites(launcher::selected_direct_calls(body)?, launcher::PROTOTYPES)
}

impl NamedFunctionText {
    pub fn from_ordinary_launcher(
        source: &str,
        signature: &FunctionSignature,
        io: [PackageCall; 4],
        acquisition: Acquisition<'_>,
        direct: &[ast::DirectCall; 8],
    ) -> Result<(Self, Value)> {
        let (text, body) = launcher::project(source, direct, &io, acquisition)?;
        let named = Self {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: io.to_vec(),
            scalar_signature: Some(launcher::SIGNATURE.into()),
            scalar_references: direct_sites(&body)?,
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        named.check_signature(signature)?;
        Ok((named, body))
    }

    pub(super) fn ordinary_launcher_body(&self, contract: &str, acquisition: Acquisition<'_>) -> Result<Option<Value>> {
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
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || contract != empty_length_contract()
        {
            return Err(invalid("invalid named ordinary launcher metadata"));
        }
        let direct = super::ordinary_run_frame::retained(&self.scalar_references, [0,1,2,3,4,5,6,7])?;
        let (named, body) = launcher::project(&self.text, &direct, io, acquisition)?;
        if self.scalar_references != direct_sites(&body)? {
            return Err(invalid("ordinary launcher direct references differ from the selected calls"));
        }
        if named != self.text {
            return Err(invalid("noncanonical ordinary launcher source"));
        }
        Ok(Some(body))
    }
}
