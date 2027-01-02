//! Closed sum declarations (ADR-046). No instance capabilities.
//! Each transfer consumes one live slot. Matching consumes the
//! scrutinee, and each payload is local to its own arm.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::canonical_ast::{
    parse_unified_body_type_annotation_in as annotation, AstEnvelope, AuthoredExpression as Expr,
    AuthoredMatchArm, AuthoredPattern as Pattern, AuthoredStatement as Stmt, BodyType, ScalarBody,
    RecordCallSignature, AST_ENCODING_VERSION, CANONICAL_TYPE_VARIABLES,
};
use crate::{invalid, Result};
use serde_json::Value;
use syn::{Expr as Syntax, Pat};

/// The predicate surface of a sum observer contains only declared,
/// fixed scalars. All type parameters occur inside a by-value sum.
pub fn observer(sig: &Value) -> bool {
    let fixed = |ty: &Value| super::nominal::scalar(ty).is_some();
    fixed(&sig["result"]) && sig["parameters"].as_array().is_some_and(|params|
        params.iter().any(|p| fixed(&p["type"])) &&
        params.iter().any(|p| !fixed(&p["type"])) &&
        params.iter().all(|p| fixed(&p["type"]) ||
            p["type"].as_str().is_some_and(|t| t.starts_with("Option<") || t.starts_with("Result<"))))
}

/// Locate the nonescaping shared input alongside an independent owner.
/// No capabilities of the underlying T are available.
pub fn shared_input_slot(sig: &Value) -> Option<usize> {
    let sig = header(sig).ok()?;
    crate::canonical_ast::shared_sum_slot(&sig.parameters, &sig.result)
}

pub fn shared_input(sig: &Value) -> bool {
    shared_input_slot(sig).is_some()
}

/// Signatures retain their original compact or JSON-quoted spelling.
/// Call keys omit the optional space at each Result separator. Additional
/// whitespace still reaches the strict type parser and fails admission.
pub fn compact_signature_type(text: &str) -> String {
    text.replace(", ", ",")
}

/// The body annotation grammar uses one space at every separator.
pub fn signature_annotation(text: &str) -> String {
    compact_signature_type(text).replace(',', ", ")
}

/// Resolve the authored binders once, in declaration order. The sum and
/// call codecs inspect the same typed header, including reversed and
/// repeated uses of any in-scope binder.
pub(super) fn header(sig: &Value) -> Result<RecordCallSignature> {
    let bad = || invalid("unsupported generic sum signature");
    let vars = sig["type_parameters"]
        .as_array()
        .ok_or_else(bad)?
        .iter()
        .map(|v| v.as_str().map(String::from).ok_or_else(bad))
        .collect::<Result<Vec<_>>>()?;
    if vars.is_empty()
        || vars.len() > CANONICAL_TYPE_VARIABLES.len()
        || sig.get("safety").is_some()
        || sig.get("callable_kind").is_some()
    {
        return Err(bad());
    }
    check_binders(&vars)?;
    let params = sig["parameters"].as_array().ok_or_else(bad)?;
    let shared = match (vars.as_slice(), params.as_slice()) {
        ([t], [left, right]) if left["name"] != right["name"] => Some(format!("Shared<{t}>")),
        _ => None,
    };
    let ty = |kind: &Value| {
        annotation(&signature_annotation(kind.as_str().ok_or_else(bad)?), &vars)
    };
    Ok(RecordCallSignature {
        parameters: params.iter().map(|p| {
            if shared.as_ref().is_some_and(|kind| p["type"] == *kind) {
                Ok(BodyType::SharedInput)
            } else {
                ty(&p["type"])
            }
        }).collect::<Result<_>>()?,
        result: ty(&sig["result"])?,
    })
}

fn supported(sig: &Value) -> Option<RecordCallSignature> {
    if super::result_option_parameter(sig).is_some() {
        return None;
    }
    let signature = header(sig).ok()?;
    super::sum_call::sum_binders(&signature).ok()?;
    Some(signature)
}

pub fn covers(sig: &Value) -> bool {
    supported(sig).is_some()
}

/// The concrete type parser bounds every path at MAX_SUM_NESTING and
/// accepts ByteVec for generic specialization. Here every leaf, including
/// the inactive side of a Result, must be a contract scalar.
pub fn scalar_sum(text: &str) -> Option<BodyType> {
    fn scalar_leaves(ty: &BodyType) -> bool {
        match ty {
            BodyType::Scalar(_) => true,
            BodyType::Option(item) => scalar_leaves(item),
            BodyType::Result(ok, err) => scalar_leaves(ok) && scalar_leaves(err),
            _ => false,
        }
    }
    if !text.starts_with("Option<") && !text.starts_with("Result<") {
        return None;
    }
    let ty = super::sum_call::concrete_type(&compact_signature_type(text)).ok()?;
    scalar_leaves(&ty).then_some(ty)
}

