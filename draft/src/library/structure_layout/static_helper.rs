//! Closed, unary U8 additions in flat constructor fields.
//! The original AST retains the exact direct call. This projection is used
//! only to check and lower the body, never for identity or dependency edges.
use crate::canonical_ast::{
    AstEnvelope, CheckedArithmetic, DirectCall, Expression, ScalarCallSignature, ScalarType,
    Statement,
};
use crate::{invalid, Result, Tables};
use serde_json::{json, Value};

pub struct Site {
    pub reference: DirectCall,
    pub argument: u8,
    pub limit: u8,
    pub increment: u8,
}

fn unsupported() -> crate::Error {
    invalid("unsupported closed constructor helper or precondition")
}

enum Step {
    Add(u8),
    Invoke(DirectCall),
}

struct Definition {
    limit: u8,
    expected: u8,
    // In evaluation order, starting with the single read of x.
    steps: Vec<Step>,
}

// Keep the existing unary contract. Accept only the spine of a checked
// addition or a direct unary call. In particular a promise of purity
// cannot authorize discarded statements, another argument or a loop.
fn check(
    reference: &DirectCall,
    signature: &str,
    provided: &str,
    arch: &str,
    os: &str,
    body: &Value,
    rules: Vec<(&str, &str)>,
) -> Option<Definition> {
    if signature != "(x: U8) -> U8"
        || provided != reference.required_contract_hash
        || (arch, os) != ("", "")
        || rules.len() != 2
    {
        return None;
    }
    let bound = rules.iter().find(|(k, _)| *k == "requires")?.1;
    let limit = bound.strip_prefix("x <= ")?.parse::<u8>().ok()?;
    let claim = rules.iter().find(|(k, _)| *k == "ensures")?.1;
    let expected = claim.strip_prefix("result == x + ")?.parse::<u8>().ok()?;
    if bound != format!("x <= {limit}") || claim != format!("result == x + {expected}") {
        return None;
    }

    let value = &body["body"]["statements"][0]["value"];
    if *body
        != json!({"encoding_version":1,"body":{"parameters":["u8"],"result":"u8",
        "statements":[{"kind":"return","value":value}]}})
    {
        return None;
    }
    let expr: Expression = serde_json::from_value(value.clone()).ok()?;
    if serde_json::to_value(&expr).ok()? != *value {
        return None;
    }
    let mut cursor = &expr;
    let mut steps = Vec::new();
    loop {
        match cursor {
            Expression::Binding { id: 0 } => break,
            Expression::CheckedArithmetic {
                operator: CheckedArithmetic::Add,
                left,
                right,
            } => {
                let Expression::Integer {
                    ty: ScalarType::U8,
                    value,
                } = right.as_ref()
                else {
                    return None;
                };
                let n = value.parse::<u8>().ok()?;
                if n.to_string() != *value {
                    return None;
                }
                steps.push(Step::Add(n));
                cursor = left;
            }
            Expression::DirectCall {
                reference,
                signature,
                arguments,
            } => {
                let [arg] = arguments.as_slice() else {
                    return None;
                };
                let ty = ScalarCallSignature {
                    parameters: vec![ScalarType::U8],
                    result: ScalarType::U8,
                };
                if *signature != ty.into() {
                    return None;
                }
                reference.validate().ok()?;
                steps.push(Step::Invoke(reference.clone()));
                cursor = arg;
            }
            _ => return None,
        }
    }
    if steps.is_empty() {
        return None;
    }
    steps.reverse();
    Some(Definition {
        limit,
        expected,
        steps,
    })
}

// A completed node proves f(x) = x + increment over 0..=limit, with
// every intermediate defined. Never memoize a declaration's claim before
// checking its body. The memo lives only within one immutable resolution.
#[derive(Default)]
struct Dag {
    complete: std::collections::BTreeMap<String, (String, u8, u8)>,
}

impl Dag {
    fn lookup(&self, r: &DirectCall) -> Option<(u8, u8)> {
        let (pin, limit, increment) = self.complete.get(&r.impl_hash)?;
        (pin == &r.required_contract_hash).then_some((*limit, *increment))
    }

