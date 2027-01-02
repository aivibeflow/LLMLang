//! Reconstruct standard-stream acquisition from named source and the retained fcntl prototype.

use crate::canonical_ast::scoped_syscall::DescriptorUse;
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{canonical_ast::{file_acquisition, PackageCall}, invalid, FunctionSignature, Result};
use serde_json::Value;

impl NamedFunctionText {
    /// A shared import or a similarly named user operation does not select a
    /// resource codec. Each candidate must still replay its full body and pins.
    pub(super) fn resource_candidate(&self, required: DescriptorUse, intrinsic: &str) -> bool {
        self.package_references.iter().any(|reference| required.matches(reference))
            && super::dispatch_identifiers(&self.text)
                .is_ok_and(|dispatch| dispatch.calls.contains(intrinsic))
    }

    /// Retain named acquisition text and the single interface used at both fcntl call sites.
    pub fn from_file_acquisition(source: &str, signature: &FunctionSignature, fcntl: PackageCall) -> Result<(Self, Value)> {
        let source = file_acquisition::project_source(&signature.typed, source)?;
        let body = source.operation(fcntl.clone())?.canonical_body()?;
        Ok((Self {
            version: TEXT_VERSION,
            text: source.text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![fcntl],
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        }, body))
    }

    /// Replay the entire canonical acquisition from the named row's own inputs.
    pub(super) fn file_acquisition_body(&self) -> Result<Option<Value>> {
        if !self.resource_candidate(DescriptorUse::COMMAND, "resource::acquire") {
            return Ok(None);
        }
        let [fcntl] = self.package_references.as_slice() else {
            return Err(invalid("named File acquisition requires exactly one fcntl requirement"));
        };
        if self.version != TEXT_VERSION || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some() || self.adapter_reference.is_some() || self.vector_clone_trap.is_some()
            || self.record_field_type.is_some() || self.record_constructor_type_hash.is_some() || !self.scalar_references.is_empty()
        {
            return Err(invalid("invalid named File acquisition envelope"));
        }
        let signature = self.scalar_signature.as_deref().ok_or_else(|| invalid("missing named File acquisition prototype"))?;
        let signature = crate::parse_function_signature(&file_acquisition::manifest(), signature)?;
        let source = file_acquisition::project_source(&signature.typed, &self.text)?;
        if source.text != self.text {
            return Err(invalid("noncanonical named File acquisition text"));
        }
        source.operation(fcntl.clone())?.canonical_body().map(Some)
    }
}

#[test]
fn resource_dispatch_requires_the_intrinsic_and_its_declared_effect() -> Result<()> {
    let review = crate::linux_review::selected()?;
    let mut named = NamedFunctionText {
        version: TEXT_VERSION,
        text: "{ resource::acquire(a, b) }".into(),
        package_references: vec![PackageCall {
            package_slot: review.descriptor.owner.clone(),
            qualified_interface: crate::linux_review::interface(DescriptorUse::COMMAND.role()?)?,
            function_signature_hash: "a".repeat(64),
            required_interface_hash: "b".repeat(64),
            required_contract_hash: "c".repeat(64),
        }],
        primitive_reference: None, adapter_reference: None, vector_clone_trap: None,
        scalar_signature: None, scalar_references: Vec::new(),
        record_field_type: None, record_constructor_type_hash: None,
    };
    assert!(named.resource_candidate(DescriptorUse::COMMAND, "resource::acquire"));
    assert!(!named.resource_candidate(DescriptorUse::RELEASE, "resource::acquire"));
    assert!(named.file_acquisition_body().is_err());
    for text in [
        "{ vendor::acquire(a, b) }", "{ vendor::resource::acquire(a, b) }",
        "{ let acquired = value; acquired }", r#"{ "resource::acquire()" }"#,
    ] {
        named.text = text.into();
        assert!(named.file_acquisition_body()?.is_none(), "{text}");
    }
    Ok(())
}