/// Types shared by concrete source replay, admission and lowering. A
/// ByteVec remains an opaque input owner and cannot enter a payload.
pub fn concrete_header(sig: &Value) -> Option<RecordCallSignature> {
    if ["type_parameters", "callable_kind", "safety"].iter().any(|key| sig.get(key).is_some()) {
        return None;
    }
    let ty = |value: &Value, input: bool| {
        let text = value.as_str()?;
        if super::nominal::scalar(value).is_some() || input && text == "ByteVec" {
            crate::canonical_ast::parse_body_type_annotation(text).ok()
        } else {
            scalar_sum(text)
        }
    };
    let parameters = sig["parameters"].as_array()?.iter()
        .map(|p| ty(&p["type"], true))
        .collect::<Option<Vec<_>>>()?;
    if !parameters.iter().any(|t| matches!(t, BodyType::Option(_) | BodyType::Result(_, _))) {
        return None;
    }
    Some(RecordCallSignature { parameters, result: ty(&sig["result"], false)? })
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
pub(super) fn sequence_with(refs: &[ScalarReference], nested: bool, block: &syn::Block, result: &BodyType, mut slots: Slots) -> Result<Vec<Stmt>> {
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
                            && !super::sum_call::abstract_move(result, &ty)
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
            Stmt::Return(value(refs, nested, output.expr.as_deref().ok_or_else(bad)?, result, &slots)?),
        syn::Stmt::Expr(expr, None) => tail(refs, nested, expr, result, slots)?,
        _ => return Err(bad()),
    });
    Ok(statements)
}

fn arm_body(refs: &[ScalarReference], nested: bool, expr: &Syntax, result: &BodyType, slots: Slots) -> Result<Vec<Stmt>> {
    match expr {
        Syntax::Block(block) if block.attrs.is_empty() && block.label.is_none() =>
            sequence_with(refs, nested, &block.block, result, slots),
        Syntax::Return(output) if output.attrs.is_empty() =>
            Ok(vec![Stmt::Return(value(refs, nested, output.expr.as_deref().ok_or_else(|| invalid("missing arm return"))?, result, &slots)?)]),
        _ => Ok(vec![tail(refs, nested, expr, result, slots)?]),
    }
}

fn binding(input: &Syntax, expected: &BodyType, slots: &Slots) -> Result<Expr> {
    let id = slot(input)?;
    if slots.iter().rev().find(|(k, _)| k == &id).map(|(_, ty)| ty) != Some(expected) {
        return Err(invalid("sum transfer needs a live slot of the exact payload type"));
    }
    Ok(Expr::Name(id))
}

fn none(ty: &BodyType) -> Expr {
    match ty.integer_scalar() {
        Some(payload) => Expr::OptionNone { payload },
        None => Expr::None { payload: ty.clone() },
    }
}

fn some(ty: &BodyType, value: Expr) -> Expr {
    let operand = Box::new(value);
    match ty.integer_scalar() {
        Some(payload) => Expr::SomeInteger { payload, operand },
        None => Expr::Some { operand },
    }
}

// Nested Some infers the payload from a live binding. Only an enclosing
// Ok/Err supplies a context for None. Recursion consumes one Option level
// and never admits a second propagation site or an untyped Ok/Err.
fn packed(input: &Syntax, expected: &BodyType, slots: &Slots, contextual: bool) -> Result<Expr> {
    if let BodyType::Option(ty) = expected {
        match input {
            Syntax::Path(path) if contextual && path.attrs.is_empty() && path.qself.is_none()
                && path.path.is_ident("None") => return Ok(none(ty)),
            Syntax::Call(call) if call.attrs.is_empty() && call.args.len() == 1
                && matches!(call.func.as_ref(), Syntax::Path(path) if path.attrs.is_empty()
                    && path.qself.is_none() && path.path.is_ident("Some")) =>
                return Ok(some(ty, packed(&call.args[0], ty, slots, false)?)),
            _ => (),
        }
    }
    binding(input, expected, slots)
}

