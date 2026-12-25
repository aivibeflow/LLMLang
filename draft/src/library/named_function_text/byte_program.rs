//! Typed replay for shared byte inputs or an exclusive byte output.
use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::{canonical_ast::byte_program, invalid, FunctionSignature, Result};
use serde_json::Value;
use syn::Ident;

fn names(text: &str) -> Option<(Ident, Ident, bool)> {
    let (input, rest) = text.strip_prefix('(')?.split_once(": ByteSlice, ")?;
    let (output, writable) = match rest.strip_suffix(": \"&mut [U8]\") -> Bool") {
        Some(output) => (output, true),
        None => (rest.strip_suffix(": ByteSlice) -> Bool")?, false),
    };
    Some((
        syn::parse_str(input).ok()?,
        syn::parse_str(output).ok()?,
        writable,
    ))
}

pub fn parameters(signature: &FunctionSignature) -> Option<(Ident, Ident, bool)> {
    names(&crate::function_signature_text(&signature.typed).ok()?)
}

impl NamedFunctionText {
    pub(crate) fn is_byte_program(&self) -> bool {
        self.scalar_signature.as_deref().and_then(names).is_some()
    }

    pub fn from_byte_program(signature: &FunctionSignature, source: &str) -> Result<(Self, Value)> {
        let (input, output, writable) =
            parameters(signature).ok_or_else(|| invalid("expected byte program parameters"))?;
        let syntax = compound::parse(source)?;
        let projected = byte_program::project(&syntax, &input, &output, writable)?;
        let named = Self {
            version: TEXT_VERSION,
            text: compound::render(&syntax)?,
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: vec![],
            package_references: vec![],
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        if named.byte_program_body()? != projected {
            return Err(invalid("byte program formatting changed its typed meaning"));
        }
        Ok((named, projected))
    }

    pub(super) fn byte_program_body(&self) -> Result<Value> {
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || !self.package_references.is_empty()
            || !self.scalar_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid byte program metadata"));
        }
        let (input, output, writable) = self
            .scalar_signature
            .as_deref()
            .and_then(names)
            .ok_or_else(|| invalid("missing byte program prototype"))?;
        let block = compound::parse(&self.text)?;
        compound::check_canonical(&block, &self.text)?;
        byte_program::project(&block, &input, &output, writable)
    }
}
