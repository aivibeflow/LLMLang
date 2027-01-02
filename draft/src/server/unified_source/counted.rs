//! Complete finite expansion shared by synchronous scalar proofs and native
//! lowering. The stored loop, references and lexical names stay unexpanded.
use super::{
    binding_name, expression, statement, unsupported, validation, Comparison, Expression, Result,
    Statement,
};
use llmlang_spg::canonical_ast::{LoopDirection, Pattern, Place, ScalarCallableKind};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn contains(items: &[Statement]) -> bool {
    items.iter().any(|item| match item {
        Statement::While { .. } | Statement::For { .. } => true,
        Statement::If {
            then_branch,
            else_branch,
            ..
        } => contains(then_branch) || contains(else_branch),
        Statement::Block { statements } => contains(statements),
        _ => false,
    })
}

// IDs are unique throughout the validated body. Only immutable scalar
// definitions can serve as nonlocal endpoints. An element write cannot
// change an array's extent.
#[derive(Default)]
struct Facts {
    lengths: BTreeMap<u32, u64>,
    literals: BTreeMap<u32, i128>,
    writes: BTreeSet<u32>,
}

impl Facts {
    fn collect(&mut self, items: &[Statement]) {
        for item in items {
            match item {
                Statement::Let {
                    id,
                    initializer: Expression::ArrayLiteral { length, .. },
                    ..
                } => {
                    self.lengths.insert(*id, *length);
                }
                Statement::Let {
                    id, initializer, ..
                } => {
                    if let Ok(value) = literal(initializer) {
                        self.literals.insert(*id, value);
                    }
                }
                Statement::Assign {
                    place: Place::Local { id },
                    ..
                } => {
                    self.writes.insert(*id);
                }
                Statement::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    self.collect(then_branch);
                    self.collect(else_branch);
                }
                Statement::For { body, .. } | Statement::While { body, .. } => self.collect(body),
                _ => {}
            }
        }
    }

    fn length(&self, expr: &Expression) -> Result<u64> {
        let len = match expr {
            Expression::ArrayLiteral { length, .. } => Some(*length),
            Expression::Binding { id } => self.lengths.get(id).copied(),
            _ => None,
        };
        len.filter(|n| (1..=256).contains(n))
            .ok_or_else(|| unsupported("non-static scalar array extent"))
    }

    fn endpoint(&self, expr: &Expression) -> Result<i128> {
        match expr {
            Expression::Binding { id } if !self.writes.contains(id) => self
                .literals
                .get(id)
                .copied()
                .ok_or_else(|| unsupported("dynamic counted loop endpoint")),
            Expression::SliceLen { operand } => Ok(i128::from(self.length(operand)?)),
            _ => literal(expr),
        }
    }
}

fn literal(expr: &Expression) -> Result<i128> {
    match expr {
        Expression::Integer { value, .. } => value.parse().map_err(validation),
        Expression::I64 { value } => Ok(i128::from(*value)),
        _ => Err(unsupported("nonliteral counted loop endpoint")),
    }
}

pub(crate) fn expand(
    items: &[Statement],
    scope: super::ScalarScope<'_>,
    kind: ScalarCallableKind,
) -> Result<Vec<Value>> {
    if kind != ScalarCallableKind::Synchronous {
        return Err(unsupported("counted loop across a suspension boundary"));
    }
    let mut facts = Facts::default();
    facts.collect(items);
    Expansion {
        scope,
        facts,
        budget: 2048,
    }
    .block(items, None, 0)
}

#[derive(Clone, Copy)]
struct Iteration<'a> {
    live: &'a str,
    step: &'a str,
    counter: Option<u32>,
    advanced: bool,
}

// Branches propagate control to their own suffix and the enclosing suffix.
// A nested loop handles its own exits.
fn exits(item: &Statement) -> bool {
    match item {
        Statement::Break | Statement::Continue => true,
        Statement::If {
            then_branch,
            else_branch,
            ..
        } => then_branch.iter().chain(else_branch).any(exits),
        _ => false,
    }
}

struct Expansion<'a> {
    scope: super::ScalarScope<'a>,
    facts: Facts,
    budget: usize,
}

