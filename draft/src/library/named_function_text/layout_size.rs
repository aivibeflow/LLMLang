//! Closed named reconstruction of an ordinary exact-layout size query.
use super::*;
use crate::canonical_ast::{ExactLayoutQuery, LayoutQueryKind};

const PROTOTYPE: &str = "() -> U64";

fn source(declaration_hash: &str) -> String {
    format!("{{ return size_of::<Record_{declaration_hash}>(); }}")
}

impl NamedFunctionText {
    /// Retain the authored declaration spelling and the separately resolved layout type.
    pub fn from_layout_size(
        signature: &FunctionSignature,
        declaration_hash: &str,
        reference: ExactLayoutQuery,
    ) -> Result<(Self, AstEnvelope)> {
        if crate::function_signature_text(&signature.typed)? != PROTOTYPE {
            return Err(invalid(
                "named layout size requires the ordinary no-argument U64 signature",
            ));
        }
        let text = Self {
            version: TEXT_VERSION,
            text: source(declaration_hash),
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(PROTOTYPE.into()),
            scalar_references: vec![ScalarReference::LayoutSize {
                declaration_hash: declaration_hash.into(),
                reference,
            }],
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        let body = text
            .layout_size_body()?
            .ok_or_else(|| invalid("missing named layout size"))?;
        Ok((text, body))
    }

    pub(super) fn layout_size_body(&self) -> Result<Option<AstEnvelope>> {
        if !self
            .scalar_references
            .iter()
            .any(|reference| matches!(reference, ScalarReference::LayoutSize { .. }))
        {
            return Ok(None);
        }
        let [ScalarReference::LayoutSize {
            declaration_hash,
            reference,
        }] = self.scalar_references.as_slice()
        else {
            return Err(invalid(
                "named layout size requires one exact layout reference",
            ));
        };
        crate::check_hash(declaration_hash)?;
        reference.validate()?;
        if self.version != TEXT_VERSION
            || self.scalar_signature.as_deref() != Some(PROTOTYPE)
            || self.text != source(declaration_hash)
            || reference.kind != LayoutQueryKind::Size
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || !self.package_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid named layout size text or metadata"));
        }
        let body = AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: ScalarBody {
                callable_form: ScalarCallableForm::Ordinary,
                callable_kind: ScalarCallableKind::Synchronous,
                parameters: Vec::new(),
                result: BodyType::Scalar(ScalarType::U64),
                statements: vec![Statement::Return {
                    value: Expression::LayoutQuery {
                        reference: reference.clone(),
                    },
                }],
            },
        };
        body.validate()?;
        Ok(Some(body))
    }
}

#[test]
fn named_layout_size_round_trips_and_preserves_typed_identity() -> Result<()> {
    use crate::{
        record::{decode_unified_function_row, encode_unified_function_row},
        semantic_identity::SemanticFunction,
    };
    use serde_json::json;

    let signature = FunctionSignature {
        typed: json!({"parameters": [], "result": "U64"}),
    };
    let declaration = "11".repeat(32);
    let reference = ExactLayoutQuery {
        kind: LayoutQueryKind::Size,
        type_hash: "22".repeat(32),
    };
    let (text, body) = NamedFunctionText::from_layout_size(&signature, &declaration, reference)?;
    let ast = serde_json::to_value(&body)?;
    let mut function =
        SemanticFunction::new(&"33".repeat(32), ast, &"44".repeat(32), "x86_64", "linux")?;
    function.named_text = Some(text.clone());
    let row = function.to_row()?;
    let wire = encode_unified_function_row(&function.impl_hash, &row)?;
    assert_eq!(
        decode_unified_function_row(&wire)?,
        (function.impl_hash.clone(), row)
    );
    text.check_signature(&signature)?;
    let mut changed = text.clone();
    changed.text = source(&"55".repeat(32));
    assert!(changed.project(&function.provided_contract_hash).is_err());
    let mut changed = text.clone();
    changed.scalar_references.clear();
    assert!(changed.project(&function.provided_contract_hash).is_err());
    let mut changed = text.clone();
    changed
        .scalar_references
        .extend(text.scalar_references.iter().cloned());
    assert!(changed.project(&function.provided_contract_hash).is_err());
    let mut changed = text.clone();
    changed.scalar_signature = Some("(port: U16) -> U64".into());
    assert!(changed.project(&function.provided_contract_hash).is_err());
    let [ScalarReference::LayoutSize { reference, .. }] = function
        .named_text
        .as_mut()
        .unwrap()
        .scalar_references
        .as_mut_slice()
    else {
        unreachable!("exact layout reference");
    };
    reference.type_hash = "66".repeat(32);
    assert!(function.validate().is_err());
    Ok(())
}
