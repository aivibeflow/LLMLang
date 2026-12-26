//! Closed, portable I64 leaf providers. Body inspection here is a purity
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
            [ast::Statement::Return {
                value: ast::Expression::Binding { .. }
                    | ast::Expression::I64 { .. }
                    | ast::Expression::Integer { .. }
            }]
        )
    {
        return Err(validation("expected an ordinary pure I64 scalar leaf"));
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
    let mut rules = Vec::new();
    for rule in package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == *contract)
    {
        let bad = || validation("expected one direct I64 comparison per scalar contract rule");
        let tokens = rule["predicate"]
            .as_str()
            .ok_or_else(bad)?
            .split_ascii_whitespace()
            .collect::<Vec<_>>();
        let [lhs, op, rhs] = tokens.as_slice() else {
            return Err(bad());
        };
        let post = rule["kind"] == "ensures";
        let operand = |s: &str| -> Result<Value> {
            if post && s == "result" {
                return Ok(json!({"result":true}));
            }
            if let Some(i) = names.iter().position(|n| *n == s) {
                return Ok(json!({"formal":i}));
            }
            let n = s.parse::<i64>().map_err(|_| bad())?;
            if n.to_string() != s {
                return Err(bad());
            }
            Ok(json!({"constant":n}))
        };
        if (!post && rule["kind"] != "requires")
            || !matches!(*op, "==" | "!=" | "<" | "<=" | ">" | ">=")
            || (post && *lhs != "result")
        {
            return Err(bad());
        }
        rules.push(json!({"rule_hash":rule["rule_hash"],"post":post,"left":operand(lhs)?,"op":op,"right":operand(rhs)?}));
    }
    if !rules.iter().any(|r| r["post"] == true) {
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
            // in Result. The provider gate admits only a parameter or
            // literal return, with no failure operation or checked arithmetic.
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
