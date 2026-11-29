//! Project the checked native floating-point fragment for the proof backend.

use super::{json, validation, Package, Result, Value};
use syn::spanned::Spanned;
use syn::{BinOp, Expr, Lit, Pat, Path, PathArguments, Stmt, UnOp};

pub(super) fn handles(check: &Value) -> bool {
    matches!(
        check["kind"].as_str(),
        Some("body_conformance" | "public_refinement" | "call_refinement")
    )
}

pub(super) fn signature(package: &Package, row: &Value) -> Option<Value> {
    let mut signature = package.function_signature(row).ok()?.typed;
    let mut has_float = false;
    fn normalize(kind: &mut Value, has_float: &mut bool) -> Option<()> {
        if let Some(name) = kind.as_str() {
            let canonical = match name {
                "E4M3FN" => "F8E4M3FN",
                "E5M2" => "F8E5M2",
                name => name,
            };
            match canonical {
                "F16" | "F32" | "F64" | "F8E4M3FN" | "F8E5M2" => {
                    *has_float = true;
                    *kind = json!(canonical);
                }
                "Bool" | "UI8" | "UI16" | "UI32" | "UI64" => {}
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
    normalize(&mut signature["result"], &mut has_float)?;
    has_float.then_some(signature)
}

pub(super) fn job(
    package: &Package,
    implementation: &str,
    signature: Value,
    check: &Value,
    lower_body: bool,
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
    job["required_rules"] = json!(rules(required));
    if lower_body
        && check["kind"] == "body_conformance"
        && !package.tables["verification_obligations"]
            .values()
            .any(|call| {
                call["kind"] == "call_compatibility" && call["caller_impl_hash"] == implementation
            })
    {
        let source = row["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("expected floating-point source"))?;
        let syntax: syn::Block = syn::parse_str(source).map_err(validation)?;
        job["body"] = block(&syntax, Tail::Function).unwrap_or(Value::Null);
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

fn block(block: &syn::Block, tail: Tail) -> Option<Value> {
    let (last, bindings) = block.stmts.split_last()?;
    let mut locals = Vec::new();
    for statement in bindings {
        let local = match statement {
            Stmt::Local(local) => local,
            // The taken branch must explicitly return. Only the remaining
            // path reaches the subsequent statements in the enclosing block.
            Stmt::Expr(Expr::If(guard), _)
                if !matches!(tail, Tail::Value)
                    && guard.attrs.is_empty()
                    && guard.else_branch.is_none() =>
            {
                locals.push(json!([
                    "guard",
                    expression(&guard.cond)?,
                    self::block(&guard.then_branch, Tail::Return)?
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
            expression(&init.expr)?
        ]));
    }
    let value = match last {
        Stmt::Expr(Expr::Return(stmt), _)
            if !matches!(tail, Tail::Value) && stmt.attrs.is_empty() =>
        {
            expression(stmt.expr.as_ref()?)?
        }
        Stmt::Expr(expr, None) if !matches!(tail, Tail::Return) => expression(expr)?,
        _ => return None,
    };
    Some(json!([locals, value]))
}

fn observed(expr: Value, label: &str, span: proc_macro2::Span) -> Value {
    let start = span.start();
    json!(["observe", {"operation": label, "line": start.line, "column": start.column + 1}, expr])
}

fn expression(expr: &Expr) -> Option<Value> {
    match expr {
        Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() => {
            Some(json!(["name", path.path.get_ident()?.to_string()]))
        }
        Expr::Paren(group) if group.attrs.is_empty() => expression(&group.expr),
        Expr::Block(value) if value.attrs.is_empty() && value.label.is_none() => {
            Some(json!(["block", block(&value.block, Tail::Value)?]))
        }
        Expr::If(value) if value.attrs.is_empty() => Some(json!([
            "if",
            expression(&value.cond)?,
            ["block", block(&value.then_branch, Tail::Value)?],
            expression(&value.else_branch.as_ref()?.1)?,
        ])),
        Expr::Lit(literal) if literal.attrs.is_empty() => match &literal.lit {
            Lit::Bool(value) => Some(json!(["bool", value.value])),
            Lit::Float(value) if matches!(value.suffix(), "" | "f32" | "f64") => Some(json!([
                "float",
                value.suffix().to_uppercase(),
                value.base10_digits()
            ])),
            Lit::Int(value) if matches!(value.suffix(), "ui8" | "ui16" | "ui32" | "ui64") => {
                Some(json!([
                    "integer",
                    value.suffix().to_uppercase(),
                    value.base10_digits()
                ]))
            }
            _ => None,
        },
        Expr::Call(call) if call.attrs.is_empty() => {
            let Expr::Path(path) = call.func.as_ref() else {
                return None;
            };
            if path.qself.is_some() || !path.attrs.is_empty() {
                return None;
            }
            let name = path_name(&path.path)?;
            let args = call
                .args
                .iter()
                .map(expression)
                .collect::<Option<Vec<_>>>()?;
            let expr = json!(["call", name, args]);
            if name.ends_with("::from_f32") || name.ends_with("::from_f64") {
                Some(observed(expr, &name, call.func.span()))
            } else {
                Some(expr)
            }
        }
        Expr::MethodCall(call) if call.attrs.is_empty() && call.turbofish.is_none() => {
            let args = call
                .args
                .iter()
                .map(expression)
                .collect::<Option<Vec<_>>>()?;
            Some(json!([
                "method",
                call.method.to_string(),
                expression(&call.receiver)?,
                args
            ]))
        }
        Expr::Binary(binary) if binary.attrs.is_empty() => {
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
                expression(&binary.left)?,
                expression(&binary.right)?
            ]);
            if matches!(op, "+" | "-" | "*" | "/") {
                Some(observed(expr, op, binary.op.span()))
            } else {
                Some(expr)
            }
        }
        Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Neg(_)) => {
            Some(json!(["negate", expression(&unary.expr)?]))
        }
        Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Not(_)) => {
            Some(json!(["not", expression(&unary.expr)?]))
        }
        _ => None,
    }
}
