use super::{NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{ordinary_launcher as launcher, ordinary_run_frame::Catalog, PackageCall, BOOTSTRAP_LENGTH_CONTRACT},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

/// The old launcher used implicit, fixed local subjects. Record the new
/// subjects in command order with the existing typed direct-call wire form.
fn projectors(body: &Value) -> Result<Vec<ScalarReference>> {
    use crate::canonical_ast::{parse_body_type_annotation as ty, RecordCallSignature};
    let bytes = ty("ByteSlice")?;
    let vector = ty("Vector<U8>")?;
    let mut command = vec![bytes.clone(); 5];
    command.push(ty("Bool")?);
    let guard = vec![bytes; 5];
    let mut row = guard.clone();
    row.insert(4, ty("U8")?);
    Ok(launcher::selected_direct_calls(body)?
        .into_iter()
        .skip(2)
        .take(3)
        .zip([command, guard, row])
        .map(|(reference, parameters)| ScalarReference::RecordDirect {
            reference,
            signature: RecordCallSignature {
                parameters,
                result: vector.clone(),
            },
        })
        .collect())
}

fn receipt(catalog: Catalog) -> String {
    if catalog == Catalog::Descriptor { catalog.header() } else { String::new() }
}

impl NamedFunctionText {
    pub fn from_ordinary_launcher(
        source: &str,
        signature: &FunctionSignature,
        io: [PackageCall; 4],
        catalog: Catalog,
    ) -> Result<(Self, Value)> {
        let (text, body) = launcher::project(source, &io, catalog)?;
        let named = Self {
            version: TEXT_VERSION,
            text: receipt(catalog) + &text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: io.to_vec(),
            scalar_signature: Some(launcher::SIGNATURE.into()),
            scalar_references: if catalog != Catalog::Original { projectors(&body)? } else { Vec::new() },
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
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || contract != BOOTSTRAP_LENGTH_CONTRACT
        {
            return Err(invalid("invalid named ordinary launcher metadata"));
        }
        let catalog = if let [ScalarReference::RecordDirect { reference, .. }, _, _] = self.scalar_references.as_slice() {
            // Identify the profile by its command projector, then rederive the
            // entire reference list from the authenticated owned row frames.
            [Catalog::FileOpen, Catalog::Numeric, Catalog::Reserved].into_iter()
                .find(|catalog| launcher::direct_calls(*catalog)[2] == *reference)
                .ok_or_else(|| invalid("unknown ordinary launcher projectors"))?
        } else if self.scalar_references.is_empty() {
            Catalog::Original
        } else {
            return Err(invalid("unknown ordinary launcher projectors"));
        };
        let catalog = if catalog == Catalog::FileOpen && Catalog::descriptor_source(&self.text) { Catalog::Descriptor } else { catalog };
        let (named, body) = launcher::project(&self.text, io, catalog)?;
        if catalog != Catalog::Original && self.scalar_references != projectors(&body)? {
            return Err(invalid("ordinary launcher references differ from the selected projectors"));
        }
        if receipt(catalog) + &named != self.text {
            return Err(invalid("noncanonical ordinary launcher source"));
        }
        Ok(Some(body))
    }
}
