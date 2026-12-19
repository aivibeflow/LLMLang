//! Replay the checked typed decimal Text composition from the original named AST.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{self, decimal_text::provider_signatures, DirectCall, PackageCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;
use std::collections::BTreeSet;
use syn::{Block, Ident, Pat, Stmt};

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
        if !self
            .scalar_signature
            .as_deref()
            .is_some_and(|signature| signature.ends_with(") -> Text"))
        {
            return Ok(None);
        }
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
        let value: Ident = self
            .scalar_signature
            .as_deref()
            .and_then(|signature| signature.strip_prefix('(')?.strip_suffix(": U64) -> Text"))
            .and_then(|name| syn::parse_str(name).ok())
            .ok_or_else(|| invalid("Text composition requires its exact U64 prototype"))?;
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
        check(&block, &value)?;
        canonical_ast::decimal_text::body(writer.clone(), append.clone(), trap.clone()).map(Some)
    }
}

fn check(block: &Block, value: &Ident) -> Result<()> {
    let reject = || invalid("expected the exact owned decimal buffer, append and UTF-8 transfer");
    let [Stmt::Local(buffer), Stmt::Local(start), Stmt::Local(digits), Stmt::Local(owner), _, Stmt::Expr(syn::Expr::Match(convert), None)] =
        block.stmts.as_slice()
    else {
        return Err(reject());
    };
    let Pat::Type(owner) = &owner.pat else {
        return Err(reject());
    };
    let [Pat::Ident(buffer), Pat::Ident(start), Pat::Ident(digits), Pat::Ident(owner)] =
        [&buffer.pat, &start.pat, &digits.pat, owner.pat.as_ref()]
    else {
        return Err(reject());
    };
    let [ok, _] = convert.arms.as_slice() else {
        return Err(reject());
    };
    let Pat::TupleStruct(success) = &ok.pat else {
        return Err(reject());
    };
    let Some(Pat::Ident(text)) = success.elems.first() else {
        return Err(reject());
    };
    let (buffer, start, digits, owner, text) = (
        &buffer.ident,
        &start.ident,
        &digits.ident,
        &owner.ident,
        &text.ident,
    );
    if [value, buffer, start, digits, owner, text]
        .into_iter()
        .map(|name| name.to_string().trim_start_matches("r#").to_owned())
        .collect::<BTreeSet<_>>()
        .len()
        != 6
    {
        return Err(reject());
    }
    let expected: Block = syn::parse_quote!({
        let mut #buffer = [0u8; 20];
        let #start = stdlib::write_decimal(&mut #buffer, #value);
        let #digits = &#buffer[#start..];
        let mut #owner: Allocation<U8> = allocation::values(slice::len(#digits));
        if !stdlib::append_bytes(&mut #owner, #digits) { builtin::trap(); }
        match allocation::into_utf8(#owner) {
            Ok(#text) => #text,
            Err(_) => builtin::trap(),
        }
    });
    if compound::render(block)? != compound::render(&expected)? {
        return Err(reject());
    }
    Ok(())
}
