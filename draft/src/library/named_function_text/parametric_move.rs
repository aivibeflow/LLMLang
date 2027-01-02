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

// A move of the sole abstract parameter has one live origin. Every
// initializer consumes the current binding before its destination becomes
// visible. A nested block must transfer its result back to its parent.
// No copy, storage, conversion, destructuring or borrow is implicit.
fn moves(value: &syn::Expr, live: &str) -> bool {
    match value {
        syn::Expr::Path(p) => p.attrs.is_empty() && p.qself.is_none() && p.path.is_ident(live),
        syn::Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => {
            moves_through(&b.block, live)
        }
        _ => false,
    }
}

fn moves_through(block: &syn::Block, input: &str) -> bool {
    let Some((syn::Stmt::Expr(result, None), prefix)) = block.stmts.split_last() else {
        return false;
    };
    let mut live = input.to_owned();
    for statement in prefix {
        let syn::Stmt::Local(local) = statement else {
            return false;
        };
        let (syn::Pat::Ident(dest), Some(init)) = (&local.pat, &local.init) else {
            return false;
        };
        if !local.attrs.is_empty()
            || !dest.attrs.is_empty()
            || dest.by_ref.is_some()
            || dest.mutability.is_some()
            || dest.subpat.is_some()
            || init.diverge.is_some()
            || crate::canonical_ast::lexical::binding_ident(&dest.ident.to_string()).is_none()
            || !moves(&init.expr, &live)
        {
            return false;
        }
        live = dest.ident.to_string();
    }
    moves(result, &live)
}

pub fn project(sig: &Value, source: &str) -> Result<NamedFunctionText> {
    let param = parameter(sig).ok_or_else(|| invalid("expected one by-value type variable"))?;
    let syntax = compound::parse_ungrouped(source)?;
    if !moves_through(&syntax, param) {
        return Err(invalid(
            "expected an uninterrupted move of the abstract parameter",
        ));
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

#[test]
fn linear_bindings_survive_replay_and_reject_consumed_sources() {
    let sig = crate::signature::decode_signature("<Payload>(initial: Payload) -> Payload").unwrap();
    for source in [
        "{ initial }",
        "{ let a = (initial); let b = a; b }",
        "{ let initial = { let inner = initial; inner }; initial }",
    ] {
        let named = project(&sig, source).unwrap();
        assert_eq!(replay(&named).unwrap(), Some(body()));
        let mut changed = named;
        changed.text = "{ let other = initial; initial }".into();
        assert!(replay(&changed).is_err());
    }
    for source in [
        "{ let a = initial; let b = initial; b }",
        "{ let a = &initial; a }",
        "{ let ref a = initial; a }",
        "{ let a = { let b = initial; b }; b }",
        "{ let a = initial; let b = inspect(a); b }",
        "{ let a = initial; a; a }",
    ] {
        assert!(project(&sig, source).is_err(), "{source}");
    }
}
