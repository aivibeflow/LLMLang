//! Source elaboration for checked unary applications. Target selection is
//! explicit in each forwarding closure. Never search by matching signature.
use super::*;
use llmlang_spg::canonical_ast::DirectCall;
use llmlang_spg::checked_callback::{self as checked, Application, Target};
use syn::{Expr, ExprCall, Pat, Stmt};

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

/// Resolve cb(x) or call(consumer, require, x, |v| target(v)).
pub(super) fn project(package: &Package, typed: &Value, source: &str) -> Result<Option<Value>> {
    let checked =
        checked::requirement(&typed["parameters"][1]["type"]).map_err(crate::validation)?;
    let forwarding = checked::identity_shape(typed);
    if !forwarding && checked.is_none() && !(source.contains('|') && source.contains("call")) {
        return Ok(None);
    }
    let block: syn::Block = match syn::parse_str(source) {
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
        if path.qself.is_some()
            || !path.attrs.is_empty()
            || path.path.leading_colon.is_some()
            || path.path.segments.len() != 2
            || path.path.segments.iter().any(|s| !s.arguments.is_empty())
        {
            return Err(invalid("unsupported callback package path"));
        }
        let slot = path.path.segments[0].ident.to_string();
        let name = format!("{slot}.{}", path.path.segments[1].ident);
        Target::PackageCall(pinned_package_requirement(package, &slot, &name)?)
    } else {
        return Err(invalid("unsupported checked callback invocation"));
    };
    let app = Application {
        consumer: direct(call)?,
        target,
    };
    Ok(Some(app.canonical_body().map_err(crate::validation)?))
}