fn value(refs: &[ScalarReference], nested: bool, expr: &Syntax, result: &BodyType, slots: &Slots) -> Result<Expr> {
    let moved = |input: &Syntax, expected: &BodyType| {
        if matches!(input, Syntax::Try(_)) {
            let (attempt, payload) = propagation(input, result, &mut slots.clone())?;
            if payload != *expected {
                return Err(invalid("propagated success payload has the wrong type"));
            }
            return Ok(attempt);
        }
        if nested {
            return packed(input, expected, slots, matches!(result, BodyType::Result(_, _)));
        }
        binding(input, expected, slots)
    };
    if let (Syntax::Path(path), BodyType::Option(payload)) = (expr, result) {
        if path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident("None") {
            return Ok(none(payload));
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
                        return Ok(some(ty, moved(input, ty)?));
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

fn tail(refs: &[ScalarReference], nested: bool, expr: &Syntax, result: &BodyType, mut slots: Slots) -> Result<Stmt> {
    let Syntax::Match(branch) = expr else {
        return Ok(Stmt::Return(value(refs, nested, expr, result, &slots)?));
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
            pattern, guard: Some(Expr::Name(local)), statements: arm_body(refs, nested, &first.body, result, scope)?,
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
    let fallback = arm_body(refs, nested, &miss.body, result, slots.clone())?;
    slots.truncate(base);
    slots.push((item, *payload));
    let arm = |pattern, statements| AuthoredMatchArm { pattern, guard: None, statements };
    arms.push(arm(success, arm_body(refs, nested, &hit.body, result, slots)?));
    arms.push(arm(failure, fallback));
    Ok(Stmt::Match { scrutinee: Expr::Name(id), arms })
}

// Only exact, ordinary scalar calls on live slots. Type arguments and
// capabilities of a generic binder never enter this concrete route.
fn scalar_call(call: &syn::ExprCall, refs: &[ScalarReference], slots: &mut Slots) -> Result<(Expr, BodyType)> {
    let bad = || invalid("expected one retained scalar call on live arguments");
    let Syntax::Path(path) = call.func.as_ref() else { return Err(bad()) };
    if !call.attrs.is_empty() || !path.attrs.is_empty() || path.qself.is_some()
        || path.path.leading_colon.is_some()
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
        let name = compound::plain_qualified_call(path).ok_or_else(bad)?;
        refs.iter().filter(|r| matches!(r, ScalarReference::Package { reference, .. }
            if crate::unified_imports::same_qualified_path(&reference.qualified_interface, &name)
                .unwrap_or(false))).collect::<Vec<_>>()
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
        if take(slots, index) != BodyType::Scalar(*kind) { return Err(bad()); }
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
    let RecordCallSignature { parameters: types, result } =
        supported(sig).ok_or_else(|| invalid("unsupported generic sum signature"))?;
    let parameters = sig["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing generic sum parameters"))?
        .iter()
        .zip(types)
        .map(|(p, ty)| Ok((name(p["name"].as_str().unwrap_or_default())?, ty)))
        .collect::<Result<Slots>>()?;
    if source.len() > 4096 {
        return Err(invalid("generic sum body exceeds text budget"));
    }
    let syntax = compound::parse_ungrouped(source)?;
    // Guard fallthrough duplicates the remaining arms in encoding v1.
    // Mirror callable_source's single-guard budget before normalization.
    fn guards(block: &[Stmt]) -> usize {
        block.iter().map(|s| match s {
            Stmt::Match { arms, .. } => arms.iter()
                .map(|a| usize::from(a.guard.is_some()) + guards(&a.statements)).sum(),
            _ => 0,
        }).sum()
    }
    let statements = sequence_with(&[], false, &syntax, &result, parameters.clone())?;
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
    fn scalar_arguments_consume_the_visible_payload_for_the_rest_of_its_arm() {
        use crate::canonical_ast::{DirectCall, ScalarCallSignature, ScalarType::Bool};
        let pin = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let refs = [ScalarReference::Direct {
            reference: DirectCall { impl_hash: pin.clone(), required_contract_hash: contract.clone() },
            signature: ScalarCallSignature { parameters: vec![Bool], result: Bool },
        }];
        let ty = BodyType::Scalar(Bool);
        let slots: Slots = vec![
            ("item".into(), BodyType::Option(Box::new(ty.clone()))), ("spare".into(), ty.clone()),
        ];
        let parse = |tail: syn::Ident| sequence_with(&refs, false, &syn::parse_quote!({
            match item {
                Some(spare) => { let out = call(#pin, #contract, spare); #tail },
                None => spare,
            }
        }), &ty, slots.clone());
        parse(syn::parse_quote!(out)).unwrap();
        assert!(parse(syn::parse_quote!(spare)).is_err());
    }

    #[test]
    fn propagation_names_and_failure_order_replay() {
        let sig = crate::signature::decode_signature(
            "<T, E>(a: Result<T,E>, b: Result<T,E>) -> Result<T,E>",
        ).unwrap();
        let (mut named, body) = project(&sig, "{ let x = a?; b?; Ok(x) }").unwrap();
        assert_eq!(replay(&named).unwrap(), Some(serde_json::to_value(&body).unwrap()));
        let (grouped, renamed) = project(&sig, "{ let kept = (a)?; (b?); (Ok((kept))) }").unwrap();
        assert_eq!(grouped.text, named.text.replace("x", "kept"));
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
            let grouped = text.replace("item", "(payload)").replace("match value", "match (value)");
            let (other, same) = project(&sig, &grouped).unwrap();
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
