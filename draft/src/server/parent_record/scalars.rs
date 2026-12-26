//! Closed, portable fixed-width leaf providers. Body inspection here is a purity
//! gate only. The constructor consumes public predicates, never a body term.
use super::*;
use crate::{obligations::ResolvedCall, unified_source};
use llmlang_spg::{canonical_ast as ast, named_function_text::ScalarReference};
use syn::visit_mut::VisitMut;

pub(crate) fn calls(row: &Value) -> Result<Vec<ResolvedCall>> {
    if row["canonical_body"]["body"]["initializer"]
        .get("projected")
        .is_none()
        || row["canonical_body"]["body"]["kind"] != parent_record::KIND
    {
        return Ok(Vec::new());
    }
    row["named_text"]["scalar_references"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let ScalarReference::Direct { reference, .. } = serde_json::from_value(r.clone())?
            else {
                return Err(validation("expected exact projected scalar call"));
            };
            Ok(ResolvedCall {
                callee_impl_hash: reference.impl_hash,
                required_contract_hash: reference.required_contract_hash,
                binding: None,
            })
        })
        .collect()
}

// Resolve signatures from the authorized snapshot before parsing operands.
// The named reader replays these exact signatures and every occurrence is
// checked against the catalog again on restoration.
pub(super) fn references(package: &Package, source: &str) -> Result<Vec<ScalarReference>> {
    #[derive(Default)]
    struct Pins(Vec<(String, String)>);
    impl VisitMut for Pins {
        fn visit_expr_call_mut(&mut self, c: &mut syn::ExprCall) {
            if let [syn::Expr::Lit(a), syn::Expr::Lit(b), ..] =
                c.args.iter().take(2).collect::<Vec<_>>().as_slice()
            {
                if let (syn::Lit::Str(x), syn::Lit::Str(y)) = (&a.lit, &b.lit) {
                    self.0.push((x.value(), y.value()));
                }
            }
            syn::visit_mut::visit_expr_call_mut(self, c);
        }
    }
    let mut pins = Pins::default();
    pins.visit_block_mut(&mut syn::parse_str(source).map_err(validation)?);
    let catalog = ast::build_exact_scalar_call_catalog(
        &package.manifest,
        &package.tables["functions"],
        &package.tables["function_signatures"],
        &pins.0,
        ("", ""),
        changes::exact_direct_contract_admission(package),
    )
    .map_err(validation)?;
    Ok(catalog
        .into_iter()
        .map(
            |((impl_hash, required_contract_hash), signature)| ScalarReference::Direct {
                reference: ast::DirectCall {
                    impl_hash,
                    required_contract_hash,
                },
                signature,
            },
        )
        .collect())
}

pub(super) fn kind(t: ast::ScalarType) -> Result<&'static str> {
    use ast::ScalarType::*;
    Ok(match t {
        I8 => "I8",
        I16 => "I16",
        I32 => "I32",
        I64 => "I64",
        U8 => "U8",
        U16 => "U16",
        U32 => "U32",
        U64 => "U64",
        Bool => "Bool",
        _ => return Err(validation("expected fixed-width projected scalar")),
    })
}

// A finite expression tree cannot loop, suspend or call out. Checked
// arithmetic can still fail. The independent body VC must exclude every
// intermediate overflow under the exact, error-free public contract.
fn pure(value: &ast::Expression) -> bool {
    use ast::{
        CheckedArithmetic::{Add, Divide, Multiply, Subtract},
        Expression::*,
    };
    match value {
        Binding { .. } | I64 { .. } | Integer { .. } | Bool { .. } => true,
        CheckedArithmetic {
            operator: Add | Subtract | Multiply | Divide,
            left,
            right,
        }
        | Compare { left, right, .. }
        | LogicalAnd { left, right }
        | LogicalOr { left, right } => pure(left) && pure(right),
        LogicalNot { operand } => pure(operand),
        _ => false,
    }
}

// Use the same typed contract frontend as the provider proof. Bind names
// to ordered formal slots before instantiating a particular occurrence.
fn term(expr: &Value, names: &[&str]) -> Result<Value> {
    let bad = || validation("expected a scalar public contract operand");
    match expr["op"].as_str() {
        // The shared frontend only binds result in a postcondition.
        Some("variable") if expr["name"] == "result" => Ok(json!({"result":true})),
        Some("variable") => {
            let i = names
                .iter()
                .position(|name| expr["name"] == *name)
                .ok_or_else(bad)?;
            Ok(json!({"formal":i}))
        }
        Some("literal") if expr["value"].is_boolean() => Ok(json!({"constant":expr["value"]})),
        Some("literal") => {
            let n = expr["value"]
                .as_str()
                .and_then(|n| n.parse::<u64>().ok())
                .ok_or_else(bad)?;
            Ok(json!({"constant":n}))
        }
        Some("negate") if expr["args"][0]["op"] == "literal" => {
            let n = format!("-{}", expr["args"][0]["value"].as_str().ok_or_else(bad)?)
                .parse::<i64>()
                .map_err(|_| bad())?;
            Ok(json!({"constant":n}))
        }
        Some(op @ ("+" | "-" | "*" | "quotient")) => Ok(json!({
            "arithmetic":op, "left":term(&expr["args"][0],names)?, "right":term(&expr["args"][1],names)?
        })),
        Some(op @ ("==" | "!=" | "<" | "<=" | ">" | ">=" | "and" | "or" | "not" | "negate")) => {
            let args = expr["args"]
                .as_array()
                .ok_or_else(bad)?
                .iter()
                .map(|arg| term(arg, names))
                .collect::<Result<Vec<_>>>()?;
            Ok(json!({"operator":op,"args":args}))
        }
        _ => Err(bad()),
    }
}

