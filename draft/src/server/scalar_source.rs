//! The braced source dialect for the executable scalar semantics.

use super::{validation, Package, Result};
use llmlang_spg::canonical_ast::PackageCall;
use llmlang_spg::named_function_text::checked_integer::try_arithmetic_operand;
use llmlang_spg::unified_imports::{slot_prefixes_interface, ImportType};
use proc_macro2::Span;
use serde_json::{json, Value};
use std::{borrow::Cow, collections::{BTreeMap, BTreeSet}};
use syn::{
    spanned::Spanned, visit_mut::{self, VisitMut}, BinOp, Block, Expr, ExprCall, ExprIf, Lit, LitInt,
    Pat, Stmt, UnOp,
};

fn diagnostic(span: Span, message: impl std::fmt::Display) -> super::ServerError {
    let start = span.start();
    validation(format!(
        "scalar body line {}, column {}: {message}",
        start.line,
        start.column + 1
    ))
}

fn total_body(block: &Block) -> Option<&Block> {
    let [Stmt::Expr(Expr::Call(call), None)] = block.stmts.as_slice() else {
        return None;
    };
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    if !call.attrs.is_empty() || !path.attrs.is_empty() || path.qself.is_some()
        || !path.path.is_ident("total_scalar") || call.args.len() != 1
    {
        return None;
    }
    let Expr::Block(inner) = call.args.first()? else {
        return None;
    };
    if inner.attrs.is_empty() && inner.label.is_none() {
        Some(&inner.block)
    } else {
        None
    }
}

pub(super) fn is_total_source(package: &Package, row: &Value) -> bool {
    package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        && row["canonical_body"].as_str().is_some_and(|source| {
            source.contains("total_scalar")
                && syn::parse_str::<Block>(source).ok().is_some_and(|block| total_body(&block).is_some())
        })
}

pub(super) fn lower(source: &str, language_version: &str) -> Result<Value> {
    lower_source(source, language_version, SourceContext::default(), &[])
}

#[cfg(test)]
pub(super) fn lower_unified(source: &str, language_version: &str) -> Result<Value> {
    lower_source(source, language_version, SourceContext { ordinary_control: false, active_size: true, calls: None }, &[])
}

// Parentheses are transparent only when they have no attributes.
fn ungroup(mut value: &Expr) -> &Expr {
    while let Expr::Paren(group) = value {
        if !group.attrs.is_empty() { break; }
        value = &group.expr;
    }
    value
}

// A statement that exits its block has no value for a continuation.
// Preserve the operand, label and enclosing loop. An ordinary expression
// tail, including the right operand of a short circuit, stays untouched.
pub(super) fn normalize_exits(block: &mut Block) -> Result<()> {
    struct Exits(Option<Span>);
    impl VisitMut for Exits {
        fn visit_stmt_mut(&mut self, stmt: &mut Stmt) {
            if let Stmt::Expr(value, semi) = stmt {
                let attrs = match ungroup(value) {
                    Expr::Return(exit) => &exit.attrs,
                    Expr::Break(exit) => &exit.attrs,
                    Expr::Continue(exit) => &exit.attrs,
                    _ => return visit_mut::visit_stmt_mut(self, stmt),
                };
                if let Some(attr) = attrs.first() {
                    self.0 = Some(attr.span());
                    return;
                }
                while let Expr::Paren(group) = value {
                    *value = std::mem::replace(&mut *group.expr, Expr::PLACEHOLDER);
                }
                semi.get_or_insert_default();
            }
            visit_mut::visit_stmt_mut(self, stmt);
        }
    }
    let mut exits = Exits(None);
    exits.visit_block_mut(block);
    if let Some(span) = exits.0 {
        return Err(diagnostic(span, "attributes on control flow exits are unsupported"));
    }
    Ok(())
}

fn result_if(value: &Expr) -> Option<&ExprIf> {
    match ungroup(value) {
        Expr::If(branch) if branch.attrs.is_empty() => Some(branch),
        _ => None,
    }
}

// Follow only branches in return position. A value used by an
// initializer, argument or operand still needs a real join. Check both
// arms even if the first already contains a statement prefix.
fn scoped_result(branch: &mut ExprIf) -> Result<bool> {
    fn arm(block: &mut Block) -> Result<bool> {
        // A return already exits the function. Keep that statement intact
        // and let the ordinary statement checker validate its operand.
        if matches!(block.stmts.last(), Some(Stmt::Expr(Expr::Return(_), Some(_)))) {
            return Ok(true);
        }
        let Some((Stmt::Expr(value, None), prefix)) = block.stmts.split_last_mut() else {
            return Err(diagnostic(block.span(), "expected a scalar result expression"));
        };
        // Expose grouped tails to return_scalar_tail too. Otherwise a
        // grouped inner choice would introduce an extra temporary.
        if matches!(value, Expr::Paren(_)) {
            if let Some(inner) = result_if(value) {
                *value = Expr::If(inner.clone());
            }
        }
        let nested = match value {
            Expr::If(inner) => scoped_result(inner)?,
            _ => false,
        };
        Ok(nested || !prefix.is_empty())
    }

    let yes = arm(&mut branch.then_branch)?;
    let no = match branch.else_branch.as_mut().map(|(_, expr)| expr.as_mut()) {
        Some(Expr::Block(other)) if other.attrs.is_empty() && other.label.is_none() =>
            arm(&mut other.block)?,
        Some(Expr::If(inner)) => scoped_result(inner)?,
        _ => return Err(diagnostic(branch.span(), "expected a scalar else block")),
    };
    Ok(yes || no)
}

// A block used directly as a return value has no continuation other
// than the function exit. Normalize its guarded exits to ordinary scalar
// statements before type checking. Never rewrite a break in a loop, an
// initializer, or a block with a different target.
fn terminal_guards(block: &mut Block, ordinary_control: bool) -> Result<()> {
    let Some(Stmt::Expr(Expr::Return(exit), Some(_))) = block.stmts.last() else {
        return Ok(());
    };
    if !exit.attrs.is_empty() {
        return Ok(());
    }
    let Some(value) = exit.expr.as_deref() else {
        return Ok(());
    };
    // Grouping a result must not turn a terminal branch into a value
    // join or hide the label of a guarded exit. Keep attributed groups.
    let value = if ordinary_control { ungroup(value) } else { value };
    // Normalize only the scoped copy. Expression-only choices keep their
    // established projection, including any value-position joins.
    if ordinary_control {
        if let Some(mut guard) = result_if(value).cloned() {
            if guard.else_branch.is_some() && scoped_result(&mut guard)? {
                block.stmts.pop();
                block.stmts.push(Stmt::Expr(Expr::If(guard), None));
                return_scalar_tail(block);
                return Ok(());
            }
        }
    }
    let returned = |expr: &Expr| {
        let mut node = exit.clone();
        node.expr = Some(Box::new(expr.clone()));
        Stmt::Expr(Expr::Return(node), Some(Default::default()))
    };
    let tail = |stmt: &Stmt| match stmt {
        Stmt::Expr(expr, None) => Ok(returned(expr)),
        _ => Err(diagnostic(
            stmt.span(),
            "expected a scalar result expression",
        )),
    };
    match value {
        Expr::Block(result) if result.attrs.is_empty() && result.label.is_some() => {
            let (last, guards) = result
                .block
                .stmts
                .split_last()
                .ok_or_else(|| diagnostic(result.span(), "missing labeled result"))?;
            let target = &result.label.as_ref().unwrap().name;
            let mut branches = Vec::<Stmt>::new();
            for guard in guards {
                let Stmt::Expr(Expr::If(branch), None) = guard else {
                    return Err(diagnostic(guard.span(), "expected a result guard"));
                };
                let [Stmt::Expr(Expr::Break(stop), Some(_))] = branch.then_branch.stmts.as_slice()
                else {
                    return Err(diagnostic(guard.span(), "expected a single labeled break"));
                };
                if branch.else_branch.is_some()
                    || !branch.attrs.is_empty()
                    || !stop.attrs.is_empty()
                    || stop.label.as_ref() != Some(target)
                {
                    return Err(diagnostic(
                        guard.span(),
                        "expected a break to the enclosing result label",
                    ));
                }
                let value = stop
                    .expr
                    .as_deref()
                    .ok_or_else(|| diagnostic(stop.span(), "missing labeled result value"))?;
                let mut guard = branch.clone();
                guard.then_branch.stmts = vec![returned(value)];
                branches.push(Stmt::Expr(Expr::If(guard), None));
            }
            branches.push(tail(last)?);
            block.stmts.pop();
            block.stmts.extend(branches);
            if ordinary_control {
                // Removing the label exposes its tail as a top-level return.
                // Normalize that smaller result exactly as on named replay.
                return terminal_guards(block, ordinary_control);
            }
        }
        Expr::If(branch) if branch.attrs.is_empty() => {
            let Some((_, otherwise)) = &branch.else_branch else {
                return Err(diagnostic(
                    value.span(),
                    "scalar result requires an else block",
                ));
            };
            // A terminal else-if has the same projection as an explicit
            // else { if ... }. Keep the existing outer return split and
            // type the nested choice once, at its original guard depth.
            if !ordinary_control && !matches!(otherwise.as_ref(), Expr::Block(_)) {
                return Err(diagnostic(otherwise.span(), "expected a scalar else block"));
            }
            let (yes, no) = llmlang_spg::named_function_text::scalar_choice(branch)
                .ok_or_else(|| diagnostic(value.span(), "expected one scalar result in each arm"))?;
            let mut guard = branch.clone();
            let mut fallback: syn::ExprBlock = syn::parse_quote!({});
            guard.then_branch.stmts = vec![returned(yes)];
            fallback.block.stmts = vec![returned(no)];
            guard.else_branch = Some((Default::default(), Box::new(Expr::Block(fallback))));
            block.stmts.pop();
            block.stmts.push(Stmt::Expr(Expr::If(guard), None));
        }
        _ => {}
    }
    Ok(())
}

fn lower_source(
    source: &str, language_version: &str, context: SourceContext<'_>, parameters: &[(String, String)],
) -> Result<Value> {
    let mut syntax: Block = syn::parse_str(source).map_err(|error| diagnostic(error.span(), error))?;
    if context.ordinary_control {
        normalize_exits(&mut syntax)?;
    }
    if context.active_size {
        terminal_guards(&mut syntax, context.ordinary_control)?;
    }
    let block = if language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        total_body(&syntax).unwrap_or(&syntax)
    } else {
        &syntax
    };
    if block.stmts.is_empty() {
        return Err(diagnostic(block.span(), "expected a nonempty function body"));
    }
    let widths = parameters.iter().filter(|(_, tag)| rust_integer(tag).is_some()).cloned().collect();
    Ok(json!(scoped_statements(block, context, widths, true)?))
}

/// Experimental canonical projection of the resolved scalar source boundary.
/// This does not replace production package/contract/edition admission.
pub(super) fn project_canonical_source(
    signature: llmlang_spg::FunctionSignature,
    source: &str,
    language_version: &str,
) -> Result<llmlang_spg::canonical_ast::ScalarBody> {
    project_canonical_source_with_references(signature, source, language_version, &[],
        &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new())
}

/// Check scalar projection and inverse text in a closed expression
/// environment without calls, package slots or layout dependencies.
pub(super) fn closed_scalar(
    signature: &llmlang_spg::FunctionSignature, source: &str, edition: &str,
    (arch, os): (&str, &str),
) -> Result<Option<(llmlang_spg::named_function_text::NamedFunctionText, Value)>> {
    if !source.contains("total_scalar") && !source.contains("try_arithmetic") {
        return Ok(None);
    }
    let Ok(syntax) = syn::parse_str::<Block>(source) else { return Ok(None); };
    let total = total_body(&syntax).is_some();
    if !total && try_arithmetic_operand(&syntax).is_none() {
        return Ok(None);
    }
    if edition != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION || llmlang_spg::source_member(arch, os) {
        return Err(validation("closed scalar proof forms require a native callable-effects scope"));
    }
    let projection = project_canonical_source(signature.clone(), source, edition)?;
    let ir = if total { lower(source, edition)? } else { lower_overflow_option(source)? };
    llmlang_spg::named_function_text::NamedFunctionText::from_closed_scalar(signature, &ir, projection)
        .map(Some).map_err(validation)
}

/// Experimental source adapter. The caller must supply authorized requirements
/// and authorized exact record revisions, not the selected provider's current
/// interface, implementation identity or layout spelling.
#[allow(dead_code)]
pub(super) fn project_canonical_source_with_references(
    signature: llmlang_spg::FunctionSignature,
    source: &str,
    language_version: &str,
    imports: &[llmlang_spg::unified_imports::Import],
    calls: &llmlang_spg::canonical_ast::ScalarCallCatalog,
    packages: &llmlang_spg::canonical_ast::ScalarPackageCallCatalog,
    layouts: &llmlang_spg::canonical_ast::ScalarLayoutQueryCatalog,
) -> Result<llmlang_spg::canonical_ast::ScalarBody> {
    use llmlang_spg::canonical_ast::{project_scalar_ir_with_references, ScalarCallableForm, ScalarType};
    let syntax: Block = syn::parse_str(source).map_err(|error| diagnostic(error.span(), error))?;
    let (form, signature, ir) = if language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        && overflow_option_type(&signature, source).is_some()
    {
        (ScalarCallableForm::OverflowOption, project_signature(signature, source).map_err(validation)?,
            lower_overflow_option(source)?)
    } else {
        let form = if language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            && total_body(&syntax).is_some()
        {
            ScalarCallableForm::Total
        } else {
            ScalarCallableForm::Ordinary
        };
        let block = if form == ScalarCallableForm::Total { total_body(&syntax).unwrap() } else { &syntax };
        let references = packages.keys().cloned().collect::<Vec<_>>();
        let context = SourceContext {
            ordinary_control: false, active_size: false, calls: Some(QualifiedCalls { imports, references: &references, legacy_array_length: false }),
        };
        (form, signature.into_scalar().map_err(validation)?, json!(statements_with_calls(block, context)?))
    };
    let scalar_type = |value: &Value| serde_json::from_value::<ScalarType>(value.clone()).map_err(validation);
    let params = signature.typed["params"].as_array().ok_or_else(|| validation("missing scalar parameters"))?
        .iter().map(|param| {
            let name = param[0].as_str().ok_or_else(|| validation("missing scalar parameter name"))?;
            Ok((name.to_owned(), scalar_type(&param[1])?))
        }).collect::<Result<Vec<_>>>()?;
    let result = scalar_type(&signature.typed["result"])?;
    project_scalar_ir_with_references(&params, result, &ir, calls, packages, layouts)
        .and_then(|body| body.with_callable_form(form)).map_err(validation)
}

/// The authorized exact layout-query resolver for a candidate package: every
/// `size_of` query in the lowered scalar IR must resolve against the
/// candidate's own structure rows exactly like the historical
/// `size_type_hash` resolution, with record-revision admission confirmed
/// through the callback. Missing rows, non-C records and unadmitted
/// revisions fail closed at authoring.
#[cfg(test)]
pub(super) fn exact_layout_query_catalog(
    package: &Package,
    ir: &Value,
    admitted_record: impl FnMut(&llmlang_spg::canonical_ast::ExactLayoutQuery) -> llmlang_spg::Result<()>,
) -> Result<llmlang_spg::canonical_ast::ScalarLayoutQueryCatalog> {
    fn records(value: &Value, pins: &mut BTreeSet<String>) {
        match value {
            Value::Array(items) => items.iter().for_each(|item| records(item, pins)),
            Value::Object(fields) => {
                if let Some(record) = fields.get("exact_layout_size").and_then(Value::as_str) {
                    pins.insert(record.to_owned());
                }
                fields.values().for_each(|value| records(value, pins));
            }
            _ => {}
        }
    }
    let mut pins = BTreeSet::new();
    records(ir, &mut pins);
    llmlang_spg::canonical_ast::build_exact_layout_query_catalog(
        &package.tables["structures"],
        &pins.into_iter().collect::<Vec<_>>(),
        admitted_record,
    ).map_err(validation)
}

// A checked-arithmetic Option is projected to the existing success and
// ArithmeticOverflow outcomes for proof. The public signature stays Option.
fn overflow_option_type(signature: &llmlang_spg::FunctionSignature, source: &str) -> Option<String> {
    let kind = signature.typed["result"].as_str()?
        .strip_prefix("Option<")?.strip_suffix('>')?;
    llmlang_spg::scalar_integer_kind(kind)?;
    if !source.contains("try_arithmetic") {
        return None;
    }
    let syntax: Block = syn::parse_str(source).ok()?;
    try_arithmetic_operand(&syntax)?;
    Some(kind.into())
}

fn project_signature(
    mut signature: llmlang_spg::FunctionSignature,
    source: &str,
) -> llmlang_spg::Result<llmlang_spg::FunctionSignature> {
    if let Some(kind) = overflow_option_type(&signature, source) {
        signature.typed["result"] = json!(kind);
    }
    signature.into_scalar()
}

pub(super) fn is_overflow_option(package: &Package, row: &Value) -> bool {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return false;
    }
    if super::unified_source::is_unified_row(package, row) {
        return row["canonical_body"]["body"]["callable_form"] == "overflow_option";
    }
    package.function_signature(row).ok().is_some_and(|signature| {
        row["canonical_body"].as_str()
            .is_some_and(|source| overflow_option_type(&signature, source).is_some())
    })
}

pub(super) fn scalar_body_signature(
    mut signature: llmlang_spg::FunctionSignature,
) -> llmlang_spg::Result<llmlang_spg::FunctionSignature> {
    // Match ordinary_scalar::body_signature and native::lower_body. Only
    // the result of the entry *body* is I32. The interface, exact pins and
    // executable exit conversion retain the authored ExitStatus identity.
    if signature.typed["result"] == "ExitStatus" && signature.typed["parameters"] == json!([]) {
        signature.typed["result"] = json!("I32");
    }
    signature.into_unified_scalar()
}

