//! Project the checked native floating-point fragment for the proof backend.
//!
//! The same source lowering also feeds the experimental canonical
//! projection. The two readers spell the sum forms differently, so every
//! entry point names its [`Reader`]: the proof job keeps the historical
//! integer-option forms, and the canonical projection reads the general
//! constructors and the match and try forms.

use super::{json, native, scalar_source, validation, Package, Result, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::spanned::Spanned;
use syn::{BinOp, Expr, ExprLit, ExprMatch, Lit, Pat, Path, PathArguments, Stmt, UnOp};

type NativeContext<'a> = (
    &'a str,
    &'a native::CallBindings,
    &'a BTreeMap<&'a str, Value>,
);

#[derive(Default)]
pub(super) struct IntegralAdmission<'a> {
    providers: BTreeSet<(&'a str, &'a str)>,
    calls: BTreeSet<(&'a str, &'a str, &'a str, &'a str)>,
}

impl IntegralAdmission<'_> {
    pub fn roots(&self) -> impl Iterator<Item = &str> {
        self.providers.iter().map(|(provider, _)| *provider)
            .chain(self.calls.iter().map(|(caller, _, _, _)| *caller))
    }

    pub fn verified(&self, report: &Value) -> bool {
        let checks = report["floating_checks"].as_array();
        let proved = |implementation: &str, kind: &str, contract: &str, other: Option<(&str, &str)>| {
            checks.is_some_and(|checks| checks.iter().any(|check| {
                check["implementation_hash"] == implementation && check["kind"] == kind
                    && check["contract_hash"] == contract && check["status"] == "VERIFIED"
                    && other.is_none_or(|(field, name)| check[field] == name)
            }))
        };
        self.providers.iter().all(|(callee, provided)| proved(callee, "body_conformance", provided, None))
            && self.calls.iter().all(|(caller, callee, required, provided)| {
                proved(caller, "callee_precondition", required, Some(("callee_impl_hash", callee)))
                    && (required == provided
                        || proved(callee, "call_refinement", required, Some(("caller_impl_hash", caller))))
            })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum IntegralConversion {
    ProofOnly,
    Checked,
}

pub(super) fn integral_conversion(
    package: &Package, row: &Value, contract: &str,
) -> Result<Option<IntegralConversion>> {
    if row["canonical_body"].as_str().is_none_or(super::builtin::uses_source_primitive) {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?.typed;
    let (Some(kind), Some([parameter])) = (
        signature["result"].as_str().and_then(|kind| super::floating_terms::Kind::parse(kind).ok()),
        signature["parameters"].as_array().map(Vec::as_slice),
    ) else {
        return Ok(None);
    };
    if parameter["type"] != "F80" {
        return Ok(None);
    }
    let name = parameter["name"].as_str().expect("typed parameter name");
    let (boundary, operation, parameters, conversion) = if kind.word() {
        ("requires", format!("fits_{}", kind.0.to_ascii_lowercase()), vec![name], IntegralConversion::ProofOnly)
    } else if kind.integer_option_payload().is_some() {
        ("ensures", "checked_integral_conversion".into(), vec![name, "result"], IntegralConversion::Checked)
    } else {
        return Ok(None);
    };
    let recognized = package.tables["contract_rules"].values().any(|rule| {
        rule["contract_hash"] == contract && rule["kind"] == boundary
            && rule["check_boundary"].is_null()
            && rule["predicate"].as_str().is_some_and(|predicate| {
                let Ok(Expr::Call(call)) = syn::parse_str::<Expr>(predicate) else { return false; };
                matches!(&*call.func, Expr::Path(path) if path.qself.is_none() && path.path.is_ident(operation.as_str()))
                    && call.args.len() == parameters.len()
                    && call.args.iter().zip(&parameters).all(|(item, name)| {
                        matches!(item, Expr::Path(path) if path.qself.is_none() && path.path.is_ident(*name))
                    })
            })
    });
    Ok(recognized.then_some(conversion))
}

/// Require a proof for resolved F80-to-integer contracts with an explicit range
/// precondition. A provider and a caller can select different contracts, so
/// either side may trigger admission and the report must cover the exact edge.
pub(super) fn integral_admission<'a>(
    package: &'a Package,
    calls: &'a super::obligations::CallsByCaller,
) -> Result<IntegralAdmission<'a>> {
    let implementations = &package.tables["functions"];
    let mut admission = IntegralAdmission::default();
    let mut matches = BTreeMap::new();
    let mut range_precondition = |implementation: &'a str, contract: &'a str| -> Result<bool> {
        if let Some(known) = matches.get(&(implementation, contract)) {
            return Ok(*known);
        }
        let matched = integral_conversion(package, &implementations[implementation], contract)?
            == Some(IntegralConversion::ProofOnly);
        matches.insert((implementation, contract), matched);
        Ok(matched)
    };
    for (caller, edges) in calls {
        let supplied = implementations[caller]["provided_contract_hash"].as_str().expect("provided contract");
        if range_precondition(caller, supplied)? {
            admission.providers.insert((caller, supplied));
        }
        for edge in edges {
            let callee = edge.callee_impl_hash.as_str();
            let required = edge.required_contract_hash.as_str();
            let provided = implementations[callee]["provided_contract_hash"].as_str().expect("provided contract");
            if range_precondition(callee, required)? || range_precondition(callee, provided)? {
                admission.calls.insert((caller, callee, required, provided));
                admission.providers.insert((callee, provided));
            }
        }
    }
    Ok(admission)
}

pub(super) fn handles(check: &Value) -> bool {
    matches!(
        check["kind"].as_str(),
        Some("body_conformance" | "public_refinement" | "call_refinement" | "callee_precondition")
    )
}

pub(super) fn signature(package: &Package, row: &Value) -> Option<Value> {
    let (signature, has_float) = proof_signature(package, row)?;
    (has_float || row["canonical_body"].as_str().is_some_and(|source| native::uses_native_operation(source, &package.manifest.language_version)))
        .then_some(signature)
}

fn proof_signature(package: &Package, row: &Value) -> Option<(Value, bool)> {
    let signature = package.function_signature(row).ok()?;
    if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous {
        return None;
    }
    let mut signature = signature.typed;
    let mut has_float = false;
    fn normalize(kind: &mut Value, has_float: &mut bool) -> Option<()> {
        if let Some(name) = kind.as_str() {
            let canonical = match name {
                "E4M3FN" => "F8E4M3FN",
                "E5M2" => "F8E5M2",
                name => name,
            };
            match canonical {
                "F16" | "F32" | "F64" | "F80" | "F8E4M3FN" | "F8E5M2" => {
                    *has_float = true;
                    *kind = json!(canonical);
                }
                "Bool" | "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64" => {}
                "ExitStatus" => *kind = json!("I32"),
                _ => return None,
            }
            Some(())
        } else {
            None
        }
    }
    for parameter in signature["parameters"].as_array_mut()? {
        normalize(&mut parameter["type"], &mut has_float)?;
    }
    let integer_option = signature["result"].as_str()
        .and_then(|kind| super::floating_terms::Kind::parse(kind).ok())
        .and_then(super::floating_terms::Kind::integer_option_payload)
        .is_some();
    if !integer_option {
        normalize(&mut signature["result"], &mut has_float)?;
    }
    Some((signature, has_float))
}

pub(super) fn job(
    package: &Package,
    implementation: &str,
    signature: Value,
    check: &Value,
    native_context: Option<NativeContext<'_>>,
) -> Result<Value> {
    let row = &package.tables["functions"][implementation];
    let provided = &row["provided_contract_hash"];
    let required = &check["contract_hash"];
    let rules = |contract: &Value| {
        package.tables["contract_rules"]
            .values()
            .filter(|rule| {
                rule["contract_hash"] == *contract && rule["kind"] != super::process_contract::KIND
            })
            .collect::<Vec<_>>()
    };
    let mut job = check.clone();
    job["implementation_hash"] = json!(implementation);
    job["signature"] = signature;
    job["provided_contract_hash"] = provided.clone();
    job["provided_rules"] = json!(rules(provided));
    let call_site = check["kind"] == "callee_precondition";
    job["required_rules"] = if call_site {
        json!([])
    } else {
        json!(rules(required))
    };
    if let Some((owner, catalogs, primitive_models)) =
        native_context.filter(|_| check["kind"] == "body_conformance" || call_site)
    {
        let mut functions = BTreeMap::new();
        let mut contracts = BTreeMap::new();
        let mut pending = vec![implementation];
        while let Some(hash) = pending.pop() {
            if functions.contains_key(hash) {
                continue;
            }
            let function = &package.tables["functions"][hash];
            let Some((typed, _)) = proof_signature(package, function) else {
                functions.insert(hash, Value::Null);
                continue;
            };
            let source = function["canonical_body"]
                .as_str()
                .ok_or_else(|| validation("expected floating-point source"))?;
            let syntax: syn::Block = syn::parse_str(source).map_err(validation)?;
            let provided = function["provided_contract_hash"].as_str().unwrap();
            contracts
                .entry(provided)
                .or_insert_with(|| rules(&function["provided_contract_hash"]));
            let body = match (primitive_models.get(hash), syntax.stmts.as_slice()) {
                (Some(model), [Stmt::Expr(expr, None)]) => {
                    let start = expr.span().start();
                    json!([[], ["primitive", model, {
                        "line": start.line, "column": start.column + 1
                    }]])
                }
                _ => block(&syntax, Tail::Function, Reader::ProofFragment).unwrap_or(Value::Null),
            };
            functions.insert(
                hash,
                json!({
                    "signature": typed,
                    "body": body,
                    "named_calls": native::proof_call_names(owner, package, function, catalogs)?,
                    "provided_contract": provided,
                }),
            );
            for call in package.tables["verification_obligations"]
                .values()
                .filter(|call| {
                    call["kind"] == "call_compatibility" && call["caller_impl_hash"] == hash
                })
            {
                let required = &call["caller_required_contract_hash"];
                contracts
                    .entry(required.as_str().unwrap())
                    .or_insert_with(|| rules(required));
                pending.push(call["callee_impl_hash"].as_str().unwrap());
            }
        }
        if functions.keys().any(|hash| {
            primitive_models.get(hash).is_some_and(|model| model.get("platform_premise").is_some())
        }) {
            let (arch, os) = llmlang_spg::target_scope(row).map_err(validation)?;
            job["proof_scope"] = json!({"arch": arch, "os": os});
        }
        job["functions"] = json!(functions);
        job["contracts"] = json!(contracts);
    }
    Ok(job)
}

