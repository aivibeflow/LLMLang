//! ADR-046's linear identity family. Check under an abstract binder, without
//! relying on a capability or representation of any particular instantiation.
use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::{invalid, Result};
use serde_json::{json, Value};

pub const KIND: &str = "parametric_move";

pub fn body() -> Value {
    json!({"encoding_version":1,"body":{"kind":KIND,"type_parameter":0,"moved_value":0}})
}

pub fn parameter(sig: &Value) -> Option<&str> {
    let [binder] = sig["type_parameters"].as_array()?.as_slice() else {
        return None;
    };
    let [param] = sig["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let name = param["name"].as_str()?;
    (binder.is_string()
        && param["type"] == *binder
        && sig["result"] == *binder
        && sig.get("safety").is_none()
        && sig.get("callable_kind").is_none()
        && name != "self")
        .then_some(name)
}

pub fn project(sig: &Value, source: &str) -> Result<NamedFunctionText> {
    let param = parameter(sig).ok_or_else(|| invalid("expected one by-value type variable"))?;
    let syntax = compound::parse(source)?;
    if !matches!(syntax.stmts.as_slice(),[syn::Stmt::Expr(syn::Expr::Path(p),None)] if
        p.attrs.is_empty() && p.qself.is_none() && p.path.is_ident(param))
    {
        return Err(invalid("expected a single move of the abstract parameter"));
    }
    Ok(NamedFunctionText {
        version: TEXT_VERSION,
        text: compound::render(&syntax)?,
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        package_references: Vec::new(),
        scalar_signature: Some(crate::function_signature_text(sig)?),
        scalar_references: Vec::new(),
        record_field_type: None,
        record_constructor_type_hash: None,
    })
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(text) = named
        .scalar_signature
        .as_deref()
        .filter(|s| s.starts_with('<'))
    else {
        return Ok(None);
    };
    let sig = crate::signature::decode_signature(text)?;
    if parameter(&sig).is_none() {
        return Ok(None);
    }
    if &project(&sig, &named.text)? != named {
        return Err(invalid("abstract move projection mismatch"));
    }
    Ok(Some(body()))
}