pub(super) fn proof_signature(
    package: &Package, row: &Value,
) -> llmlang_spg::Result<llmlang_spg::FunctionSignature> {
    if super::unified_simd::source(row).is_some() {
        return Err(llmlang_spg::Error::Invalid("register operations use native SIMD boundaries".into()));
    }
    if super::hosted::covers(row) {
        return Err(llmlang_spg::Error::Invalid("hosted execution has a separate proof boundary".into()));
    }
    if super::errno_adapter::covers(row) {
        return Err(llmlang_spg::Error::Invalid("errno access requires conditional storage and syscall verification".into()));
    }
    if super::startup_frame::ordinary_output::covers(row) || super::startup_frame::project_helper::covers(row) || super::startup_frame::ordinary_launcher::covers(row) {
        return Err(llmlang_spg::Error::Invalid(
            "ordinary compiler projection uses checked linked resource verification".into(),
        ));
    }
    if llmlang_spg::canonical_ast::dependent_call::scoped_abi_reference(&row["canonical_body"]).is_some() {
        return Err(llmlang_spg::Error::Invalid("scoped ABI calls use the reviewed native boundary".into()));
    }
    let signature = package.function_signature(row)?;
    if super::unified_source::is_unified_row(package, row)
        && matches!(super::unified_source::primitive_name(row), Ok(None))
    {
        if is_overflow_option(package, row) {
            return signature.arithmetic_option_payload()?.into_scalar();
        }
        if row["canonical_body"]["body"]["callable_kind"] == "async" {
            return super::unified_computation::result_signature(signature);
        }
        if signature.callable_kind() == llmlang_spg::CallableKind::Suspending {
            use llmlang_spg::canonical_ast::AstEnvelope;
            // The graph checks exact prototypes. Project only this no-checkpoint,
            // Copy-only tail for ordinary scalar VCs. The scheduling gate still
            // checks the original callable identity and selected implementation.
            let tail: AstEnvelope = serde_json::from_value(row["canonical_body"].clone())?;
            tail.validate()?;
            let declared = package.tables["contract_rules"].values().any(|rule|
                rule["kind"] == "scheduling_effects" && rule["contract_hash"] == row["provided_contract_hash"]);
            if !declared || signature.is_movable_fiber() || !tail.scalar_package_tail() {
                return Err(llmlang_spg::Error::Invalid("missing bounded stackful package tail".into()));
            }
            let mut signature = signature;
            signature.typed.as_object_mut().unwrap().remove("callable_kind");
            return signature.into_scalar();
        }
        // The selected entry and its startup are checked separately by
        // check_limits. Preserve the normal body/refinement VCs here.
        if signature.typed["result"] == "ExitStatus"
            && package.tables["contract_rules"].values().any(|rule|
                rule["contract_hash"] == row["provided_contract_hash"] && rule["kind"] == "only_features")
        {
            return scalar_body_signature(signature);
        }
        signature.into_unified_scalar()
    } else if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        project_signature(signature, row["canonical_body"].as_str().unwrap_or_default())
    } else {
        signature.into_scalar()
    }
}

/// Is the callable boundary supported by checked scalar lowering?
pub(super) fn supported_signature(package: &Package, row: &Value) -> bool {
    // Archived scalar SIMD wrappers retain their native identities in the
    // graph. Archive ownership is checked before any functions are combined.
    if package.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION {
        return super::native_region::exact_guarded_result(package, row).is_some()
            && proof_signature(package, row).is_ok();
    }
    if llmlang_spg::is_c_import(row) {
        return false;
    }
    if row["canonical_body"].as_str().is_some_and(|source| {
        super::builtin::uses_source_primitive(source) || super::native::uses_native_operation(source, &package.manifest.language_version)
            || (super::native_record::uses_source(&package.manifest.language_version, source)
                && (!source.contains("size_of") || lower(source, &package.manifest.language_version).is_err()))
    }) {
        return false;
    }
    proof_signature(package, row).is_ok()
}

// Project only the scalar proof body. The authored source and its binding
// identity still pass through the native resolver and package validation.
pub(super) fn portable_interface_body(
    owner: &str, package: &Package, row: &Value, catalogs: &super::native::CallBindings,
) -> Option<Result<Value>> {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || llmlang_spg::target_scope(row).ok()? != ("", "")
        || supported_signature(package, row)
    {
        return None;
    }
    package.function_signature(row).ok()?.into_scalar().ok()?;
    let source = row["canonical_body"].as_str()?;
    if !source.contains("::") {
        return None;
    }
    let calls = super::native::proof_call_names(owner, package, row, catalogs).ok()?;
    let functions = &package.tables["functions"];
    if calls.is_empty() {
        return None;
    }

    struct PinCalls<'a>(&'a BTreeMap<String, (String, String)>);
    impl VisitMut for PinCalls<'_> {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            visit_mut::visit_expr_call_mut(self, call);
            let Expr::Path(path) = call.func.as_ref() else { return };
            if !call.attrs.is_empty() || !path.attrs.is_empty() || path.qself.is_some()
                || path.path.leading_colon.is_some()
                || path.path.segments.iter().any(|segment| !segment.arguments.is_empty())
            {
                return;
            }
            let name = super::native::call_spelling(&path.path);
            if let Some((implementation, required)) = self.0.get(&name) {
                call.func = Box::new(syn::parse_quote!(call));
                call.args.insert(0, syn::parse_quote!(#required));
                call.args.insert(0, syn::parse_quote!(#implementation));
            }
        }
    }

    let mut block = syn::parse_str::<Block>(source).ok()?;
    PinCalls(&calls).visit_block_mut(&mut block);
    return_scalar_tail(&mut block);
    let body = json!(statements(&block).ok()?);
    let mut pinned = std::collections::BTreeSet::new();
    super::obligations::collect_pins(&body, &mut pinned);
    if !pinned.iter().all(|pin| {
        functions.get(&pin.callee_impl_hash).and_then(|callee| package.function_signature(callee).ok())
            .and_then(|signature| signature.into_scalar().ok()).is_some()
    }) {
        // A scalar-shaped caller can still contain genuine floating calls.
        return None;
    }
    let catalog = catalogs.interfaces.get(row["impl_hash"].as_str()?)?;
    for (name, (implementation, required)) in &calls {
        let binding = super::native::interface_call(name, catalog).ok()?;
        if binding.pin.required_contract_hash != *required
            || !llmlang_spg::BUILD_TARGETS.iter().all(|&target| {
                binding.select(target, functions).ok().is_some_and(|(_, selected)| selected == implementation.as_str())
            })
        {
            return Some(Err(super::ServerError::new("UnsupportedProfile",
                "portable scalar call requires the same implementation on every supported target",
            )));
        }
    }
    if !pinned.iter().all(|pin| supported_signature(package, &functions[&pin.callee_impl_hash])) {
        return Some(Err(super::ServerError::new("UnsupportedProfile",
            "portable scalar call requires a provider in the scalar proof fragment",
        )));
    }
    Some(Ok(body))
}

fn return_scalar_tail(block: &mut Block) {
    fn return_if(branch: &mut ExprIf) {
        let Some((_, otherwise)) = &mut branch.else_branch else { return };
        return_scalar_tail(&mut branch.then_branch);
        match otherwise.as_mut() {
            Expr::Block(otherwise) => return_scalar_tail(&mut otherwise.block),
            Expr::If(otherwise) => return_if(otherwise),
            _ => {}
        }
    }

    if let Some(Stmt::Expr(value, semicolon @ None)) = block.stmts.last_mut() {
        if let Expr::If(branch) = value {
            return_if(branch);
        } else {
            *value = syn::parse_quote!(return #value);
            *semicolon = Some(Default::default());
        }
    }
}

/// Historical scalar proof lowering without platform premises. Native
/// source bodies stay intact for the owning snapshot's binding catalog.
pub(super) fn body<'a>(package: &Package, row: &'a Value) -> Result<Cow<'a, Value>> {
    proof_body(package, row).map(|(body, _)| body)
}

/// Source rows use historical lowering for obligation derivation too.
/// Unified callers derive their references directly from stored AST nodes.
pub(super) use body as obligation_body;

/// Proof lowering of a function body together with its platform premises.
pub(super) fn proof_body<'a>(package: &Package, row: &'a Value) -> Result<(Cow<'a, Value>, Vec<Value>)> {
    let mut platform_premises = Vec::new();
    let source = &row["canonical_body"];
    if supported_signature(package, row) {
        if let Some(projected) = super::native_region::exact_guarded_result(package, row) {
            return lower(&projected, &package.manifest.language_version).map(|body| (Cow::Owned(body), platform_premises));
        }
        let text = source
            .as_str()
            .ok_or_else(|| validation("expected function source"))?;
        if is_overflow_option(package, row) {
            return lower_overflow_option(text).map(|body| (Cow::Owned(body), platform_premises));
        }
        let mut body = lower(text, &package.manifest.language_version)?;
        if super::native_record::uses_source(&package.manifest.language_version, text) {
            let mut combined = package.clone();
            combined.manifest.dependencies.clear();
            let graph = llmlang_spg::Graph::from_package(&combined).map_err(validation)?;
            resolve_layout_sizes(&mut body, package, &graph, &mut platform_premises)?;
        }
        return Ok((Cow::Owned(body), platform_premises));
    }
    Ok((Cow::Borrowed(source), platform_premises))
}

