//! Closed sum declarations (ADR-046). No instance capabilities.
//! Each transfer consumes one live slot. Matching consumes the
//! scrutinee, and each payload is local to its own arm.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::canonical_ast::{
    parse_unified_body_type_annotation_in as annotation, AstEnvelope, AuthoredExpression as Expr,
    AuthoredMatchArm, AuthoredPattern as Pattern, AuthoredStatement as Stmt, BodyType, ScalarBody,
    AST_ENCODING_VERSION,
};
use crate::{invalid, Result};
use serde_json::Value;
use syn::{Expr as Syntax, Pat};

/// The predicate surface of a sum observer contains only declared,
/// fixed scalars. All type parameters occur inside a by-value sum.
pub fn observer(sig: &Value) -> bool {
    let fixed = |ty: &Value| matches!(ty.as_str(), Some("Bool" | "I32"));
    fixed(&sig["result"]) && sig["parameters"].as_array().is_some_and(|params|
        params.iter().any(|p| fixed(&p["type"])) &&
        params.iter().any(|p| !fixed(&p["type"])) &&
        params.iter().all(|p| fixed(&p["type"]) ||
            p["type"].as_str().is_some_and(|t| t.starts_with("Option<") || t.starts_with("Result<"))))
}

/// The first parameter is a nonescaping shared input. The second is an
/// independent owner. No capabilities of the underlying T are available.
pub fn shared_input(sig: &Value) -> bool {
    let Some([var]) = sig["type_parameters"].as_array().map(Vec::as_slice) else { return false };
    let Some([loan, owned]) = sig["parameters"].as_array().map(Vec::as_slice) else { return false };
    let Some(t) = var.as_str() else { return false };
    loan["type"] == format!("Shared<{t}>") && loan["name"] != owned["name"]
        && owned["type"] == sig["result"]
        && (sig["result"] == format!("Option<{t}>") || sig["result"] == format!("Result<{t},{t}>"))
}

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
    if shared_input(sig) { return Some(vars); }
    let scalar_result = observer(sig);
    let mut sum = false;
    for kind in sig["parameters"]
        .as_array()?
        .iter()
        .map(|p| &p["type"])
        .chain([&sig["result"]])
    {
        let text = kind.as_str()?;
        if (scalar_result && matches!(text, "Bool" | "I32"))
            || (!scalar_result && vars.iter().any(|v| v == text))
        {
            continue;
        }
        if vars.iter().any(|v| text == format!("Option<{v}>"))
            || vars.iter().any(|v| text == format!("Result<{v},{v}>"))
            || scalar_result && vars.iter().any(|v| {
                ["Bool", "I32"].iter().any(|fixed|
                        text == format!("Result<{fixed},{v}>") || text == format!("Result<{v},{fixed}>"))
            })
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

pub(super) fn name(value: &str) -> Result<String> {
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

// Moving a shadowing binder cannot make an older homonym live again.
// Each arm receives its own environment, so the sibling stays unaffected.
fn take(slots: &mut Slots, index: usize) -> BodyType {
    let (name, ty) = slots.remove(index);
    slots.retain(|(other, _)| other != &name);
    ty
}

fn abstract_move(ty: &BodyType) -> bool {
    match ty {
        BodyType::TypeVar { .. } => true,
        BodyType::Option(inner) => abstract_move(inner),
        BodyType::Result(ok, err) => abstract_move(ok) && abstract_move(err),
        _ => false,
    }
}

// A failed try returns the original error or None. On success the sum
// is consumed, and only its payload can enter the continuation.
fn propagation(expr: &Syntax, result: &BodyType, slots: &mut Slots) -> Result<(Expr, BodyType)> {
    let bad = || invalid("propagation requires a live slot of the exact result sum type");
    let Syntax::Try(attempt) = expr else { return Err(bad()) };
    if !attempt.attrs.is_empty() {
        return Err(bad());
    }
    let id = slot(&attempt.expr)?;
    let index = slots.iter().rposition(|(key, _)| key == &id).ok_or_else(bad)?;
    let ty = take(slots, index);
    if &ty != result {
        return Err(bad());
    }
    let payload = match ty {
        BodyType::Option(t) | BodyType::Result(t, _) => *t,
        _ => return Err(bad()),
    };
    Ok((Expr::Try { operand: Box::new(Expr::Name(id)) }, payload))
}

// Restrict the prefix to immutable moves out of sums and explicit
// discard. A name cannot hide a consumed parameter and resurrect it.
pub(super) fn sequence_with(refs: &[ScalarReference], block: &syn::Block, result: &BodyType, mut slots: Slots) -> Result<Vec<Stmt>> {
    let bad = || invalid("expected immutable sum propagation followed by a tail result");
    let (last, prefix) = block.stmts.split_last().ok_or_else(bad)?;
    let mut names = slots.iter().map(|(id, _)| id.clone()).collect::<std::collections::BTreeSet<_>>();
    let mut statements = Vec::new();
    for statement in prefix {
        statements.push(match statement {
            syn::Stmt::Local(local) if local.attrs.is_empty() => {
                let Pat::Ident(binding) = &local.pat else { return Err(bad()) };
                let init = local.init.as_ref().ok_or_else(bad)?;
                let id = name(&binding.ident.to_string())?;
                if !binding.attrs.is_empty() || binding.by_ref.is_some() || binding.subpat.is_some()
                    || binding.mutability.is_some() || init.diverge.is_some() || !names.insert(id.clone())
                {
                    return Err(bad());
                }
                let (initializer, ty) = match init.expr.as_ref() {
                    Syntax::Call(call) if !refs.is_empty() => scalar_call(call, refs, &mut slots)?,
                    Syntax::Path(_) => {
                        let source = slot(&init.expr)?;
                        let index = slots.iter().rposition(|(key, _)| key == &source).ok_or_else(bad)?;
                        let ty = take(&mut slots, index);
                        if ty != crate::canonical_ast::parse_body_type_annotation("ByteVec")?
                            && !(abstract_move(result) && abstract_move(&ty))
                        {
                            return Err(bad());
                        }
                        (Expr::Name(source), ty)
                    }
                    _ => propagation(&init.expr, result, &mut slots)?,
                };
                slots.push((id.clone(), ty.clone()));
                Stmt::Let { name: id, ty, initializer }
            }
            syn::Stmt::Expr(expr, Some(_)) =>
                Stmt::Discard(propagation(expr, result, &mut slots)?.0),
            _ => return Err(bad()),
        });
    }
    statements.push(match last {
        syn::Stmt::Expr(Syntax::Return(output), _) if output.attrs.is_empty() =>
            Stmt::Return(value(refs, output.expr.as_deref().ok_or_else(bad)?, result, &slots)?),
        syn::Stmt::Expr(expr, None) => tail(refs, expr, result, slots)?,
        _ => return Err(bad()),
    });
    Ok(statements)
}

fn arm_body(refs: &[ScalarReference], expr: &Syntax, result: &BodyType, slots: Slots) -> Result<Vec<Stmt>> {
    match expr {
        Syntax::Block(block) if block.attrs.is_empty() && block.label.is_none() =>
            sequence_with(refs, &block.block, result, slots),
        Syntax::Return(output) if output.attrs.is_empty() =>
            Ok(vec![Stmt::Return(value(refs, output.expr.as_deref().ok_or_else(|| invalid("missing arm return"))?, result, &slots)?)]),
        _ => Ok(vec![tail(refs, expr, result, slots)?]),
    }
}

fn value(refs: &[ScalarReference], expr: &Syntax, result: &BodyType, slots: &Slots) -> Result<Expr> {
    let moved = |input: &Syntax, expected: &BodyType| {
        if matches!(input, Syntax::Try(_)) {
            let (attempt, payload) = propagation(input, result, &mut slots.clone())?;
            if payload != *expected {
                return Err(invalid("propagated success payload has the wrong type"));
            }
            return Ok(attempt);
        }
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
        if !refs.is_empty() && matches!(result, BodyType::Scalar(_)) {
            let (call, ty) = scalar_call(call, refs, &mut slots.clone())?;
            if &ty != result { return Err(invalid("wrong sum observer result")); }
            return Ok(call);
        }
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

fn tail(refs: &[ScalarReference], expr: &Syntax, result: &BodyType, mut slots: Slots) -> Result<Stmt> {
    let Syntax::Match(branch) = expr else {
        return Ok(Stmt::Return(value(refs, expr, result, &slots)?));
    };
    let bad = || invalid("expected exhaustive by-value Some/None or Ok/Err arms");
    let (guarded, hit, miss) = match branch.arms.as_slice() {
        [hit, miss] => (None, hit, miss),
        [first, hit, miss] if first.guard.is_some() => (Some(first), hit, miss),
        _ => return Err(bad()),
    };
    if !branch.attrs.is_empty() || branch.arms.iter().any(|a| !a.attrs.is_empty())
        || hit.guard.is_some() || miss.guard.is_some()
    {
        return Err(bad());
    }
    let id = slot(&branch.expr)?;
    let index = slots.iter().rposition(|(k, _)| k == &id).ok_or_else(bad)?;
    let ty = take(&mut slots, index);
    let (pat, item) = success_pattern(&hit.pat)?;
    let mut arms = Vec::new();
    if let Some(first) = guarded {
        let (constructor, local) = success_pattern(&first.pat)?;
        let (_, test) = first.guard.as_ref().ok_or_else(bad)?;
        let bool_ty = BodyType::Scalar(crate::canonical_ast::ScalarType::Bool);
        if slot(test)? != local {
            return Err(bad());
        }
        let binding = Box::new(Pattern::Binding(local.clone()));
        let pattern = match &ty {
            BodyType::Option(t) if **t == bool_ty && constructor.path.is_ident("Some") => Pattern::Some(binding),
            BodyType::Result(t, _) if **t == bool_ty && constructor.path.is_ident("Ok") => Pattern::Ok(binding),
            _ => return Err(bad()),
        };
        let mut scope = slots.clone();
        scope.push((local.clone(), bool_ty));
        arms.push(AuthoredMatchArm {
            pattern, guard: Some(Expr::Name(local)), statements: arm_body(refs, &first.body, result, scope)?,
        });
    }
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
    let fallback = arm_body(refs, &miss.body, result, slots.clone())?;
    slots.truncate(base);
    slots.push((item, *payload));
    let arm = |pattern, statements| AuthoredMatchArm { pattern, guard: None, statements };
    arms.push(arm(success, arm_body(refs, &hit.body, result, slots)?));
    arms.push(arm(failure, fallback));
    Ok(Stmt::Match { scrutinee: Expr::Name(id), arms })
}

// Only exact, ordinary scalar calls on live slots. Type arguments and
// capabilities of a generic binder never enter this concrete route.
fn scalar_call(call: &syn::ExprCall, refs: &[ScalarReference], slots: &mut Slots) -> Result<(Expr, BodyType)> {
    let bad = || invalid("expected one retained scalar call on live arguments");
    let Syntax::Path(path) = call.func.as_ref() else { return Err(bad()) };
    if !call.attrs.is_empty() || !path.attrs.is_empty() || path.qself.is_some()
        || path.path.leading_colon.is_some() || path.path.segments.iter().any(|s| !s.arguments.is_empty())
    {
        return Err(bad());
    }
    let mut args = call.args.iter();
    let mut matches = if path.path.is_ident("call") {
        let mut hash = || match args.next() {
            Some(Syntax::Lit(syn::ExprLit { attrs, lit: syn::Lit::Str(s), .. }))
                if attrs.is_empty() && s.suffix().is_empty() => Ok(s.value()),
            _ => Err(bad()),
        };
        let (pin, contract) = (hash()?, hash()?);
        refs.iter().filter(|r| matches!(r, ScalarReference::Direct { reference, .. }
            if reference.impl_hash == pin && reference.required_contract_hash == contract)).collect::<Vec<_>>()
    } else {
        let name = path.path.segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join(".");
        refs.iter().filter(|r| matches!(r, ScalarReference::Package { reference, .. }
            if reference.qualified_interface == name)).collect::<Vec<_>>()
    };
    if matches.len() != 1 { return Err(bad()); }
    let entry = matches.pop().ok_or_else(bad)?;
    let (ScalarReference::Direct { signature, .. } | ScalarReference::Package { signature, .. }) = entry
        else { return Err(bad()) };
    if args.len() != signature.parameters.len() { return Err(bad()); }
    let mut arguments = Vec::new();
    for (arg, kind) in args.zip(&signature.parameters) {
        let id = slot(arg)?;
        let index = slots.iter().rposition(|(key, _)| key == &id).ok_or_else(bad)?;
        if slots.remove(index).1 != BodyType::Scalar(*kind) { return Err(bad()); }
        arguments.push(Expr::Name(id));
    }
    let result = BodyType::Scalar(signature.result);
    let expr = match entry {
        ScalarReference::Direct { reference, signature } => Expr::DirectCall {
            reference: reference.clone(), signature: signature.clone().into(), arguments,
        },
        ScalarReference::Package { reference, signature } => Expr::PackageCall {
            reference: reference.clone(), signature: crate::canonical_ast::PackageCallSignature::Scalar(signature.clone()), arguments,
        },
        _ => return Err(bad()),
    };
    Ok((expr, result))
}

fn success_pattern(pattern: &Pat) -> Result<(&syn::PatTupleStruct, String)> {
    let bad = || invalid("expected exhaustive by-value Some/None or Ok/Err arms");
    let Pat::TupleStruct(pat) = pattern else {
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
    Ok((pat, name(&item.ident.to_string())?))
}

pub(super) fn check_binders(vars: &[String]) -> Result<()> {
    for var in vars {
        name(var)?;
        if !matches!(annotation(var, vars)?, BodyType::TypeVar { .. }) {
            return Err(invalid("generic sum binder shadows a built-in type"));
        }
    }
    Ok(())
}

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, AstEnvelope)> {
    let vars = supported(sig).ok_or_else(|| invalid("unsupported generic sum signature"))?;
    check_binders(&vars)?;
    let ty = |kind: &Value| {
        if shared_input(sig) && kind == &sig["parameters"][0]["type"] {
            return Ok(BodyType::SharedInput);
        }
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
    // Guard fallthrough duplicates the remaining arms in encoding v1.
    // Mirror callable_source's single-guard budget before normalization.
    fn guards(block: &[Stmt]) -> usize {
        block.iter().map(|s| match s {
            Stmt::Match { arms, .. } => arms.iter()
                .map(|a| usize::from(a.guard.is_some()) + guards(&a.statements)).sum(),
            _ => 0,
        }).sum()
    }
    let statements = sequence_with(&[], &syntax, &result, parameters.clone())?;
    if guards(&statements) > 1 {
        return Err(invalid("generic sum admits one success guard"));
    }
    let body = ScalarBody::normalize(&parameters, result, &statements)?;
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
    fn abstract_moves_do_not_resurrect_shadowed_or_consumed_slots() {
        let sig = crate::signature::decode_signature(
            "<T>(item: Result<T,T>, spare: T) -> Result<T,T>",
        ).unwrap();
        let body = "{ let tmp = item; match tmp { Ok(spare) => { let keep = spare; Ok(keep) }, Err(e) => Err(spare) } }";
        let (named, ast) = project(&sig, body).unwrap();
        assert_eq!(replay(&named).unwrap(), Some(serde_json::to_value(&ast).unwrap()));
        assert_eq!(project(&sig, &body.replace("keep", "transfer")).unwrap().1, ast);
        for invalid in [
            body.replace("Ok(keep)", "Ok(spare)"),
            body.replace("match tmp", "match item"),
            body.replace("Err(spare)", "Err(keep)"),
            body.replace("Ok(keep)", "Ok(&keep)"),
            body.replace("Ok(keep)", "Ok(keep.clone())"),
            body.replace("let keep = spare;", "let gone = spare; let keep = spare;"),
        ] {
            assert!(project(&sig, &invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn propagation_names_and_failure_order_replay() {
        let sig = crate::signature::decode_signature(
            "<T, E>(a: Result<T,E>, b: Result<T,E>) -> Result<T,E>",
        ).unwrap();
        let (mut named, body) = project(&sig, "{ let x = a?; b?; Ok(x) }").unwrap();
        assert_eq!(replay(&named).unwrap(), Some(serde_json::to_value(&body).unwrap()));
        let (_, renamed) = project(&sig, "{ let kept = a?; b?; Ok(kept) }").unwrap();
        let (_, reordered) = project(&sig, "{ b?; let x = a?; Ok(x) }").unwrap();
        assert_eq!(body, renamed);
        assert_ne!(body.body.body_hash().unwrap(), reordered.body.body_hash().unwrap());
        named.text = named.text.replace("b?;", "a?;");
        assert!(replay(&named).is_err());
    }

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