fn path_name(path: &Path) -> Option<String> {
    if path.leading_colon.is_some()
        || path
            .segments
            .iter()
            .any(|part| !matches!(part.arguments, PathArguments::None))
    {
        return None;
    }
    Some(
        path.segments
            .iter()
            .map(|part| part.ident.to_string())
            .collect::<Vec<_>>()
            .join("::"),
    )
}

#[derive(Clone, Copy)]
enum Tail {
    Function,
    Value,
    Return,
}

/// The reader of one lowering. The proof job and the canonical projection
/// share the source lowering but read different sum forms, so each entry
/// point names its reader and the lowering emits only that reader's forms.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reader {
    /// The Z3 proof fragment (`floating_body`). It reads the historical
    /// integer-option forms only: `Some` lowers to `some_integer`, `None`
    /// keeps its name form, and the general constructors, `?` and tail
    /// matches do not lower. The lowered IR is unchanged from before the
    /// canonical sum increment.
    ProofFragment,
    /// The canonical projection (`project_float_ir`). It reads the general
    /// `some`, `ok` and `err` constructors, the `try` node and the match
    /// tail form, and disambiguates the constructor family by the operand's
    /// own type.
    CanonicalProjection,
}

fn block(block: &syn::Block, tail: Tail, reader: Reader) -> Option<Value> {
    let (last, bindings) = block.stmts.split_last()?;
    let mut locals = Vec::new();
    for statement in bindings {
        let local = match statement {
            Stmt::Local(local) => local,
            Stmt::Expr(expr @ Expr::Call(_), Some(_)) => {
                locals.push(json!(["discard", expression(expr, reader)?]));
                continue;
            }
            // The taken branch must explicitly return. Only the remaining
            // path reaches the subsequent statements in the enclosing block.
            Stmt::Expr(Expr::If(guard), _)
                if !matches!(tail, Tail::Value)
                    && guard.attrs.is_empty()
                    && guard.else_branch.is_none() =>
            {
                locals.push(json!([
                    "guard",
                    expression(&guard.cond, reader)?,
                    self::block(&guard.then_branch, Tail::Return, reader)?
                ]));
                continue;
            }
            _ => return None,
        };
        if !local.attrs.is_empty() {
            return None;
        }
        let init = local.init.as_ref()?;
        if init.diverge.is_some() {
            return None;
        }
        let (pat, annotation) = match &local.pat {
            Pat::Type(typed) if typed.attrs.is_empty() => {
                let syn::Type::Path(kind) = typed.ty.as_ref() else {
                    return None;
                };
                if kind.qself.is_some() {
                    return None;
                }
                (typed.pat.as_ref(), Some(path_name(&kind.path)?))
            }
            pat => (pat, None),
        };
        let Pat::Ident(name) = pat else { return None };
        if !name.attrs.is_empty()
            || name.mutability.is_some()
            || name.by_ref.is_some()
            || name.subpat.is_some()
        {
            return None;
        }
        locals.push(json!([
            "let",
            name.ident.to_string(),
            annotation,
            expression(&init.expr, reader)?
        ]));
    }
    let value = match last {
        Stmt::Expr(Expr::Return(stmt), _)
            if !matches!(tail, Tail::Value) && stmt.attrs.is_empty() =>
        {
            expression(stmt.expr.as_ref()?, reader)?
        }
        Stmt::Expr(Expr::Match(value), None)
            if reader == Reader::CanonicalProjection
                && !matches!(tail, Tail::Return)
                && value.attrs.is_empty() =>
        {
            // A tail match lowers to the match tail form for the canonical
            // projection, which desugars it into a statement match with a
            // return on every arm. The proof fragment has no match form, so
            // a match does not lower for it.
            match_tail(value, reader)?
        }
        Stmt::Expr(expr, None) if !matches!(tail, Tail::Return) => expression(expr, reader)?,
        _ => return None,
    };
    Some(json!([locals, value]))
}

/// Lower a tail `match` expression into the match tail form for the
/// canonical projection:
/// `["match", scrutinee, [[pattern, [statements, tail]], ...]]`. Arm bodies
/// lower like function blocks so guards and explicit returns keep their
/// statement form; a bare expression arm body becomes the arm's tail value.
fn match_tail(value: &ExprMatch, reader: Reader) -> Option<Value> {
    let scrutinee = expression(&value.expr, reader)?;
    let mut arms = Vec::new();
    for arm in &value.arms {
        if arm.guard.is_some() {
            return None;
        }
        let pattern = pattern_ir(&arm.pat)?;
        let body = match arm.body.as_ref() {
            Expr::Block(arm_block)
                if arm_block.attrs.is_empty() && arm_block.label.is_none() =>
            {
                self::block(&arm_block.block, Tail::Function, reader)?
            }
            expr => json!([[], expression(expr, reader)?]),
        };
        arms.push(json!([pattern, body]));
    }
    Some(json!(["match", scrutinee, arms]))
}

/// Lower one match arm pattern. Admitted: `Some`/`Ok`/`Err` with one
/// non-generic payload pattern, the `None` unit path, one wildcard, and one
/// plain immutable binding. Guarded, or-, literal-, range- and
/// tuple-structured patterns, generic constructor payloads and qualified
/// constructor paths fail closed.
fn pattern_ir(pattern: &Pat) -> Option<Value> {
    match pattern {
        Pat::Paren(paren) if paren.attrs.is_empty() => pattern_ir(&paren.pat),
        Pat::Wild(wild) if wild.attrs.is_empty() => Some(json!(["wildcard"])),
        Pat::Ident(name)
            if name.attrs.is_empty()
                && name.by_ref.is_none()
                && name.mutability.is_none()
                && name.subpat.is_none()
                && name.ident.to_string() == "None" =>
        {
            // The unit variant spelling parses as a plain identifier.
            Some(json!(["none"]))
        }
        Pat::Path(path)
            if path.attrs.is_empty()
                && path.qself.is_none()
                && path.path.leading_colon.is_none()
                && path.path.segments.len() == 1
                && path.path.segments[0].ident == "None"
                && matches!(path.path.segments[0].arguments, PathArguments::None) =>
        {
            Some(json!(["none"]))
        }
        Pat::Ident(name)
            if name.attrs.is_empty()
                && name.by_ref.is_none()
                && name.mutability.is_none()
                && name.subpat.is_none()
                && name.ident.to_string() != "None"
                && !name.ident.to_string().starts_with("r#") =>
        {
            Some(json!(["bind", name.ident.to_string()]))
        }
        Pat::TupleStruct(tuple)
            if tuple.attrs.is_empty()
                && tuple.elems.len() == 1
                && tuple.path.leading_colon.is_none()
                && tuple.path.segments.len() == 1
                && matches!(tuple.path.segments[0].arguments, PathArguments::None) =>
        {
            let kind = match tuple.path.segments[0].ident.to_string().as_str() {
                "Some" => "some",
                "Ok" => "ok",
                "Err" => "err",
                _ => return None,
            };
            Some(json!([kind, pattern_ir(tuple.elems.first()?)?]))
        }
        _ => None,
    }
}

/// Precise fail-closed diagnostics for the sum forms outside this
/// increment's admitted fragment: match guards, let-else, initializer and
/// operand matches, range and literal patterns, or-patterns, closures,
/// generic constructor payloads and the discard form of `?`. The
/// Option-based lowering fails closed either way; this pre-check only
/// sharpens the authoring diagnostic with the exact source position.
/// Experimental like the canonical source adapters.
#[allow(dead_code)]
pub(super) fn unsupported_sum_form(block: &syn::Block) -> Option<String> {
    unsupported_in_statements(&block.stmts, true)
}

#[allow(dead_code)]
fn position(span: proc_macro2::Span, message: &str) -> String {
    let start = span.start();
    format!("scalar body line {}, column {}: {message}", start.line, start.column + 1)
}

fn unsupported_in_statements(statements: &[Stmt], is_tail: bool) -> Option<String> {
    let (last, rest) = statements.split_last()?;
    for statement in rest {
        if let Some(message) = unsupported_in_statement(statement, false) {
            return Some(message);
        }
    }
    unsupported_in_statement(last, is_tail)
}

