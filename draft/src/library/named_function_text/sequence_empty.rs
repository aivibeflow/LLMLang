//! Zero-length observation over a shared sequence. No element is moved or read.
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        AstEnvelope, BodyType, BorrowRole, Comparison, Expression, ScalarBody, ScalarType,
        Statement, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT,
    },
    invalid, Result,
};
use quote::ToTokens;
use serde_json::Value;

pub const PROTOTYPE: &str = "<T>(value: Sequence<T>) -> Bool";

/// Canonical typed length observation, independently compared to source projection.
pub fn envelope() -> AstEnvelope {
    AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: vec![BodyType::Sequence {
                role: BorrowRole::Shared,
                element: Box::new(BodyType::TypeVar { name: "T".into() }),
            }],
            result: BodyType::Scalar(ScalarType::Bool),
            statements: vec![Statement::Return {
                value: Expression::Compare {
                    operator: Comparison::Equal,
                    left: Box::new(Expression::SliceLen {
                        operand: Box::new(Expression::Binding { id: 0 }),
                    }),
                    right: Box::new(Expression::Integer {
                        ty: ScalarType::Usize,
                        value: "0".into(),
                    }),
                },
            }],
        },
    }
}

impl NamedFunctionText {
    pub fn from_empty_sequence(source: &str, contract: &str) -> Result<Self> {
        let syntax: syn::Block =
            syn::parse_str(source).map_err(|_| invalid("invalid sequence observation"))?;
        let text = syntax.to_token_stream().to_string();
        if contract != BOOTSTRAP_LENGTH_CONTRACT || text != "{ slice :: len (value) == 0 }" {
            return Err(invalid(
                "expected a shared sequence length equality with the rule-free contract",
            ));
        }
        Ok(Self {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(PROTOTYPE.into()),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        })
    }
    pub(super) fn empty_sequence(&self, contract: &str) -> Result<Value> {
        if self != &Self::from_empty_sequence(&self.text, contract)? {
            return Err(invalid("noncanonical shared sequence observation"));
        }
        let ast = envelope();
        ast.validate()?;
        Ok(serde_json::to_value(ast)?)
    }
}
