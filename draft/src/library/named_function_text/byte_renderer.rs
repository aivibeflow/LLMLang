//! Named reconstruction of the counted renderer's typed comparison body.

use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::canonical_ast::{byte_renderer_source, AstEnvelope, PackageCall};
use crate::{invalid, FunctionSignature, Result};

pub(crate) fn check_reserved_record(
    manifest: &crate::Manifest, function: &crate::semantic_identity::SemanticFunction,
) -> Result<()> {
    use byte_renderer_source::reserved::{REFERENCE_BODY_HASH, SIGNATURE};
    let text = function.named_text.as_ref().ok_or_else(|| invalid("missing reserved renderer named source"))?;
    let (body, reference) = text.reserved_renderer_bodies()?
        .ok_or_else(|| invalid("missing reserved renderer body"))?;
    if manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
        || function.provided_contract_hash != crate::canonical_ast::BOOTSTRAP_LENGTH_CONTRACT
        || reference.body.body_hash()? != REFERENCE_BODY_HASH
        || serde_json::to_value(body)? != function.canonical_body
    {
        return Err(invalid("reserved renderer record differs from its exact Linux source and contract"));
    }
    crate::resolve_function_signature(manifest, &function.function_signature_hash, SIGNATURE)?;
    Ok(())
}

impl NamedFunctionText {
    pub fn reopen_reserved_renderer(
        manifest: &crate::Manifest, function: &crate::semantic_identity::SemanticFunction,
    ) -> Result<crate::semantic_identity::SemanticFunction> {
        check_reserved_record(manifest, function)?;
        let raw = crate::record::encode_unified_function_row(&function.impl_hash, &function.to_row()?)?;
        let (key, row) = crate::record::decode_unified_function_row(&raw)?;
        let reopened = crate::semantic_identity::SemanticFunction::from_row(&key, &row)?;
        check_reserved_record(manifest, &reopened)?;
        if function.to_row()? != reopened.to_row()? {
            return Err(invalid("reserved renderer changed during named-record replay"));
        }
        Ok(reopened)
    }

    pub fn from_reserved_renderer(
        source: &str, signature: &FunctionSignature, requirements: [PackageCall; 3],
    ) -> Result<(Self, AstEnvelope, AstEnvelope)> {
        if crate::function_signature_text(&signature.typed)? != byte_renderer_source::reserved::SIGNATURE {
            return Err(invalid("invalid reserved renderer prototype"));
        }
        let text = Self {
            version: TEXT_VERSION,
            text: compound::render(&compound::parse(source)?)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: requirements.into(),
            scalar_signature: Some(byte_renderer_source::reserved::SIGNATURE.into()),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        text.check_signature(signature)?;
        let (body, reference) = text.reserved_renderer_bodies()?
            .ok_or_else(|| invalid("missing reserved renderer body"))?;
        Ok((text, body, reference))
    }

    pub(crate) fn is_reserved_renderer(&self) -> bool {
        self.scalar_signature.as_deref() == Some(byte_renderer_source::reserved::SIGNATURE)
    }

    pub(super) fn reserved_renderer_bodies(&self) -> Result<Option<(AstEnvelope, AstEnvelope)>> {
        if !self.is_reserved_renderer() { return Ok(None); }
        if self.version != TEXT_VERSION || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some() || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some() || !self.scalar_references.is_empty()
            || self.record_field_type.is_some() || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid reserved renderer named metadata"));
        }
        let requirements = self.package_references.as_slice().try_into()
            .map_err(|_| invalid("reserved renderer requires three ordered append and comparison references"))?;
        let syntax = compound::parse(&self.text)?;
        compound::check_canonical(&syntax, &self.text)?;
        let bodies = byte_renderer_source::reserved::project(&syntax, requirements)?;
        bodies.0.validate()?;
        bodies.1.validate()?;
        Ok(Some(bodies))
    }

    /// Retain renderer source and the exact vector requirements for reconstruction.
    /// Executable admission still requires provider and caller proof.
    pub fn from_counted_renderer(
        source: &str,
        signature: &FunctionSignature,
        requirements: [PackageCall; 2],
    ) -> Result<(Self, AstEnvelope)> {
        let text = Self {
            version: TEXT_VERSION,
            text: compound::render(&compound::parse(source)?)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: requirements.into(),
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        text.check_signature(signature)?;
        let body = text
            .counted_renderer_body()?
            .ok_or_else(|| invalid("invalid renderer prototype"))?;
        Ok((text, body))
    }

    pub(crate) fn counted_renderer_signature(&self) -> Option<&str> {
        if self.package_references.is_empty() {
            return None;
        }
        self.scalar_signature
            .as_deref()
            .filter(|prototype| *prototype == byte_renderer_source::SIGNATURE)
    }

    /// Rebuild the complete typed body before the stored BodyHash is checked.
    pub(super) fn counted_renderer_body(&self) -> Result<Option<AstEnvelope>> {
        let Some(prototype) = self.counted_renderer_signature() else {
            return Ok(None);
        };
        let requirements: &[PackageCall; 2] = self
            .package_references
            .as_slice()
            .try_into()
            .map_err(|_| invalid("renderer requires exactly two ordered vector references"))?;
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || !self.scalar_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid counted renderer named metadata"));
        }
        let syntax = compound::parse(&self.text)?;
        compound::check_canonical(&syntax, &self.text)?;
        let signature = crate::parse_function_signature(
            &crate::canonical_ast::file_acquisition::manifest(),
            prototype,
        )?;
        let envelope = byte_renderer_source::project(
            &signature,
            &syntax,
            requirements,
            byte_renderer_source::SizeSpelling::Active,
        )?;
        envelope.validate()?;
        Ok(Some(envelope))
    }
}
