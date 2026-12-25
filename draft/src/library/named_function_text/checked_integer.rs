//! Named, portable checked arithmetic with exact shared receiver and overflow guard.
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        fixed_integer_comparison, AstEnvelope, CheckedArithmetic, AST_ENCODING_VERSION,
    },
    invalid, Result,
};
use quote::ToTokens;
use serde_json::Value;

pub(crate) const SIGNATURE: &str = "<T>(value: FixedInteger<T>, other: T) -> Option<T>";

fn project(text: &str, contract: &str) -> Result<Value> {
    let operator = match (text, contract) {
        (
            "{ return try_arithmetic (value + other) ; }",
            "0b63a74af5ea05181b63f677d87a987abcd3f220149ee950187d2c207932fffe",
        ) => CheckedArithmetic::Add,
        (
            "{ return try_arithmetic (value - other) ; }",
            "006f67c5dbb7b1b8523587c5e836698e10683589d10bd2f59a0c90681595ea01",
        ) => CheckedArithmetic::Subtract,
        (
            "{ return try_arithmetic (value * other) ; }",
            "d03005eb596e6eee124d9203729523d61205a19891522f818f03b126834fd1cc",
        ) => CheckedArithmetic::Multiply,
        _ => {
            return Err(invalid(
                "checked integer requires its exact ordered arithmetic and overflow contract",
            ))
        }
    };
    Ok(serde_json::to_value(AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: fixed_integer_comparison::body(operator, 0, 1)?,
    })?)
}

impl NamedFunctionText {
    /// Rebuild a portable checked integer body, retaining the exact prototype.
    pub fn from_checked_integer(source: &str, contract: &str) -> Result<(Self, Value)> {
        let syntax: syn::Block =
            syn::parse_str(source).map_err(|_| invalid("invalid checked integer source"))?;
        let text = syntax.to_token_stream().to_string();
        let ast = project(&text, contract)?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: Vec::new(),
                scalar_signature: Some(SIGNATURE.into()),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            ast,
        ))
    }
    pub(super) fn checked_integer(&self, contract: &str) -> Result<Value> {
        if !self.scalar_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid(
                "checked integer arithmetic cannot retain other references",
            ));
        }
        project(&self.text, contract)
    }
}