    fn prove(
        &mut self,
        root: &DirectCall,
        resolve: &impl Fn(&DirectCall) -> Option<Definition>,
    ) -> Option<(u8, u8)> {
        // Explicit postorder stack: graph depth is not Rust stack depth.
        // Reuse completed nodes in diamonds, but check every call site.
        let mut active = std::collections::BTreeSet::new();
        let mut work = vec![(root.clone(), None::<Definition>)];
        while let Some((r, pending)) = work.pop() {
            if let Some(def) = pending {
                let mut offset = 0u8;
                for step in def.steps {
                    let increment = match step {
                        Step::Add(n) => n,
                        Step::Invoke(child) => {
                            let (bound, increment) = self.lookup(&child)?;
                            // Monotonicity of x + offset makes the upper
                            // endpoint sufficient for the entire domain.
                            if def.limit.checked_add(offset)? > bound {
                                return None;
                            }
                            increment
                        }
                    };
                    offset = offset.checked_add(increment)?;
                    def.limit.checked_add(offset)?;
                }
                if offset != def.expected {
                    return None;
                }
                active.remove(&r.impl_hash);
                self.complete
                    .insert(r.impl_hash, (r.required_contract_hash, def.limit, offset));
            } else if self.complete.contains_key(&r.impl_hash) {
                self.lookup(&r)?;
            } else {
                if !active.insert(r.impl_hash.clone()) {
                    return None;
                }
                let def = resolve(&r)?;
                let children: Vec<_> = def
                    .steps
                    .iter()
                    .rev()
                    .filter_map(|step| match step {
                        Step::Invoke(child) => Some((child.clone(), None)),
                        Step::Add(_) => None,
                    })
                    .collect();
                work.push((r, Some(def)));
                work.extend(children);
            }
        }
        self.lookup(root)
    }
}

pub fn expand(ast: &mut AstEnvelope, tables: &Tables) -> Result<Vec<Site>> {
    project(ast, |r| {
        let f = tables.get("functions")?.get(&r.impl_hash)?;
        let sig = tables
            .get("function_signatures")?
            .get(f["function_signature_hash"].as_str()?)?;
        let rules = tables
            .get("contract_rules")?
            .values()
            .filter(|row| row["contract_hash"] == r.required_contract_hash)
            .map(|row| Some((row["kind"].as_str()?, row["predicate"].as_str()?)))
            .collect::<Option<Vec<_>>>()?;
        check(
            r,
            sig["function_signature_content"].as_str()?,
            f["provided_contract_hash"].as_str()?,
            f["arch"].as_str()?,
            f["os"].as_str()?,
            &f["canonical_body"],
            rules,
        )
    })
}

pub(super) fn expand_graph(ast: &mut AstEnvelope, graph: &crate::Graph) -> Result<Vec<Site>> {
    use crate::Row;
    project(ast, |r| {
        let Row::UnifiedFunction(f) = &graph.get("functions", &[&r.impl_hash])?.object().row else {
            return None;
        };
        let Row::SignatureRow(sig) = &graph
            .get("function_signatures", &[&f.function_signature_hash])?
            .object()
            .row
        else {
            return None;
        };
        let rules = graph
            .objects_in_tables(&["contract_rules"])
            .filter_map(|node| {
                let Row::ContractRule(rule) = &node.object().row else {
                    return None;
                };
                (rule.contract_hash == r.required_contract_hash).then_some(rule)
            })
            .map(|row| Some((row.kind.as_str(), row.predicate.as_ref()?.as_str()?)))
            .collect::<Option<Vec<_>>>()?;
        check(
            r,
            &sig.function_signature_content,
            &f.provided_contract_hash,
            &f.arch,
            &f.os,
            &f.canonical_body,
            rules,
        )
    })
}

