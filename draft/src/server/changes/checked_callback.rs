//! Source elaboration for checked unary applications. Target selection is
//! explicit in each forwarding closure. Never search by matching signature.
use super::*;
use llmlang_spg::canonical_ast::{DirectCall, PackageCall};
use llmlang_spg::checked_callback::{self as checked, Application, Target};
use syn::{Expr, ExprCall, Pat, Stmt};

/// A callable names a contract by content, independent of the implementation
/// eventually passed to it. Retain its exact rules in the staged graph just
/// like a locally authored requirement. Requests and reviews belong to the
/// provider and cannot become the caller's publication roots.
pub(super) fn retain(package: &mut Package, pin: &str, catalog: &AuthoringCatalog<'_>) -> Result<()> {
    if package.tables["contracts"].contains_key(pin) {
        return Ok(());
    }
    let Some((server, owner)) = catalog.providers else { return Ok(()) };
    let mut selected = None;
    let prefix = format!("{pin}:");
    for provider in server.pinned_providers(owner, &package.tables["imports"])?.into_values() {
        let version = crate::Server::unified_version_hash(provider)?;
        let manifest = &provider.tables["versions"][version]["selected_manifest"];
        if !manifest["contract_requests"].as_array().is_some_and(|contracts| {
            contracts.iter().any(|row| row["contract_hash"] == pin)
        }) {
            continue;
        }
        let row = provider.tables["contracts"].get(pin)
            .ok_or_else(|| crate::validation("missing selected callback contract"))?;
        if row["contract_hash"] != pin || row["contract_kind"] != "function" || !row["state_signature"].is_null() {
            return Err(crate::validation("expected a selected callback function contract"));
        }
        let rules: Vec<_> = provider.tables["contract_rules"].range(prefix.clone()..)
            .take_while(|(key, _)| key.starts_with(&prefix)).collect();
        if selected.as_ref().is_some_and(|previous| previous != &rules) {
            return Err(crate::validation("conflicting selected callback contract rules"));
        }
        selected = Some(rules);
    }
    let rules = selected.ok_or_else(|| crate::validation("checked callback requires a resolved function contract"))?;
    insert_row(package, "contracts", pin, json!({
        "contract_hash": pin, "contract_kind": "function", "user_request_texts": [], "review_records": []
    }))?;
    for (key, row) in rules {
        insert_row(package, "contract_rules", key, row.clone())?;
    }
    check_exact_function_contract(package, pin)
}

/// Check parameter names and predicate types even for a retained
/// callback with no application yet. Run this again on restored packages.
pub(crate) fn check_requirements(package: &Package) -> Result<()> {
    for row in package.tables["function_signatures"].values() {
        if !string(row, "function_signature_content")?.contains("\"callable\"") {
            continue;
        }
        let typed = package.function_signature(row).map_err(crate::validation)?.typed;
        let Some(pin) = checked::requirement(&typed["parameters"][1]["type"]).map_err(crate::validation)? else {
            continue;
        };
        let inner = package.function_signature(&json!({"function_signature_hash": pin.signature_hash}))
            .map_err(crate::validation)?;
        if checked::record_operand(&typed).is_some() {
            crate::dependency_upgrade::callbacks::records::check_requirement(
                package, &inner.typed, &pin.required_contract_hash,
            )?;
        } else if !checked::pointer_shape(&typed) {
            let shape = inner.unified_scalar_contract_types().map_err(crate::validation)?;
            crate::dependency_upgrade::scalar_contract(&package.tables, &pin.required_contract_hash, &shape)?;
        }
    }
    Ok(())
}

fn variable(expr: &Expr, name: &str) -> bool {
    matches!(expr,Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident(name))
}
fn digest(expr: &Expr) -> Result<String> {
    let Expr::Lit(lit) = expr else {
        return Err(invalid("expected exact callback digest"));
    };
    let syn::Lit::Str(text) = &lit.lit else {
        return Err(invalid("expected quoted callback digest"));
    };
    let value = text.value();
    if !lit.attrs.is_empty() || text.token().to_string() != format!("\"{value}\"") {
        return Err(invalid("nonliteral callback digest"));
    }
    Ok(value)
}
fn direct(call: &ExprCall) -> Result<DirectCall> {
    if !call.attrs.is_empty() || !variable(&call.func, "call") || call.args.len() < 2 {
        return Err(invalid("expected exact callback call"));
    }
    let reference = DirectCall {
        impl_hash: digest(&call.args[0])?,
        required_contract_hash: digest(&call.args[1])?,
    };
    reference.validate().map_err(crate::validation)?;
    Ok(reference)
}

fn package_target(package: &Package, owner: &str, name: &str) -> Result<PackageCall> {
    qualified_call_reference(package, owner, name)?
        .ok_or_else(|| invalid("a package callback requires a native import"))
}

/// Recheck the retained selection in the caller's own catalog on reload.
pub(crate) fn check_declaration(package: &Package, owner: &str, body: &Value) -> Result<()> {
    if let Some(Application { target: Target::PackageCall(reference), .. }) =
        Application::from_body(body).map_err(crate::validation)?
    {
        if package_target(package, owner, &reference.qualified_interface)? != reference {
            return Err(crate::validation("changed package callback requirement"));
        }
    }
    Ok(())
}