fn unsupported_in_statement(statement: &Stmt, is_tail: bool) -> Option<String> {
    match statement {
        Stmt::Local(local) => {
            let init = local.init.as_ref()?;
            if init.diverge.is_some() {
                return Some(position(local.span(), "let-else is not admitted in the sum fragment"));
            }
            unsupported_in_expression(&init.expr)
        }
        Stmt::Expr(expr, semicolon) => match expr {
            Expr::Match(value) if semicolon.is_none() && is_tail && value.attrs.is_empty() => {
                unsupported_match(value)
            }
            Expr::Match(_) => Some(position(expr.span(),
                "a match expression is admitted only as the body tail; initializer and operand matches have no temporary binding scheme")),
            Expr::Try(_) if semicolon.is_some() => {
                Some(position(expr.span(), "the discard form of ? is not admitted"))
            }
            expr => unsupported_in_expression(expr),
        },
        _ => None,
    }
}

fn unsupported_match(value: &ExprMatch) -> Option<String> {
    for arm in &value.arms {
        if let Some((_, guard_condition)) = arm.guard.as_ref() {
            return Some(position(guard_condition.span(),
                "match guards require a temporary binding scheme and fail closed in this increment"));
        }
        if let Some(message) = unsupported_pattern(&arm.pat) {
            return Some(message);
        }
        match arm.body.as_ref() {
            Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() => {
                if let Some(message) = unsupported_in_statements(&block.block.stmts, true) {
                    return Some(message);
                }
            }
            Expr::Match(nested) if nested.attrs.is_empty() => {
                // A bare-expression arm body is the arm's tail, so a nested
                // tail match keeps its admitted position.
                if let Some(message) = unsupported_match(nested) {
                    return Some(message);
                }
            }
            expr => {
                if let Some(message) = unsupported_in_expression(expr) {
                    return Some(message);
                }
            }
        }
    }
    None
}

fn unsupported_pattern(pattern: &Pat) -> Option<String> {
    let unsupported = || position(pattern.span(),
        "unsupported match pattern; only Some/None/Ok/Err, one wildcard and one plain binding are admitted");
    match pattern {
        Pat::Paren(paren) if paren.attrs.is_empty() => unsupported_pattern(&paren.pat),
        Pat::Wild(wild) if wild.attrs.is_empty() => None,
        Pat::Ident(name)
            if name.attrs.is_empty()
                && name.by_ref.is_none()
                && name.mutability.is_none()
                && name.subpat.is_none()
                && !name.ident.to_string().starts_with("r#") =>
        {
            // The unit None spelling parses as a plain identifier and the
            // binding form admits any other immutable name.
            None
        }
        Pat::Path(path)
            if path.attrs.is_empty()
                && path.qself.is_none()
                && path.path.leading_colon.is_none()
                && path.path.segments.len() == 1
                && path.path.segments[0].ident == "None"
                && matches!(path.path.segments[0].arguments, PathArguments::None) =>
        {
            None
        }
        Pat::TupleStruct(tuple)
            if tuple.attrs.is_empty()
                && tuple.path.leading_colon.is_none()
                && tuple.path.segments.len() == 1 =>
        {
            if matches!(tuple.path.segments[0].arguments, PathArguments::AngleBracketed(_)) {
                return Some(position(tuple.span(),
                    "generic constructor payload arguments are not admitted"));
            }
            if matches!(tuple.path.segments[0].ident.to_string().as_str(), "Some" | "Ok" | "Err")
                && tuple.elems.len() == 1
            {
                unsupported_pattern(tuple.elems.first()?)
            } else {
                Some(unsupported())
            }
        }
        Pat::Or(_) => Some(position(pattern.span(), "or-patterns are not admitted in the sum fragment")),
        Pat::Range(_) => Some(position(pattern.span(), "range patterns are not admitted in the sum fragment")),
        Pat::Lit(_) => Some(position(pattern.span(), "literal patterns are not admitted in the sum fragment")),
        _ => Some(unsupported()),
    }
}

/// The expression-interior checks for non-tail positions: matches, closures
/// and generic constructor payload arguments never belong inside an
/// initializer or operand. The walk covers the admitted expression forms;
/// anything else fails closed in the lowering either way.
fn unsupported_in_expression(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Match(value) if value.attrs.is_empty() => Some(position(value.span(),
            "a match expression is admitted only as the body tail; initializer and operand matches have no temporary binding scheme")),
        Expr::Closure(closure) => Some(position(closure.span(),
            "closures are not admitted in the sum fragment")),
        Expr::Call(call) => {
            if let Expr::Path(path) = call.func.as_ref() {
                if path.qself.is_none()
                    && path.path.segments.len() == 1
                    && matches!(path.path.segments[0].arguments, PathArguments::AngleBracketed(_))
                    && matches!(path.path.segments[0].ident.to_string().as_str(), "Some" | "Ok" | "Err")
                {
                    return Some(position(call.span(),
                        "generic constructor payload arguments are not admitted"));
                }
            }
            call.args.iter().find_map(unsupported_in_expression)
        }
        Expr::Paren(paren) if paren.attrs.is_empty() => unsupported_in_expression(&paren.expr),
        Expr::Binary(binary) if binary.attrs.is_empty() => unsupported_in_expression(&binary.left)
            .or_else(|| unsupported_in_expression(&binary.right)),
        Expr::Unary(unary) if unary.attrs.is_empty() => unsupported_in_expression(&unary.expr),
        Expr::Try(operand) if operand.attrs.is_empty() => unsupported_in_expression(&operand.expr),
        Expr::Cast(cast) if cast.attrs.is_empty() => unsupported_in_expression(&cast.expr),
        // A block or branch tail keeps its value position, where a tail match
        // stays admitted exactly like in the lowering.
        Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() => {
            unsupported_in_statements(&block.block.stmts, true)
        }
        Expr::If(branch) if branch.attrs.is_empty() => unsupported_in_expression(&branch.cond)
            .or_else(|| unsupported_in_statements(&branch.then_branch.stmts, true))
            .or_else(|| {
                branch.else_branch.as_ref().and_then(|(_, else_expr)| unsupported_in_expression(else_expr))
            }),
        _ => None,
    }
}

fn observed(expr: Value, label: &str, span: proc_macro2::Span) -> Value {
    let start = span.start();
    json!(["observe", {"operation": label, "line": start.line, "column": start.column + 1}, expr])
}

fn expression(expr: &Expr, reader: Reader) -> Option<Value> {
    match expr {
        Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() => {
            Some(json!(["name", path.path.get_ident()?.to_string()]))
        }
        Expr::Paren(group) if group.attrs.is_empty() => expression(&group.expr, reader),
        Expr::Block(value) if value.attrs.is_empty() && value.label.is_none() => {
            Some(json!(["block", block(&value.block, Tail::Value, reader)?]))
        }
        Expr::If(value) if value.attrs.is_empty() => Some(json!([
            "if",
            expression(&value.cond, reader)?,
            ["block", block(&value.then_branch, Tail::Value, reader)?],
            expression(&value.else_branch.as_ref()?.1, reader)?,
        ])),
        Expr::Lit(literal) if literal.attrs.is_empty() => match &literal.lit {
            Lit::Bool(value) => Some(json!(["bool", value.value])),
            Lit::Float(value) if matches!(value.suffix(), "" | "f32" | "f64" | "f80") => Some(json!([
                "float",
                value.suffix().to_uppercase(),
                value.base10_digits()
            ])),
            Lit::Int(value) if matches!(value.suffix(), "" | "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "u128") => {
                Some(json!([
                    "integer",
                    value.suffix().to_uppercase(),
                    value.base10_digits()
                ]))
            }
            _ => None,
        },
        Expr::Cast(cast) if cast.attrs.is_empty() => {
            let syn::Type::Path(target) = cast.ty.as_ref() else { return None };
            if target.qself.is_some() {
                return None;
            }
            let target = target.path.get_ident()?.to_string();
            let operation = match target.as_str() {
                "F32" | "F64" => "float_cast",
                "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64" | "U128" => "word_cast",
                _ => return None,
            };
            Some(json!([operation, target, expression(&cast.expr, reader)?]))
        }
        Expr::Call(call) if call.attrs.is_empty() => {
            let Expr::Path(path) = call.func.as_ref() else {
                return None;
            };
            if path.qself.is_some() || !path.attrs.is_empty() {
                return None;
            }
            if super::bitcast::has_type_arguments(&path.path) {
                let pair = super::bitcast::Pair::parse(call).ok()?;
                return Some(json!(["bitcast", pair.source, pair.target, expression(&call.args[0], reader)?]));
            }
            let name = path_name(&path.path)?;
            if super::native::f80_words_operation(&name).is_some() {
                let args = call.args.iter().map(|argument| expression(argument, reader)).collect::<Option<Vec<_>>>()?;
                return Some(json!(["f80_words", name, args]));
            }
            if name == "Some" {
                let value = call.args.first().filter(|_| call.args.len() == 1)?;
                // The two readers spell the Some constructor differently. The
                // proof fragment reads only the historical integer-option
                // form. The canonical projection reads the general spelling
                // and disambiguates the constructor family by the operand's
                // own type, exactly like the None name precedent.
                let tag = match reader {
                    Reader::ProofFragment => "some_integer",
                    Reader::CanonicalProjection => "some",
                };
                return Some(json!([tag, expression(value, reader)?]));
            }
            if reader == Reader::CanonicalProjection && name == "Ok" {
                let value = call.args.first().filter(|_| call.args.len() == 1)?;
                return Some(json!(["ok", expression(value, reader)?]));
            }
            if reader == Reader::CanonicalProjection && name == "Err" {
                let value = call.args.first().filter(|_| call.args.len() == 1)?;
                return Some(json!(["err", expression(value, reader)?]));
            }
            if name == "call" {
                let mut args = call.args.iter();
                let implementation =
                    scalar_source::exact_hash(args.next(), call.span(), "implementation").ok()?;
                let contract =
                    scalar_source::exact_hash(args.next(), call.span(), "contract").ok()?;
                let args = args.map(|argument| expression(argument, reader)).collect::<Option<Vec<_>>>()?;
                let start = call.func.span().start();
                return Some(json!(["direct_call", implementation, contract, args,
                    {"line": start.line, "column": start.column + 1}]));
            }
            let args = call
                .args
                .iter()
                .map(|argument| expression(argument, reader))
                .collect::<Option<Vec<_>>>()?;
            let start = call.func.span().start();
            Some(json!(["call", name, args, {"line": start.line, "column": start.column + 1}]))
        }
        Expr::Binary(binary) if binary.attrs.is_empty() => {
            if matches!(binary.op, BinOp::Shl(_) | BinOp::Shr(_)) {
                let left_shift = matches!(binary.op, BinOp::Shl(_));
                if let Expr::Lit(ExprLit { lit: Lit::Int(count), attrs }) = binary.right.as_ref() {
                    if !attrs.is_empty() || !matches!(count.suffix(), "" | "u8" | "u16" | "u32" | "u64" | "u128"
                        | "i8" | "i16" | "i32" | "i64")
                    {
                        return None;
                    }
                    return Some(json!(["word_shift", left_shift, expression(&binary.left, reader)?,
                                       count.base10_parse::<u32>().ok()?]));
                }
                return Some(json!(["dynamic_word_shift", left_shift, expression(&binary.left, reader)?,
                                   expression(&binary.right, reader)?]));
            }
            let op = match binary.op {
                BinOp::BitAnd(_) => "&",
                BinOp::BitOr(_) => "|",
                BinOp::BitXor(_) => "^",
                BinOp::Eq(_) => "==",
                BinOp::Ne(_) => "!=",
                BinOp::Lt(_) => "<",
                BinOp::Le(_) => "<=",
                BinOp::Gt(_) => ">",
                BinOp::Ge(_) => ">=",
                BinOp::And(_) => "and",
                BinOp::Or(_) => "or",
                BinOp::Add(_) => "+",
                BinOp::Sub(_) => "-",
                BinOp::Mul(_) => "*",
                BinOp::Div(_) => "/",
                _ => return None,
            };
            let expr = json!([
                "binary",
                op,
                expression(&binary.left, reader)?,
                expression(&binary.right, reader)?
            ]);
            if matches!(op, "+" | "-" | "*" | "/") {
                Some(observed(expr, op, binary.op.span()))
            } else {
                Some(expr)
            }
        }
        Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Neg(_)) => {
            Some(json!(["negate", expression(&unary.expr, reader)?]))
        }
        Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Not(_)) => {
            Some(json!(["not", expression(&unary.expr, reader)?]))
        }
        Expr::Try(operand)
            if reader == Reader::CanonicalProjection && operand.attrs.is_empty() =>
        {
            // Error propagation over a closed sum operand for the canonical
            // projection: the success payload flows onward and the propagated
            // sum type is checked against the body result at admission. The
            // proof fragment has no try form.
            Some(json!(["try", expression(&operand.expr, reader)?]))
        }
        _ => None,
    }
}