impl Expansion<'_> {
    fn fresh(&self, prefix: &str) -> String {
        let mut name = format!("loop_{prefix}_{}", self.budget);
        while self.scope.parameters.contains(&name) {
            name.push('_');
        }
        name
    }

    fn block(
        &mut self,
        items: &[Statement],
        mut iteration: Option<Iteration<'_>>,
        guards: usize,
    ) -> Result<Vec<Value>> {
        if guards > 12 {
            return Err(unsupported("counted guard nesting limit"));
        }
        let mut out = Vec::new();
        for (index, item) in items.iter().enumerate() {
            self.budget = self
                .budget
                .checked_sub(1)
                .ok_or_else(|| unsupported("counted loop expansion budget"))?;
            match item {
                Statement::While { body, .. } | Statement::For { body, .. } => {
                    let live = self.fresh("live");
                    let step = self.fresh("step");
                    let mut counter = None;
                    let mut element = None;
                    let mut condition = None;
                    let trips = match item {
                        Statement::For {
                            iterator, pattern, ..
                        } => {
                            let n = self.facts.length(iterator)?;
                            // An inline literal must finish evaluating every
                            // element before *any* iteration, even for '_'.
                            let name = match iterator {
                                Expression::Binding { id } => binding_name(*id, self.scope.parameters),
                                Expression::ArrayLiteral { .. } => {
                                    let name = self.fresh("array");
                                    out.push(json!([
                                        "let",
                                        name,
                                        expression(iterator, self.scope)?
                                    ]));
                                    name
                                }
                                _ => return Err(unsupported("non-array traversal")),
                            };
                            match pattern {
                                Pattern::Binding { id } => {
                                    element = Some((binding_name(*id, self.scope.parameters), name))
                                }
                                Pattern::Wildcard => {}
                                _ => return Err(unsupported("non-scalar traversal pattern")),
                            }
                            n
                        }
                        Statement::While {
                            condition: test,
                            measure,
                            ..
                        } => {
                            // Intervening initializers cannot write to an existing scalar.
                            let Some(Statement::Let { id, initializer, .. }) = items[..index].iter().rev()
                                .take_while(|s| matches!(s, Statement::Let { .. }))
                                .find(|s| matches!(s, Statement::Let { id, .. } if *id == measure.counter))
                            else {
                                return Err(unsupported("nonlocal counter initialization"));
                            };
                            // Short-circuit order is essential: the first
                            // comparison must already be false at exhaustion.
                            let mut first = test;
                            while let Expression::LogicalAnd { left, .. } = first {
                                first = left;
                            }
                            let Expression::Compare {
                                operator,
                                left,
                                right,
                            } = first
                            else {
                                return Err(unsupported("missing leading counted comparison"));
                            };
                            if *id != measure.counter
                                || measure.direction != LoopDirection::IncrementToBound
                                || **left != (Expression::Binding { id: *id })
                                || **right != measure.bound
                                || !matches!(operator, Comparison::Less | Comparison::LessOrEqual)
                            {
                                return Err(unsupported("non-unit counted loop"));
                            }
                            // An inclusive endpoint at the type maximum
                            // retains the checked overflow on the last step.
                            let n = self.facts.endpoint(right)?
                                - self.facts.endpoint(initializer)?
                                + i128::from(*operator == Comparison::LessOrEqual);
                            if n > 256 {
                                return Err(unsupported(
                                    "counted loop exceeds 256 possible iterations",
                                ));
                            }
                            counter = Some(*id);
                            condition = Some(expression(test, self.scope)?);
                            // Retain the first (false) test and its guarded body
                            // even for zero trips. This keeps every reference
                            // visible to admission and dependency extraction.
                            n.max(1) as u64
                        }
                        _ => unreachable!(),
                    };
                    let control = body.iter().any(exits);
                    out.push(json!(["let", live, ["bool", true]]));
                    for i in 0..trips {
                        let mut steps = Vec::new();
                        if let Some((binding, array)) = &element {
                            steps.push(json!(["let", binding, ["index", array, ["usize", i]]]));
                        }
                        if control {
                            steps.push(json!(["let", step, ["bool", true]]));
                        }
                        let state = Iteration {
                            live: &live,
                            step: &step,
                            counter,
                            advanced: counter.is_none(),
                        };
                        steps.extend(self.block(body, Some(state), guards)?);
                        if steps.is_empty() {
                            return Err(unsupported("empty wildcard traversal"));
                        }
                        if let Some(test) = &condition {
                            steps = vec![json!([
                                "if",
                                test,
                                steps,
                                [["assign", live, ["bool", false]]]
                            ])];
                        }
                        out.push(json!(["if", ["var", live], steps, []]));
                    }
                }
                Statement::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    let test = expression(condition, self.scope)?;
                    let yes = self.block(then_branch, iteration, guards)?;
                    let no = self.block(else_branch, iteration, guards)?;
                    out.push(json!(["if", test, yes, no]));
                }
                Statement::Break | Statement::Continue => {
                    let state =
                        iteration.ok_or_else(|| unsupported("loop control outside iteration"))?;
                    if matches!(item, Statement::Break) {
                        out.push(json!(["assign", state.live, ["bool", false]]));
                    } else if !state.advanced {
                        return Err(unsupported("continue before counted progress"));
                    }
                    out.push(json!(["assign", state.step, ["bool", false]]));
                }
                Statement::Block { .. } => {
                    return Err(unsupported("standalone block in counted projection"))
                }
                _ => {
                    if let (
                        Some(state),
                        Statement::Assign {
                            place: Place::Local { id },
                            ..
                        },
                    ) = (&mut iteration, item)
                    {
                        if state.counter == Some(*id) {
                            state.advanced = true;
                        }
                    }
                    out.push(statement(item, self.scope)?);
                }
            }
            if exits(item) && index + 1 < items.len() {
                let state = iteration.ok_or_else(|| unsupported("unscoped loop exit"))?;
                let rest = self.block(&items[index + 1..], iteration, guards + 1)?;
                out.push(json!(["if", ["var", state.step], rest, []]));
                break;
            }
        }
        Ok(out)
    }
}
