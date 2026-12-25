//! A single tail call with disjoint whole places. The argument order maps
//! callee slots to caller slots, including the unique returned owner.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{BodyType, DirectCall, RecordCallSignature},
    invalid,
    structure::{receiver_type, ReceiverMode},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{Expr, Stmt};

pub const KIND: &str = "record_forward";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    kind: String,
    pub reference: DirectCall,
    pub signature: RecordCallSignature,
    pub arguments: Vec<usize>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    kind: String,
    pub parameters: Vec<Value>,
    pub result: Value,
    pub call: Call,
}

impl Body {
    pub fn ast(&self) -> Result<Value> {
        self.call.reference.validate()?;
        let mut slots = std::collections::BTreeSet::new();
        let mut owner = None;
        if self.kind != KIND
            || self.call.kind != "interface_call"
            || self.parameters.is_empty()
            || self.parameters.len() != self.call.arguments.len()
            || self.parameters.len() != self.call.signature.parameters.len()
        {
            return Err(invalid("record call requires every argument exactly once"));
        }
        for (&slot, ty) in self
            .call
            .arguments
            .iter()
            .zip(&self.call.signature.parameters)
        {
            let (pin, mode) = self
                .parameters
                .get(slot)
                .and_then(receiver_type)
                .ok_or_else(|| invalid("invalid record argument slot"))?;
            crate::check_hash(pin)?;
            if !slots.insert(slot) {
                return Err(invalid("overlapping record loan or repeated move"));
            }
            let BodyType::Record(layout) = ty else {
                return Err(invalid("missing exact record argument type"));
            };
            crate::check_hash(layout)?;
            if mode == ReceiverMode::Owned && owner.replace((slot, ty)).is_some() {
                return Err(invalid("multiple owned record transfers"));
            }
        }
        match owner {
            Some((i, ty))
                if self.result == self.parameters[i] && ty == &self.call.signature.result => {}
            None if (super::record_mutation::scalar(&self.result) || self.result == "Unit")
                && crate::canonical_ast::parse_body_type_annotation(
                    self.result.as_str().unwrap(),
                )? == self.call.signature.result => {}
            _ => {
                return Err(invalid(
                    "record call must transfer its owner exactly once or return a scalar",
                ))
            }
        }
        Ok(json!({"encoding_version":1,"body":self}))
    }
}

pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    serde_json::from_value::<Body>(ast["body"].clone())?.ast()
}

fn tail(syntax: &syn::Block) -> Result<(&syn::ExprCall, String)> {
    let bad = || {
        invalid(
            "record mutation requires one qualified tail call without later use of moved values",
        )
    };
    let [Stmt::Expr(Expr::Call(call), None)] = syntax.stmts.as_slice() else {
        return Err(bad());
    };
    let Expr::Path(p) = &*call.func else {
        return Err(bad());
    };
    if !p.attrs.is_empty()
        || !call.attrs.is_empty()
        || p.qself.is_some()
        || p.path.leading_colon.is_some()
        || p.path.segments.len() != 2
        || p.path.segments.iter().any(|s| !s.arguments.is_empty())
    {
        return Err(bad());
    }
    Ok((
        call,
        p.path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>()
            .join("."),
    ))
}

pub fn candidate(sig: &Value, source: &str) -> bool {
    sig["parameters"].as_array().is_some_and(|args| {
        !args.is_empty() && args.iter().all(|a| receiver_type(&a["type"]).is_some())
    }) && compound::parse(source).is_ok_and(|block| block.stmts.iter().any(|stmt| {
        let expr = match stmt {
            Stmt::Local(local) => local.init.as_ref().map(|init| &*init.expr),
            Stmt::Expr(expr, _) => Some(expr),
            _ => None,
        };
        matches!(expr, Some(Expr::Call(call)) if matches!(&*call.func,Expr::Path(p) if p.path.segments.len()==2))
    }))
}

