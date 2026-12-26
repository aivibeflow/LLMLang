//! Closed, by-value sum declarations (ADR-046). No instance capabilities.
//! Each arm transfers at most one live slot. Matching consumes the
//! scrutinee, and each payload is local to its own arm.
use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::canonical_ast::{
    parse_unified_body_type_annotation_in as annotation, AstEnvelope, AuthoredExpression as Expr,
    AuthoredMatchArm, AuthoredPattern as Pattern, AuthoredStatement as Stmt, BodyType, ScalarBody,
    AST_ENCODING_VERSION,
};
use crate::{invalid, Result};
use serde_json::Value;
use syn::{Expr as Syntax, Pat};

fn supported(sig: &Value) -> Option<Vec<String>> {
    let vars = sig["type_parameters"]
        .as_array()?
        .iter()
        .map(|v| v.as_str().map(String::from))
        .collect::<Option<Vec<_>>>()?;
    if vars.is_empty()
        || vars.len() > 2
        || sig.get("safety").is_some()
        || sig.get("callable_kind").is_some()
        || super::result_option_parameter(sig).is_some()
    {
        return None;
    }
    let mut sum = false;
    for kind in sig["parameters"]
        .as_array()?
        .iter()
        .map(|p| &p["type"])
        .chain([&sig["result"]])
    {
        let text = kind.as_str()?;
        if vars.iter().any(|v| v == text) {
            continue;
        }
        if vars.iter().any(|v| text == format!("Option<{v}>"))
            || matches!(vars.as_slice(), [a,b] if text == format!("Result<{a},{b}>"))
        {
            sum = true;
        } else {
            return None;
        }
    }
    sum.then_some(vars)
}

pub fn covers(sig: &Value) -> bool {
    supported(sig).is_some()
}

fn name(value: &str) -> Result<String> {
    if value.starts_with("r#")
        || matches!(value, "Some" | "None" | "Ok" | "Err" | "Option" | "Result")
        || syn::parse_str::<syn::Ident>(value).is_err()
    {
        return Err(invalid("invalid or shadowed generic sum identifier"));
    }
    Ok(value.to_owned())
}

fn slot(expr: &Syntax) -> Result<String> {
    if let Syntax::Path(path) = expr {
        if path.attrs.is_empty() && path.qself.is_none() {
            if let Some(id) = path.path.get_ident() {
                return name(&id.to_string());
            }
        }
    }
    Err(invalid("expected a by-value sum slot"))
}

type Slots = Vec<(String, BodyType)>;

fn value(expr: &Syntax, result: &BodyType, slots: &Slots) -> Result<Expr> {
    let moved = |input, expected: &BodyType| {
        let id = slot(input)?;
        if slots.iter().rev().find(|(k, _)| k == &id).map(|(_, ty)| ty) != Some(expected) {
            return Err(invalid(
                "generic sum transfer needs a live slot of the exact payload type",
            ));
        }
        Ok(Expr::Name(id))
    };
    if let Syntax::Path(path) = expr {
        if path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident("None") {
            if let BodyType::Option(payload) = result {
                return Ok(Expr::None {
                    payload: *payload.clone(),
                });
            }
        }
    }
    if let Syntax::Call(call) = expr {
        if let Syntax::Path(path) = call.func.as_ref() {
            if call.attrs.is_empty()
                && path.attrs.is_empty()
                && path.qself.is_none()
                && call.args.len() == 1
            {
                let input = &call.args[0];
                match result {
                    BodyType::Option(ty) if path.path.is_ident("Some") => {
                        return Ok(Expr::Some {
                            operand: Box::new(moved(input, ty)?),
                        })
                    }
                    BodyType::Result(ok, _) if path.path.is_ident("Ok") => {
                        return Ok(Expr::Ok {
                            operand: Box::new(moved(input, ok)?),
                        })
                    }
                    BodyType::Result(_, err) if path.path.is_ident("Err") => {
                        return Ok(Expr::Err {
                            operand: Box::new(moved(input, err)?),
                        })
                    }
                    _ => (),
                }
            }
        }
        return Err(invalid("expected an exact generic sum constructor"));
    }
    moved(expr, result)
}