pub(super) fn provider(
    package: &Package,
    reference: &ast::DirectCall,
    signature: &ast::ScalarCallSignature,
) -> Result<Value> {
    let pin = &reference.impl_hash;
    let contract = &reference.required_contract_hash;
    let key = (pin.clone(), contract.clone());
    let catalog = ast::build_exact_scalar_call_catalog(
        &package.manifest,
        &package.tables["functions"],
        &package.tables["function_signatures"],
        std::slice::from_ref(&key),
        ("", ""),
        changes::exact_direct_contract_admission(package),
    )
    .map_err(validation)?;
    let row = &package.tables["functions"][pin];
    native::check_direct_target(row)?;
    let body = unified_source::decode_row(package, row)?.body;
    if catalog.get(&key) != Some(signature)
        || body.callable_kind != ast::ScalarCallableKind::Synchronous
        || !matches!(
            body.statements.as_slice(),
            [ast::Statement::Return {value}] if pure(value)
        )
    {
        return Err(validation(
            "expected an ordinary pure fixed-width scalar leaf",
        ));
    }
    let sig = package.function_signature(row).map_err(validation)?;
    let names = sig.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing scalar formals"))?
        .iter()
        .map(|p| {
            p["name"]
                .as_str()
                .filter(|n| *n != "result")
                .ok_or_else(|| validation("invalid scalar formal"))
        })
        .collect::<Result<Vec<_>>>()?;
    let types = signature
        .parameters
        .iter()
        .map(|t| Ok(kind(*t)?.to_ascii_lowercase()))
        .collect::<Result<Vec<_>>>()?;
    let params = names
        .iter()
        .copied()
        .zip(types.iter().map(String::as_str))
        .collect::<Vec<_>>();
    let result = kind(signature.result)?.to_ascii_lowercase();
    let mut rules = Vec::new();
    for rule in package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == *contract)
    {
        let bad = || validation("expected scalar clauses and no error outcomes");
        let post = rule["kind"] == "ensures";
        if !post && rule["kind"] != "requires" {
            return Err(bad());
        }
        let clauses = crate::scalar_backend::clauses(&[rule], &params, &result)?;
        let ir = crate::contract_frontend::compile(&clauses)?.ir;
        let [expr] = ir[if post { "ensures" } else { "requires" }]
            .as_array()
            .ok_or_else(bad)?
            .as_slice()
        else {
            return Err(bad());
        };
        if matches!(
            expr["op"].as_str(),
            Some("==" | "!=" | "<" | "<=" | ">" | ">=")
        ) {
            rules.push(json!({
                "rule_hash":rule["rule_hash"], "post":post, "op":expr["op"],
                "left":term(&expr["args"][0],&names)?, "right":term(&expr["args"][1],&names)?
            }));
        } else {
            rules.push(
                json!({"rule_hash":rule["rule_hash"],"post":post,"predicate":term(expr,&names)?}),
            );
        }
    }
    fn mentions_result(v: &Value) -> bool {
        match v {
            Value::Array(items) => items.iter().any(mentions_result),
            Value::Object(map) => {
                map.get("result") == Some(&Value::Bool(true)) || map.values().any(mentions_result)
            }
            _ => false,
        }
    }
    if !rules
        .iter()
        .any(|r| r["post"] == true && mentions_result(r))
    {
        return Err(validation(
            "projected scalar call requires a public result guarantee",
        ));
    }
    Ok(
        json!({"callee_impl_hash":pin,"required_contract_hash":contract,"function_signature_hash":row["function_signature_hash"],"rules":rules}),
    )
}

// The typed projection has already rejected every other call form.
// Keep the source tree intact so guards and operand order survive emission.
pub(super) fn lower(block: &mut syn::Block, calls: &[Value]) -> Result<()> {
    struct Lower<'a> {
        calls: &'a [Value],
        index: usize,
        invalid: bool,
    }
    impl VisitMut for Lower<'_> {
        fn visit_expr_mut(&mut self, expr: &mut syn::Expr) {
            syn::visit_mut::visit_expr_mut(self, expr);
            let syn::Expr::Call(call) = expr else { return };
            let Some(expected) = self.calls.get(self.index) else {
                self.invalid = true;
                return;
            };
            let mut args = call.args.iter();
            for key in ["callee_impl_hash", "required_contract_hash"] {
                if !matches!(args.next(),Some(syn::Expr::Lit(syn::ExprLit{lit:syn::Lit::Str(s),..})) if expected[key]==s.value())
                {
                    self.invalid = true;
                    return;
                }
            }
            let symbol = native::source_symbol(expected["callee_impl_hash"].as_str().unwrap());
            // The ordinary scalar ABI wraps even an unconditional return
            // in Result. The no-error body VC excludes failures on the
            // domain established independently by each guarded call VC.
            *expr = syn::parse_quote!(#symbol(#(#args),*).unwrap());
            self.index += 1;
        }
    }
    let mut lower = Lower {
        calls,
        index: 0,
        invalid: false,
    };
    lower.visit_block_mut(block);
    if lower.invalid || lower.index != calls.len() {
        return Err(validation("projected call order or identity changed"));
    }
    Ok(())
}
