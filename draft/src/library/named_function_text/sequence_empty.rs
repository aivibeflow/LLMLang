//! Replay of the stored direct zero-length observation. New named calls
//! select an imported operation through shared_call instead.
use super::{compound, contract_hash, shared_call, NamedFunctionText};
use crate::{
    canonical_ast::{BodyType, Expression, ScalarType},
    invalid, Result,
};
use quote::ToTokens;
use serde_json::Value;
use syn::{BinOp, Expr, Lit, Stmt};

/// Select the shared element variable by its declaration, independent of
/// both the generic binder and the operand spelling.
fn element(typed: &Value) -> Option<&str> {
    let [variable] = typed["type_parameters"].as_array()?.as_slice() else { return None };
    let [parameter] = typed["parameters"].as_array()?.as_slice() else { return None };
    let name = variable.as_str()?;
    (typed["result"] == "Bool"
        && typed.get("callable_kind").is_none()
        && typed.get("safety").is_none()
        && parameter["type"] == format!("Sequence<{name}>")
        && crate::function_signature_text(typed).is_ok())
        .then_some(name)
}

fn accepts(typed: &Value) -> bool {
    element(typed).is_some()
}

pub fn signature(header: &str) -> Option<crate::FunctionSignature> {
    if !header.starts_with('<') {
        return None;
    }
    let typed = crate::signature::decode_signature(header).ok()?;
    if !accepts(&typed) || crate::function_signature_text(&typed).ok()? != header {
        return None;
    }
    Some(crate::FunctionSignature { typed })
}

/// Replay only the original, unlinked syntax. No spelling here grants a
/// provider binding. A linked observation must go through shared_call.
impl NamedFunctionText {
    pub fn empty_sequence(&self, contract: &str) -> Result<Value> {
        let bad = || invalid("invalid stored direct sequence observation");
        let header = self.ordinary_scalar_signature()?;
        let sig = signature(header).ok_or_else(bad)?;
        if self.text.len() > crate::MAX_RECORD || contract != contract_hash(&[])? {
            return Err(bad());
        }
        let name = sig.typed["parameters"][0]["name"].as_str().ok_or_else(bad)?;
        crate::canonical_ast::lexical::binding_ident(name).ok_or_else(bad)?;
        let block = compound::parse(&self.text)?;
        let [Stmt::Expr(Expr::Binary(binary), None)] = block.stmts.as_slice() else {
            return Err(bad());
        };
        // Preserve the historical grammar before the shared projection can
        // normalize literal bases, operand order or return syntax.
        let (Expr::Call(call), BinOp::Eq(_), Expr::Lit(literal)) =
            (&*binary.left, &binary.op, &*binary.right) else { return Err(bad()) };
        if call.args.trailing_punct() || !matches!(&literal.lit, Lit::Int(n) if n.to_string() == "0") {
            return Err(bad());
        }
        let site = shared_call::parsed_site(&sig, &block).ok_or_else(bad)?;
        let [slot] = site.bindings.as_slice() else { return Err(bad()) };
        if site.name != "slice.len" {
            return Err(bad());
        }
        let length = Expression::SliceLen {
            operand: Box::new(Expression::Binding { id: *slot as u32 }),
        };
        let (mut named, body) = shared_call::observation(
            site, length, BodyType::Scalar(ScalarType::Usize), header.into(), Vec::new(),
        )?;
        // The archive predates the compound text printer.
        named.text = block.to_token_stream().to_string();
        if self != &named {
            return Err(bad());
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::empty_length_contract;

    #[test]
    fn direct_replay_retains_exact_grammar_and_binding() -> Result<()> {
        let stored = |source: &str| -> Result<NamedFunctionText> {
            Ok(NamedFunctionText {
                version: super::super::TEXT_VERSION,
                text: compound::parse(source)?.to_token_stream().to_string(),
                scalar_signature: Some("<Item>(records: Sequence<Item>) -> Bool".into()),
                package_references: vec![],
                scalar_references: vec![],
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                record_field_type: None,
                record_constructor_type_hash: None,
            })
        };
        let mut named = stored("{ slice::len(records) == 0 }")?;
        let body = named.empty_sequence(empty_length_contract())?;
        let value = &body["body"]["statements"][0]["value"];
        assert_eq!(value["left"]["operand"]["id"], 0);
        assert_eq!(value["operator"], "equal");
        assert_eq!(value["right"]["value"], "0");
        assert!(named.empty_sequence(&"aa".repeat(32)).is_err());
        named.primitive_reference = Some("builtin__len".into());
        assert!(named.empty_sequence(empty_length_contract()).is_err());
        for source in [
            "{ slice::len(value) == 0 }", "{ slice::len(records,) == 0 }",
            "{ slice::len(records) == 0x0 }", "{ slice::len(records) == 0u64 }",
            "{ 0 == slice::len(records) }", "{ return slice::len(records) == 0; }",
            "{ slice::len(records) != 0 }", "{ builtin::len(records) == 0 }",
            "{ slice::len(records) == 1 }", "{ slice::len((records)) == 0 }",
        ] {
            assert!(stored(source)?.empty_sequence(empty_length_contract()).is_err(), "{source}");
        }
        Ok(())
    }
}