fn resolve_layout_sizes(
    body: &mut Value, package: &Package, graph: &llmlang_spg::Graph, premises: &mut Vec<Value>,
) -> Result<()> {
    if let Some(record) = body.get("exact_layout_size").and_then(Value::as_str) {
        let kind = super::native_record::size_type_hash(package, record)?;
        let layout = graph.c_structure_layout(kind)
            .ok_or_else(|| validation("missing target layout for size_of"))?;
        premises.push(json!({"abi": llmlang_spg::LINUX_X86_64_C_ABI, "version": 1,
            "type_hash": kind, "size": layout.size}));
        *body = json!(["u64", layout.size]);
    } else {
        match body {
            Value::Array(values) => {
                for value in values {
                    resolve_layout_sizes(value, package, graph, premises)?;
                }
            }
            Value::Object(values) => {
                for value in values.values_mut() {
                    resolve_layout_sizes(value, package, graph, premises)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub(super) fn lower_overflow_option(source: &str) -> Result<Value> {
    fn is_arithmetic(value: &Value) -> bool {
        match value.as_array().map(Vec::as_slice) {
            Some([tag, _]) => tag == "var" || tag.as_str().and_then(rust_integer).is_some(),
            Some([tag, operator, left, right]) if tag == "bin" =>
                matches!(operator.as_str(), Some("+" | "-" | "*"))
                    && is_arithmetic(left) && is_arithmetic(right),
            _ => false,
        }
    }

    let syntax: Block = syn::parse_str(source).map_err(|error| diagnostic(error.span(), error))?;
    let operand = try_arithmetic_operand(&syntax)
        .ok_or_else(|| diagnostic(syntax.span(), "expected return try_arithmetic(expression)"))?;
    let term = expression(operand)?;
    if !is_arithmetic(&term) {
        return Err(diagnostic(operand.span(), "try_arithmetic permits integer operands and +, -, or *"));
    }
    Ok(json!([["return", term]]))
}

pub(super) fn render(value: &Value) -> Result<String> {
    llmlang_spg::named_function_text::render_scalar_ir(value).map_err(validation)
}

#[derive(Clone, Copy, Default)]
struct SourceContext<'a> {
    ordinary_control: bool,
    active_size: bool,
    calls: Option<QualifiedCalls<'a>>,
}

#[derive(Clone, Copy)]
struct QualifiedCalls<'a> {
    imports: &'a [llmlang_spg::unified_imports::Import],
    references: &'a [PackageCall],
    legacy_array_length: bool,
}

/// The caller's declared slots and retained prototypes. Provider versions
/// and selected implementations stay outside the package-call identity.
pub(super) struct RequirementContext {
    packages: llmlang_spg::canonical_ast::ScalarPackageCallCatalog,
}

impl RequirementContext {
    /// The exact retained requirement catalog of the context: the projection
    /// consumes it as the authoritative package-call resolver.
    pub(super) fn packages(&self) -> &llmlang_spg::canonical_ast::ScalarPackageCallCatalog {
        &self.packages
    }
}

pub(super) fn has_qualified_calls(source: &str) -> bool {
    !qualified_calls(source).0.is_empty()
}

/// Second flag permits the local length intrinsic only in the absence
/// of a retained requirement. Other callers keep the full path scan.
pub(super) fn qualified_calls(source: &str) -> (BTreeSet<String>, bool) {
    use syn::visit_mut::VisitMut;
    if !source.contains("::") {
        return (BTreeSet::new(), false);
    }
    struct Qualified { names: BTreeSet<String>, other: bool, length: bool, array: bool }
    impl VisitMut for Qualified {
        fn visit_expr_mut(&mut self, expr: &mut Expr) {
            self.array |= matches!(expr, Expr::Array(_) | Expr::Repeat(_));
            visit_mut::visit_expr_mut(self, expr);
        }
        fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
            let length = super::callable_source::slice_len_path(call).is_some();
            if let Expr::Path(path) = call.func.as_ref() {
                if path.qself.is_none() && path.path.segments.len() >= 2 {
                    self.length |= length;
                    self.other |= !length;
                    self.names.insert(path.path.segments.iter()
                        .map(|segment| segment.ident.to_string()).collect::<Vec<_>>().join("."));
                }
            }
            visit_mut::visit_expr_call_mut(self, call);
        }
    }
    let Ok(mut block) = syn::parse_str::<Block>(source) else {
        return (BTreeSet::new(), false);
    };
    let mut visit = Qualified { names: BTreeSet::new(), other: false, length: false, array: false };
    visit.visit_block_mut(&mut block);
    (visit.names, visit.length && visit.array && !visit.other)
}

/// Build the retained requirement catalog from the adopting profile's own
/// native-package imports and declared interface prototypes. Neither an
/// edition nor the spelling of a historical source call opts into ADR-073.
pub(super) fn unified_requirement_context(package: &Package, source: &str) -> Result<Option<RequirementContext>> {
    if !package.is_unified_profile() {
        return Ok(None);
    }
    let (imports, mut requirements) = retained_requirements(package)?;
    let names = qualified_calls(source).0;
    requirements.retain(|r| names.contains(&r.qualified_interface.replace("::", ".")));
    if requirements.is_empty() {
        return Ok(None);
    }
    checked_requirements(package, imports, &requirements).map(Some)
}

type Imports = Vec<llmlang_spg::unified_imports::Import>;

pub(super) fn retained_requirements(package: &Package) -> Result<(Imports, Vec<PackageCall>)> {
    let imports = llmlang_spg::unified_imports::from_rows(&package.tables["imports"], false)
        .map_err(validation)?;
    let mut requirements = BTreeSet::new();
    for import in imports.iter().filter(|row| row.kind == ImportType::NativePackage) {
        for (hash, row) in &package.tables["interfaces"] {
            let name = row["name"].as_str().ok_or_else(|| validation("missing interface name"))?;
            if !slot_prefixes_interface(&import.library, name).map_err(validation)? {
                continue;
            }
            let revision = llmlang_spg::semantic_identity::UnifiedInterface::from_row(hash, row)
                .map_err(validation)?;
            requirements.insert(PackageCall {
                package_slot: import.library.clone(),
                qualified_interface: revision.name,
                required_interface_hash: revision.interface_hash,
                required_contract_hash: revision.public_contract_hash,
                function_signature_hash: revision.function_signature_hash,
            });
        }
    }
    Ok((imports, requirements.into_iter().collect()))
}

fn checked_requirements(
    package: &Package, imports: Imports, requirements: &[PackageCall],
) -> Result<RequirementContext> {
    let packages = llmlang_spg::canonical_ast::build_unified_scalar_package_catalog(
        package, &imports, requirements, super::changes::exact_package_requirement_admission(package),
    ).map_err(validation)?;
    Ok(RequirementContext { packages })
}

/// Resolve against the full retained set first, so even an incompatible
/// overload makes a source path ambiguous. Require scalar types only for
/// calls the body actually makes. This intermediate IR is never staged.
pub(super) fn lower_unified_scalar(
    package: &Package, source: &str, parameters: &[(String, String)],
) -> Result<(Value, Option<RequirementContext>)> {
    let (qualified, local_length) = qualified_calls(source);
    let version = &package.manifest.language_version;
    if qualified.is_empty() {
        let context = SourceContext { ordinary_control: true, active_size: true, calls: None };
        return Ok((lower_source(source, version, context, parameters)?, None));
    }
    let (imports, references) = retained_requirements(package)?;
    if references.is_empty() && !local_length {
        return Err(super::invalid(
            "the qualified package calls do not resolve against the candidate's retained package requirements",
        ));
    }
    // An occupied namespace must resolve through the retained graph even
    // if its native slot has no usable prototype. Never fall back on error.
    let path = super::native::SLICE_LEN;
    let legacy_array_length = qualified.contains(&path.replace("::", "."))
        && llmlang_spg::unified_imports::retained_qualified_candidates(
            &imports, &package.tables["interfaces"], path,
        ).map_err(validation)?.is_none()
        && super::changes::local_interface(package, path)?.is_none();
    let calls = Some(QualifiedCalls { imports: &imports, references: &references, legacy_array_length });
    let ir = lower_source(source, version, SourceContext { ordinary_control: true, active_size: true, calls }, parameters)?;
    let mut used = BTreeSet::new();
    super::obligations::collect_package_calls(&ir, &mut used)?;
    if used.is_empty() {
        return Ok((ir, None));
    }
    let context = checked_requirements(package, imports, &used.into_iter().collect::<Vec<_>>())?;
    // The typed projection in put_scalar_function checks argument counts
    // and types using both catalogs. This IR alone has no direct-call return
    // types and cannot infer the type of a local initialized by such a call.
    Ok((ir, Some(context)))
}

/// Infer the scalar IR type tag of an expression. Direct calls have no IR-level
/// type, so package call arguments pinned through them cannot be checked here.
fn ir_type(
    value: &Value, types: &BTreeMap<String, String>,
) -> Option<String> {
    match value.as_array().map(Vec::as_slice) {
        Some([tag, _]) if tag == "bool" || tag == "not" => Some("bool".into()),
        Some([tag, _]) if tag == "i64" => Some("i64".into()),
        Some([tag, _]) if tag.as_str().and_then(rust_integer).is_some() => {
            Some(tag.as_str().unwrap_or_default().to_owned())
        }
        Some([tag, name]) if tag == "var" => types.get(name.as_str()?).cloned(),
        Some([tag, _]) if tag == "len" => Some("usize".into()),
        Some([tag, _, yes, no]) if tag == "value_if" => {
            let kind = ir_type(yes, types)?;
            (kind == ir_type(no, types)?).then_some(kind)
        }
        Some([tag, entries]) if tag == "array" =>
            Some(format!("array:{}", ir_type(entries.as_array()?.first()?, types)?)),
        Some([tag, name, _]) if tag == "index" =>
            Some(types.get(name.as_str()?)?.strip_prefix("array:")?.to_owned()),
        Some([tag, operator, left, _]) if tag == "bin" => {
            if matches!(operator.as_str(), Some("&&" | "||" | "==" | "!=" | "<" | "<=" | ">" | ">=")) {
                Some("bool".into())
            } else {
                ir_type(left, types)
            }
        }
        Some([tag, target, ..]) if tag == "integer_conversion" => target.as_str().map(str::to_owned),
        _ => None,
    }
}

fn statements(block: &Block) -> Result<Vec<Value>> {
    statements_with_calls(block, SourceContext::default())
}

fn statements_with_calls(block: &Block, context: SourceContext<'_>) -> Result<Vec<Value>> {
    scoped_statements(block, context, BTreeMap::new(), true)
}

// The ordinary scalar grammar defaults unsuffixed integers to I64. A write
// with a known integer place can instead type a bare RHS literal from the
// place, as in the existing callable-source assignment adapter. Never
// reinterpret an explicit suffix or turn a mismatched update into a cast.
type LocalWidths = BTreeMap<String, String>;

fn scoped_statements(
    block: &Block, context: SourceContext<'_>, mut widths: LocalWidths, tail: bool,
) -> Result<Vec<Value>> {
    block.stmts.iter().enumerate().map(|(index, stmt)| {
        let ir = statement(stmt, context, &widths, tail && index + 1 == block.stmts.len())?;
        if context.active_size && matches!(stmt, Stmt::Local(_)) {
            let name = ir[1].as_str().ok_or_else(|| validation("missing scalar binding"))?;
            // Infer the initializer before shadowing its inputs. Keep array
            // types intact so an indexed read recovers exactly one element.
            let kind = ir_type(&ir[2], &widths);
            widths.remove(name);
            if let Some(kind) = kind { widths.insert(name.to_owned(), kind); }
        }
        Ok(ir)
    }).collect()
}

fn assignment_literal(expr: &Expr, width: &str, read: &Value, value: &mut Value) -> Result<()> {
    let (operand, negative) = match ungroup(expr) {
        Expr::Unary(u) if u.attrs.is_empty() && matches!(u.op, UnOp::Neg(_)) => (ungroup(&u.expr), true),
        other => (other, false),
    };
    match operand {
        Expr::Lit(syn::ExprLit { lit: Lit::Int(number), attrs })
            if attrs.is_empty() && number.suffix().is_empty() => {
            let typed = LitInt::new(&format!("{number}{width}"), number.span());
            *value = integer(&typed, negative, true)?;
        }
        // A handwritten expansion of x += 1 must resolve exactly like
        // its compound spelling, including any grouping parentheses.
        Expr::Binary(binary) if !negative && matches!(binary.op,
            BinOp::Add(_) | BinOp::Sub(_) | BinOp::Mul(_) | BinOp::Div(_)) => {
            if value[2] == *read {
                assignment_literal(&binary.right, width, read, &mut value[3])?;
            } else if value[3] == *read {
                assignment_literal(&binary.left, width, read, &mut value[2])?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn statement(
    stmt: &Stmt, context: SourceContext<'_>, widths: &LocalWidths, tail: bool,
) -> Result<Value> {
    match stmt {
        Stmt::Local(local) if local.attrs.is_empty() => {
            let (pattern, target) = if let Pat::Type(typed) = &local.pat {
                let target = match typed.ty.as_ref() {
                    syn::Type::Path(path) if path.qself.is_none() => path
                        .path
                        .get_ident()
                        .and_then(|name| {
                            if context.active_size && name == "Bool" {
                                Some("bool")
                            } else if context.active_size {
                                llmlang_spg::target_word::conversion_tag(&name.to_string())
                            } else {
                                llmlang_spg::scalar_integer_kind(&name.to_string())
                            }
                        }),
                    _ => None,
                }
                .ok_or_else(|| {
                    diagnostic(typed.ty.span(), "expected a fixed-width integer type")
                })?;
                (typed.pat.as_ref(), Some(target))
            } else {
                (&local.pat, None)
            };
            let Pat::Ident(name) = pattern else {
                return Err(diagnostic(
                    local.pat.span(),
                    "expected a scalar local name",
                ));
            };
            if name.by_ref.is_some()
                || (!context.active_size && name.mutability.is_some())
                || name.subpat.is_some()
                || name.ident.to_string().starts_with("r#")
            {
                return Err(diagnostic(
                    name.span(),
                    "expected a plain scalar local name",
                ));
            }
            let mutable = name.mutability.is_some();
            let init = local
                .init
                .as_ref()
                .filter(|init| init.diverge.is_none())
                .ok_or_else(|| diagnostic(local.span(), "expected one local initializer"))?;
            if target == Some("bool") {
                let value = expression_with_calls(&init.expr, context)?;
                let tag = if mutable { "let_mut_bool" } else { "let_bool" };
                return Ok(json!([tag, name.ident.to_string(), value]));
            }
            let value = if let Some(target) = target {
                integer_initializer(&init.expr, target, context)?
            } else {
                expression_with_calls(&init.expr, context)?
            };
            let tag = if mutable { "let_mut" } else { "let" };
            Ok(json!([tag, name.ident.to_string(), value]))
        }
        Stmt::Expr(expr @ (Expr::Assign(_) | Expr::Binary(_)), Some(_)) if context.active_size => {
            let (place, op, rhs) = match expr {
                Expr::Assign(assign) if assign.attrs.is_empty() =>
                    (&assign.left, None, &assign.right),
                Expr::Binary(binary) if binary.attrs.is_empty() => {
                    let op = match binary.op {
                        BinOp::AddAssign(_) => "+",
                        BinOp::SubAssign(_) => "-",
                        BinOp::MulAssign(_) => "*",
                        BinOp::DivAssign(_) => "/",
                        _ => return Err(diagnostic(expr.span(), "expected checked scalar assignment")),
                    };
                    (&binary.left, Some(op), &binary.right)
                }
                _ => return Err(diagnostic(expr.span(), "unsupported assignment")),
            };
            let read = expression_with_calls(place, context)?;
            if read[0] == "index" {
                if op.is_some() && !matches!(read[2][0].as_str(), Some("var" | "usize")) {
                    return Err(diagnostic(place.span(), "compound assignment requires a plain index read"));
                }
            } else if read[0] != "var" {
                return Err(diagnostic(place.span(), "expected a scalar local"));
            }
            let mut value = expression_with_calls(rhs, context)?;
            if let Some(width) = ir_type(&read, widths).as_deref().filter(|kind| rust_integer(kind).is_some()) {
                assignment_literal(rhs, width, &read, &mut value)?;
            }
            if let Some(op) = op {
                value = json!(["bin", op, read, value]);
            }
            if read[0] == "index" {
                return Ok(json!(["store", read[1], read[2], value]));
            }
            Ok(json!(["assign", read[1], value]))
        }
        Stmt::Expr(Expr::Return(value), Some(_)) if value.attrs.is_empty() => {
            let value = value.expr.as_deref()
                .ok_or_else(|| diagnostic(value.span(), "return requires a value"))?;
            let value = if context.ordinary_control { ungroup(value) } else { value };
            if let Expr::Call(call) = value {
                if matches!(call.func.as_ref(), Expr::Path(path) if path.qself.is_none()
                    && path.attrs.is_empty() && path.path.is_ident(super::builtin::FAIL))
                {
                    // Parentheses preserve a direct exit. Attributes and literal
                    // suffixes have no representation in the canonical error.
                    let label = call.args.first().map(|arg| {
                        if context.ordinary_control { ungroup(arg) } else { arg }
                    });
                    if let Some(Expr::Lit(syn::ExprLit { lit: Lit::Str(text), attrs })) = label {
                        if call.args.len() == 1 && call.attrs.is_empty()
                            && attrs.is_empty() && text.suffix().is_empty()
                        {
                            return Ok(json!(["fail", text.value()]));
                        }
                    }
                    return Err(diagnostic(call.span(), "expected one literal error label"));
                }
            }
            Ok(json!(["return", expression_with_calls(value, context)?]))
        }
        Stmt::Expr(Expr::ForLoop(f), None) if context.ordinary_control && f.attrs.is_empty() && f.label.is_none() => {
            let name = match f.pat.as_ref() {
                Pat::Ident(p) if p.attrs.is_empty() && p.by_ref.is_none() && p.mutability.is_none()
                    && p.subpat.is_none() => p.ident.to_string(),
                Pat::Wild(p) if p.attrs.is_empty() => "_".into(),
                _ => return Err(diagnostic(f.pat.span(), "expected immutable scalar element or wildcard")),
            };
            let source = expression_with_calls(&f.expr, context)?;
            let mut inner = widths.clone();
            inner.remove(&name);
            if let Some(element) = ir_type(&source, widths).as_deref()
                .and_then(|kind| kind.strip_prefix("array:"))
            {
                inner.insert(name.clone(), element.to_owned());
            }
            Ok(json!(["for", name, source, scoped_statements(&f.body, context, inner, false)?]))
        }
        Stmt::Expr(Expr::While(w), None) if context.ordinary_control && w.attrs.is_empty() && w.label.is_none() =>
            Ok(json!(["while", expression_with_calls(&w.cond, context)?,
                scoped_statements(&w.body, context, widths.clone(), false)?])),
        Stmt::Expr(Expr::Break(b), Some(_)) if context.ordinary_control && b.attrs.is_empty()
            && b.label.is_none() && b.expr.is_none() => Ok(json!(["break"])),
        Stmt::Expr(Expr::Continue(c), Some(_)) if context.ordinary_control && c.attrs.is_empty()
            && c.label.is_none() => Ok(json!(["continue"])),
        Stmt::Expr(value, semi) if semi.is_none() || context.ordinary_control => {
            // A grouped if needs a semicolon before a continuation. With
            // a semicolon its arms cannot supply an implicit result.
            let tail = tail && semi.is_none();
            let value = if context.ordinary_control { ungroup(value) } else { value };
            if let Expr::If(branch) = value {
                return branch_statement(branch, context, widths, tail);
            }
            // A predicate tail supplies the function result only when every
            // enclosing block is also in result position. A loop body or an
            // earlier branch has a continuation, so it needs an explicit exit.
            if context.active_size && tail {
                let ir = expression_with_calls(value, context)?;
                if ir[0] == "index" || ir[0] == "not"
                    || (ir[0] == "bin" && matches!(ir[1].as_str(), Some("&&" | "||")))
                {
                    return Ok(json!(["return", ir]));
                }
            }
            Err(diagnostic(value.span(), "expected let, return, or if"))
        }
        _ => Err(diagnostic(stmt.span(), "expected let, return, or if")),
    }
}

/// The existing fixed-integer annotation shorthand inserts a proof conversion.
/// A word source must have an explicit cast before that shorthand erases syntax.
pub(super) fn check_word_initializers(
    source: &str, statements: &[llmlang_spg::canonical_ast::Statement],
) -> Result<()> {
    // A value choice inserts an if and temporary bindings before its
    // consumer. Match actual lets in lexical order instead of pairing
    // statement indices, and include locals inside branches and loops.
    #[derive(Default)]
    struct Initializers(Vec<Option<Span>>);
    impl VisitMut for Initializers {
        fn visit_local_mut(&mut self, local: &mut syn::Local) {
            let Some(init) = &mut local.init else { return };
            self.visit_expr_mut(&mut init.expr);
            let value = ungroup(&init.expr);
            let explicit = matches!(value, Expr::Cast(cast) if cast.attrs.is_empty());
            self.0.push((!explicit).then(|| value.span()));
        }
    }
    use llmlang_spg::canonical_ast::{ConversionMode, Expression, ScalarType, Statement};

    fn check(statements: &[Statement], locals: &mut impl Iterator<Item = Option<Span>>) -> Result<()> {
        for statement in statements {
            match statement {
                Statement::Let { initializer, .. } => {
                    let span = locals.next().ok_or_else(|| validation("missing word initializer"))?;
                    if let (Some(span), Expression::IntegerConversion {
                        source: ScalarType::IWord | ScalarType::UWord, mode: ConversionMode::Proof, ..
                    }) = (span, initializer) {
                        return Err(diagnostic(span, "word conversion requires an explicit cast"));
                    }
                }
                Statement::If { then_branch, else_branch, .. } => {
                    check(then_branch, locals)?;
                    check(else_branch, locals)?;
                }
                Statement::Block { statements: body } | Statement::While { body, .. }
                | Statement::Loop { body } | Statement::For { body, .. } => check(body, locals)?,
                Statement::Match { arms, .. } => {
                    for arm in arms { check(&arm.statements, locals)?; }
                }
                Statement::TempLet { .. } | Statement::Return { .. } | Statement::Fail { .. }
                | Statement::Assign { .. } | Statement::Discard { .. }
                | Statement::Break | Statement::Continue => {}
            }
        }
        Ok(())
    }

    let mut parsed = syn::parse_str::<Block>(source).map_err(validation)?;
    let mut locals = Initializers::default();
    locals.visit_block_mut(&mut parsed);
    let mut source = locals.0.into_iter();
    check(statements, &mut source)?;
    if source.next().is_some() { return Err(validation("missing projected word initializer")); }
    Ok(())
}

fn integer_initializer(expr: &Expr, target: &str, context: SourceContext<'_>) -> Result<Value> {
    // Grouping must not turn an explicit cast into a second, implicit
    // proof conversion. Check the outer cast against the local exactly once.
    let expr = ungroup(expr);
    if context.active_size && matches!(expr, Expr::Cast(_)) {
        let cast = expression_with_calls(expr, context)?;
        if cast[0] != "integer_conversion" || cast[1] != target {
            return Err(diagnostic(expr.span(), "expected an explicit matching integer cast"));
        }
        return Ok(cast);
    }
    let (mode, value) = match expr {
        Expr::Call(call)
            if matches!(call.func.as_ref(), Expr::Path(path)
            if path.path.get_ident().is_some_and(|name| name.to_string().starts_with("narrow_"))) =>
        {
            let Expr::Path(path) = call.func.as_ref() else {
                unreachable!()
            };
            let name = path.path.get_ident().unwrap().to_string();
            let suffix = name.strip_prefix("narrow_").unwrap();
            let word = context.active_size && matches!(target, "iword" | "uword");
            if suffix != target || (!word && integer_suffix(suffix).is_none())
            {
                return Err(diagnostic(
                    call.span(),
                    "conversion target must match the binding type",
                ));
            }
            if !call.attrs.is_empty() || call.args.len() != 2 {
                return Err(diagnostic(
                    call.span(),
                    "expected narrow_<type>(value, runtime|disable)",
                ));
            }
            let mode = match &call.args[1] {
                Expr::Path(path) if path.qself.is_none() && path.attrs.is_empty() => {
                    if path.path.is_ident("runtime") {
                        "runtime"
                    } else if path.path.is_ident("disable") {
                        "disable"
                    } else {
                        return Err(diagnostic(path.span(), "expected runtime or disable"));
                    }
                }
                other => return Err(diagnostic(other.span(), "expected runtime or disable")),
            };
            (mode, &call.args[0])
        }
        _ if matches!(target, "iword" | "uword") =>
            return Err(diagnostic(expr.span(), "expected an explicit matching word conversion")),
        _ => ("proof", expr),
    };
    if mode == "disable" && matches!(target, "iword" | "uword") {
        return Err(diagnostic(expr.span(), "unchecked word conversion"));
    }
    integer_conversion(expr.span(), target, mode, value, context)
}

fn integer_conversion(
    span: Span, target: &str, mode: &str, value: &Expr, context: SourceContext<'_>,
) -> Result<Value> {
    let start = span.start();
    Ok(json!([
        "integer_conversion",
        target,
        mode,
        start.line,
        start.column + 1,
        expression_with_calls(value, context)?
    ]))
}

// Inspect the selected typed body independently of other native admission
// requirements. All local arrays must have a complete literal initializer.
pub(super) fn has_array_initializer(body: &Value) -> bool {
    match body {
        Value::Array(items) => items.iter().any(has_array_initializer),
        Value::Object(map) => body["kind"] == "array_literal" || map.values().any(has_array_initializer),
        _ => false,
    }
}

pub(super) fn verified_array_body(report: &Value, implementation: &str, contract: &Value) -> bool {
    contract.is_string() && report["checks"].as_array().is_some_and(|checks| checks.iter().any(|check| {
        check["body"] == "verified" && check["function"].as_str().is_some_and(|name| {
            let identity = &report["identities"][name];
            identity["implementation_hash"] == implementation && identity["provided_contract_hash"] == *contract
        })
    }))
}

#[test]
fn array_proof_requires_the_selected_body_and_contract() {
    let mut report = json!({"checks":[{"body":"verified","function":"f"}],
        "identities":{"f":{"implementation_hash":"a","provided_contract_hash":"b"}}});
    assert!(verified_array_body(&report, "a", &json!("b")));
    assert!(!verified_array_body(&report, "other", &json!("b")));
    assert!(!verified_array_body(&report, "a", &json!("other")));
    report["checks"][0]["body"] = json!("unchecked");
    assert!(!verified_array_body(&report, "a", &json!("b")));
    assert!(!verified_array_body(&Value::Null, "a", &json!("b")));
}

pub(super) fn requires_array_proof(body: &Value) -> bool {
    match body {
        Value::Array(items) => matches!(items.first().and_then(Value::as_str), Some("index" | "store" | "array"))
            || items.iter().any(requires_array_proof),
        Value::Object(map) => map.get("arguments").is_some_and(requires_array_proof),
        _ => false,
    }
}

pub(super) fn requires_narrowing_proof(body: &Value) -> bool {
    // Exact direct and package calls store arguments in an object. A proof
    // conversion beneath a short-circuit argument still needs its own VC.
    if let Some(arguments) = body.get("arguments") {
        return requires_narrowing_proof(arguments);
    }
    body.as_array().is_some_and(|items| {
        (items.first().and_then(Value::as_str) == Some("integer_conversion")
            && items.get(2).and_then(Value::as_str) == Some("proof"))
            || items.iter().any(requires_narrowing_proof)
    })
}

fn branch_statement(
    branch: &ExprIf, context: SourceContext<'_>, widths: &LocalWidths, tail: bool,
) -> Result<Value> {
    if !branch.attrs.is_empty() || branch.then_branch.stmts.is_empty() {
        return Err(diagnostic(
            branch.span(),
            "expected a plain if with a nonempty then block",
        ));
    }
    let otherwise = match branch.else_branch.as_ref().map(|(_, body)| body.as_ref()) {
        None => Vec::new(),
        Some(Expr::If(nested)) => vec![branch_statement(nested, context, widths, tail)?],
        Some(Expr::Block(body)) if body.attrs.is_empty() && body.label.is_none() => {
            scoped_statements(&body.block, context, widths.clone(), tail)?
        }
        Some(body) => return Err(diagnostic(body.span(), "expected else block")),
    };
    Ok(json!([
        "if",
        expression_with_calls(&branch.cond, context)?,
        scoped_statements(&branch.then_branch, context, widths.clone(), tail)?,
        otherwise
    ]))
}

fn integer_suffix(suffix: &str) -> Option<(&'static str, u32)> {
    let kind = match suffix {
        "i8" => ("i8", 8),
        "i16" => ("i16", 16),
        "i32" => ("i32", 32),
        "i64" => ("i64", 64),
        "u8" => ("u8", 8),
        "u16" => ("u16", 16),
        "u32" => ("u32", 32),
        "u64" => ("u64", 64),
        _ => return None,
    };
    Some(kind)
}

pub(super) fn rust_integer(kind: &str) -> Option<syn::Ident> {
    match kind {
        "usize" => Some(quote::format_ident!("u64")),
        other => integer_suffix(other).map(|(name, _)| quote::format_ident!("{name}")),
    }
}

fn integer(lit: &LitInt, negated: bool, active_size: bool) -> Result<Value> {
    let spelling = lit.to_string();
    let digits = spelling.strip_suffix(lit.suffix()).unwrap();
    if !digits
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b'_')
    {
        return Err(diagnostic(lit.span(), "expected a decimal integer"));
    }
    let suffix = if lit.suffix().is_empty() {
        "i64"
    } else {
        lit.suffix()
    };
    let (kind, width) = if active_size && suffix == "usize" {
        ("usize", 64)
    } else {
        integer_suffix(suffix)
            .ok_or_else(|| diagnostic(lit.span(), "unsupported fixed-width integer suffix"))?
    };
    let magnitude = lit
        .base10_parse::<u64>()
        .map_err(|_| diagnostic(lit.span(), "integer literal out of range"))?;
    if kind.starts_with('u') {
        if negated {
            return Err(diagnostic(
                lit.span(),
                "unsigned integer cannot be negative",
            ));
        }
        if u128::from(magnitude) >= 1_u128 << width {
            return Err(diagnostic(
                lit.span(),
                format!("integer literal outside {kind} range"),
            ));
        }
        Ok(json!([kind, magnitude]))
    } else {
        let value = if negated {
            -i128::from(magnitude)
        } else {
            i128::from(magnitude)
        };
        let limit = 1_i128 << (width - 1);
        if !(-limit..limit).contains(&value) {
            return Err(diagnostic(
                lit.span(),
                format!("integer literal outside {kind} range"),
            ));
        }
        Ok(json!([kind, value as i64]))
    }
}

fn expression(expr: &Expr) -> Result<Value> {
    expression_with_calls(expr, SourceContext::default())
}

/// An unexpanded byte repeat has a fixed type and a single literal
/// operand. No heap reservation, canonical array node or proof follows
/// from computing the extent. The scalar admission bound still applies.
fn byte_repeat(value: &LitInt, count: &LitInt) -> Result<(llmlang_spg::canonical_ast::BodyType, u8)> {
    use llmlang_spg::canonical_ast::{BodyType, ScalarType};
    let literal = integer(value, false, true)?;
    let byte = literal[1].as_u64().and_then(|v| u8::try_from(v).ok())
        .filter(|_| literal[0] == "u8")
        .ok_or_else(|| diagnostic(value.span(), "expected a U8 repeat operand"))?;
    let length = count.base10_parse::<u64>().ok().filter(|_| count.suffix().is_empty())
        .ok_or_else(|| diagnostic(count.span(), "expected an unsuffixed fixed length"))?;
    // Both supported hosts have 64-bit address spaces. Check the actual
    // object layout as well as the language's unsigned length.
    let layout = usize::try_from(length).ok()
        .and_then(|n| std::alloc::Layout::array::<u8>(n).ok())
        .ok_or_else(|| diagnostic(count.span(), "fixed U8 array exceeds addressable object size"))?;
    Ok((BodyType::Array {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        length: layout.size() as u64,
    }, byte))
}

fn expression_with_calls(expr: &Expr, context: SourceContext<'_>) -> Result<Value> {
    match expr {
        Expr::If(branch) if context.ordinary_control => {
            let (yes, no) = llmlang_spg::named_function_text::scalar_choice(branch)
                .ok_or_else(|| diagnostic(expr.span(), "expected two value branches"))?;
            Ok(json!(["value_if", expression_with_calls(&branch.cond, context)?,
                expression_with_calls(yes, context)?, expression_with_calls(no, context)?]))
        }
        Expr::Array(array) if context.active_size && array.attrs.is_empty() => {
            let items = array.elems.iter().map(|entry| expression_with_calls(entry, context))
                .collect::<Result<Vec<_>>>()?;
            Ok(json!(["array", items]))
        }
        Expr::Repeat(array) if context.active_size && array.attrs.is_empty() => {
            let Expr::Lit(syn::ExprLit { lit: Lit::Int(count), attrs }) = ungroup(&array.len) else {
                return Err(diagnostic(expr.span(), "expected literal array length"));
            };
            let element = ungroup(&array.expr);
            if let Expr::Lit(syn::ExprLit { lit: Lit::Int(value), attrs: operand }) = element {
                if value.suffix() == "u8" && attrs.is_empty() && operand.is_empty() {
                    let (ty, byte) = byte_repeat(value, count)?;
                    let llmlang_spg::canonical_ast::BodyType::Array { length, .. } = ty else {
                        return Err(diagnostic(expr.span(), "expected a fixed array"));
                    };
                    if !(1..=256).contains(&length) {
                        return Err(diagnostic(expr.span(), format!(
                            "[U8; {length}] exceeds scalar admission range of 1 to 256 initialized elements"
                        )));
                    }
                    return Ok(json!(["array", vec![json!(["u8", byte]); length as usize]]));
                }
            }
            let count = count.base10_parse::<usize>().ok()
                .filter(|n| attrs.is_empty() && count.suffix().is_empty() && (1..=256).contains(n))
                .ok_or_else(|| diagnostic(expr.span(), "expected 1 to 256 initialized elements"))?;
            // A signed integer literal is a unary node in syn. The ordinary
            // literal reader below still checks suffix, width and range.
            if !matches!(element, Expr::Lit(_))
                && !matches!(element, Expr::Unary(u) if matches!(u.op, UnOp::Neg(_)))
            {
                return Err(diagnostic(expr.span(), "only a scalar literal can be repeated"));
            }
            let value = expression_with_calls(element, context)?;
            Ok(json!(["array", vec![value; count]]))
        }
        Expr::Index(access) if context.active_size && access.attrs.is_empty() => {
            let base = expression_with_calls(&access.expr, context)?;
            if base[0] != "var" { return Err(diagnostic(access.span(), "expected a local array")); }
            let mut index = expression_with_calls(&access.index, context)?;
            assignment_literal(&access.index, "usize", &Value::Null, &mut index)?;
            Ok(json!(["index", base[1], index]))
        }
        Expr::Call(call) if context.active_size && super::callable_source::slice_len_path(call).is_some()
            && context.calls.is_none_or(|calls| calls.legacy_array_length) => {
            if call.args.len() != 1 { return Err(diagnostic(call.span(), "expected one array binding")); }
            let base = expression_with_calls(&call.args[0], context)?;
            if base[0] != "var" { return Err(diagnostic(call.span(), "expected a local array")); }
            Ok(json!(["len", base[1]]))
        }
        Expr::Lit(literal) if literal.attrs.is_empty() => match &literal.lit {
            Lit::Int(lit) => integer(lit, false, context.active_size),
            Lit::Bool(lit) => Ok(json!(["bool", lit.value])),
            Lit::CStr(value) if context.active_size => {
                let bytes = llmlang_spg::named_function_text::c_literal_bytes(value)
                    .map_err(|error| diagnostic(expr.span(), error))?;
                Err(diagnostic(expr.span(), format!(
                    "C-string literal ({} bytes including NUL) requires an exact ABI operand, not a scalar local",
                    bytes.as_bytes_with_nul().len()
                )))
            }
            _ => Err(diagnostic(expr.span(), "expected a scalar literal")),
        },
        Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Neg(_)) => {
            // Check sign and magnitude together, including the minimum signed value.
            let operand = if context.active_size { ungroup(&unary.expr) } else { unary.expr.as_ref() };
            if let Expr::Lit(syn::ExprLit { lit: Lit::Int(lit), attrs }) = operand {
                if attrs.is_empty() {
                    return integer(lit, true, context.active_size);
                }
            }
            Err(diagnostic(
                expr.span(),
                "unary minus requires an integer literal",
            ))
        }
        Expr::Unary(unary) if context.active_size && unary.attrs.is_empty()
            && matches!(unary.op, UnOp::Not(_)) => {
            Ok(json!(["not", expression_with_calls(&unary.expr, context)?]))
        }
        Expr::Cast(cast) if context.active_size && cast.attrs.is_empty() => {
            let name = match cast.ty.as_ref() {
                syn::Type::Path(path) if path.qself.is_none() => path.path.get_ident(),
                _ => None,
            };
            let target = name.and_then(|name| llmlang_spg::target_word::conversion_tag(&name.to_string()))
                .ok_or_else(|| diagnostic(cast.span(), "unsupported scalar expression"))?;
            integer_conversion(cast.span(), target, "proof", &cast.expr, context)
        }
        Expr::Paren(parens) if parens.attrs.is_empty() => expression_with_calls(&parens.expr, context),
        Expr::Path(path) if path.qself.is_none() && path.attrs.is_empty() => {
            let name = path
                .path
                .get_ident()
                .map(ToString::to_string)
                .filter(|name| !name.starts_with("r#"))
                .ok_or_else(|| diagnostic(path.span(), "expected a local name"))?;
            Ok(json!(["var", name]))
        }
        Expr::Binary(binary) if binary.attrs.is_empty() => {
            let operator = match binary.op {
                BinOp::Add(_) => "+",
                BinOp::Sub(_) => "-",
                BinOp::Mul(_) => "*",
                BinOp::Div(_) => "/",
                BinOp::Eq(_) => "==",
                BinOp::Ne(_) => "!=",
                BinOp::Lt(_) => "<",
                BinOp::Le(_) => "<=",
                BinOp::Gt(_) => ">",
                BinOp::Ge(_) => ">=",
                BinOp::And(_) if context.active_size => "&&",
                BinOp::Or(_) if context.active_size => "||",
                _ => return Err(diagnostic(binary.op.span(), "unsupported scalar operator")),
            };
            Ok(json!([
                "bin",
                operator,
                expression_with_calls(&binary.left, context)?,
                expression_with_calls(&binary.right, context)?
            ]))
        }
        Expr::Call(call) if super::native_record::size_query(call).is_some() => {
            Ok(json!({"exact_layout_size": super::native_record::size_query(call)}))
        }
        Expr::Call(call)
            if call.attrs.is_empty()
                && matches!(call.func.as_ref(), Expr::Path(path) if path.qself.is_none() && path.attrs.is_empty() && path.path.is_ident("call")) =>
        {
            let mut args = call.args.iter();
            // syn accepts suffixes on string literals. LitStr::value would
            // silently drop them before the typed call and text are stored.
            if context.ordinary_control {
                for arg in call.args.iter().take(2) {
                    if let Expr::Lit(syn::ExprLit { lit: Lit::Str(pin), .. }) = arg {
                        if !pin.suffix().is_empty() {
                            return Err(diagnostic(pin.span(), "call requires unsuffixed hash literals"));
                        }
                    }
                }
            }
            let callee = exact_hash(args.next(), call.span(), "implementation")?;
            let required = exact_hash(args.next(), call.span(), "contract")?;
            let arguments = args.map(|arg| expression_with_calls(arg, context)).collect::<Result<Vec<_>>>()?;
            Ok(
                json!({"callee_impl_hash": callee, "required_contract_hash": required, "arguments": arguments}),
            )
        }
        Expr::Call(call) if context.calls.is_some() && call.attrs.is_empty() => {
            let qualified = context.calls.unwrap();
            let Expr::Path(path) = call.func.as_ref() else {
                return Err(diagnostic(call.span(), "expected qualified interface path"));
            };
            if path.qself.is_some() || !path.attrs.is_empty() || path.path.leading_colon.is_some()
                || path.path.segments.len() < 2
                || path.path.segments.iter().any(|segment| !segment.arguments.is_none() || segment.ident.to_string().starts_with("r#"))
            {
                return Err(diagnostic(path.span(), "expected explicit qualified interface path"));
            }
            let authored = path.path.segments.iter().map(|segment| segment.ident.to_string()).collect::<Vec<_>>().join("::");
            let reference = llmlang_spg::canonical_ast::resolve_retained_package_call(&authored, qualified.imports, qualified.references.iter())
                .map_err(|error| diagnostic(path.span(), error))?;
            let arguments = call.args.iter().map(|arg| expression_with_calls(arg, context)).collect::<Result<Vec<_>>>()?;
            Ok(json!({"package_call": reference, "arguments": arguments}))
        }
        Expr::Unsafe(scope) if context.active_size && scope.attrs.is_empty() => {
            // A bare spelling has no selected package slot. In particular
            // never guess a syscall provider from the operation name.
            if let [Stmt::Expr(Expr::Call(call), None)] = scope.block.stmts.as_slice() {
                if let Expr::Path(path) = call.func.as_ref() {
                    if let Some(name) = path.path.get_ident().filter(|_| {
                        call.attrs.is_empty() && path.attrs.is_empty() && path.qself.is_none()
                    }) {
                        return Err(diagnostic(expr.span(), format!(
                            "unsafe call {name} lacks a qualified selected interface and checked operand contract"
                        )));
                    }
                }
            }
            Err(diagnostic(expr.span(), "unsafe operation requires a checked ABI call site"))
        }
        _ => Err(diagnostic(expr.span(), "unsupported scalar expression")),
    }
}

pub(super) fn exact_hash(expr: Option<&Expr>, span: Span, role: &str) -> Result<String> {
    if let Some(Expr::Lit(literal)) = expr {
        if let Lit::Str(text) = &literal.lit {
            let hash = text.value();
            if literal.attrs.is_empty()
                && hash.len() == 64
                && hash
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Ok(hash);
            }
        }
    }
    Err(diagnostic(
        expr.map_or(span, Spanned::span),
        format!("call requires a literal {role} hash"),
    ))
}

/// Emit Rust for the same checked operations supplied to the verifier.
pub(super) fn compile(body: &Value) -> Result<Block> {
    compile_with_polls(body, BTreeMap::new())
}

/// Await only the exact top-level call at its checked AST statement.
/// Arguments are evaluated normally before polling the resulting future.
pub(super) fn compile_with_polls(body: &Value, mut polls: super::unified_computation::Polls) -> Result<Block> {
    use proc_macro2::TokenStream;
    use quote::quote;

    fn operand(value: &Value) -> Result<TokenStream> {
        expression(value, None)
    }

    fn expression(value: &Value, poll: Option<super::unified_computation::Activation>) -> Result<TokenStream> {
        use super::unified_computation::Activation::*;
        if let Some(Transfer(id)) = poll {
            if *value != serde_json::json!(["var", format!("v{id}")]) {
                return Err(validation("native move changed its binding"));
            }
            return operand(value);
        }
        if matches!(poll, Some(Branch(..))) {
            return Err(validation("lost an activation branch"));
        }
        if let Some(Resume(id)) = poll {
            if *value != serde_json::json!(["var",format!("v{id}")]) {
                return Err(validation("native resume changed its binding"));
            }
            let future = operand(value)?;
            return Ok(quote!(#future.await?));
        }
        if let Some(Immediate(pin) | Construct(pin)) = &poll {
            if value["callee_impl_hash"] != pin.impl_hash || value["required_contract_hash"] != pin.required_contract_hash {
                return Err(validation("native await changed its exact call"));
            }
        }
        if value.is_object() {
            if value.get("package_call").is_some() {
                return Err(validation("package calls require resolved provider compatibility"));
            }
            let callee = value["callee_impl_hash"]
                .as_str()
                .ok_or_else(|| validation("missing call implementation"))?;
            let symbol = super::native::source_symbol(callee);
            let arguments = value["arguments"]
                .as_array()
                .ok_or_else(|| validation("missing call arguments"))?
                .iter()
                .map(operand)
                .collect::<Result<Vec<_>>>()?;
            if matches!(poll, Some(Construct(_))) {
                return Ok(quote!(#symbol(#(#arguments),*)));
            }
            let wait = poll.map(|_| quote!(.await));
            return Ok(quote!(#symbol(#(#arguments),*)#wait?));
        }
        match value.as_array().map(Vec::as_slice) {
            Some([tag, elements]) if tag == "array" => {
                let items = elements.as_array().ok_or_else(|| validation("missing array initializer"))?
                    .iter().map(operand).collect::<Result<Vec<_>>>()?;
                Ok(quote!([#(#items),*]))
            }
            Some([tag, name]) if tag == "len" => {
                let name = local_name(name)?;
                Ok(quote!((#name.len() as u64)))
            }
            Some([tag, name, index]) if tag == "index" => {
                let name = local_name(name)?;
                let index = operand(index)?;
                Ok(quote!(*#name.get((#index) as usize).ok_or(LlmlangError::InvalidInput)?))
            }
            Some([tag, target, mode, _, _, value]) if tag == "integer_conversion" => {
                let value = operand(value)?;
                let target = target
                    .as_str()
                    .and_then(rust_integer)
                    .ok_or_else(|| validation("invalid integer conversion target"))?;
                match mode.as_str() {
                    Some("proof" | "disable") => Ok(quote!((#value) as #target)),
                    Some("runtime") => Ok(quote!(#target::try_from(#value)
                        .map_err(|_| LlmlangError::ArithmeticOverflow)?)),
                    _ => Err(validation("invalid integer conversion mode")),
                }
            }
            Some([tag, value]) if tag.as_str().and_then(rust_integer).is_some() => {
                let kind = tag.as_str().unwrap();
                let name = rust_integer(kind).unwrap();
                let text = format!("{value}{name}");
                text.parse().map_err(validation)
            }
            Some([tag, value]) if tag == "bool" => {
                let value = value
                    .as_bool()
                    .ok_or_else(|| validation("invalid boolean"))?;
                Ok(quote!(#value))
            }
            Some([tag, name]) if tag == "var" => {
                let name = local_name(name)?;
                Ok(quote!(#name))
            }
            Some([tag, op, left, right]) if tag == "bin" => {
                let left = operand(left)?;
                let right = operand(right)?;
                let method = match op.as_str() {
                    Some("+") => "checked_add",
                    Some("-") => "checked_sub",
                    Some("*") => "checked_mul",
                    Some("/") => {
                        return Ok(quote!({
                            let (dividend, divisor) = (#left, #right);
                            if divisor == 0 {
                                return Err(LlmlangError::DivisionByZero);
                            }
                            dividend.checked_div(divisor).ok_or(LlmlangError::ArithmeticOverflow)?
                        }));
                    }
                    Some("&&" | "||" | "==" | "!=" | "<" | "<=" | ">" | ">=") => {
                        let op: TokenStream = op.as_str().unwrap().parse().map_err(validation)?;
                        return Ok(quote!((#left) #op (#right)));
                    }
                    _ => return Err(validation("unsupported scalar operator")),
                };
                let method = quote::format_ident!("{method}");
                Ok(quote!((#left).#method(#right).ok_or(LlmlangError::ArithmeticOverflow)?))
            }
            _ => Err(validation("invalid scalar operand")),
        }
    }

    fn local_name(value: &Value) -> Result<syn::Ident> {
        syn::parse_str(
            value
                .as_str()
                .ok_or_else(|| validation("missing local name"))?,
        )
        .map_err(validation)
    }

    fn statements(body: &Value, polls: &mut super::unified_computation::Polls) -> Result<Vec<TokenStream>> {
        body.as_array()
            .ok_or_else(|| validation("missing checked body"))?
            .iter()
            .enumerate()
            .map(|(index, stmt)| match stmt.as_array().map(Vec::as_slice) {
                Some([tag, name, index, value]) if tag == "store" => {
                    let name = local_name(name)?;
                    let index = operand(index)?;
                    let value = operand(value)?;
                    Ok(quote!({
                        let (position, updated) = ({
                            let position = (#index) as usize;
                            if position >= #name.len() { return Err(LlmlangError::InvalidInput); }
                            position
                        }, #value);
                        #name[position] = updated;
                    }))
                }
                Some([tag, name, value]) if tag == "assign" => {
                    let name = local_name(name)?;
                    let value = operand(value)?;
                    Ok(quote!(#name = #value;))
                }
                Some([tag, name, value]) if tag == "let" || tag == "let_mut" => {
                    let mutable = (tag == "let_mut").then(|| quote!(mut));
                    let name = local_name(name)?;
                    let value = expression(value, polls.remove(&index))?;
                    Ok(quote!(let #mutable #name = #value;))
                }
                Some([tag, value]) if tag == "return" => {
                    let value = expression(value, polls.remove(&index))?;
                    Ok(quote!(return Ok(#value);))
                }
                Some([tag, name]) if tag == "fail" => {
                    let variant = match name.as_str() {
                        Some("ArithmeticOverflow" | "DivisionByZero" | "InvalidInput") => {
                            local_name(name)?
                        }
                        _ => return Err(validation("unsupported error label")),
                    };
                    Ok(quote!(return Err(LlmlangError::#variant);))
                }
                Some([tag, condition, yes, no]) if tag == "if" => {
                    let condition = operand(condition)?;
                    let (mut left, mut right) = match polls.remove(&index) {
                        Some(super::unified_computation::Activation::Branch(left, right)) => (left, right),
                        None => Default::default(),
                        _ => return Err(validation("expected branch activation sites")),
                    };
                    let yes = statements(yes, &mut left)?;
                    let no = statements(no, &mut right)?;
                    if !left.is_empty() || !right.is_empty() {
                        return Err(validation("lost a branch poll"));
                    }
                    Ok(quote!(if #condition { #(#yes)* } else { #(#no)* }))
                }
                _ => Err(validation("invalid checked statement")),
            })
            .collect()
    }

    let statements = statements(body, &mut polls)?;
    if !polls.is_empty() {
        return Err(validation("lost an await in native lowering"));
    }
    syn::parse2(quote!({ #(#statements)* })).map_err(validation)
}

#[cfg(test)]
pub(crate) mod canonical_ast_tests {
    use super::*;
    use llmlang_spg::canonical_ast::{
        project_scalar_ir, AuthoredExpression, AuthoredStatement, BodyType, CheckedArithmetic,
        Comparison, ConversionMode, Expression, Pattern, Place, ScalarType, Statement,
    };

    /// Fail-closed downstream: replay, checked compilation and the Boogie
    /// emitter keep rejecting package call nodes until provider resolution
    /// reaches production (ADR-073 steps 040 and later).
    #[test]
    fn replay_rejects_package_call_bodies() {
        let reference = json!({
            "package_slot": "org.pkg", "qualified_interface": "org.pkg.io.read",
            "required_interface_hash": "ab".repeat(32),
            "required_contract_hash": "cd".repeat(32),
            "function_signature_hash": "ef".repeat(32),
        });
        let ir = json!([["return", {"package_call": reference, "arguments": []}]]);
        let program = json!({"schema": "llmlang-spg/v1", "functions": {"f": {
            "params": [], "result": "i64", "body": ir,
        }}});
        let replay = super::super::scalar_replay::evaluate(
            &program, "f", &serde_json::Map::new(), |_, _, _| Ok(()),
        ).unwrap_err();
        assert!(replay.diagnostic().contains("package call"), "{}", replay.diagnostic());
        assert!(compile(&ir).err().is_some_and(|error| error.message.contains("package call")));

        let manifest = json!({
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "language_component_registry_digest": "test-registry",
        });
        let guarantee = json!({
            "parameters": [], "requires": [],
            "ensures": [{"op": ">=", "args": [
                {"op": "variable", "name": "result", "type": "Int"},
                {"op": "literal", "value": "0", "type": "Int"},
            ]}],
            "errors": {},
        });
        let boogie_program = json!({"functions": {"caller": {
            "impl_hash": "caller-implementation", "provided_contract_hash": "caller-contract",
            "params": [], "result": "i64", "body": ir,
        }}});
        let contract = json!({"ir": guarantee, "hash": "caller-contract"});
        let contracts = json!({"caller": {"provided": contract, "public": contract}});
        let lowered = super::super::boogie_lower::lower(
            &boogie_program, &contracts, &manifest, &Default::default(),
        ).unwrap_err();
        assert!(lowered.message.contains("package call"), "{}", lowered.message);
    }

    #[test]
    fn body_identity_ignores_scalar_source_spelling() {
        let hash = |source, parameter: &str| {
            let ir = lower(source, llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION).unwrap();
            let parameters = [(parameter.to_owned(), ScalarType::I64)];
            project_scalar_ir(&parameters, ScalarType::I64, &ir)
                .unwrap()
                .body_hash()
                .unwrap()
        };
        let original = hash(
            "{ let value = input; let input = 1000; return value; }",
            "input",
        );
        let formatted = hash(
            "{
                // Copy the argument before shadowing it.
                let saved = (number);
                let number = 1_000i64;
                return (saved); /* trailing comment */
            }",
            "number",
        );
        assert_eq!(original, formatted);
        assert_ne!(
            original,
            hash(
                "{ let value = input; let input = 1000; return input; }",
                "input",
            ),
        );
    }

    #[test]
    fn array_length_cannot_bypass_a_native_slot_or_an_unbound_declaration() {
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        }).as_unified_profile().unwrap();
        let source = "{ let values = [1u8, 2u8]; return slice::len(values); }";
        let lower = |package: &Package| lower_unified_scalar(package, source, &[]);
        assert!(lower(&package).is_ok());
        package.tables.get_mut("imports").unwrap().insert("slice:native_package".into(), json!({
            "library": "slice", "type": "native_package", "version": "ab".repeat(32),
        }));
        assert!(lower(&package).is_err());
        package.tables.get_mut("imports").unwrap().clear();
        for name in ["slice.len", "slice::len"] {
            package.tables.get_mut("interfaces").unwrap().insert("prototype".into(), json!({"name":name}));
            assert!(lower(&package).is_err());
        }
    }

    #[test]
    fn qualified_source_adapter_keeps_provider_versions_out_of_identity() {
        use llmlang_spg::canonical_ast::{PackageCall, ScalarCallSignature};
        use llmlang_spg::unified_imports::{Import, ImportType};
        let reference = PackageCall {
            package_slot: "org.pkg".into(), qualified_interface: "org.pkg.io.read".into(),
            required_interface_hash: "ab".repeat(32), required_contract_hash: "cd".repeat(32),
            function_signature_hash: "ef".repeat(32),
        };
        let packages = BTreeMap::from([(reference.clone(), ScalarCallSignature {
            parameters: vec![ScalarType::I64], result: ScalarType::I64,
        })]);
        let imports = |version: &str| vec![Import {
            library: "org.pkg".into(), kind: ImportType::NativePackage, version: Some(version.into()),
        }];
        let project = |source: &str, version: &str| project_canonical_source_with_references(
            llmlang_spg::FunctionSignature { typed: json!({"parameters":[{"name":"a","type":"I64"}],"result":"I64"}) },
            source, llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION, &imports(version), &BTreeMap::new(), &packages, &BTreeMap::new());
        let source = "{ let b = org::pkg::io::read(a); return org::pkg::io::read(b); }";
        let a = project(source, &"01".repeat(32)).unwrap();
        let b = project(source, &"02".repeat(32)).unwrap();
        assert_eq!(a.body_hash().unwrap(), b.body_hash().unwrap());
        let Statement::Let { initializer: Expression::PackageCall { reference: actual, .. }, .. } = &a.statements[0] else {
            panic!("expected package call");
        };
        assert_eq!(actual, &reference);
        assert!(project("{ return read(a); }", &"01".repeat(32)).is_err());
        assert!(project("{ return alias::io::read(a); }", &"01".repeat(32)).is_err());
        assert!(project("{ return org::pkg::io::read(true); }", &"01".repeat(32)).is_err());
        assert!(lower(source, llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION).is_err());
    }

    #[test]
    fn canonical_source_size_of_keeps_exact_revision_and_defers_numeric_size() {
        use llmlang_spg::canonical_ast::{ExactLayoutQuery, Expression, LayoutQueryKind};
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let wide = package.stage_structure(&serde_json::from_value(json!({
            "name": "records.Wide", "parents": [], "copy_policy": "forbidden",
            "fields": [{"name": "value", "type": "I64"}],
        })).unwrap()).unwrap();
        let split = package.stage_structure(&serde_json::from_value(json!({
            "name": "records.Split", "parents": [], "copy_policy": "forbidden",
            "fields": [{"name": "low", "type": "I32"}, {"name": "high", "type": "I32"}],
        })).unwrap()).unwrap();
        let wide_hash = package.tables["structures"][&wide]["type_hash"].as_str().unwrap().to_owned();
        let split_hash = package.tables["structures"][&split]["type_hash"].as_str().unwrap().to_owned();
        // Both revisions carry the same numeric size under distinct identities.
        let graph = llmlang_spg::Graph::from_package(&package).unwrap();
        assert_eq!(graph.c_structure_layout(&wide_hash).unwrap().size, 8);
        assert_eq!(graph.c_structure_layout(&split_hash).unwrap().size, 8);
        let signature = || llmlang_spg::FunctionSignature { typed: json!({"parameters": [], "result": "U64"}) };
        let source = |pin: &str| format!("{{ return size_of::<Record_{pin}>(); }}");
        let catalog = |pin: &str, admit: bool| {
            let ir = lower(&source(pin), llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION).unwrap();
            exact_layout_query_catalog(&package, &ir, |_query| if admit { Ok(()) }
                else { Err(llmlang_spg::Error::Invalid("unadmitted record revision".into())) })
                .map(|catalog| (ir, catalog.get(pin).cloned().unwrap()))
                .map(|(ir, query)| (ir, BTreeMap::from([(pin.to_owned(), query)])))
        };
        let (wide_ir, wide_layouts) = catalog(&wide, true).unwrap();
        let project = |pin: &str, layouts: &BTreeMap<String, ExactLayoutQuery>| {
            project_canonical_source_with_references(signature(), &source(pin),
                llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                &[], &BTreeMap::new(), &BTreeMap::new(), layouts)
        };
        let body = project(&wide, &wide_layouts).unwrap();
        let llmlang_spg::canonical_ast::Statement::Return {
            value: Expression::LayoutQuery { reference },
        } = &body.statements[0] else {
            panic!("expected an exact layout query");
        };
        assert_eq!(reference, &ExactLayoutQuery {
            kind: LayoutQueryKind::Size, type_hash: wide_hash.clone(),
        });
        // Equal numeric size, distinct record revisions: distinct BodyHash.
        let (_, split_layouts) = catalog(&split, true).unwrap();
        let split_body = project(&split, &split_layouts).unwrap();
        assert_ne!(body.body_hash().unwrap(), split_body.body_hash().unwrap());
        // Unresolvable record revisions fail closed at authoring.
        assert!(catalog("ab".repeat(32).as_str(), true).is_err());
        assert!(catalog(&wide, false).is_err());
        assert!(project_canonical_source_with_references(signature(), &source(&wide),
            llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &[], &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new()).is_err());
        // The lowered IR carries only the authored pin, never the type hash.
        assert_eq!(wide_ir, json!([["return", {"exact_layout_size": wide}]]));
    }

    #[test]
    fn canonical_direct_source_call_retains_exact_pins() {
        use llmlang_spg::canonical_ast::{project_scalar_ir_with_calls, DirectCall, ScalarCallSignature};
        let implementation = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let source = format!("{{ return call({:?}, {:?}, a, 2); }}", implementation, contract);
        let ir = lower(&source, llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION).unwrap();
        let signature = ScalarCallSignature { parameters: vec![ScalarType::I64, ScalarType::I64], result: ScalarType::I64 };
        let catalog = BTreeMap::from([((implementation.clone(), contract.clone()), signature.clone())]);
        let body = project_scalar_ir_with_calls(&[("a".into(), ScalarType::I64)], ScalarType::I64, &ir, &catalog).unwrap();
        assert_eq!(body.statements, vec![Statement::Return { value: Expression::DirectCall {
            reference: DirectCall { impl_hash: implementation, required_contract_hash: contract },
            signature: signature.into(),
            arguments: vec![Expression::Binding { id: 0 }, Expression::I64 { value: 2 }],
        }}]);
    }

    #[test]
    fn canonical_explicit_failure_preserves_label_and_branch_position() {
        use llmlang_spg::canonical_ast::ScalarError;
        let params = [("flag".to_owned(), ScalarType::Bool)];
        for (label, error) in [
            ("ArithmeticOverflow", ScalarError::ArithmeticOverflow),
            ("DivisionByZero", ScalarError::DivisionByZero),
            ("InvalidInput", ScalarError::InvalidInput),
        ] {
            let source = format!("{{ if flag {{ return builtin__fail({:?}); }} return 7; }}", label);
            let ir = lower(&source, llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION).unwrap();
            let body = project_scalar_ir(&params, ScalarType::I64, &ir).unwrap();
            let Statement::If { then_branch, else_branch, .. } = &body.statements[0] else {
                panic!("expected conditional exit");
            };
            assert_eq!(then_branch.as_slice(), &[Statement::Fail { error }]);
            assert!(else_branch.is_empty());
            let program = json!({"schema":"llmlang-spg/v1","functions":{"f":{
                "params":[["flag","bool"]],"result":"i64","body":ir
            }}});
            for flag in [true, false] {
                let args = json!({"flag":flag});
                let replay = super::super::scalar_replay::evaluate(
                    &program, "f", args.as_object().unwrap(), |_, _, _| Ok(())
                ).unwrap_or_else(|error| panic!("{}", error.diagnostic()));
                let expected = if flag { json!({"value":null,"error":label}) }
                    else { json!({"value":7,"error":null}) };
                assert_eq!(replay, expected);
            }
        }
    }

    #[test]
    fn canonical_source_retains_callable_boundary_before_proof_projection() {
        use llmlang_spg::canonical_ast::ScalarCallableForm;
        let signature = |result: &str| llmlang_spg::FunctionSignature {
            typed: json!({"parameters":[{"name":"a","type":"I64"}],"result":result}),
        };
        let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let project = |result, source, form| {
            let body = project_canonical_source(signature(result), source, edition).unwrap();
            let ir = match form {
                ScalarCallableForm::OverflowOption => lower_overflow_option(source),
                _ => lower(source, edition),
            }.unwrap();
            let proof = project_scalar_ir(&[("a".into(), ScalarType::I64)], ScalarType::I64, &ir)
                .unwrap().with_callable_form(form).unwrap();
            assert_eq!(proof.body_hash().unwrap(), body.body_hash().unwrap(), "{source}");
            body
        };
        let ordinary = project("I64", "{ return a + 1; }", ScalarCallableForm::Ordinary);
        let total = project("I64", "{ total_scalar({ return a + 1; }) }", ScalarCallableForm::Total);
        let option = project("Option<I64>", "{ return try_arithmetic(a + 1); }", ScalarCallableForm::OverflowOption);
        assert_eq!(ordinary.statements, total.statements);
        assert_eq!(ordinary.statements, option.statements);
        assert_eq!(ordinary.callable_form, ScalarCallableForm::Ordinary);
        assert_eq!(total.callable_form, ScalarCallableForm::Total);
        assert_eq!(option.callable_form, ScalarCallableForm::OverflowOption);
        assert_ne!(ordinary.body_hash().unwrap(), total.body_hash().unwrap());
        assert_ne!(total.body_hash().unwrap(), option.body_hash().unwrap());
        assert!(project_canonical_source(signature("Option<I64>"), "{ return try_arithmetic(a / 1); }", edition).is_err());
        assert!(project_canonical_source(signature("I64"), "{ return try_arithmetic(a + 1); }", edition).is_err());
        assert!(project_canonical_source(signature("Option<U64>"), "{ return try_arithmetic(a + 1); }", edition).is_err());
    }

    #[test]
    fn canonical_integer_conversion_preserves_policy_and_replay_outcomes() {
        for (initializer, mode) in [
            ("a", ConversionMode::Proof),
            ("narrow_u8(a, runtime)", ConversionMode::Runtime),
            ("narrow_u8(a, disable)", ConversionMode::Disable),
        ] {
            let source = format!("{{ let b: U8 = {}; return b; }}", initializer);
            let ir = lower(&source, llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION).unwrap();
            let params = [("a".to_owned(), ScalarType::I64)];
            let body = project_scalar_ir(&params, ScalarType::U8, &ir).unwrap();
            assert_eq!(body.statements[0], Statement::Let {
                id: 1, ty: llmlang_spg::canonical_ast::BodyType::Scalar(ScalarType::U8),
                initializer: Expression::IntegerConversion {
                    source: ScalarType::I64, target: ScalarType::U8, mode,
                    operand: Box::new(Expression::Binding { id: 0 }),
                },
            });
            let reformatted = format!("{{\n // shift diagnostic position\n let b: U8 = {}; return b; }}", initializer);
            let shifted = lower(&reformatted, llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION).unwrap();
            assert_eq!(body.body_hash().unwrap(),
                project_scalar_ir(&params, ScalarType::U8, &shifted).unwrap().body_hash().unwrap());
            let program = json!({"schema":"llmlang-spg/v1","functions":{"f":{
                "params":[["a","i64"]],"result":"u8","body":ir
            }}});
            for a in [i64::MIN, -1, 0, 255, 256, i64::MAX] {
                let args = json!({"a":a});
                let replay = super::super::scalar_replay::evaluate(
                    &program, "f", args.as_object().unwrap(), |_, _, _| Ok(())
                );
                if (0..=255).contains(&a) {
                    assert_eq!(replay.unwrap_or_else(|error| panic!("{}", error.diagnostic())),
                        json!({"value":a,"error":null}));
                } else {
                    match mode {
                        ConversionMode::Proof => assert!(matches!(replay,
                            Err(super::super::scalar_replay::ReplayError::Narrowing { .. }))),
                        ConversionMode::Runtime => assert_eq!(
                            replay.unwrap_or_else(|error| panic!("{}", error.diagnostic())),
                            json!({"value":null,"error":"ArithmeticOverflow"})),
                        ConversionMode::Disable => assert_eq!(
                            replay.unwrap_or_else(|error| panic!("{}", error.diagnostic())),
                            json!({"value":a.rem_euclid(256),"error":null})),
                    }
                }
            }
        }
    }

    #[test]
    fn signed_literals_in_repeats_and_assignments() {
        let parse = |elements: &str| lower_unified(
            &format!("{{ let mut fds = [{elements}]; return fds[0]; }}"),
            llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        );
        for literal in ["-1_i32", "-2147483648i32", "-128i8", "-32768i16"] {
            assert_eq!(
                parse(&format!("{literal}; 2")).unwrap(),
                parse(&format!("{literal}, {literal}")).unwrap(),
            );
        }
        assert_eq!(parse("(-((128i8))); (2)").unwrap(), parse("-128i8, -128i8").unwrap());
        for invalid in ["-1_u32", "-2147483649i32", "-fds", "-read()", "-(1 + 1)", "--1", "((read()))"] {
            assert!(parse(&format!("{invalid}; 2")).is_err(), "{invalid}");
        }
        for count in ["0", "257", "2u32", "(2 + 1)"] {
            assert!(parse(&format!("-1_i32; {count}")).is_err(), "{count}");
        }
        let write = |body: &str| lower_unified(body, llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION);
        assert_eq!(
            write("{ let mut a = [0i8]; a[0] = -(127); a[0] += -1; return a[0]; }").unwrap(),
            write("{ let mut a = [0i8]; a[0] = -127i8; a[0] = a[0] + -1i8; return a[0]; }").unwrap(),
        );
        for (ty, min) in [("i8", "-128"), ("i64", "-9223372036854775808")] {
            let ir = write(&format!("{{ let mut x = 0{ty}; x = ({min}); return x; }}")).unwrap();
            assert_eq!(ir[1][2], json!([ty, min.parse::<i64>().unwrap()]));
        }
        for body in ["{ let mut x = 0i8; x = -129; return x; }", "{ let mut x = 0u8; x = -1; return x; }"] {
            assert!(write(body).is_err());
        }
    }

    #[test]
    fn canonical_fixed_width_source_literals_match_replay() {
        for (kind, ty, literal, expected) in [
            ("i8", ScalarType::I8, "-128i8", json!(-128)),
            ("i16", ScalarType::I16, "-32768i16", json!(-32768)),
            ("i32", ScalarType::I32, "-2147483648i32", json!(i32::MIN)),
            ("u8", ScalarType::U8, "255u8", json!(255)),
            ("u16", ScalarType::U16, "65535u16", json!(65535)),
            ("u32", ScalarType::U32, "4294967295u32", json!(u32::MAX)),
            ("u64", ScalarType::U64, "18446744073709551615u64", json!(u64::MAX)),
        ] {
            let source = format!("{{ return {}; }}", literal);
            let ir = lower(&source, llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION).unwrap();
            let body = project_scalar_ir(&[], ty, &ir).unwrap();
            assert_eq!(body.statements, vec![Statement::Return {
                value: Expression::Integer { ty, value: expected.to_string() },
            }]);
            let program = json!({"schema":"llmlang-spg/v1","functions":{"f":{
                "params":[],"result":kind,"body":ir
            }}});
            let args = json!({});
            let replay = super::super::scalar_replay::evaluate(
                &program, "f", args.as_object().unwrap(), |_, _, _| Ok(())
            ).unwrap_or_else(|error| panic!("{}", error.diagnostic()));
            assert_eq!(replay, json!({"value":expected,"error":null}));
        }
    }

    #[test]
    fn canonical_checked_i64_arithmetic_agrees_with_replay() {
        for (symbol, expected_op) in [
            ("+", CheckedArithmetic::Add), ("-", CheckedArithmetic::Subtract),
            ("*", CheckedArithmetic::Multiply), ("/", CheckedArithmetic::Divide),
        ] {
            let source = format!("{{ return a {} b; }}", symbol);
            let ir = lower(&source, llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION).unwrap();
            let parameters = [("a".to_owned(), ScalarType::I64), ("b".to_owned(), ScalarType::I64)];
            let body = project_scalar_ir(&parameters, ScalarType::I64, &ir).unwrap();
            let [Statement::Return { value: Expression::CheckedArithmetic { operator, left, right } }] =
                body.statements.as_slice() else { panic!("expected checked arithmetic"); };
            assert_eq!(*operator, expected_op);
            assert_eq!(**left, Expression::Binding { id: 0 });
            assert_eq!(**right, Expression::Binding { id: 1 });
            let program = json!({"schema":"llmlang-spg/v1","functions":{"f":{
                "params":[["a","i64"],["b","i64"]],"result":"i64","body":ir
            }}});
            for (a, b) in [(7, 2), (-7, 2), (0, 0), (i64::MAX, 1),
                (i64::MIN, 1), (i64::MIN, -1), (i64::MAX, 2), (i64::MIN, 2)] {
                let value = match operator {
                    CheckedArithmetic::Add => a.checked_add(b),
                    CheckedArithmetic::Subtract => a.checked_sub(b),
                    CheckedArithmetic::Multiply => a.checked_mul(b),
                    CheckedArithmetic::Divide => a.checked_div(b),
                        CheckedArithmetic::Remainder => a.checked_rem(b),
                };
                let expected = match value {
                    Some(value) => json!({"value":value,"error":null}),
                    None if *operator == CheckedArithmetic::Divide && b == 0 =>
                        json!({"value":null,"error":"DivisionByZero"}),
                    None => json!({"value":null,"error":"ArithmeticOverflow"}),
                };
                let args = json!({"a":a,"b":b});
                let replay = super::super::scalar_replay::evaluate(
                    &program, "f", args.as_object().unwrap(), |_, _, _| Ok(())
                ).unwrap_or_else(|error| panic!("{}", error.diagnostic()));
                assert_eq!(replay, expected, "{} {} {}", a, symbol, b);
            }
        }
    }

    /// The fixture call harness of the interface-call evaluation: the
    /// resolver supplies the projected statements of one pinned callee by
    /// its implementation hash, so the estimator can interpret bodies that
    /// call the candidate's own functions.
    pub(crate) trait InterfaceCalls {
        fn resolve(&self, implementation: &str) -> Option<(&[Statement], usize)>;

        /// Supply a checked scalar outcome without hiding evaluation order.
        fn checked_call(
            &self, _reference: &llmlang_spg::canonical_ast::DirectCall, _arguments: &[Value],
        ) -> Value {
            panic!("no checked scalar provider for this fixture")
        }

        /// Supply a borrow-only direct provider for a fixture with shared views.
        fn borrowed_call(
            &self, _reference: &llmlang_spg::canonical_ast::DirectCall, _arguments: &[Value],
        ) -> Value {
            panic!("no borrowed direct provider for this fixture")
        }

        /// Execute a resolved package call in a fixture that supplies its provider semantics.
        fn package_call(
            &self, _reference: &llmlang_spg::canonical_ast::PackageCall, _arguments: &mut [Value],
        ) -> Value {
            panic!("no package provider semantics for this fixture")
        }
    }

    /// The call-free evaluator: every interface call panics.
    struct NoCalls;

    impl InterfaceCalls for NoCalls {
        fn resolve(&self, _implementation: &str) -> Option<(&[Statement], usize)> {
            None
        }
    }

    /// The initialized elements of one owner-shaped fixture value: the
    /// vector spelling carries its elements directly, the allocation
    /// spelling carries them under `initialized`.
    fn owner_elements(value: &Value) -> &Vec<Value> {
        if let Some(elements) = value.get("vector").and_then(Value::as_array) {
            return elements;
        }
        value.get("allocation")
            .and_then(|allocation| allocation.get("initialized"))
            .and_then(Value::as_array)
            .expect("fixture owner values carry their initialized elements")
    }

    /// Whether one fixture value carries an owner shape.
    fn is_owner_value(value: &Value) -> bool {
        value.get("vector").is_some() || value.get("allocation").is_some()
    }

    /// The storage elements of one owner value, for the shared view pass.
    fn owner_view(value: Value) -> Value {
        match value {
            Value::Array(_) => value,
            value if value.get("vector").is_some() => value["vector"].clone(),
            value if value.get("allocation").is_some() => value["allocation"]["initialized"].clone(),
            value => value,
        }
    }

    /// Evaluate the canonical scalar nodes of the branch fixture
    /// independently of the projection and of the replay engine. Owner
    /// bindings mutate in place through the allocation operations, and
    /// interface calls resolve through the fixture harness.
    fn expression(
        expr: &Expression,
        bindings: &mut BTreeMap<u32, Value>,
        calls: &dyn InterfaceCalls,
    ) -> Value {
        use llmlang_spg::canonical_ast::{ConversionMode::Proof, ScalarType::{I32, U8, Usize}};
        match expr {
            Expression::Bool { value } => json!(value),
            Expression::I64 { value } => json!(value),
            Expression::ByteString { bytes, length } => {
                assert_eq!(*length, bytes.len() as u64);
                json!(bytes)
            }
            Expression::IntegerConversion {
                source: llmlang_spg::canonical_ast::ScalarType::U8,
                target: llmlang_spg::canonical_ast::ScalarType::Usize,
                operand, ..
            } => {
                let byte = number_of(&expression(operand, bindings, calls));
                json!(u8::try_from(byte).expect("fixture byte conversion is lossless"))
            }
            Expression::IntegerConversion { source: Usize, target: I32, mode: Proof, operand } => {
                let value = number_of(&expression(operand, bindings, calls));
                json!(i32::try_from(value).expect("fixture index fits I32"))
            }
            Expression::IntegerConversion { source: U8, target: I32, mode: Proof, operand } => {
                let value = number_of(&expression(operand, bindings, calls));
                json!(i32::from(u8::try_from(value).expect("fixture reader source fits U8")))
            }
            Expression::IntegerConversion { source: I32, target: Usize, mode: Proof, operand } => {
                let value = number_of(&expression(operand, bindings, calls));
                let value = i32::try_from(value).expect("fixture stride payload fits I32");
                json!(u64::try_from(value).expect("fixture stride payload is nonnegative"))
            }
            Expression::IntegerConversion { source: I32, target: U8, mode: Proof, operand } => {
                let value = number_of(&expression(operand, bindings, calls));
                json!(u8::try_from(value).expect("fixture reader payload fits U8"))
            }
            Expression::PackageCall { reference, signature, arguments } => {
                let llmlang_spg::canonical_ast::PackageCallSignature::Specialized {
                    argument_roles, ..
                } = signature else { panic!("fixture package call must be specialized"); };
                let mut values: Vec<_> = arguments.iter()
                    .map(|argument| expression(argument, bindings, calls)).collect();
                let result = calls.package_call(reference, &mut values);
                for (argument, (role, value)) in arguments.iter().zip(argument_roles.iter().zip(values)) {
                    if *role == llmlang_spg::canonical_ast::ArgumentRole::Exclusive {
                        let Expression::Binding { id } = argument
                        else { panic!("fixture exclusive argument must name its owner"); };
                        bindings.insert(*id, value);
                    }
                }
                result
            }
            Expression::DirectCall {
                reference, signature: llmlang_spg::canonical_ast::DirectCallSignature::Scalar(_),
                arguments,
            } => {
                let (body, arity) = calls.resolve(&reference.impl_hash).expect("exact scalar fixture provider");
                assert_eq!(arguments.len(), arity);
                let inputs = arguments.iter().enumerate()
                    .map(|(index, argument)| (index as u32, expression(argument, bindings, calls)))
                    .collect();
                run_with_calls(body, inputs, calls).0.expect("fixture scalar provider returns a value")
            }
            Expression::DirectCall {
                reference, signature: llmlang_spg::canonical_ast::DirectCallSignature::Checked { .. },
                arguments,
            } => {
                let values: Vec<_> = arguments.iter()
                    .map(|argument| expression(argument, bindings, calls)).collect();
                calls.checked_call(reference, &values)
            }
            Expression::DirectCall {
                reference, signature: llmlang_spg::canonical_ast::DirectCallSignature::Borrowed { argument_roles, .. },
                arguments,
            } => {
                assert!(!argument_roles.contains(&llmlang_spg::canonical_ast::ArgumentRole::Exclusive),
                    "the fixture does not simulate exclusive direct calls");
                let values: Vec<_> = arguments.iter()
                    .map(|argument| expression(argument, bindings, calls)).collect();
                calls.borrowed_call(reference, &values)
            }
            Expression::Constant { .. } | Expression::IntegerConversion { .. } | Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } | Expression::LayoutQuery { .. }
            | Expression::RecordLiteral { .. }
            | Expression::MethodCall { .. }
            | Expression::FloatLiteral { .. } | Expression::FloatArithmetic { .. }
            | Expression::FloatNegate { .. } | Expression::FloatCompare { .. }
            | Expression::GuardedFloat { .. } | Expression::FloatCast { .. } | Expression::FloatToBits { .. }
            | Expression::FloatFromBits { .. } | Expression::F80FromWords { .. }
            | Expression::F80SignExponent { .. } | Expression::F80Significand { .. }
            | Expression::WordCast { .. } | Expression::U128 { .. }
            | Expression::Ok { .. } | Expression::Err { .. }
            | Expression::Try { .. }
            | Expression::Await { .. } | Expression::CallbackCall { .. }
            | Expression::Closure { .. }
            | Expression::FloatDirectCall { .. } | Expression::PrimitiveCall { .. }
            | Expression::WordShift { .. } | Expression::DynamicWordShift { .. }
            | Expression::BitwiseAnd { .. } | Expression::BitwiseOr { .. }
            | Expression::BitwiseXor { .. } | Expression::BitwiseNot { .. }
            | Expression::SimdLoad { .. } | Expression::SimdAddSat { .. }
            | Expression::SimdStore { .. } | Expression::VectorFromArray { .. }
            | Expression::VectorToArray { .. } | Expression::CpuSupports { .. }
            | Expression::AsmXmmU64 { .. } | Expression::AsmXmmV128 { .. }
            | Expression::AsmRegU32 { .. }
            => panic!("expression outside branch fixture"),
            // The iterator constructors evaluate to the inert fixture
            // marker: no admitted node consumes an iterator, so the value
            // is carried but never read. The pull semantics are checked by
            // the pull-step harness below.
            Expression::FromFn { .. } | Expression::IntoIter { .. } => {
                json!({"iterator": true})
            }
            Expression::Integer { value, .. } => {
                let number = value.parse::<u64>().map(i128::from)
                    .or_else(|_| value.parse::<i128>())
                    .expect("fixture integer literals are exact");
                json!(number)
            }
            Expression::Some { operand } => json!({"some": expression(operand, bindings, calls)}),
            Expression::None { .. } => json!({"none": null}),
            Expression::SomeInteger { operand, .. } => {
                json!({"some": expression(operand, bindings, calls)})
            }
            Expression::OptionNone { .. } => json!({"none": null}),
            Expression::FieldAccess { base, field, .. } => {
                let base = expression(base, bindings, calls);
                base.as_object().expect("fixture record bases are objects")
                    [field.as_str()].clone()
            }
            Expression::LogicalAnd { left, right } => json!(
                expression(left, bindings, calls).as_bool().unwrap()
                    && expression(right, bindings, calls).as_bool().unwrap()
            ),
            Expression::LogicalOr { left, right } => json!(
                expression(left, bindings, calls).as_bool().unwrap()
                    || expression(right, bindings, calls).as_bool().unwrap()
            ),
            Expression::LogicalNot { operand } => {
                json!(!expression(operand, bindings, calls).as_bool().unwrap())
            }
            Expression::SliceLen { operand } => {
                let value = expression(operand, bindings, calls);
                match value {
                    Value::Array(elements) => json!(elements.len()),
                    owner if is_owner_value(&owner) => json!(owner_elements(&owner).len()),
                    value => json!(value.as_array().map(Vec::len)),
                }
            }
            Expression::Index { base, index } => {
                let base = expression(base, bindings, calls);
                let position = expression(index, bindings, calls).as_u64()
                    .expect("fixture indices are usize") as usize;
                base.as_array().expect("fixture bases are arrays")[position].clone()
            }
            Expression::RangeSlice { base, start, end } => {
                let base = expression(base, bindings, calls);
                let start = expression(start, bindings, calls).as_u64()
                    .expect("fixture bounds are usize") as usize;
                let end = match end {
                    Some(end) => expression(end, bindings, calls).as_u64()
                        .expect("fixture bounds are usize") as usize,
                    None => owner_elements(&base).len().max(base.as_array().map(Vec::len).unwrap_or(0)),
                };
                match base {
                    Value::Array(elements) => Value::Array(elements[start..end].to_vec()),
                    owner => Value::Array(owner_elements(&owner)[start..end].to_vec()),
                }
            }
            // The allocation family over the owner-shaped fixture values.
            Expression::Values { capacity } => {
                let capacity = expression(capacity, bindings, calls).as_u64()
                    .expect("fixture capacities are usize");
                json!({"allocation": {"initialized": [], "capacity": capacity}})
            }
            Expression::TryValues { capacity } => {
                let capacity = expression(capacity, bindings, calls).as_u64()
                    .expect("fixture capacities are usize");
                json!({"some": {"allocation": {"initialized": [], "capacity": capacity}}})
            }
            Expression::Push { owner, value } => {
                let owner_value = expression(owner, bindings, calls);
                let byte = expression(value, bindings, calls);
                let allocation = owner_value.get("allocation")
                    .expect("push mutates an allocation fixture value");
                let initialized = allocation["initialized"].as_array()
                    .expect("fixture allocations carry their elements").clone();
                let capacity = allocation["capacity"].as_u64()
                    .expect("fixture allocations carry their capacity");
                if initialized.len() as u64 >= capacity {
                    return json!({"err": byte});
                }
                let mut initialized = initialized;
                initialized.push(byte);
                let mutated = json!({
                    "allocation": {"initialized": initialized, "capacity": capacity},
                });
                if let Expression::Binding { id } = owner.as_ref() {
                    bindings.insert(*id, mutated.clone());
                }
                json!({"ok": null})
            }
            Expression::Pop { owner } => {
                let owner_value = expression(owner, bindings, calls);
                let allocation = owner_value.get("allocation")
                    .expect("pop mutates an allocation fixture value");
                let initialized = allocation["initialized"].as_array()
                    .expect("fixture allocations carry their elements").clone();
                let capacity = allocation["capacity"].as_u64()
                    .expect("fixture allocations carry their capacity");
                let mut initialized = initialized;
                let popped = initialized.pop();
                let mutated = json!({
                    "allocation": {"initialized": initialized, "capacity": capacity},
                });
                if let Expression::Binding { id } = owner.as_ref() {
                    bindings.insert(*id, mutated.clone());
                }
                match popped {
                    Some(byte) => json!({"some": byte}),
                    None => json!({"none": null}),
                }
            }
            Expression::Len { owner } => {
                json!(owner_elements(&expression(owner, bindings, calls)).len())
            }
            Expression::Capacity { owner } => {
                let owner_value = expression(owner, bindings, calls);
                json!(owner_value.get("allocation")
                    .and_then(|allocation| allocation.get("capacity"))
                    .and_then(Value::as_u64)
                    .expect("fixture allocations carry their capacity"))
            }
            Expression::IntoUtf8 { .. } => panic!("UTF-8 ownership is outside the scalar fixture evaluator"),
            Expression::IntoValues { owner } => {
                let owner_value = expression(owner, bindings, calls);
                if let Expression::Binding { id } = owner.as_ref() {
                    // The consumption moves the owner: the binding keeps its
                    // last state for the fixture harness, and the produced
                    // vector carries the elements.
                    bindings.insert(*id, owner_value.clone());
                }
                match owner_value {
                    value if value.get("allocation").is_some() => json!({"vector": value["allocation"]["initialized"]}),
                    value if value.get("vector").is_some() => value,
                    _ => panic!("into_values consumes an allocation fixture value"),
                }
            }
            Expression::InterfaceCall { reference, arguments, argument_roles, .. } => {
                let (callee_statements, arity) = calls.resolve(&reference.impl_hash)
                    .expect("fixture interface calls resolve through the harness");
                assert_eq!(arity, arguments.len(), "fixture call arity");
                let mut callee_bindings = BTreeMap::new();
                for (index, argument) in arguments.iter().enumerate() {
                    let role = argument_roles.get(index).copied()
                        .unwrap_or(llmlang_spg::canonical_ast::ArgumentRole::Value);
                    let value = expression(argument, bindings, calls);
                    // A shared view pass lends the owner storage; an
                    // exclusive pass keeps the owner state for the
                    // copy-back below.
                    let value = if role == llmlang_spg::canonical_ast::ArgumentRole::Shared
                        && is_owner_value(&value)
                    {
                        owner_view(value)
                    } else {
                        value
                    };
                    callee_bindings.insert(index as u32, value);
                }
                let (result, final_bindings) =
                    run_with_calls(callee_statements, callee_bindings, calls);
                // The exclusively borrowed arguments keep the callee's
                // final owner state in the caller's bindings.
                for (index, role) in argument_roles.iter().enumerate() {
                    if *role == llmlang_spg::canonical_ast::ArgumentRole::Exclusive {
                        if let Expression::Binding { id } = &arguments[index] {
                            if let Some(value) = final_bindings.get(&(index as u32)) {
                                bindings.insert(*id, value.clone());
                            }
                        }
                    }
                }
                result.expect("fixture interface calls return")
            }
            Expression::ArrayLiteral { elements, .. } => json!(
                elements.iter().map(|element| expression(element, bindings, calls))
                    .collect::<Vec<_>>()
            ),
            Expression::Binding { id } => bindings[id].clone(),
            Expression::CheckedArithmetic { operator, left, right } => {
                let left = number_of(&expression(left, bindings, calls));
                let right = number_of(&expression(right, bindings, calls));
                let result = match operator {
                    CheckedArithmetic::Add => left.checked_add(right),
                    CheckedArithmetic::Subtract => left.checked_sub(right),
                    CheckedArithmetic::Multiply => left.checked_mul(right),
                    CheckedArithmetic::Divide => left.checked_div(right),
                        CheckedArithmetic::Remainder => left.checked_rem(right),
                }.expect("branch fixture must not fail arithmetic");
                json!(result)
            }
            Expression::Compare { operator, left, right } => {
                let left = expression(left, bindings, calls);
                let right = expression(right, bindings, calls);
                let ordered = |value: &Value| number_of(value);
                json!(match operator {
                    Comparison::Equal => left == right,
                    Comparison::NotEqual => left != right,
                    Comparison::Less => ordered(&left) < ordered(&right),
                    Comparison::LessOrEqual => ordered(&left) <= ordered(&right),
                    Comparison::Greater => ordered(&left) > ordered(&right),
                    Comparison::GreaterOrEqual => ordered(&left) >= ordered(&right),
                })
            }
        }
    }

    /// Whether one constructor pattern matches a fixture sum value,
    /// binding the payload of a binding pattern.
    fn fixture_match(
        pattern: &llmlang_spg::canonical_ast::Pattern,
        value: &Value,
        bindings: &mut BTreeMap<u32, Value>,
    ) -> bool {
        use llmlang_spg::canonical_ast::Pattern;
        match pattern {
            Pattern::Wildcard => true,
            Pattern::ByteRanges { ranges } => value.as_u64().and_then(|byte| u8::try_from(byte).ok())
                .is_some_and(|byte| ranges.iter().any(|range| (range.start..=range.end).contains(&byte))),
            Pattern::ByteString { bytes, length } => value.as_array().is_some_and(|items| {
                items.len() as u64 == *length && items.iter().map(Value::as_u64)
                    .eq(bytes.iter().map(|byte| Some(u64::from(*byte))))
            }),
            Pattern::Binding { id } => {
                bindings.insert(*id, value.clone());
                true
            }
            Pattern::Some { payload } => value.get("some")
                .map(|payload_value| fixture_match(payload, payload_value, bindings))
                .unwrap_or(false),
            Pattern::None => value.get("none").is_some(),
            Pattern::Ok { payload } => value.get("ok")
                .map(|payload_value| fixture_match(payload, payload_value, bindings))
                .unwrap_or(false),
            Pattern::Err { payload } => value.get("err")
                .map(|payload_value| fixture_match(payload, payload_value, bindings))
                .unwrap_or(false),
        }
    }

    /// The binding identifiers one pattern introduces.
    fn fixture_pattern_bindings(
        pattern: &llmlang_spg::canonical_ast::Pattern,
    ) -> Vec<u32> {
        use llmlang_spg::canonical_ast::Pattern;
        match pattern {
            Pattern::Binding { id } => vec![*id],
            Pattern::Some { payload } | Pattern::Ok { payload } | Pattern::Err { payload } => {
                fixture_pattern_bindings(payload)
            }
            Pattern::Wildcard | Pattern::None | Pattern::ByteRanges { .. } | Pattern::ByteString { .. } => Vec::new(),
        }
    }

    /// The exact integer value of one evaluated fixture value.
    fn number_of(value: &Value) -> i128 {
        value.as_i64().map(i128::from)
            .or_else(|| value.as_u64().map(i128::from))
            .expect("fixture values are exact integers")
    }

    /// The canonical statement evaluator of the scalar fixtures, shared with
    /// the callable-source loop fixtures through the test build.
    pub(crate) fn evaluate(statements: &[Statement], bindings: BTreeMap<u32, Value>) -> Option<Value> {
        run_with_calls(statements, bindings, &NoCalls).0
    }

    /// The evaluator with the fixture call harness: interface calls resolve
    /// through the supplied callee statements.
    pub(crate) fn run_with_calls(
        statements: &[Statement],
        bindings: BTreeMap<u32, Value>,
        calls: &dyn InterfaceCalls,
    ) -> (Option<Value>, BTreeMap<u32, Value>) {
        match run_flow(statements, bindings, calls) {
            (Flow::Exit(value), bindings) => (Some(value), bindings),
            (_, bindings) => (None, bindings),
        }
    }

    /// The control-flow exit of one evaluated block.
    enum Flow {
        Normal,
        Break,
        Continue,
        Exit(Value),
    }

    /// The bounded unroll budget of the loop-aware estimator. Admission
    /// guarantees every counted loop terminates, so the budget is only a
    /// test-harness runaway bound, not a semantics boundary.
    const LOOP_UNROLL_BUDGET: u64 = 4096;

    /// Run one statement list and return its exit value together with the
    /// bindings it leaves behind.
    pub(crate) fn run(
        statements: &[Statement],
        bindings: BTreeMap<u32, Value>,
    ) -> (Option<Value>, BTreeMap<u32, Value>) {
        run_with_calls(statements, bindings, &NoCalls)
    }

    /// The pull-step harness of the from_fn fixtures: evaluates the pull
    /// closure a limited number of times against the state its captures
    /// seed, collecting the option each step returns. The step limit is the
    /// harness unroll bound; admission admits no iterator consumption, so
    /// the steps are a fixture-level evaluation of the dialect's pull
    /// semantics ("each step calls pull exactly once"), not a canonical
    /// node. The assigns of the pull body mutate the retained state, which
    /// is how the cursor keeps its position between steps.
    pub(crate) fn evaluate_pull_steps(
        pull: &Expression,
        bindings: &BTreeMap<u32, Value>,
        steps: usize,
    ) -> Vec<Value> {
        let Expression::Closure { captures, parameters, statements, .. } = pull else {
            panic!("the fixture pull is a closure");
        };
        assert!(parameters.is_empty(), "the fixture pull is zero-argument");
        let mut state = BTreeMap::new();
        for capture in captures {
            let value = bindings.get(&capture.id)
                .expect("the pull captures live bindings")
                .clone();
            state.insert(capture.id, value);
        }
        let mut results = Vec::with_capacity(steps);
        for _ in 0..steps {
            let (value, inner) = run_with_calls(statements, state.clone(), &NoCalls);
            let value = value.expect("the pull exits on every path");
            results.push(value);
            state = inner;
        }
        results
    }

    /// Run one statement list with loop control: `break` and `continue`
    /// propagate to the nearest enclosing loop, and a counted `while` or a
    /// `for` traversal unrolls under the fixed budget.
    fn run_flow(
        statements: &[Statement],
        mut bindings: BTreeMap<u32, Value>,
        calls: &dyn InterfaceCalls,
    ) -> (Flow, BTreeMap<u32, Value>) {
        for statement in statements {
            let flow = match statement {
                Statement::Let { id, initializer, .. } => {
                    let value = expression(initializer, &mut bindings, calls);
                    bindings.insert(*id, value);
                    Flow::Normal
                }
                Statement::Return { value } => {
                    return (Flow::Exit(expression(value, &mut bindings, calls)), bindings);
                }
                Statement::Fail { .. } => panic!("explicit failure outside branch fixture"),
                Statement::Discard { value: value @ Expression::PackageCall { .. } } => {
                    expression(value, &mut bindings, calls);
                    Flow::Normal
                }
                Statement::Discard { .. } => panic!("discard outside branch fixture"),
                Statement::Match { scrutinee, arms, temporary } => {
                    // The constructor match over a closed sum: the first
                    // matching arm runs in its own scope, the scrutinee
                    // temporary stays visible to every arm, and the pattern
                    // bindings keep the arm scope only.
                    let scrutinee_value = expression(scrutinee, &mut bindings, calls);
                    let live: BTreeSet<u32> = bindings.keys().copied().collect();
                    let mut executed = false;
                    for arm in arms {
                        let mut arm_bindings = bindings.clone();
                        if let Some(id) = temporary {
                            arm_bindings.insert(*id, scrutinee_value.clone());
                        }
                        if fixture_match(&arm.pattern, &scrutinee_value, &mut arm_bindings) {
                            let (flow, inner) = run_flow(&arm.statements, arm_bindings, calls);
                            match flow {
                                Flow::Break => return (Flow::Break, bindings),
                                Flow::Continue => return (Flow::Continue, bindings),
                                Flow::Exit(value) => return (Flow::Exit(value), bindings),
                                Flow::Normal => {
                                    bindings.extend(inner.into_iter().filter(|(id, _)| {
                                        live.contains(id) || *id >= 1 << 31
                                    }));
                                    if let Some(id) = temporary {
                                        bindings.remove(&id);
                                    }
                                    for id in fixture_pattern_bindings(&arm.pattern) {
                                        bindings.remove(&id);
                                    }
                                }
                            }
                            executed = true;
                            break;
                        }
                    }
                    assert!(executed, "fixture matches are exhaustive");
                    Flow::Normal
                }
                // A join temporary binds its branch value like a local.
                Statement::TempLet { id, initializer, .. } => {
                    let value = expression(initializer, &mut bindings, calls);
                    bindings.insert(*id, value);
                    Flow::Normal
                }
                // Block locals keep their scope.
                Statement::Block { statements } => {
                    let (flow, inner) = run_flow(statements, bindings.clone(), calls);
                    for (id, value) in &mut bindings {
                        *value = inner[id].clone();
                    }
                    flow
                }
                Statement::If { condition, then_branch, else_branch } => {
                    let guard = expression(condition, &mut bindings, calls).as_bool().unwrap();
                    let branch = if guard { then_branch } else { else_branch };
                    // Assignments to bindings that exist before the branch
                    // persist past it exactly like the canonical block
                    // scope; the branch's own locals keep their scope, and
                    // only the temporary a value-position form joins
                    // outlives its branch.
                    let live: BTreeSet<u32> = bindings.keys().copied().collect();
                    let (flow, inner) = run_flow(branch, bindings.clone(), calls);
                    if matches!(flow, Flow::Normal) {
                        bindings.extend(inner.into_iter().filter(|(id, _)| {
                            live.contains(id) || *id >= 1 << 31
                        }));
                    }
                    flow
                }
                Statement::For { iterator, pattern, body } => {
                    // The traversal pulls one element per iteration, binds
                    // it to the pattern, runs the body and ends at
                    // exhaustion. The element binding keeps the loop's own
                    // scope, and the persisting-binding rule matches the
                    // while unrolling.
                    let elements: Vec<Value> = {
                        let value = expression(iterator, &mut bindings, calls);
                        match value {
                            Value::Array(elements) => elements,
                            owner if is_owner_value(&owner) => owner_elements(&owner).clone(),
                            value => panic!("fixture for iterators are arrays or owners: {value}"),
                        }
                    };
                    let live: BTreeSet<u32> = bindings.keys().copied().collect();
                    let bound = match pattern {
                        llmlang_spg::canonical_ast::Pattern::Binding { id } => Some(*id),
                        _ => None,
                    };
                    for element in elements {
                        if let Some(id) = bound {
                            bindings.insert(id, element.clone());
                        }
                        let (flow, inner) = run_flow(body, bindings.clone(), calls);
                        match flow {
                            Flow::Break => break,
                            Flow::Continue | Flow::Normal => {
                                bindings.extend(inner.into_iter().filter(|(id, _)| {
                                    live.contains(id) || *id >= 1 << 31
                                }));
                            }
                            Flow::Exit(value) => return (Flow::Exit(value), bindings),
                        }
                    }
                    if let Some(id) = bound {
                        bindings.remove(&id);
                    }
                    Flow::Normal
                }
                Statement::While { condition, body, .. } => {
                    // Assignments to bindings that exist before the loop
                    // (the counter, accumulators) persist across iterations;
                    // fresh loop-body locals keep their scope.
                    let live: BTreeSet<u32> = bindings.keys().copied().collect();
                    let mut iterations = 0;
                    loop {
                        if !expression(condition, &mut bindings, calls).as_bool().unwrap() {
                            break;
                        }
                        iterations += 1;
                        if iterations > LOOP_UNROLL_BUDGET {
                            panic!("loop unroll budget exhausted");
                        }
                        let (flow, inner) = run_flow(body, bindings.clone(), calls);
                        match flow {
                            Flow::Break => break,
                            Flow::Continue | Flow::Normal => {
                                bindings.extend(inner.into_iter().filter(|(id, _)| {
                                    live.contains(id) || *id >= 1 << 31
                                }));
                            }
                            Flow::Exit(value) => return (Flow::Exit(value), bindings),
                        }
                    }
                    Flow::Normal
                }
                Statement::Loop { body } => {
                    // The unconditional loop runs until a `break` binds to
                    // it; the persisting-binding rule matches the while
                    // unrolling, and the budget stays the harness runaway
                    // bound. A diverging loop only ever exits through the
                    // budget or a return inside the body.
                    let live: BTreeSet<u32> = bindings.keys().copied().collect();
                    let mut iterations = 0;
                    loop {
                        iterations += 1;
                        if iterations > LOOP_UNROLL_BUDGET {
                            panic!("loop unroll budget exhausted");
                        }
                        let (flow, inner) = run_flow(body, bindings.clone(), calls);
                        match flow {
                            Flow::Break => break,
                            Flow::Continue | Flow::Normal => {
                                bindings.extend(inner.into_iter().filter(|(id, _)| {
                                    live.contains(id) || *id >= 1 << 31
                                }));
                            }
                            Flow::Exit(value) => return (Flow::Exit(value), bindings),
                        }
                    }
                    Flow::Normal
                }
                Statement::Assign { place, value } => {
                    match place {
                        Place::Local { id } => {
                            let value = expression(value, &mut bindings, calls);
                        bindings.insert(*id, value);
                        }
                        Place::Element { base, index } => {
                            let Expression::Binding { id } = base.as_ref() else {
                                panic!("fixture element bases are bindings");
                            };
                            let position = expression(index, &mut bindings, calls).as_u64()
                                .expect("fixture indices are usize") as usize;
                            let element = expression(value, &mut bindings, calls);
                            let array = bindings.get_mut(id)
                                .expect("assignment to a live binding");
                            array.as_array_mut().expect("fixture bases are arrays")[position]
                                = element;
                        }
                    }
                    Flow::Normal
                }
                Statement::Break => return (Flow::Break, bindings),
                Statement::Continue => return (Flow::Continue, bindings),
            };
            if !matches!(flow, Flow::Normal) {
                return (flow, bindings);
            }
        }
        (Flow::Normal, bindings)
    }

    #[test]
    fn canonical_scalar_branch_agrees_with_existing_replay() {
        let source = "{
            let fallback = seed;
            if outer {
                let choice = 9;
                if inner != (seed < 0) { return choice; }
            } else {
                if inner != (seed < 0) { return -9; }
            }
            return fallback;
        }";
        let ir = lower(source, llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION).unwrap();
        let parameters = [
            ("seed".to_owned(), ScalarType::I64),
            ("outer".to_owned(), ScalarType::Bool),
            ("inner".to_owned(), ScalarType::Bool),
        ];
        let body = project_scalar_ir(&parameters, ScalarType::I64, &ir).unwrap();
        let program = json!({
            "schema": "llmlang-spg/v1",
            "functions": {"f": {
                "params": [["seed", "i64"], ["outer", "bool"], ["inner", "bool"]],
                "result": "i64",
                "body": ir,
            }},
        });
        for seed in [i64::MIN, 0, i64::MAX] {
            for (outer, inner) in [(false, false), (false, true), (true, false), (true, true)] {
                let arguments = json!({"seed": seed, "outer": outer, "inner": inner});
                let previous = super::super::scalar_replay::evaluate(
                    &program,
                    "f",
                    arguments.as_object().unwrap(),
                    |_, _, _| Ok(()),
                )
                .unwrap_or_else(|error| panic!("{}", error.diagnostic()));
                let canonical = evaluate(
                    &body.statements,
                    BTreeMap::from([(0, json!(seed)), (1, json!(outer)), (2, json!(inner))]),
                );
                let expected = if inner != (seed < 0) {
                    if outer { 9 } else { -9 }
                } else {
                    seed
                };
                assert_eq!(canonical, Some(json!(expected)));
                assert_eq!(previous, json!({"value": expected, "error": null}));
            }
        }
    }

    /// A value-position if joins a temporary that stays visible after the
    /// statement: the independent evaluator runs the authored form directly
    /// and agrees with the reference for every combination of the guards.
    #[test]
    fn canonical_temporary_join_agrees_with_independent_evaluation() {
        let body = llmlang_spg::canonical_ast::ScalarBody::normalize(
            &[
                ("seed".to_owned(), BodyType::Scalar(ScalarType::I64)),
                ("outer".to_owned(), BodyType::Scalar(ScalarType::Bool)),
                ("inner".to_owned(), BodyType::Scalar(ScalarType::Bool)),
            ],
            BodyType::Scalar(ScalarType::I64),
            &[
                AuthoredStatement::Let {
                    name: "choice".to_owned(),
                    ty: BodyType::Scalar(ScalarType::I64),
                    initializer: AuthoredExpression::ValueIf {
                        ty: BodyType::Scalar(ScalarType::I64),
                        condition: Box::new(AuthoredExpression::Name("outer".to_owned())),
                        then_statements: Vec::new(),
                        then_value: Box::new(AuthoredExpression::I64(9)),
                        else_statements: Vec::new(),
                        else_value: Box::new(AuthoredExpression::I64(-9)),
                    },
                },
                AuthoredStatement::If {
                    condition: AuthoredExpression::Name("inner".to_owned()),
                    then_branch: vec![AuthoredStatement::Return(AuthoredExpression::Name("choice".to_owned()))],
                    else_branch: Vec::new(),
                },
                AuthoredStatement::Return(AuthoredExpression::Name("seed".to_owned())),
            ],
        )
        .unwrap();
        let [Statement::If { then_branch, else_branch, .. }, Statement::Let { initializer, .. }, ..] =
            body.statements.as_slice()
        else {
            panic!("expected a hoisted value-if join: {:?}", body.statements)
        };
        let (Statement::TempLet { id: then_temporary, .. }, Statement::TempLet { id: else_temporary, .. }) =
            (then_branch.last().unwrap(), else_branch.last().unwrap())
        else {
            panic!("both branches end with the temporary binding")
        };
        assert_eq!(then_temporary, else_temporary);
        assert!(matches!(initializer, Expression::Binding { id } if id == then_temporary));
        let evaluate_join = |seed: i64, outer: bool, inner: bool| {
            let bindings = BTreeMap::from([(0, json!(seed)), (1, json!(outer)), (2, json!(inner))]);
            evaluate(&body.statements, bindings)
        };
        for seed in [i64::MIN, -1, 0, i64::MAX] {
            for (outer, inner) in [(false, false), (false, true), (true, false), (true, true)] {
                let expected = if inner { if outer { 9 } else { -9 } } else { seed };
                assert_eq!(evaluate_join(seed, outer, inner), Some(json!(expected)),
                    "{seed} {outer} {inner}");
            }
        }
    }

    /// The flow of one sum expression: a plain value, or the body result a
    /// `try` propagates.
    enum SumFlow {
        Value(Value),
        Exit(Value),
    }

    /// The success payload of an option or result value, or `None` for its
    /// failure variant.
    fn success(value: &Value) -> Option<&Value> {
        value.get("some").or_else(|| value.get("ok"))
    }

    /// The plain payload of a sum constructor of the fixture.
    fn payload(expr: &Expression, bindings: &mut BTreeMap<u32, Value>) -> Value {
        match sum_expression(expr, bindings) {
            SumFlow::Value(value) => value,
            SumFlow::Exit(_) => panic!("constructor payloads are plain values"),
        }
    }

    /// The U64 word of one arithmetic or comparison operand of the fixture.
    fn word(expr: &Expression, bindings: &mut BTreeMap<u32, Value>) -> u64 {
        payload(expr, bindings).as_u64().expect("fixture operands are U64 words")
    }

    /// Evaluate one expression of the integer-sum fixture. Sums are JSON
    /// objects (`{"some": v}`, `{"none": null}`, `{"ok": v}`, `{"err": v}`);
    /// a `try` yields the success payload or propagates the failure.
    fn sum_expression(expr: &Expression, bindings: &mut BTreeMap<u32, Value>) -> SumFlow {
        match expr {
            Expression::Integer { value, .. } => {
                SumFlow::Value(json!(value.parse::<u64>().unwrap()))
            }
            Expression::SomeInteger { operand, .. } | Expression::Some { operand } => {
                SumFlow::Value(json!({"some": payload(operand, bindings)}))
            }
            Expression::Ok { operand } => {
                SumFlow::Value(json!({"ok": payload(operand, bindings)}))
            }
            Expression::Err { operand } => {
                SumFlow::Value(json!({"err": payload(operand, bindings)}))
            }
            Expression::Try { operand } => match sum_expression(operand, bindings) {
                SumFlow::Value(value) => match success(&value) {
                    Some(payload) => SumFlow::Value(payload.clone()),
                    None => SumFlow::Exit(value),
                },
                exit => exit,
            },
            Expression::CheckedArithmetic { operator, left, right } => {
                let (left, right) = (word(left, bindings), word(right, bindings));
                let value = match operator {
                    CheckedArithmetic::Add => left.checked_add(right),
                    CheckedArithmetic::Subtract => left.checked_sub(right),
                    CheckedArithmetic::Multiply => left.checked_mul(right),
                    CheckedArithmetic::Divide => left.checked_div(right),
                        CheckedArithmetic::Remainder => left.checked_rem(right),
                }
                .expect("fixture arithmetic must not fail");
                SumFlow::Value(json!(value))
            }
            Expression::Compare { operator, left, right } => {
                let (left, right) = (word(left, bindings), word(right, bindings));
                let compared = match operator {
                    Comparison::Equal => left == right,
                    Comparison::NotEqual => left != right,
                    Comparison::Less => left < right,
                    Comparison::LessOrEqual => left <= right,
                    Comparison::Greater => left > right,
                    Comparison::GreaterOrEqual => left >= right,
                };
                SumFlow::Value(json!(compared))
            }
            other => SumFlow::Value(expression(other, bindings, &NoCalls)),
        }
    }

    /// Whether one pattern matches a sum value of the integer-sum fixture,
    /// binding the payload of a binding pattern.
    fn sum_match(pattern: &Pattern, value: &Value, bindings: &mut BTreeMap<u32, Value>) -> bool {
        match pattern {
            Pattern::ByteRanges { .. } | Pattern::ByteString { .. } => fixture_match(pattern, value, bindings),
            Pattern::Wildcard => true,
            Pattern::Binding { id } => {
                bindings.insert(*id, value.clone());
                true
            }
            Pattern::None => value.get("none").is_some(),
            Pattern::Some { payload } => match value.get("some") {
                Some(inner) => sum_match(payload, inner, bindings),
                None => false,
            },
            Pattern::Ok { payload } => match value.get("ok") {
                Some(inner) => sum_match(payload, inner, bindings),
                None => false,
            },
            Pattern::Err { payload } => match value.get("err") {
                Some(inner) => sum_match(payload, inner, bindings),
                None => false,
            },
        }
    }

    /// Match guards, let-else and the discard form of `?` agree with an
    /// independent evaluation of the same authored program: the let-else
    /// keeps its pattern binding alive after the statement, the discarded
    /// `try` propagates its failure and drops its success payload, and a
    /// false guard moves on to the next arm in the authored order. The
    /// reference is the same program written in Rust.
    #[test]
    fn canonical_guards_let_else_and_discard_try_agree_with_independent_evaluation() {
        use llmlang_spg::canonical_ast::{AuthoredMatchArm, AuthoredPattern};
        type Sum = std::result::Result<u64, u64>;
        let u64_type = BodyType::Scalar(ScalarType::U64);
        let result_type = BodyType::Result(Box::new(u64_type.clone()), Box::new(u64_type.clone()));
        let name = |binding: &str| AuthoredExpression::Name(binding.to_owned());
        let integer = |value: u64| AuthoredExpression::Integer {
            ty: ScalarType::U64,
            value: value.to_string(),
        };
        let add = |left: &str, right: u64| AuthoredExpression::CheckedArithmetic {
            operator: CheckedArithmetic::Add,
            left: Box::new(name(left)),
            right: Box::new(integer(right)),
        };
        let ok = |payload: AuthoredExpression| AuthoredExpression::Ok { operand: Box::new(payload) };
        let err = |payload: AuthoredExpression| AuthoredExpression::Err { operand: Box::new(payload) };
        let payload_binding =
            |binding: &str| AuthoredPattern::Ok(Box::new(AuthoredPattern::Binding(binding.to_owned())));
        let arm = |pattern: AuthoredPattern, guard: Option<AuthoredExpression>, value: AuthoredExpression| {
            AuthoredMatchArm { pattern, guard, statements: vec![AuthoredStatement::Return(value)] }
        };
        let body = llmlang_spg::canonical_ast::ScalarBody::normalize(
            &[
                ("r".to_owned(), result_type.clone()),
                ("flag".to_owned(), BodyType::Scalar(ScalarType::Bool)),
                ("step".to_owned(), result_type.clone()),
            ],
            result_type,
            &[
                // let Ok(v) = r else { return Err(7); };
                AuthoredStatement::LetElse {
                    scrutinee: name("r"),
                    pattern: payload_binding("v"),
                    binding: Some(u64_type.clone()),
                    else_statements: vec![AuthoredStatement::Return(err(integer(7)))],
                },
                // step?;
                AuthoredStatement::Discard(AuthoredExpression::Try { operand: Box::new(name("step")) }),
                // match r {
                //     Ok(x) if x > 1 => Ok(v + 1),
                //     Ok(x) if flag => Ok(v + 2),
                //     Ok(x) => Ok(x),
                //     Err(e) => Err(e),
                // }
                AuthoredStatement::Match {
                    scrutinee: name("r"),
                    arms: vec![
                        arm(
                            payload_binding("x"),
                            Some(AuthoredExpression::Compare {
                                operator: Comparison::Greater,
                                left: Box::new(name("x")),
                                right: Box::new(integer(1)),
                            }),
                            ok(add("v", 1)),
                        ),
                        arm(payload_binding("x"), Some(name("flag")), ok(add("v", 2))),
                        arm(payload_binding("x"), None, ok(name("x"))),
                        arm(
                            AuthoredPattern::Err(Box::new(AuthoredPattern::Binding("e".to_owned()))),
                            None,
                            err(name("e")),
                        ),
                    ],
                },
            ],
        )
        .unwrap();
        // The lowered shape: the let-else joins the pattern binding, the
        // guarded match owns the next scrutinee temporary, and the discard
        // carries the try.
        let [Statement::Match { temporary: None, .. },
            Statement::Discard { value: Expression::Try { .. } },
            Statement::Match { temporary: Some(_), .. }] = body.statements.as_slice() else {
            panic!("expected the let-else, the discard-try and the guarded match: {:?}", body.statements)
        };

        /// Run one statement list of the fixture and return its exit value
        /// together with the bindings it leaves behind. A match arm runs in
        /// a copy of the bindings; when it falls through, only the join
        /// temporary it binds outlives the arm — the scrutinee temporary and
        /// the pattern bindings keep their scope.
        fn run(
            statements: &[Statement],
            mut bindings: BTreeMap<u32, Value>,
        ) -> (Option<Value>, BTreeMap<u32, Value>) {
            for statement in statements {
                match statement {
                    Statement::Let { id, initializer, .. }
                    | Statement::TempLet { id, initializer, .. } => match sum_expression(initializer, &mut bindings) {
                        SumFlow::Value(value) => {
                            bindings.insert(*id, value);
                        }
                        SumFlow::Exit(value) => return (Some(value), bindings),
                    },
                    Statement::Return { value } => {
                        let value = match sum_expression(value, &mut bindings) {
                            SumFlow::Value(value) | SumFlow::Exit(value) => value,
                        };
                        return (Some(value), bindings);
                    }
                    Statement::Discard { value } => {
                        if let SumFlow::Exit(value) = sum_expression(value, &mut bindings) {
                            return (Some(value), bindings);
                        }
                    }
                    Statement::Match { scrutinee, arms, temporary } => {
                        let SumFlow::Value(scrutinee) = sum_expression(scrutinee, &mut bindings) else {
                            panic!("the fixture scrutinees are plain names")
                        };
                        let mut matched = false;
                        for arm in arms {
                            let mut arm_bindings = bindings.clone();
                            if let Some(id) = temporary {
                                arm_bindings.insert(*id, scrutinee.clone());
                            }
                            if !sum_match(&arm.pattern, &scrutinee, &mut arm_bindings) {
                                continue;
                            }
                            matched = true;
                            let (exit, mut inner) = run(&arm.statements, arm_bindings);
                            if exit.is_some() {
                                return (exit, inner);
                            }
                            inner.retain(|id, _| *id >= 1 << 31 && Some(*id) != *temporary);
                            bindings.extend(inner);
                            break;
                        }
                        assert!(matched, "the fixture matches are exhaustive");
                    }
                    // A guarded arm is the guard `if` over the arm body with
                    // its fallthrough match in the else branch.
                    Statement::If { condition, then_branch, else_branch } => {
                        let SumFlow::Value(guard) = sum_expression(condition, &mut bindings) else {
                            panic!("fixture conditions are plain values")
                        };
                        let branch = if guard.as_bool().unwrap() { then_branch } else { else_branch };
                        let (exit, _) = run(branch, bindings.clone());
                        if exit.is_some() {
                            return (exit, bindings);
                        }
                    }
                    other => panic!("statement outside the sum guard fixture: {other:?}"),
                }
            }
            (None, bindings)
        }

        let reference = |r: Sum, flag: bool, step: Sum| -> Sum {
            let Ok(v) = r else { return Err(7) };
            step?;
            match r {
                Ok(x) if x > 1 => Ok(v + 1),
                Ok(_) if flag => Ok(v + 2),
                Ok(x) => Ok(x),
                Err(error) => Err(error),
            }
        };
        let datum = |value: &Sum| match value {
            Ok(payload) => json!({"ok": payload}),
            Err(error) => json!({"err": error}),
        };
        let exit = |value: Value| match value {
            Value::Object(sum) if sum.contains_key("ok") => Ok(sum["ok"].as_u64().unwrap()),
            Value::Object(sum) => Err(sum["err"].as_u64().unwrap()),
            other => panic!("expected a result value: {other:?}"),
        };
        for r in [Ok(0), Ok(1), Ok(2), Err(3)] {
            for flag in [false, true] {
                for step in [Ok(9), Err(4)] {
                    let bindings = BTreeMap::from([
                        (0u32, datum(&r)),
                        (1, json!(flag)),
                        (2, datum(&step)),
                    ]);
                    let (actual, _) = run(&body.statements, bindings);
                    let actual = actual.expect("every path of the fixture exits");
                    assert_eq!(exit(actual), reference(r, flag, step), "{r:?} {flag} {step:?}");
                }
            }
        }
    }
}

#[test]
fn fixed_byte_shape_precedes_expansion_and_proof_limits() {
    use llmlang_spg::canonical_ast::{BodyType, ScalarType};
    let body: Block = syn::parse_quote!({ let mut buf = [0u8; 8192]; });
    let Stmt::Local(local) = &body.stmts[0] else { panic!() };
    let Expr::Repeat(array) = local.init.as_ref().unwrap().expr.as_ref() else { panic!() };
    let int = |expr: &Expr| syn::parse_str::<LitInt>(&quote::quote!(#expr).to_string()).unwrap();
    let (ty, value) = byte_repeat(&int(&array.expr), &int(&array.len)).unwrap();
    assert_eq!(value, 0);
    assert_eq!(ty, BodyType::Array {
        element: Box::new(BodyType::Scalar(ScalarType::U8)), length: 8192,
    });
    let parse = |text: &str| lower_unified(
        &format!("{{ let mut buf = [{text}]; return buf[0]; }}"),
        llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION,
    );
    assert!(parse("255u8; 256").is_ok());
    for bad in ["256u8; 8192", "0u8; 0", "0u8; 257", "0u8; 8192", "0u8; 8192u32",
                "0u8; 18446744073709551615", "0u8; 18446744073709551616"] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn scoped_scalar_results_preserve_branch_scope_and_expression_joins() {
    use llmlang_spg::canonical_ast::{project_scalar_ir, ScalarType};
    let parameters = [("enabled".to_owned(), ScalarType::Bool), ("input".to_owned(), ScalarType::U8)];
    let lower = |source: &str| lower_source(
        source,
        llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION,
        SourceContext { ordinary_control: true, active_size: true, calls: None },
        &[],
    );
    let project = |source: &str| {
        project_scalar_ir(&parameters, ScalarType::U8, &lower(source).unwrap()).unwrap()
    };
    let source = "{ return if enabled { input } else if input == 0u8 { let seed = 4u8; seed } else { 2u8 }; }";
    let explicit = "{ if enabled { return input; } else { if input == 0u8 { let seed = 4u8; return seed; } else { return 2u8; } } }";
    assert_eq!(lower(source).unwrap(), lower(explicit).unwrap());
    let early = source.replace("seed }", "return seed; }");
    assert_eq!(lower(&early).unwrap(), lower(explicit).unwrap());
    let grouped = "{ return ((if enabled { input } else { (if input == 0u8 { let seed = 4u8; seed } else { 2u8 }) })); }";
    assert_eq!(lower(grouped).unwrap(), lower(explicit).unwrap());
    let nested = "{ return if enabled { let n = input; if n == 0u8 { 4u8 } else { n } } else { 2u8 }; }";
    let wrapped = nested.replace("if n == 0u8 { 4u8 } else { n }", "(if n == 0u8 { 4u8 } else { n })");
    assert_eq!(project(nested), project(&wrapped));
    assert_eq!(project(source), project(&source.replace("seed", "start")));
    assert_ne!(project(source), project(&source.replace("4u8", "5u8")));

    let pure = "{ return if enabled { input } else if input == 0u8 { 4u8 } else { 2u8 }; }";
    assert_eq!(lower(pure).unwrap()[0][3][0][1][0], "value_if");
    let guarded = "{ return 'exit: { if enabled { break 'exit input; } 2u8 }; }";
    for text in [pure, guarded] {
        let grouped = text.replace("return ", "return ((").replace("};", "}));");
        assert_eq!(lower(text).unwrap(), lower(&grouped).unwrap());
    }
    let labeled = "{ return 'exit: { if enabled { break 'exit input; } if input == 0u8 { 4u8 } else { 2u8 } }; }";
    let replay = "{ if enabled { return input; } return (if input == 0u8 { 4u8 } else { 2u8 }); }";
    assert_eq!(lower(labeled).unwrap(), lower(replay).unwrap());
    assert_ne!(project(pure), project(&pure.replace("input == 0u8", "0u8 == input")));
    let predicate = "{ (if a { !b } else if b { a && b } else { !a }) }";
    let exits = "{ if a { return !b; } else if b { return a && b; } else { return !a; } }";
    assert_eq!(lower(predicate).unwrap(), lower(exits).unwrap());
    let guard = "{ if input <= 127u8 && !((input as I8) == 0i8) { return input; } return 0u8; }";
    let grouped = "{ (if input <= 127u8 && !(((input) as I8) == 0i8) { return input; }); return 0u8; }";
    assert_eq!(project(guard), project(grouped));
    assert_ne!(project(guard), project(&grouped.replace("&&", "||")));
    assert!(lower("{ if a { return !b; } return b; }").is_ok());
    let nested = "{ for i in [1u8, input] { for j in [2u8, input] { \
        if enabled && i != j { break; } if !enabled { continue; } return j; } } return input; }";
    let grouped = nested.replace("break;", "((break))").replace("continue;", "(continue);")
        .replace("return input;", "(return input)");
    assert_eq!(project(nested), project(&grouped));
    assert_ne!(project(nested), project(&nested.replace("break;", "continue;")));
    for invalid in [
        "{ if a { !b } return b; }",
        "{ (if a { !b } else { !a }); }",
        "{ if a { if b { !a } else { a && b } } return a; }",
        "{ for item in [true, false] { !item } return true; }",
        "{ while a { values[0] } return b; }",
        "{ for i in [input] { (break i); } return input; }",
        "{ for i in [input] { (continue 'outer); } return input; }",
        "{ return if enabled { let a = input; a } else { if enabled { input } }; }",
        "{ return if enabled { let a = input; a } else { input; }; }",
        "{ return if enabled { return; } else { input }; }",
        "{ let n = if enabled { let a = input; a } else { input }; return n; }",
    ] {
        assert!(lower(invalid).is_err(), "{invalid}");
    }

    // A temporary from a value choice must not hide a later word cast.
    for source in [
        "{ let v = if true { 0u8 } else { 1u8 }; let n: U64 = x; return n; }",
        "{ if true { let n: U64 = x; return n; } return 0u64; }",
    ] {
        let params = [("x".into(), ScalarType::UWord)];
        let body = project_scalar_ir(&params, ScalarType::U64, &lower(source).unwrap()).unwrap();
        assert!(check_word_initializers(source, &body.statements).is_err());
        assert!(check_word_initializers(&source.replace("= x;", "= ((x as U64));"), &body.statements).is_ok());
    }
}
