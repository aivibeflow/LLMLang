//! Verify one transition of an owned iterator filter.

use super::{sequence_proof, Result};
use serde_json::{json, Value};
use syn::{Block, Expr, Pat, Stmt, UnOp};

use sequence_proof::{binding, direct_callee, iterator_pull_block, path_is, unsupported};

const MAX_SOURCE_BYTES: usize = 4096;
const MAX_PREDICATE_CALLS: usize = 8;

enum Action {
    Continue,
    Yield,
    Stop,
}

#[derive(Clone, Default)]
struct Path {
    guards: Vec<String>,
    calls: usize,
}

struct Filter<'a> {
    item: &'a str,
    predicate: &'a str,
    failures: Vec<String>,
}

impl Filter<'_> {
    fn condition(&self, expr: &Expr, path: &mut Path) -> Result<String> {
        match expr {
            Expr::Paren(inner) if inner.attrs.is_empty() => self.condition(&inner.expr, path),
            Expr::Unary(inner) if inner.attrs.is_empty() && matches!(inner.op, UnOp::Not(_)) => {
                Ok(format!("(not {})", self.condition(&inner.expr, path)?))
            }
            Expr::Lit(literal) if literal.attrs.is_empty() => {
                let syn::Lit::Bool(value) = &literal.lit else {
                    return Err(unsupported());
                };
                Ok(value.value.to_string())
            }
            Expr::Call(call) if direct_callee(call, 1)? == self.predicate => {
                let Expr::Reference(argument) = &call.args[0] else {
                    return Err(unsupported());
                };
                if !argument.attrs.is_empty()
                    || argument.mutability.is_some()
                    || !path_is(&argument.expr, self.item)
                    || path.calls == MAX_PREDICATE_CALLS
                {
                    return Err(unsupported());
                }
                let observation = format!("predicate_{}", path.calls);
                path.calls += 1;
                Ok(observation)
            }
            _ => Err(unsupported()),
        }
    }

    fn finish(&mut self, path: Path, action: Action) {
        let conforms = match (path.calls, action) {
            (1, Action::Continue) => "(not predicate_0)",
            (1, Action::Yield) => "predicate_0",
            _ => "false",
        };
        let guards = path.guards.join(" ");
        self.failures
            .push(format!("(and yielded true {guards} (not {conforms}))"));
    }

    fn step(&mut self, block: &Block, mut path: Path) -> Result<()> {
        match block.stmts.as_slice() {
            [] => self.finish(path, Action::Continue),
            [Stmt::Expr(Expr::Return(result), Some(_))] if result.attrs.is_empty() => {
                let result = result.expr.as_deref().ok_or_else(unsupported)?;
                let action = if path_is(result, "None") {
                    Action::Stop
                } else {
                    let Expr::Call(some) = result else {
                        return Err(unsupported());
                    };
                    if direct_callee(some, 1)? != "Some" || !path_is(&some.args[0], self.item) {
                        return Err(unsupported());
                    }
                    Action::Yield
                };
                self.finish(path, action);
            }
            [Stmt::Expr(Expr::If(branch), None)] if branch.attrs.is_empty() => {
                let condition = self.condition(&branch.cond, &mut path)?;
                let mut selected = path.clone();
                selected.guards.push(condition.clone());
                self.step(&branch.then_branch, selected)?;
                path.guards.push(format!("(not {condition})"));
                if let Some((_, other)) = &branch.else_branch {
                    let Expr::Block(other) = other.as_ref() else {
                        return Err(unsupported());
                    };
                    if !other.attrs.is_empty() || other.label.is_some() {
                        return Err(unsupported());
                    }
                    self.step(&other.block, path)?;
                } else {
                    self.finish(path, Action::Continue);
                }
            }
            _ => return Err(unsupported()),
        }
        Ok(())
    }
}

fn conditions(source: &str, iterator: &str, predicate: &str) -> Result<String> {
    if source.len() > MAX_SOURCE_BYTES || iterator == predicate {
        return Err(unsupported());
    }
    let syntax: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let [input_local, predicate_local, Stmt::Expr(Expr::Call(factory), None)] =
        syntax.stmts.as_slice()
    else {
        return Err(unsupported());
    };
    for (local, parameter) in [(input_local, iterator), (predicate_local, predicate)] {
        let (name, value) = binding(local, true)?;
        if name != parameter || !path_is(value, parameter) {
            return Err(unsupported());
        }
    }
    let body = iterator_pull_block(factory)?;
    let [Stmt::Expr(Expr::ForLoop(step), None), Stmt::Expr(after, None)] = body.stmts.as_slice()
    else {
        return Err(unsupported());
    };
    let Expr::Reference(input) = step.expr.as_ref() else {
        return Err(unsupported());
    };
    let Pat::Ident(item) = step.pat.as_ref() else {
        return Err(unsupported());
    };
    if !step.attrs.is_empty()
        || step.label.is_some()
        || !input.attrs.is_empty()
        || input.mutability.is_none()
        || !path_is(&input.expr, iterator)
        || !item.attrs.is_empty()
        || item.by_ref.is_some()
        || item.mutability.is_some()
        || item.subpat.is_some()
        || item.ident == iterator
        || item.ident == predicate
        || !path_is(after, "None")
    {
        return Err(unsupported());
    }

    // One observation on the borrowed source enters the loop on Some.
    // None skips the loop, invokes no callback, and reaches the None tail.
    // A continuing step has consumed only that item and its observed
    // predicate call. Composing such steps preserves the full rejected
    // prefix, including effects of a stateful predicate, before the first
    // yielded match or the next None event.
    let item = item.ident.to_string();
    let mut filter = Filter {
        item: &item,
        predicate,
        failures: Vec::new(),
    };
    filter.step(&step.body, Path::default())?;
    let declarations = (0..MAX_PREDICATE_CALLS)
        .map(|index| format!("(declare-const predicate_{index} Bool)"))
        .collect::<Vec<_>>()
        .join(
            "
",
        );
    Ok(format!(
        "(declare-const yielded Bool)
{declarations}
(assert (or {}))",
        filter.failures.join(
            "
"
        )
    ))
}

pub(super) fn job(
    signature: &Value,
    source: &str,
    implementation: &str,
    check: &Value,
    rules: &[&Value],
) -> Result<Option<Value>> {
    let Some([element]) = signature["type_parameters"].as_array().map(Vec::as_slice) else {
        return Ok(None);
    };
    let Some(element) = element.as_str() else {
        return Ok(None);
    };
    let Some([input, callback]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return Ok(None);
    };
    if input["type"] != format!("Iterator<{element}>")
        || signature["result"] != format!("Iterator<{element}>")
        || callback["type"] != format!("CallableMut<Shared<{element}>,Bool>")
    {
        return Ok(None);
    }
    let (Some(input), Some(callback)) = (input["name"].as_str(), callback["name"].as_str()) else {
        return Ok(None);
    };
    let [rule] = rules else {
        return Ok(None);
    };
    if rule["kind"] != "ensures"
        || rule["predicate"] != format!("filters_in_order({input}, {callback})")
        || !rule["check_boundary"].is_null()
    {
        return Ok(None);
    }
    match conditions(source, input, callback) {
        Ok(conditions) => {
            let mut job = check.clone();
            job["implementation_hash"] = json!(implementation);
            job["rule_hash"] = rule["rule_hash"].clone();
            job["predicate"] = rule["predicate"].clone();
            job["conditions"] = json!(conditions);
            Ok(Some(job))
        }
        Err(error) if error.code == "UnsupportedProfile" => Ok(None),
        Err(error) => Err(error),
    }
}