#[cfg(test)]
mod canonical_projection_tests {
    use super::*;
    use llmlang_spg::canonical_ast::{
        project_float_ir, BodyType, Expression, FloatType, ScalarType, Statement,
    };

    fn project(source: &str, parameter_type: FloatType) -> llmlang_spg::Result<llmlang_spg::canonical_ast::ScalarBody> {
        let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
        let ir = block(&syntax, Tail::Function, Reader::CanonicalProjection).expect("fixture lowers to float proof IR");
        let parameters = [("x".to_owned(), BodyType::Float(parameter_type))];
        project_float_ir(&parameters, BodyType::Float(parameter_type), &ir)
    }

    /// Source fixtures lowered by the proof job's own lowering must project
    /// into the canonical AST with spelling-independent identity: guards and
    /// tail if-expressions desugar to statement form and observe sites stay
    /// outside the hash.
    #[test]
    fn float_sources_project_with_desugaring_and_stable_identity() {
        let guarded = "{ let y: F64 = x + 1.5; if y < 2.0 { return 0.5; } y * 4.0 }";
        let body = project(guarded, FloatType::F64).unwrap();
        let guard_hash = body.body_hash().unwrap();
        // Parentheses, an explicit return tail and a renamed local keep the
        // identity; the guard stays a statement-form if with an empty else.
        let renamed = "{ let other: F64 = (x) + 1.5; if other < 2.0 { return 0.5; } return other * 4.0; }";
        assert_eq!(project(renamed, FloatType::F64).unwrap().body_hash().unwrap(), guard_hash);
        match body.statements.as_slice() {
            [llmlang_spg::canonical_ast::Statement::Let { initializer, .. },
             llmlang_spg::canonical_ast::Statement::If { else_branch, then_branch, .. },
             llmlang_spg::canonical_ast::Statement::Return { .. }] => {
                assert!(matches!(
                    initializer,
                    Expression::FloatArithmetic { operator: llmlang_spg::canonical_ast::FloatOperator::Add, .. }
                ));
                assert!(matches!(
                    then_branch.as_slice(),
                    [Statement::Return { value: Expression::FloatLiteral { ty: FloatType::F64, .. } }]
                ));
                assert!(else_branch.is_empty(), "a guard desugars without an else branch");
            }
            other => panic!("unexpected guard body shape: {other:?}"),
        }
        // A tail if-expression with an else-if chain desugars to nested
        // statement-form ifs, one return on every exit.
        let chained = "{ if x < 1.0 { 2.0 } else if x < 2.0 { 3.0 } else { 4.0 } }";
        let chain = project(chained, FloatType::F64).unwrap();
        let chain_ast = serde_json::to_value(
            llmlang_spg::canonical_ast::AstEnvelope { encoding_version: 1, body: chain.clone() },
        ).unwrap();
        assert_eq!(
            llmlang_spg::canonical_ast::decode_body(
                &llmlang_spg::canonical_ast::encode_body(&chain_ast).unwrap(),
            ).unwrap(),
            chain_ast,
            "the desugared body round-trips through the strict codec",
        );
        // Unsuffixed small-format literals infer from their annotation and
        // sibling operands; F80 keeps its word pair.
        let small = "{ let a: F16 = 1.0; a + 2.0 }";
        assert!(project(small, FloatType::F16).is_ok());
        let extended = "{ let z: F80 = 1.5f80; z * 2.0f80 }";
        let f80 = project(extended, FloatType::F80).unwrap();
        let extended_hash = f80.body_hash().unwrap();
        // Different formats for the same spelling project differently; an
        // unannotated let of a bare literal has no inferable format.
        assert_ne!(project("{ let z = 1.5f64; z * 2.0f64 }", FloatType::F64)
            .unwrap().body_hash().unwrap(), extended_hash);
        assert!(project("{ let z = 1.5; z * 2.0 }", FloatType::F64).is_err());
        // A guard whose taken branch is the whole body cannot lower: the
        // proof fragment requires the remaining path to reach the tail, so
        // every projected body exits on all paths.
        let fall_through: syn::Block =
            syn::parse_str("{ if x < 1.0 { return 0.5; } }").unwrap();
        assert!(block(&fall_through, Tail::Function, Reader::CanonicalProjection).is_none());
        // Calls are later increments and fail closed here; casts and bit
        // reinterpretation project (see the conversion fixture below), and a
        // cast result that disagrees with the body result still fails closed.
        assert!(project("{ other(x) * 2.0 }", FloatType::F64).is_err());
        assert!(project("{ (x as F32) * 2.0 }", FloatType::F64).is_err());
        // Mixed formats fail closed.
        let mixed = project("{ let y: F64 = x + 1.5; y }", FloatType::F32);
        assert!(mixed.is_err());
    }

