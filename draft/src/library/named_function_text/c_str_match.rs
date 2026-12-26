//! The non-escaping literal arm of slice::as_c_str. Retain every byte,
//! including invalid encodings and any embedded zero, in semantic identity.
use super::*;
use quote::{quote, ToTokens};
use syn::{Block, Expr, Lit, Stmt};

const SIG: &str = "() -> Bool";

fn parse(source: &str) -> Result<AstEnvelope> {
    let bad = || invalid("expected closed slice::as_c_str literal match with no escaping view");
    let block = syn::parse_str::<Block>(source).map_err(|_| bad())?;
    let [Stmt::Expr(Expr::Match(m), None)] = block.stmts.as_slice() else {
        return Err(bad());
    };
    let Expr::Call(call) = m.expr.as_ref() else {
        return Err(bad());
    };
    let Some(Expr::Lit(lit)) = call.args.first() else {
        return Err(bad());
    };
    let Lit::ByteStr(bytes) = &lit.lit else {
        return Err(bad());
    };
    let expected = quote!({match slice::as_c_str(#bytes){Some(_)=>true,None=>false,}});
    if !bytes.suffix().is_empty() || block.to_token_stream().to_string() != expected.to_string() {
        return Err(bad());
    }
    let bytes = bytes.value();
    let body = AstEnvelope {
        encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
        body: ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: vec![],
            result: BodyType::Scalar(ScalarType::Bool),
            statements: vec![Statement::Return {
                value: Expression::LiteralCStrMatch {
                    length: bytes.len() as u64,
                    bytes,
                },
            }],
        },
    };
    body.validate()?;
    Ok(body)
}

fn render(body: &AstEnvelope) -> Result<NamedFunctionText> {
    body.validate()?;
    let [Statement::Return {
        value: Expression::LiteralCStrMatch { bytes, .. },
    }] = body.body.statements.as_slice()
    else {
        return Err(invalid("expected literal C-string match"));
    };
    let literal = syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
    Ok(NamedFunctionText {
        version: TEXT_VERSION,
        text: format!(
            "{{ match slice::as_c_str({}) {{ Some(_) => true, None => false, }} }}",
            literal.to_token_stream()
        ),
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        package_references: vec![],
        scalar_signature: Some(SIG.into()),
        scalar_references: vec![],
        record_field_type: None,
        record_constructor_type_hash: None,
    })
}

impl NamedFunctionText {
    pub fn from_c_str_match(
        signature: &FunctionSignature,
        source: &str,
    ) -> Result<(Self, AstEnvelope)> {
        if crate::function_signature_text(&signature.typed)? != SIG {
            return Err(invalid(
                "expected ordinary () -> Bool C-string literal test",
            ));
        }
        let body = parse(source)?;
        let named = render(&body)?;
        if parse(&named.text)? != body {
            return Err(invalid("C-string match did not round trip"));
        }
        Ok((named, body))
    }
    pub(super) fn c_str_match(&self) -> Result<Option<AstEnvelope>> {
        if !self.text.starts_with("{ match slice::as_c_str(") {
            return Ok(None);
        }
        let body = parse(&self.text)?;
        if &render(&body)? != self {
            return Err(invalid(
                "noncanonical C-string literal test or unexpected references",
            ));
        }
        Ok(Some(body))
    }
}

#[test]
fn literal_c_str_match_replay() -> Result<()> {
    use crate::{
        record::{decode_unified_function_row, encode_unified_function_row},
        semantic_identity::SemanticFunction,
    };
    let signature = FunctionSignature {
        typed: serde_json::json!({"parameters":[],"result":"Bool"}),
    };
    let author = |source: &str| NamedFunctionText::from_c_str_match(&signature, source);
    let source = r#"{match slice::as_c_str(b"input\0"){Some(_)=>true,None=>false,}}"#;
    let (text, body) = author(source)?;
    assert_eq!(
        (text.clone(), body.clone()),
        author(&source.replace("input", r"in\x70ut"))?
    );
    text.check_signature(&signature)?;
    let mut f = SemanticFunction::new(
        &"33".repeat(32),
        serde_json::to_value(&body)?,
        &"44".repeat(32),
        "x86_64",
        "linux",
    )?;
    f.named_text = Some(text.clone());
    let row = f.to_row()?;
    let wire = encode_unified_function_row(&f.impl_hash, &row)?;
    assert_eq!(
        decode_unified_function_row(&wire)?,
        (f.impl_hash.clone(), row)
    );
    f.named_text = Some(author(&source.replace("input", "other"))?.0);
    assert!(f.to_row().is_err());
    let mut stale = text.clone();
    stale.primitive_reference = Some("builtin__trap".into());
    assert!(stale.c_str_match().is_err());
    let mut changed = body.clone();
    if let Statement::Return {
        value: Expression::LiteralCStrMatch { length, .. },
    } = &mut changed.body.statements[0]
    {
        *length += 1;
    }
    assert!(changed.validate().is_err());
    for (old, new) in [
        ("Some(_)", "Some(path)"),
        ("true", "false"),
        ("None", "_"),
        ("slice::", "foreign::"),
        (r#"b"input\0""#, "&[0u16]"),
        ("match", "retain(); match"),
    ] {
        let bad = source.replace(old, new);
        assert_ne!(bad, source);
        assert!(author(&bad).is_err(), "{bad}");
    }
    Ok(())
}