fn tail(expr: &Syntax, result: &BodyType, mut slots: Slots) -> Result<Stmt> {
    let Syntax::Match(branch) = expr else {
        return Ok(Stmt::Return(value(expr, result, &slots)?));
    };
    let bad = || invalid("expected exhaustive by-value Some/None or Ok/Err arms");
    let [hit, miss] = branch.arms.as_slice() else {
        return Err(bad());
    };
    if !branch.attrs.is_empty()
        || branch
            .arms
            .iter()
            .any(|a| !a.attrs.is_empty() || a.guard.is_some())
    {
        return Err(bad());
    }
    let id = slot(&branch.expr)?;
    let index = slots.iter().position(|(k, _)| k == &id).ok_or_else(bad)?;
    let (_, ty) = slots.remove(index);
    let Pat::TupleStruct(pat) = &hit.pat else {
        return Err(bad());
    };
    let Some(Pat::Ident(item)) = pat.elems.first() else {
        return Err(bad());
    };
    if !pat.attrs.is_empty()
        || pat.qself.is_some()
        || pat.elems.len() != 1
        || !item.attrs.is_empty()
        || item.by_ref.is_some()
        || item.mutability.is_some()
        || item.subpat.is_some()
    {
        return Err(bad());
    }
    let ident = &item.ident;
    let item = name(&ident.to_string())?;
    let binding = Box::new(Pattern::Binding(item.clone()));
    let base = slots.len();
    let (payload, success, failure) = match ty {
        BodyType::Option(t)
            if pat.path.is_ident("Some")
                && matches!(&miss.pat,Pat::Ident(none) if none.ident=="None" && none.attrs.is_empty()
                && none.mutability.is_none() && none.by_ref.is_none() && none.subpat.is_none()) =>
        {
            (t, Pattern::Some(binding), Pattern::None)
        }
        BodyType::Result(t, e) if pat.path.is_ident("Ok") => {
            let Pat::TupleStruct(err) = &miss.pat else {
                return Err(bad());
            };
            if err.qself.is_some()
                || !err.path.is_ident("Err")
                || !err.attrs.is_empty()
                || err.elems.len() != 1
            {
                return Err(bad());
            }
            let error = match err.elems.first() {
                Some(Pat::Wild(w)) if w.attrs.is_empty() => Pattern::Wildcard,
                Some(Pat::Ident(v))
                    if v.attrs.is_empty()
                        && v.by_ref.is_none()
                        && v.mutability.is_none()
                        && v.subpat.is_none() =>
                {
                    let id = name(&v.ident.to_string())?;
                    slots.push((id.clone(), *e));
                    Pattern::Binding(id)
                }
                _ => return Err(bad()),
            };
            (t, Pattern::Ok(binding), Pattern::Err(Box::new(error)))
        }
        _ => return Err(bad()),
    };
    let fallback = value(&miss.body, result, &slots)?;
    slots.truncate(base);
    slots.push((item, *payload));
    let arm = |pattern, v| AuthoredMatchArm {
        pattern,
        guard: None,
        statements: vec![Stmt::Return(v)],
    };
    Ok(Stmt::Match {
        scrutinee: Expr::Name(id),
        arms: vec![
            arm(success, value(&hit.body, result, &slots)?),
            arm(failure, fallback),
        ],
    })
}

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, AstEnvelope)> {
    let vars = supported(sig).ok_or_else(|| invalid("unsupported generic sum signature"))?;
    for var in &vars {
        name(var)?;
        if !matches!(annotation(var, &vars)?, BodyType::TypeVar { .. }) {
            return Err(invalid("generic sum binder shadows a built-in type"));
        }
    }
    let ty = |kind: &Value| {
        annotation(
            &kind
                .as_str()
                .ok_or_else(|| invalid("missing generic sum type"))?
                .replace(',', ", "),
            &vars,
        )
    };
    let parameters = sig["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing generic sum parameters"))?
        .iter()
        .map(|p| {
            Ok((
                name(p["name"].as_str().unwrap_or_default())?,
                ty(&p["type"])?,
            ))
        })
        .collect::<Result<Slots>>()?;
    let result = ty(&sig["result"])?;
    if source.len() > 4096 {
        return Err(invalid("generic sum body exceeds text budget"));
    }
    let syntax = compound::parse(source)?;
    let [syn::Stmt::Expr(expr, None)] = syntax.stmts.as_slice() else {
        return Err(invalid("expected one generic sum tail expression"));
    };
    let statement = tail(expr, &result, parameters.clone())?;
    let body = ScalarBody::normalize(&parameters, result, &[statement])?;
    let named = NamedFunctionText {
        version: TEXT_VERSION,
        text: compound::render(&syntax)?,
        scalar_signature: Some(crate::function_signature_text(sig)?),
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        package_references: vec![],
        scalar_references: vec![],
        record_field_type: None,
        record_constructor_type_hash: None,
    };
    Ok((
        named,
        AstEnvelope {
            encoding_version: AST_ENCODING_VERSION,
            body,
        },
    ))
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
    if !covers(&sig) {
        return Ok(None);
    }
    let (actual, ast) = project(&sig, &named.text)?;
    if &actual != named {
        return Err(invalid("generic sum named metadata or spelling mismatch"));
    }
    Ok(Some(serde_json::to_value(ast)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_sum_roundtrip_preserves_names_and_binds_positions() {
        // Independent v1 semantic trees in tools/bootstrap/check_parametric_sums.py.
        for (signature, text, expected) in [
            (
                "<T>(value: Option<T>, fallback: T) -> T",
                "{ match value { Some(item) => item, None => fallback, } }",
                "19fe45e33a3dd7139fb4dac57c2bdcac105aaf5d07d2cc84e65681b09628aecf",
            ),
            (
                "<T, E>(value: Result<T,E>) -> Option<E>",
                "{ match value { Ok(item) => None, Err(reason) => Some(reason) } }",
                "ed532d0c4348dc0ae16071071a8054ef3d7e6f32378cd831369b931285f70261",
            ),
            (
                "<T, E>(value: Option<T>, error: E) -> Result<T,E>",
                "{ match value { Some(item) => Ok(item), None => Err(error) } }",
                "a998dd0abfb45d5a0ce55c14dc84128e0383cdf7088c80c6db450db248da92fd",
            ),
        ] {
            let sig = crate::signature::decode_signature(signature).unwrap();
            let (mut named, body) = project(&sig, text).unwrap();
            assert_eq!(body.body.body_hash().unwrap(), expected);
            let (other, same) = project(&sig, &text.replace("item", "payload")).unwrap();
            assert_eq!(body, same);
            assert_eq!(named.text.replace("item", "payload"), other.text);
            assert_eq!(
                replay(&named).unwrap(),
                Some(serde_json::to_value(body).unwrap())
            );
            let mut wrong = sig.clone();
            wrong["parameters"][0]["name"] = Value::String("changed".into());
            let error = named
                .check_signature(&crate::FunctionSignature { typed: wrong })
                .unwrap_err();
            assert!(error
                .to_string()
                .contains("generic sum named signature mismatch"));
            named.primitive_reference = Some("00".repeat(32));
            assert!(replay(&named).is_err());
            named.primitive_reference = None;
            named.text.push(' ');
            assert!(replay(&named).is_err());
        }
    }

    #[test]
    fn generic_sum_linear_and_arm_scope_checks_precede_storage() {
        let signature = crate::signature::decode_signature(
            "<T, E>(value: Result<T,E>, fallback: T) -> Result<T,E>",
        )
        .unwrap();
        let valid = "{ match value { Ok(item) => Ok(item), Err(reason) => Err(reason) } }";
        let (_, body) = project(&signature, valid).unwrap();
        let (_, different) =
            project(&signature, &valid.replace("=> Ok(item)", "=> Ok(fallback)")).unwrap();
        assert_ne!(
            body.body.body_hash().unwrap(),
            different.body.body_hash().unwrap()
        );
        for edit in [
            "value",
            "Ok(item)",
            "Ok(reason)",
            "Err(fallback)",
            "Err(&reason)",
            "Err(r#reason)",
        ] {
            assert!(
                project(
                    &signature,
                    &valid.replace("=> Err(reason)", &format!("=> {edit}"))
                )
                .is_err(),
                "{edit}"
            );
        }
    }
}