    /// Conversion and bit-reinterpretation sources lower through the proof
    /// job's own lowering and project into the typed nodes: casts, bitcast
    /// pairs, the canonical F80 words, the word-only U128 with word casts,
    /// and the minimal integer-option forms.
    #[test]
    fn float_conversion_sources_project_through_the_proof_lowering() {
        let project = |source: &str, parameters: &[(String, BodyType)], result: BodyType| {
            let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
            let ir = block(&syntax, Tail::Function, Reader::CanonicalProjection).expect("fixture lowers to float proof IR");
            project_float_ir(parameters, result, &ir)
        };
        let float = |name: &str, ty: FloatType| (name.to_owned(), BodyType::Float(ty));
        let scalar = |name: &str, ty: ScalarType| (name.to_owned(), BodyType::Scalar(ty));
        use llmlang_spg::canonical_ast::{AstEnvelope, WordType};

        // A narrowing cast projects into the typed float_cast node with the
        // exact source and target formats.
        let casted = project(
            "{ (x as F32) * 2.0f32 }",
            &[float("x", FloatType::F64)],
            BodyType::Float(FloatType::F32),
        ).unwrap();
        match casted.statements.as_slice() {
            [Statement::Return { value: Expression::FloatArithmetic { left, .. } }] => {
                assert!(matches!(
                    **left,
                    Expression::FloatCast {
                        source: FloatType::F64,
                        target: FloatType::F32,
                        ..
                    }
                ));
            }
            other => panic!("expected a cast return: {other:?}"),
        }
        // Bit reinterpretation keeps the exact word pairs per format.
        let to_bits = project(
            "{ bitcast::<F64, U64>(x) }",
            &[float("x", FloatType::F64)],
            BodyType::Scalar(ScalarType::U64),
        ).unwrap();
        assert!(matches!(
            to_bits.statements.as_slice(),
            [Statement::Return { value: Expression::FloatToBits { ty: FloatType::F64, .. } }]
        ));
        let from_bits = project(
            "{ bitcast::<U64, F64>(w) }",
            &[scalar("w", ScalarType::U64)],
            BodyType::Float(FloatType::F64),
        ).unwrap();
        assert!(matches!(
            from_bits.statements.as_slice(),
            [Statement::Return { value: Expression::FloatFromBits { ty: FloatType::F64, .. } }]
        ));
        // F80 has no single word: its two canonical words are separate
        // operations, and the assembled value round-trips through the codec.
        let rebuilt = project(
            "{ f80::from_words(f80::sign_exponent(z), f80::significand(z)) }",
            &[float("z", FloatType::F80)],
            BodyType::Float(FloatType::F80),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: rebuilt }).unwrap();
        assert_eq!(
            ast["body"]["statements"][0]["value"],
            serde_json::json!({"kind": "f80_from_words",
                "sign_exponent": {"kind": "f80_sign_exponent",
                    "operand": {"id": 0, "kind": "binding"}},
                "significand": {"kind": "f80_significand",
                    "operand": {"id": 0, "kind": "binding"}}})
        );
        assert_eq!(
            llmlang_spg::canonical_ast::decode_body(
                &llmlang_spg::canonical_ast::encode_body(&ast).unwrap(),
            ).unwrap(),
            ast,
            "the word body round-trips through the strict codec",
        );
        // The word-only U128 literal narrows through a word cast; other
        // uses (word shifts) are later increments and fail closed.
        let narrowed = project(
            "{ let w: U128 = 5u128; w as U64 }",
            &[],
            BodyType::Scalar(ScalarType::U64),
        ).unwrap();
        match narrowed.statements.as_slice() {
            [Statement::Let { initializer: Expression::U128 { value }, .. },
             Statement::Return { value: Expression::WordCast {
                 source: WordType::U128, target: WordType::U64, .. } }] => {
                assert_eq!(value, "5");
            }
            other => panic!("expected a word cast body: {other:?}"),
        }
        let shift = project(
            "{ let w: U128 = 1u128; w << 1u128 }",
            &[],
            BodyType::Scalar(ScalarType::U64),
        );
        assert!(shift.is_err(), "word shifts are a later increment");
        // The minimal option forms project with their payloads; None infers
        // its payload from the body result and fails closed without one.
        // Non-U128 integer literals stay outside the fragment, so the Some
        // operand arrives through a word cast.
        let option = |payload| BodyType::Option(Box::new(BodyType::Scalar(payload)));
        let some = project(
            "{ let w: U128 = 5u128; let n: U64 = w as U64; Some(n) }",
            &[],
            option(ScalarType::U64),
        ).unwrap();
        assert!(matches!(
            some.statements.as_slice(),
            [Statement::Let { .. }, Statement::Let { .. },
             Statement::Return { value: Expression::SomeInteger { payload: ScalarType::U64, .. } }]
        ));
        let none = project("{ None }", &[], option(ScalarType::U64)).unwrap();
        assert!(matches!(
            none.statements.as_slice(),
            [Statement::Return { value: Expression::OptionNone { payload: ScalarType::U64 } }]
        ));
        assert!(project("{ None }", &[], BodyType::Float(FloatType::F64)).is_err());
        // A float body cannot compare the option forms: the tag is observed
        // only through the contract.
        assert!(project(
            "{ Some(5u64) == None }",
            &[],
            BodyType::Scalar(ScalarType::Bool),
        ).is_err());
    }

    /// Call, primitive, discard, integer and word-bit sources lower through
    /// the proof job's own lowering and project into the new nodes: the
    /// catalog-resolved direct call, the libm F80 conversion projections with
    /// their required explicit truncation arguments, the registered primitive
    /// reference, the observable discard, and the word bit operations.
    #[test]
    fn float_call_primitive_and_word_sources_project_through_the_proof_lowering() {
        use llmlang_spg::canonical_ast::{
            project_float_ir_with_calls, AstEnvelope, Expression, FloatCallCatalog,
            FloatCallSignature,
        };
        let lower = |source: &str| {
            let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
            block(&syntax, Tail::Function, Reader::CanonicalProjection).expect("fixture lowers to float proof IR")
        };
        let float = |name: &str, ty: FloatType| (name.to_owned(), BodyType::Float(ty));
        let scalar = |name: &str, ty: ScalarType| (name.to_owned(), BodyType::Scalar(ty));

        // An exact direct call resolves through the authorized catalog; the
        // same source with an unresolved pin fails closed.
        let implementation = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let mut calls = FloatCallCatalog::new();
        calls.insert(
            (implementation.clone(), contract.clone()),
            FloatCallSignature {
                parameters: vec![BodyType::Float(FloatType::F64)],
                result: BodyType::Float(FloatType::F64),
            },
        );
        let parameters = [float("x", FloatType::F64)];
        let called = project_float_ir_with_calls(
            &parameters,
            BodyType::Float(FloatType::F64),
            &lower(&format!(r#"{{ call("{implementation}", "{contract}", x) }}"#)),
            &calls,
        ).unwrap();
        assert!(matches!(
            called.statements.as_slice(),
            [Statement::Return { value: Expression::FloatDirectCall { .. } }]
        ));
        let unresolved = project_float_ir_with_calls(
            &parameters,
            BodyType::Float(FloatType::F64),
            &lower(&format!(r#"{{ call("{implementation}", "{}", x) }}"#, "ef".repeat(32))),
            &calls,
        );
        assert!(unresolved.is_err(), "an unresolved pin must fail closed");

        // The conversion projections consume the required truncation
        // argument; a raw operand fails closed exactly like the admission.
        let f80 = [float("x", FloatType::F80)];
        let proof = project_float_ir_with_calls(
            &f80,
            BodyType::Scalar(ScalarType::I64),
            &lower("{ libm::to_i64_f80(libm::trunc_f80(x)) }"),
            &FloatCallCatalog::new(),
        ).unwrap();
        assert!(matches!(
            proof.statements.as_slice(),
            [Statement::Return { value: Expression::F80ToInteger { .. } }]
        ));
        let checked = project_float_ir_with_calls(
            &f80,
            BodyType::Option(Box::new(BodyType::Scalar(ScalarType::U64))),
            &lower("{ libm::try_to_u64_f80(libm::trunc_f80(x)) }"),
            &FloatCallCatalog::new(),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: checked }).unwrap();
        assert_eq!(ast["body"]["result"], serde_json::json!("Option<U64>"));
        assert_eq!(
            llmlang_spg::canonical_ast::decode_body(
                &llmlang_spg::canonical_ast::encode_body(&ast).unwrap(),
            ).unwrap(),
            ast,
            "the checked conversion body round-trips through the strict codec",
        );
        assert!(project_float_ir_with_calls(
            &f80,
            BodyType::Scalar(ScalarType::I64),
            &lower("{ libm::to_i64_f80(x) }"),
            &FloatCallCatalog::new(),
        ).is_err(), "the ADR-047 explicit truncation is required");

        // The widening projection takes the declared integer operand.
        let widened = project_float_ir_with_calls(
            &[scalar("n", ScalarType::I64)],
            BodyType::Float(FloatType::F80),
            &lower("{ libm::from_i64_f80(n) }"),
            &FloatCallCatalog::new(),
        ).unwrap();
        assert!(matches!(
            widened.statements.as_slice(),
            [Statement::Return { value: Expression::F80FromInteger { .. } }]
        ));

        // The registered primitive call: the exact sha256 reference is the
        // node identity and the platform premise field never enters it.
        let reference = format!("sha256:{}", "11".repeat(32));
        let primitive_ir = serde_json::json!([
            [],
            ["primitive",
                {"outcome": {"kind": "floating_square_root", "parameter": "x"},
                 "contract_hash": reference, "platform_premise": "linux_x86_64_guarded_floating"},
                {"line": 1, "column": 1}],
        ]);
        let primitive = project_float_ir_with_calls(
            &[float("x", FloatType::F64)],
            BodyType::Float(FloatType::F64),
            &primitive_ir,
            &FloatCallCatalog::new(),
        ).unwrap();
        assert!(matches!(
            primitive.statements.as_slice(),
            [Statement::Return { value: Expression::PrimitiveCall { .. } }]
        ));

        // The observable discard, the word bit operations and the word
        // arithmetic reuse the canonical nodes with their exact operands.
        let discarded = project_float_ir_with_calls(
            &parameters,
            BodyType::Float(FloatType::F64),
            &lower(&format!(r#"{{ call("{implementation}", "{contract}", x); 1.0 }}"#)),
            &calls,
        ).unwrap();
        assert!(matches!(
            discarded.statements.as_slice(),
            [Statement::Discard { value: Expression::FloatDirectCall { .. } }, Statement::Return { .. }]
        ));
        let shifted = project_float_ir_with_calls(
            &parameters,
            BodyType::Scalar(ScalarType::U64),
            &lower("{ let s: U64 = bitcast::<F64, U64>(x); s << 3u64 }"),
            &FloatCallCatalog::new(),
        ).unwrap();
        assert!(matches!(
            shifted.statements.as_slice(),
            [Statement::Let { .. },
             Statement::Return { value: Expression::WordShift { count: 3, .. } }]
        ));
        let combined = project_float_ir_with_calls(
            &parameters,
            BodyType::Scalar(ScalarType::U64),
            &lower("{ let s: U64 = bitcast::<F64, U64>(x); (s & 255u64) + 1u64 }"),
            &FloatCallCatalog::new(),
        ).unwrap();
        assert!(matches!(
            combined.statements.as_slice(),
            [Statement::Let { .. },
             Statement::Return { value: Expression::CheckedArithmetic {
                 operator: llmlang_spg::canonical_ast::CheckedArithmetic::Add, ..
             } }]
        ));
    }
}

#[cfg(test)]
mod sum_source_tests {
    use super::*;
    use llmlang_spg::canonical_ast::{
        project_float_ir, AstEnvelope, BodyType, Expression, FloatType, Pattern, ScalarType,
        Statement,
    };
    use std::time::{Duration, Instant};

    fn boolean() -> BodyType {
        BodyType::Scalar(ScalarType::Bool)
    }

    fn option_bool() -> BodyType {
        BodyType::Option(Box::new(boolean()))
    }

    fn result_bool_bool() -> BodyType {
        BodyType::Result(Box::new(boolean()), Box::new(boolean()))
    }

    fn project(
        source: &str,
        parameters: &[(String, BodyType)],
        result: BodyType,
    ) -> llmlang_spg::Result<llmlang_spg::canonical_ast::ScalarBody> {
        let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
        let ir = block(&syntax, Tail::Function, Reader::CanonicalProjection).expect("fixture lowers to float proof IR");
        project_float_ir(parameters, result, &ir)
    }

    /// The tail match and try sources lower through the shared source
    /// lowering for the canonical projection reader and project into the
    /// statement match and try nodes: the monomorphic and_then analog with a
    /// return on every arm, the renamed and parenthesized spelling preserving
    /// identity, and the constructor family disambiguated by the operand's
    /// own type.
    #[test]
    fn sum_sources_project_with_tail_match_and_try() {
        let parameters = [("input".to_owned(), option_bool())];
        // The monomorphic and_then analog: a tail match with a return on
        // every arm.
        let body = project(
            "{ match input { Some(v) => Some(!v), None => None } }",
            &parameters.clone(),
            option_bool(),
        ).unwrap();
        match body.statements.as_slice() {
            [Statement::Match { scrutinee, arms }] => {
                assert!(matches!(scrutinee, Expression::Binding { id: 0 }));
                assert_eq!(arms.len(), 2);
                assert!(matches!(&arms[0].pattern, Pattern::Some { payload }
                    if matches!(**payload, Pattern::Binding { id: 1 })));
                assert!(matches!(&arms[1].pattern, Pattern::None));
                assert!(matches!(arms[0].statements.as_slice(),
                    [Statement::Return { value: Expression::Some { operand } }]
                    if matches!(**operand, Expression::LogicalNot { .. })));
                assert!(matches!(arms[1].statements.as_slice(),
                    [Statement::Return { value: Expression::None { .. } }]));
            }
            other => panic!("expected a tail match body: {other:?}"),
        }
        // Renames and parentheses keep the identity; arm order stays part of
        // it.
        let renamed = project(
            "{ match renamed { Some((w)) => Some((!(w))), None => (None) } }",
            &[("renamed".to_owned(), option_bool())],
            option_bool(),
        ).unwrap();
        assert_eq!(body.body_hash().unwrap(), renamed.body_hash().unwrap());
        let reversed = project(
            "{ match input { None => None, Some(v) => Some(!v) } }",
            &parameters.clone(),
            option_bool(),
        ).unwrap();
        assert_ne!(body.body_hash().unwrap(), reversed.body_hash().unwrap());
        // Try propagation: the projected node carries the operand only and
        // the body keeps the propagated sum result.
        let try_body = project(
            "{ let v = r?; Err(!v) }",
            &[("r".to_owned(), result_bool_bool())],
            result_bool_bool(),
        ).unwrap();
        assert!(matches!(try_body.statements.as_slice(),
            [Statement::Let { initializer: Expression::Try { .. }, .. },
             Statement::Return { value: Expression::Err { .. } }]));
        assert_eq!(try_body.body_hash().unwrap(),
            "06eade616a777be2fe2072a0cae148b11948ed19f709fb7a850fb8a2a10975b0",
            "the source path agrees with the pinned canonical vector");
        // The match source agrees with the pinned canonical vector too.
        let matched = project(
            "{ match r { Err(Some(x)) => 1u64, Err(_) => 0u64, Ok(w) => 2u64 } }",
            &[("r".to_owned(), BodyType::Result(
                Box::new(boolean()),
                Box::new(BodyType::Option(Box::new(BodyType::Scalar(ScalarType::U64))))))],
            BodyType::Scalar(ScalarType::U64),
        ).unwrap();
        assert_eq!(matched.body_hash().unwrap(),
            "b1f506ed27a0f1a4a5b576500f60d95f5caa1204eedde28dc0c285e2a69fe672");
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: matched }).unwrap();
        assert_eq!(
            llmlang_spg::canonical_ast::decode_body(
                &llmlang_spg::canonical_ast::encode_body(&ast).unwrap(),
            ).unwrap(),
            ast,
            "the desugared match body round-trips through the strict codec",
        );
        // The constructor family disambiguates by the operand's own type,
        // exactly like the None name precedent: integer payloads keep the
        // dedicated some_integer node and other payloads construct the
        // general some node.
        let integer_some = project(
            "{ Some(n) }",
            &[("n".to_owned(), BodyType::Scalar(ScalarType::U64))],
            BodyType::Option(Box::new(BodyType::Scalar(ScalarType::U64))),
        ).unwrap();
        assert!(matches!(integer_some.statements.as_slice(),
            [Statement::Return { value: Expression::SomeInteger { .. } }]));
        let bool_some = project(
            "{ Some(flag) }",
            &[("flag".to_owned(), boolean())],
            option_bool(),
        ).unwrap();
        assert!(matches!(bool_some.statements.as_slice(),
            [Statement::Return { value: Expression::Some { .. } }]));
        // The ok and err constructors project against a result context.
        let constructed = project(
            "{ let w = flag; Ok(w) }",
            &[("flag".to_owned(), boolean())],
            result_bool_bool(),
        ).unwrap();
        assert!(matches!(constructed.statements.as_slice(),
            [Statement::Let { .. }, Statement::Return { value: Expression::Ok { .. } }]));
    }

    /// The listed fail-closed source forms report their exact diagnostics
    /// and never lower: match guards, let-else, initializer and non-tail
    /// matches, range, literal and or-patterns, closures, generic payload
    /// arguments and the discard form of `?`. A match over a non-sum
    /// scrutinee lowers structurally and fails closed at admission.
    #[test]
    fn sum_source_fail_closed_forms_report_precise_diagnostics() {
        let rejected = |source: &str, expected: &str| {
            let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
            let message = unsupported_sum_form(&syntax).expect("expected a precise diagnostic");
            assert!(message.contains(expected), "{message}");
            assert!(message.contains("scalar body line"), "{message}");
            assert!(block(&syntax, Tail::Function, Reader::CanonicalProjection).is_none(), "the lowering must fail closed");
        };
        let bool_input = [("input".to_owned(), option_bool())];
        let result_input = [("r".to_owned(), result_bool_bool())];
        // Match guards fail closed in this increment.
        rejected(
            "{ match input { Some(v) if v => Some(v), None => None } }",
            "match guards require a temporary binding scheme",
        );
        // let-else is not admitted.
        rejected(
            "{ let Err(e) = r else { return Err(e); }; Ok(true) }",
            "let-else is not admitted",
        );
        // An initializer match has no temporary binding scheme.
        rejected(
            "{ let x = match input { Some(v) => Some(v), None => None }; x }",
            "a match expression is admitted only as the body tail",
        );
        // A non-tail match statement likewise.
        rejected(
            "{ match input { Some(v) => Some(v), None => None }; Ok(true) }",
            "a match expression is admitted only as the body tail",
        );
        // Range, literal and or-patterns fail closed.
        rejected(
            "{ match r { Err(0..=9) => Ok(true), Err(_) => Ok(false), Ok(_) => Ok(true) } }",
            "range patterns are not admitted",
        );
        rejected(
            "{ match r { Err(true) => Ok(true), Err(_) => Ok(false), Ok(_) => Ok(true) } }",
            "literal patterns are not admitted",
        );
        rejected(
            "{ match input { Some(v) | None => Some(v) } }",
            "or-patterns are not admitted",
        );
        // Closures are not admitted.
        rejected(
            "{ let f = |v| Some(v); f }",
            "closures are not admitted",
        );
        // Generic constructor payload arguments fail closed on patterns and
        // on expressions.
        rejected(
            "{ match input { Some::<Bool>(v) => Some(v), None => None } }",
            "generic constructor payload arguments are not admitted",
        );
        rejected(
            "{ Some::<Bool>(input) }",
            "generic constructor payload arguments are not admitted",
        );
        // The discard form of `?` fails closed.
        rejected(
            "{ r?; Ok(true) }",
            "the discard form of ? is not admitted",
        );
        // A match over a non-sum scrutinee lowers structurally and the
        // admission rejects the scrutinee type.
        let error = project(
            "{ match n { _ => 1u64 } }",
            &[("n".to_owned(), BodyType::Scalar(ScalarType::U64))],
            BodyType::Scalar(ScalarType::U64),
        ).expect_err("a match over a non-sum scrutinee must fail closed");
        assert!(error.to_string().contains("match requires an option or result scrutinee"), "{error}");
        // An initializer `?` still projects; only the discard form fails.
        let propagated = project(
            "{ let v = input?; Some(v) }",
            &bool_input.clone(),
            option_bool(),
        ).unwrap();
        assert!(matches!(propagated.statements.as_slice(),
            [Statement::Let { initializer: Expression::Try { .. }, .. },
             Statement::Return { value: Expression::Some { .. } }]));
        let _ = result_input;
    }

    /// The exact source of the numeric suite fixture
    /// `f80_integer_option_target.checked_u64_source`: the body of
    /// `check_f80_integer_option` with the signature `(value: F80) ->
    /// Option<U64>`.
    const CHECKED_U64_SOURCE: &str = r#"{
    let significand = f80::significand(value);
    if significand == 0u64 { return Some(0u64); }
    let head = f80::sign_exponent(value);
    if head & 0x8000u16 != 0u16 { return None; }
    let exponent = head & 0x7fffu16;
    if exponent < 0x3fffu16 || exponent > 0x403eu16 { return None; }
    let shift = 0x403eu16 - exponent;
    let right_32 = if shift & 32u16 != 0u16 { significand >> 32 } else { significand };
    let right_16 = if shift & 16u16 != 0u16 { right_32 >> 16 } else { right_32 };
    let right_8 = if shift & 8u16 != 0u16 { right_16 >> 8 } else { right_16 };
    let right_4 = if shift & 4u16 != 0u16 { right_8 >> 4 } else { right_8 };
    let right_2 = if shift & 2u16 != 0u16 { right_4 >> 2 } else { right_4 };
    let right_1 = if shift & 1u16 != 0u16 { right_2 >> 1 } else { right_2 };
    let left_32 = if shift & 32u16 != 0u16 { right_1 << 32 } else { right_1 };
    let left_16 = if shift & 16u16 != 0u16 { left_32 << 16 } else { left_32 };
    let left_8 = if shift & 8u16 != 0u16 { left_16 << 8 } else { left_16 };
    let left_4 = if shift & 4u16 != 0u16 { left_8 << 4 } else { left_8 };
    let left_2 = if shift & 2u16 != 0u16 { left_4 << 2 } else { left_4 };
    let left_1 = if shift & 1u16 != 0u16 { left_2 << 1 } else { left_2 };
    if left_1 != significand { return None; }
    Some(right_1)
}"#;

    /// The exact published body of `libm::try_to_i32_f80` in
    /// `draft/packages/libm/functions.json`.
    const TRY_TO_I32_SOURCE: &str = r#"{
    let significand = f80::significand(value);
    if significand == 0u64 { return Some(0i32); }
    let head = f80::sign_exponent(value);
    let negative = head & 0x8000u16 != 0u16;
    let exponent = head & 0x7fffu16;
    if exponent < 0x3fffu16 || exponent > 0x403eu16 { return None; }
    let shift = 0x403eu16 - exponent;
    let magnitude = significand >> shift;
    if (magnitude << shift) != significand { return None; }
    if negative {
        if magnitude > 2147483648u64 { return None; }
        let encoded = (magnitude ^ 0xffffffffffffffffu64) + 1u64;
        return Some((encoded as U32) as I32);
    }
    if magnitude >= 2147483648u64 { return None; }
    Some((magnitude as U32) as I32)
}"#;

    /// Lower one source for one reader.
    fn lower(source: &str, reader: Reader) -> Value {
        let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
        block(&syntax, Tail::Function, reader).expect("fixture lowers to float proof IR")
    }

    /// Expand one lowered body exactly like the proof job does before the
    /// solver runs (`floating_native::Job::verify`): the single `value`
    /// parameter is an F80 input and the body expands on the always-true
    /// path. No solver takes part.
    fn expand(result: &str, body: &Value) -> Result<super::super::floating_terms::Term> {
        use super::super::floating_body::{Body, Environment, PremiseEvidence};
        use super::super::floating_terms::{Formula, Kind};
        let implementation = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let functions = BTreeMap::from([(
            implementation.clone(),
            json!({
                "signature": {"parameters": [{"name": "value", "type": "F80"}], "result": result},
                "body": body,
                "named_calls": {},
                "provided_contract": contract.as_str(),
            }),
        )]);
        let contracts = BTreeMap::from([(contract, json!([]))]);
        let job = json!({"functions": functions, "contracts": contracts});
        let (bodies, public_bodies, refinements) =
            (BTreeMap::new(), BTreeMap::new(), BTreeSet::new());
        let evidence = PremiseEvidence {
            bodies: &bodies,
            public_bodies: &public_bodies,
            refinements: &refinements,
            allow_public_contracts: false,
        };
        let mut formula = Formula::default();
        let mut inputs = Environment::new();
        inputs.insert("value".to_owned(), formula.input(Kind("F80"))?);
        let always = formula.boolean(true);
        Body::new(&job, Instant::now() + Duration::from_secs(60), &evidence).evaluate(
            &mut formula,
            &implementation,
            &inputs,
            always,
        )
    }

    /// The sum constructor and match tags of one lowered body, in source
    /// order.
    fn sum_tags(node: &Value) -> Vec<&str> {
        fn walk<'a>(node: &'a Value, found: &mut Vec<&'a str>) {
            match node {
                Value::Array(items) => {
                    for (index, child) in items.iter().enumerate() {
                        // A leading string is the node tag, never a nested
                        // node; the statement list of a block pair is.
                        match (index, child.as_str()) {
                            (0, Some(tag @ ("some_integer" | "some" | "ok" | "err" | "try" | "match"))) => {
                                found.push(tag);
                            }
                            (0, Some(_)) => {}
                            _ => walk(child, found),
                        }
                    }
                }
                Value::Object(fields) => fields.values().for_each(|child| walk(child, found)),
                _ => {}
            }
        }
        let mut found = Vec::new();
        walk(node, &mut found);
        found
    }

    /// The proof fragment keeps the historical integer-option forms. This is
    /// the regression from Required CI run 48800085691 (`llmlang-server /
    /// verification (numeric)`): the general `some` spelling introduced for
    /// the canonical projection reached the proof expander, which rejected
    /// the checked F80-to-integer bodies outside the fragment. Both fixture
    /// bodies lower to `some_integer` and to the `None` name form, the proof
    /// expander accepts them, and the general sum forms do not lower.
    #[test]
    fn proof_fragment_keeps_the_historical_integer_option_forms() {
        let checked = lower(CHECKED_U64_SOURCE, Reader::ProofFragment);
        assert_eq!(sum_tags(&checked), ["some_integer", "some_integer"]);
        let published = lower(TRY_TO_I32_SOURCE, Reader::ProofFragment);
        assert_eq!(sum_tags(&published), ["some_integer", "some_integer", "some_integer"]);
        // The suite fixture keeps the exact historical IR at its option
        // sites: the guarded `Some(0u64)`, the guarded `None` and the
        // `Some(right_1)` tail.
        let [statements, tail] = checked.as_array().map(Vec::as_slice).expect("a lowered block")
        else {
            panic!("expected a lowered block: {checked}")
        };
        assert_eq!(statements[1][2][1], json!(["some_integer", ["integer", "U64", "0"]]));
        assert_eq!(statements[3][2][1], json!(["name", "None"]));
        assert_eq!(tail, &json!(["some_integer", ["name", "right_1"]]));
        assert!(sum_tags(&lower("{ None }", Reader::ProofFragment)).is_empty());
        // The proof expander reads both bodies, as it did before the
        // canonical sum increment.
        let error = expand("Option<U64>", &checked).err();
        assert!(error.is_none(), "{error:?}");
        let error = expand("Option<I32>", &published).err();
        assert!(error.is_none(), "{error:?}");
        // The general sum forms do not reach the proof fragment: `?` and a
        // tail match do not lower, and `Ok`/`Err` keep their historical
        // named-call form.
        for source in [
            "{ match input { Some(v) => Some(!v), None => None } }",
            "{ let v = r?; Err(!v) }",
        ] {
            let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
            assert!(
                block(&syntax, Tail::Function, Reader::ProofFragment).is_none(),
                "{source}"
            );
        }
        for name in ["Ok", "Err"] {
            let lowered = lower(&format!("{{ {name}(flag) }}"), Reader::ProofFragment);
            let [tag, callee, arguments, _site] =
                lowered[1].as_array().map(Vec::as_slice).expect("a call")
            else {
                panic!("expected a named call: {lowered}")
            };
            assert_eq!(tag, &json!("call"));
            assert_eq!(callee, &json!(name));
            assert_eq!(arguments, &json!([["name", "flag"]]));
        }
    }

    /// The `Some` constructor follows the reader. The proof fragment lowers
    /// every `Some` to the historical `some_integer` form and rejects a
    /// non-integer payload there. The canonical projection reads the general
    /// `some` spelling and maps it by the operand's own type: `SomeInteger`
    /// for a fixed-width integer payload, with the identity of the historical
    /// form, and `Some` for any other payload.
    #[test]
    fn some_constructor_follows_the_reader() {
        // The proof fragment: Some(integer) lowers to some_integer.
        assert_eq!(
            lower("{ Some(0u64) }", Reader::ProofFragment),
            json!([[], ["some_integer", ["integer", "U64", "0"]]]),
        );
        // A float payload stays outside the proof fragment exactly as before:
        // the expander rejects it at the integer-option constructor.
        let error = expand("Option<U64>", &lower("{ Some(1.5f64) }", Reader::ProofFragment))
            .err()
            .expect("a float payload stays outside the proof fragment");
        assert!(
            error.message.contains("floating proofs support options of fixed-width integers"),
            "{error:?}"
        );
        // The canonical projection: Some(float) lowers to the general form.
        assert_eq!(
            lower("{ Some(1.5f64) }", Reader::CanonicalProjection),
            json!([[], ["some", ["float", "F64", "1.5"]]]),
        );
        let project = |source: &str, payload: BodyType| {
            let result = BodyType::Option(Box::new(payload));
            project_float_ir(&[], result, &lower(source, Reader::CanonicalProjection)).unwrap()
        };
        let float_some = project("{ Some(1.5f64) }", BodyType::Float(FloatType::F64));
        assert!(matches!(float_some.statements.as_slice(),
            [Statement::Return { value: Expression::Some { operand } }]
            if matches!(&**operand, Expression::FloatLiteral { ty: FloatType::F64, .. })));
        let integer_some = project("{ Some(0u64) }", BodyType::Scalar(ScalarType::U64));
        assert!(matches!(integer_some.statements.as_slice(),
            [Statement::Return { value: Expression::SomeInteger { payload: ScalarType::U64, .. } }]));
        // The projection still reads the historical form, and both spellings
        // of one integer payload keep one identity.
        let historical = project_float_ir(
            &[],
            BodyType::Option(Box::new(BodyType::Scalar(ScalarType::U64))),
            &json!([[], ["some_integer", ["integer", "U64", "0"]]]),
        )
        .unwrap();
        assert_eq!(historical.body_hash().unwrap(), integer_some.body_hash().unwrap());
    }

    /// The canonical match and try semantics agree with an independent
    /// evaluation of the same sum programs. The scalar replay engine has no
    /// sum surface, so the existing-replay leg of the branch fixture is
    /// replaced by the Rust-native reference implementation of the same
    /// authored program.
    #[test]
    fn canonical_sum_match_and_try_agree_with_reference_semantics() {
        #[derive(Debug, Clone, PartialEq)]
        enum Datum {
            Bool(bool),
            OptionValue(Option<bool>),
            // The body-result shape Result<Bool, Bool>...
            ResultValue(std::result::Result<bool, bool>),
            // ...and the nested fixture's Result<Bool, Option<Bool>>
            // scrutinee, whose err payload stays an option datum.
            NestedResultValue(std::result::Result<bool, Option<bool>>),
        }

        type Bindings = BTreeMap<u32, Datum>;

        fn match_pattern(
            pattern: &Pattern,
            datum: &Datum,
            bindings: &mut Bindings,
        ) -> bool {
            match (pattern, datum) {
                (Pattern::Wildcard, _) => true,
                (Pattern::Binding { id }, value) => {
                    bindings.insert(*id, value.clone());
                    true
                }
                (Pattern::None, Datum::OptionValue(None)) => true,
                (Pattern::Some { payload }, Datum::OptionValue(Some(value))) => {
                    match_pattern(payload, &Datum::Bool(*value), bindings)
                }
                (Pattern::Ok { payload }, Datum::ResultValue(Ok(value)))
                | (Pattern::Ok { payload }, Datum::NestedResultValue(Ok(value))) => {
                    match_pattern(payload, &Datum::Bool(*value), bindings)
                }
                (Pattern::Err { payload }, Datum::ResultValue(Err(value))) => {
                    match_pattern(payload, &Datum::Bool(*value), bindings)
                }
                (Pattern::Err { payload }, Datum::NestedResultValue(Err(value))) => {
                    match_pattern(payload, &Datum::OptionValue(*value), bindings)
                }
                _ => false,
            }
        }

        enum Flow {
            Continue(Datum),
            // The body result value produced by a propagation or return.
            Exit(Datum),
        }

        fn expression(expr: &Expression, bindings: &Bindings) -> Flow {
            match expr {
                Expression::Bool { value } => Flow::Continue(Datum::Bool(*value)),
                Expression::Binding { id } => {
                    Flow::Continue(bindings[id].clone())
                }
                Expression::LogicalNot { operand } => match expression(operand, bindings) {
                    Flow::Continue(Datum::Bool(value)) => Flow::Continue(Datum::Bool(!value)),
                    _ => panic!("fixture expressions are total"),
                },
                Expression::Some { operand } => match expression(operand, bindings) {
                    Flow::Continue(Datum::Bool(value)) => {
                        Flow::Continue(Datum::OptionValue(Some(value)))
                    }
                    _ => panic!("fixture expressions are total"),
                },
                Expression::None { .. } => Flow::Continue(Datum::OptionValue(None)),
                Expression::Ok { operand } => match expression(operand, bindings) {
                    Flow::Continue(Datum::Bool(value)) => {
                        Flow::Continue(Datum::ResultValue(Ok(value)))
                    }
                    _ => panic!("fixture expressions are total"),
                },
                Expression::Err { operand } => match expression(operand, bindings) {
                    Flow::Continue(Datum::Bool(value)) => {
                        Flow::Continue(Datum::ResultValue(Err(value)))
                    }
                    _ => panic!("fixture expressions are total"),
                },
                Expression::Try { operand } => match expression(operand, bindings) {
                    Flow::Continue(Datum::OptionValue(Some(value))) => {
                        Flow::Continue(Datum::Bool(value))
                    }
                    Flow::Continue(Datum::OptionValue(None)) => {
                        Flow::Exit(Datum::OptionValue(None))
                    }
                    Flow::Continue(Datum::ResultValue(Ok(value))) => {
                        Flow::Continue(Datum::Bool(value))
                    }
                    Flow::Continue(Datum::ResultValue(Err(value))) => {
                        Flow::Exit(Datum::ResultValue(Err(value)))
                    }
                    Flow::Continue(Datum::NestedResultValue(Ok(value))) => {
                        Flow::Continue(Datum::Bool(value))
                    }
                    Flow::Continue(Datum::NestedResultValue(Err(value))) => {
                        Flow::Exit(Datum::NestedResultValue(Err(value)))
                    }
                    _ => panic!("fixture expressions are total"),
                },
                other => panic!("expression outside the sum fixture: {other:?}"),
            }
        }

        fn evaluate(statements: &[Statement], bindings: &Bindings) -> Option<Datum> {
            let mut bindings = bindings.clone();
            for statement in statements {
                let flow = match statement {
                    Statement::Let { id, initializer, .. } => match expression(initializer, &bindings) {
                        Flow::Continue(value) => {
                            bindings.insert(*id, value);
                            None
                        }
                        Flow::Exit(value) => Some(value),
                    },
                    Statement::Return { value } => match expression(value, &bindings) {
                        Flow::Continue(value) => Some(value),
                        Flow::Exit(value) => Some(value),
                    },
                    Statement::Block { statements } => evaluate(statements, &bindings),
                    Statement::Match { scrutinee, arms } => {
                        let scrutinee = match expression(scrutinee, &bindings) {
                            Flow::Continue(value) => value,
                            Flow::Exit(value) => return Some(value),
                        };
                        let mut result = None;
                        for arm in arms {
                            let mut arm_bindings = bindings.clone();
                            if match_pattern(&arm.pattern, &scrutinee, &mut arm_bindings) {
                                result = evaluate(&arm.statements, &arm_bindings);
                                break;
                            }
                        }
                        result
                    }
                    other => panic!("statement outside the sum fixture: {other:?}"),
                };
                if flow.is_some() {
                    return flow;
                }
            }
            None
        }

        // The monomorphic and_then analog: a tail match over Option<Bool>.
        let and_then = project(
            "{ match input { Some(v) => Some(!v), None => None } }",
            &[("input".to_owned(), option_bool())],
            option_bool(),
        ).unwrap();
        let reference_and_then = |input: Option<bool>| match input {
            Some(value) => Some(!value),
            None => None,
        };
        for input in [None, Some(true), Some(false)] {
            let bindings = BTreeMap::from([(0u32, Datum::OptionValue(input))]);
            let expected = Some(Datum::OptionValue(reference_and_then(input)));
            assert_eq!(evaluate(&and_then.statements, &bindings), expected, "{input:?}");
        }
        // The try body: `let v = r?; err(!v)` propagates Err and maps Ok.
        let try_body = project(
            "{ let v = r?; Err(!v) }",
            &[("r".to_owned(), result_bool_bool())],
            result_bool_bool(),
        ).unwrap();
        let reference_try = |input: std::result::Result<bool, bool>| match input {
            Err(value) => Err(value),
            Ok(value) => Err(!value),
        };
        for input in [Ok(true), Ok(false), Err(true), Err(false)] {
            let bindings = BTreeMap::from([(0u32, Datum::ResultValue(input))]);
            let expected = Some(Datum::ResultValue(reference_try(input)));
            assert_eq!(evaluate(&try_body.statements, &bindings), expected, "{input:?}");
        }
        // The nested match body: Err(Some(x)), Err(_) and Ok(w) arms.
        let nested = project(
            "{ match r { Err(Some(x)) => Ok(!x), Err(_) => Err(false), Ok(w) => Ok(w) } }",
            &[("r".to_owned(), BodyType::Result(
                Box::new(boolean()),
                Box::new(option_bool()))),
            ],
            result_bool_bool(),
        ).unwrap();
        let reference_nested = |input: std::result::Result<bool, Option<bool>>| match input {
            Ok(value) => Ok(value),
            Err(None) => Err(false),
            Err(Some(value)) => Ok(!value),
        };
        for err_payload in [None, Some(true), Some(false)] {
            for ok_payload in [true, false] {
                let input = if err_payload.is_some() { Err(err_payload) } else { Ok(ok_payload) };
                let bindings = BTreeMap::from([
                    (0u32, Datum::NestedResultValue(input)),
                ]);
                let expected = Some(Datum::ResultValue(reference_nested(input)));
                assert_eq!(evaluate(&nested.statements, &bindings), expected, "{input:?}");
            }
        }
    }
}