/// Resolve cb(x) or call(consumer, require, x, |v| target(v)).
pub(super) fn project(
    package: &Package, owner: &str, typed: &Value, source: &str,
) -> Result<Option<Value>> {
    let checked =
        checked::requirement(&typed["parameters"][1]["type"]).map_err(crate::validation)?;
    let forwarding = checked::identity_shape(typed);
    if !forwarding && checked.is_none() && !(source.contains('|') && source.contains("call")) {
        return Ok(None);
    }
    let block = match llmlang_spg::named_function_text::NamedFunctionText::checked_forward_syntax(source) {
        Ok(block) => block,
        Err(_) if checked.is_none() => return Ok(None),
        Err(e) => return Err(invalid(e.to_string())),
    };
    let expr = match block.stmts.as_slice() {
        [Stmt::Expr(Expr::Return(ret), Some(_))] if ret.attrs.is_empty() => ret.expr.as_deref(),
        [Stmt::Expr(expr, None)] => Some(expr),
        _ => None,
    };
    let name = typed["parameters"][0]["name"].as_str().unwrap_or_default();
    let expr = if forwarding {
        if checked.is_none() && typed["parameters"].as_array().map(Vec::len) == Some(1)
            && expr.is_some_and(|e| variable(e, name))
        {
            return Ok(Some(checked::identity_body(checked::record_operand(typed).is_some(), false)));
        }
        if checked.is_none() {
            if let Some(expr) = expr {
                if let Some((_,ast)) = llmlang_spg::checked_record_transform::project(typed,expr).map_err(crate::validation)? {
                    return Ok(Some(ast));
                }
            }
        }
        if checked.is_none() && !source.contains('|') { return Ok(None); }
        let Some(Expr::Unsafe(scope)) = expr else {
            return Err(invalid("identity callback invocation requires explicit unsafe scope"));
        };
        let [Stmt::Expr(inner, None)] = scope.block.stmts.as_slice() else {
            return Err(invalid("identity callback invocation must be the entire unsafe expression"));
        };
        if !scope.attrs.is_empty() { return Err(invalid("unexpected identity callback attributes")); }
        Some(inner)
    } else { expr };
    let Some(Expr::Call(call)) = expr else {
        if checked.is_some() {
            return Err(invalid("expected a unary callback invocation"));
        }
        return Ok(None);
    };
    if let Some(pin) = checked {
        check_exact_function_contract(package, &pin.required_contract_hash)?;
        if !call.attrs.is_empty()
            || !variable(
                &call.func,
                typed["parameters"][1]["name"].as_str().unwrap_or_default(),
            )
            || call.args.len() != 1
            || !variable(&call.args[0], name)
        {
            return Err(invalid(
                "callback argument or override differs from signature",
            ));
        }
        return Ok(Some(
            checked::consumer_body(typed).map_err(crate::validation)?,
        ));
    }
    if !variable(&call.func, "call") || call.args.len() != 4 {
        return Ok(None);
    }
    let Expr::Closure(closure) = &call.args[3] else {
        return Ok(None);
    };
    if !variable(&call.args[2], name)
        || !closure.attrs.is_empty()
        || closure.capture.is_some()
        || closure.movability.is_some()
        || closure.lifetimes.is_some()
        || closure.constness.is_some()
        || closure.asyncness.is_some()
        || closure.inputs.len() != 1
        || !matches!(closure.output, syn::ReturnType::Default)
    {
        return Err(invalid("unsupported callback capture or forwarding"));
    }
    let Pat::Ident(arg) = &closure.inputs[0] else {
        return Err(invalid("expected a callback argument"));
    };
    if !arg.attrs.is_empty()
        || arg.by_ref.is_some()
        || arg.mutability.is_some()
        || arg.subpat.is_some()
    {
        return Err(invalid("unsupported callback parameter"));
    }
    let Expr::Call(inner) = closure.body.as_ref() else {
        return Err(invalid("callback target must be an exact call"));
    };
    if !inner.attrs.is_empty()
        || !inner
            .args
            .last()
            .is_some_and(|v| variable(v, &arg.ident.to_string()))
    {
        return Err(invalid("callback must forward its argument exactly"));
    }
    let target = if inner.args.len() == 3 {
        Target::DirectCall(direct(inner)?)
    } else if inner.args.len() == 1 {
        let Expr::Path(path) = inner.func.as_ref() else {
            return Err(invalid("expected qualified callback target"));
        };
        let name = llmlang_spg::named_function_text::plain_qualified_call(path)
            .ok_or_else(|| invalid("unsupported callback package path"))?;
        Target::PackageCall(package_target(package, owner, &name)?)
    } else {
        return Err(invalid("unsupported checked callback invocation"));
    };
    let app = Application {
        consumer: direct(call)?,
        target,
    };
    Ok(Some(app.canonical_body().map_err(crate::validation)?))
}
