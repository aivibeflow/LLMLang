//! Replay the checked typed decimal Text composition from the original named AST.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{self, decimal_text::provider_signatures, DirectCall, PackageCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;
use syn::Block;

impl NamedFunctionText {
    pub fn decimal_text_signature(signature: &FunctionSignature) -> bool {
        signature.typed["result"] == "Text"
            && signature.typed["parameters"].as_array().is_some_and(
                |params| matches!(params.as_slice(), [value] if value["type"] == "U64"),
            )
    }

    pub fn from_decimal_text(
        source: &str,
        signature: &FunctionSignature,
        calls: [DirectCall; 2],
        trap: PackageCall,
    ) -> Result<(Self, Value)> {
        let text = Self {
            version: TEXT_VERSION,
            text: compound::render(&compound::parse(source)?)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![trap],
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: calls
                .into_iter()
                .zip(provider_signatures())
                .map(|(reference, signature)| ScalarReference::RecordDirect {
                    reference,
                    signature,
                })
                .collect(),
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        let body = text
            .decimal_text_body()?
            .ok_or_else(|| invalid("missing owned Text references"))?;
        Ok((text, body))
    }

    pub fn decimal_text_body(&self) -> Result<Option<Value>> {
        let Some(prototype) = self
            .scalar_signature
            .as_deref()
            .filter(|signature| signature.ends_with(") -> Text"))
        else {
            return Ok(None);
        };
        let [ScalarReference::RecordDirect {
            reference: writer,
            signature: writer_type,
        }, ScalarReference::RecordDirect {
            reference: append,
            signature: append_type,
        }] = self.scalar_references.as_slice()
        else {
            return Err(invalid(
                "Text composition requires its ordered writer and append references",
            ));
        };
        let signatures = provider_signatures();
        if [writer_type, append_type] != [&signatures[0], &signatures[1]] {
            return Err(invalid(
                "owned Text references have the wrong argument and result types",
            ));
        }
        let [trap] = self.package_references.as_slice() else {
            return Err(invalid(
                "Text composition requires its exact trap requirement",
            ));
        };
        let signature = super::ordinary_scalar::stored_signature(prototype)?;
        if signature.typed.as_object().is_none_or(|fields| fields.len() != 2)
            || !Self::decimal_text_signature(&signature)
        {
            return Err(invalid("Text composition requires its exact U64 prototype"));
        }
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid named Text composition metadata"));
        }
        let block = compound::parse(&self.text)?;
        compound::check_canonical(&block, &self.text)?;
        canonical_ast::c_string::match_abort(&block, trap)?;
        check(&block, &signature)?;
        canonical_ast::decimal_text::body(writer.clone(), append.clone(), trap.clone()).map(Some)
    }
}

fn check(block: &Block, signature: &FunctionSignature) -> Result<()> {
    let [write, append] = canonical_ast::decimal_text::text_paths(block)
        .ok_or_else(|| invalid("expected qualified writer and copy paths"))?;
    let abort = canonical_ast::c_string::abort_path(block).ok_or_else(|| invalid("missing decimal abort"))?;
    let expected: Block = syn::parse_quote!({
        let mut buffer = [0u8; 20];
        let start = #write(&mut buffer, value);
        let digits = &buffer[start..];
        let mut owner: Allocation<U8> = allocation::values(slice::len(digits));
        if !#append(&mut owner, digits) {
            #abort();
        }
        match allocation::into_utf8(owner) {
            Ok(text) => text,
            Err(_) => #abort(),
        }
    });
    if !compound::matches_bindings(block, expected, signature, &["value"])? {
        return Err(invalid(
            "expected the exact owned decimal buffer, append and UTF-8 transfer",
        ));
    }
    Ok(())
}