pub fn arguments(sig: &Value, source: &str) -> Result<(String, Vec<usize>)> {
    if sig.get("type_parameters").is_some()
        || sig.get("callable_kind").is_some()
        || sig["safety"] == "unsafe"
    {
        return Err(invalid("expected safe synchronous record call"));
    }
    let syntax = compound::parse(source)?;
    let (call, name) = tail(&syntax)?;
    let params = sig["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing caller parameters"))?;
    let mut slots = Vec::new();
    for arg in &call.args {
        let bad = || invalid("expected a whole owner, shared reborrow or exclusive reborrow");
        let (place, mode) = match arg {
            Expr::Reference(r) if r.attrs.is_empty() => {
                let Expr::Unary(d) = &*r.expr else {
                    return Err(bad());
                };
                if !d.attrs.is_empty() || !matches!(d.op, syn::UnOp::Deref(_)) {
                    return Err(bad());
                }
                (
                    &*d.expr,
                    if r.mutability.is_some() {
                        ReceiverMode::Exclusive
                    } else {
                        ReceiverMode::Shared
                    },
                )
            }
            _ => (arg, ReceiverMode::Owned),
        };
        let Expr::Path(p) = place else {
            return Err(bad());
        };
        if p.qself.is_some() || !p.attrs.is_empty() {
            return Err(bad());
        }
        let id = p.path.get_ident().ok_or_else(bad)?.to_string();
        let i = params
            .iter()
            .position(|a| a["name"] == id)
            .ok_or_else(bad)?;
        if slots.contains(&i) {
            return Err(invalid("overlapping record loans or use after move"));
        }
        if receiver_type(&params[i]["type"]).map(|(_, m)| m) != Some(mode) {
            return Err(invalid("record argument passing mode mismatch"));
        }
        slots.push(i);
    }
    Ok((name, slots))
}

pub fn project(
    sig: &Value,
    source: &str,
    reference: DirectCall,
    signature: RecordCallSignature,
) -> Result<(NamedFunctionText, Value)> {
    let (_, arguments) = arguments(sig, source)?;
    let body = Body {
        kind: KIND.into(),
        parameters: sig["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["type"].clone())
            .collect(),
        result: sig["result"].clone(),
        call: Call {
            kind: "interface_call".into(),
            reference: reference.clone(),
            signature: signature.clone(),
            arguments,
        },
    };
    let named = NamedFunctionText {
        version: TEXT_VERSION,
        text: compound::render(&compound::parse(source)?)?,
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        package_references: Vec::new(),
        scalar_signature: Some(crate::function_signature_text(sig)?),
        scalar_references: vec![ScalarReference::RecordDirect {
            reference,
            signature,
        }],
        record_field_type: None,
        record_constructor_type_hash: None,
    };
    Ok((named, body.ast()?))
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let [ScalarReference::RecordDirect {
        reference,
        signature,
    }] = named.scalar_references.as_slice()
    else {
        return Ok(None);
    };
    let Some(text) = named
        .scalar_signature
        .as_deref()
        .filter(|t| t.contains("struct_impl_hash"))
    else {
        return Ok(None);
    };
    let sig = crate::signature::decode_signature(text)?;
    if !candidate(&sig, &named.text) {
        return Ok(None);
    }
    let (expected, ast) = project(&sig, &named.text, reference.clone(), signature.clone())?;
    if &expected != named {
        return Err(invalid("record mutation call projection mismatch"));
    }
    Ok(Some(ast))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};

    #[test]
    fn exact_call_slots_and_contract_survive_wire_replay() -> Result<()> {
        let pin = json!({"struct_impl_hash":"a".repeat(64)});
        let ty = BodyType::Record("b".repeat(64));
        let sig = json!({"parameters":[{"name":"dst","type":{"borrow":"exclusive","type":pin}},
            {"name":"source","type":pin}],"result":pin});
        let reference = DirectCall {
            impl_hash: "c".repeat(64),
            required_contract_hash: "d".repeat(64),
        };
        let signature = RecordCallSignature {
            parameters: vec![ty.clone(), ty.clone()],
            result: ty,
        };
        let (named, ast) = project(
            &sig,
            "{ records::move_to(source, &mut *dst) }",
            reference,
            signature,
        )?;
        assert_eq!(named.project(&"d".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        for (path, value) in [
            ("/body/call/arguments", json!([0, 0])),
            ("/body/call/arguments", json!([2, 0])),
            ("/body/call/signature/result", json!("I64")),
            (
                "/body/call/reference/required_contract_hash",
                json!("stale"),
            ),
            ("/body/parameters/1", json!({"borrow":"shared","type":pin})),
        ] {
            let mut forged = ast.clone();
            *forged.pointer_mut(path).unwrap() = value;
            assert!(encode_body(&forged).is_err());
        }
        Ok(())
    }
}