fn project(
    ast: &mut AstEnvelope,
    resolve: impl Fn(&DirectCall) -> Option<Definition>,
) -> Result<Vec<Site>> {
    fn visit(
        expr: &mut Expression,
        resolve: &mut impl FnMut(&DirectCall) -> Option<(u8, u8)>,
        sites: &mut Vec<Site>,
    ) -> Result<()> {
        use Expression as E;
        match expr {
            E::CheckedArithmetic { left, right, .. } => {
                visit(left, resolve, sites)?;
                visit(right, resolve, sites)?;
            }
            E::IntegerConversion { operand, .. } => visit(operand, resolve, sites)?,
            E::DirectCall {
                reference,
                signature,
                arguments,
            } => {
                let [argument] = arguments.as_mut_slice() else {
                    return Err(unsupported());
                };
                let expected = ScalarCallSignature {
                    parameters: vec![ScalarType::U8],
                    result: ScalarType::U8,
                };
                if *signature != expected.into() {
                    return Err(unsupported());
                }
                visit(argument, resolve, sites)?;
                let (ScalarType::U8, n) =
                    super::closed_unsigned(argument).ok_or_else(unsupported)?
                else {
                    return Err(unsupported());
                };
                let (limit, increment) = resolve(reference).ok_or_else(unsupported)?;
                let n = u8::try_from(n).map_err(|_| unsupported())?;
                if n > limit {
                    return Err(invalid("closed constructor helper precondition is false"));
                }
                sites.push(Site {
                    reference: reference.clone(),
                    argument: n,
                    limit,
                    increment,
                });
                *expr = E::CheckedArithmetic {
                    operator: CheckedArithmetic::Add,
                    left: Box::new(argument.clone()),
                    right: Box::new(E::Integer {
                        ty: ScalarType::U8,
                        value: increment.to_string(),
                    }),
                };
            }
            _ => {}
        }
        Ok(())
    }
    let mut dag = Dag::default();
    let mut sites = Vec::new();
    if let [Statement::Return {
        value: Expression::RecordLiteral { fields, .. },
    }] = ast.body.statements.as_mut_slice()
    {
        for field in fields {
            visit(
                &mut field.value,
                &mut |r| dag.prove(r, &resolve),
                &mut sites,
            )?;
        }
    }
    if !sites.is_empty() && !ast.body.parameters.is_empty() {
        return Err(unsupported());
    }
    Ok(sites)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic graph at the resolver boundary. Ordinary publication cannot
    // create hash cycles, so exercise traversal rejection directly as well.
    fn pin(id: usize) -> DirectCall {
        DirectCall {
            impl_hash: format!("{id:064x}"),
            required_contract_hash: "e".repeat(64),
        }
    }

    fn identity(steps: Vec<Step>) -> Option<Definition> {
        Some(Definition {
            limit: 255,
            expected: 0,
            steps,
        })
    }

    #[test]
    fn static_dag_cycles_missing_and_stale_edges_refuse() {
        assert!(Dag::default()
            .prove(&pin(0), &|_| identity(vec![Step::Invoke(pin(0))]))
            .is_none());
        assert!(Dag::default()
            .prove(&pin(0), &|r| {
                let child = if *r == pin(1) { 0 } else { 1 };
                identity(vec![Step::Invoke(pin(child))])
            })
            .is_none());
        assert!(Dag::default()
            .prove(&pin(0), &|r| {
                if *r == pin(1) {
                    return None;
                }
                identity(vec![Step::Invoke(pin(1))])
            })
            .is_none());
        let mut wrong = pin(1);
        wrong.required_contract_hash = "f".repeat(64);
        assert!(Dag::default()
            .prove(&pin(0), &|r| {
                if *r == pin(1) {
                    return identity(vec![Step::Add(0)]);
                }
                identity(vec![Step::Invoke(pin(1)), Step::Invoke(wrong.clone())])
            })
            .is_none());
    }

    #[test]
    fn static_dag_repeated_edges_visit_once_and_check_every_use() {
        use std::cell::Cell;
        let visits = Cell::new(0);
        let mut dag = Dag::default();
        let result = dag.prove(&pin(4096), &|r| {
            visits.set(visits.get() + 1);
            let id = usize::from_str_radix(&r.impl_hash, 16).ok()?;
            if id == 0 {
                return identity(vec![Step::Add(0)]);
            }
            identity(vec![Step::Invoke(pin(id - 1)), Step::Invoke(pin(id - 1))])
        });
        assert_eq!(result, Some((255, 0)));
        assert_eq!(visits.get(), 4097);

        // Calling the same helper a second time crosses its entry bound.
        let twice = |limit| {
            Dag::default().prove(&pin(0), &|r| {
                if *r == pin(1) {
                    return Some(Definition {
                        limit: 41,
                        expected: 1,
                        steps: vec![Step::Add(1)],
                    });
                }
                Some(Definition {
                    limit,
                    expected: 2,
                    steps: vec![Step::Invoke(pin(1)), Step::Invoke(pin(1))],
                })
            })
        };
        assert_eq!(twice(40), Some((40, 2)));
        assert_eq!(twice(41), None);
    }
}
