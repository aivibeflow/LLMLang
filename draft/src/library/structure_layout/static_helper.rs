//! Closed, unary U8 arithmetic in flat constructor fields.
//! The original AST retains the exact direct call. This projection is used
//! only to check and lower the body, never for identity or dependency edges.
use crate::canonical_ast::{
    AstEnvelope, CheckedArithmetic, DirectCall, Expression, ScalarCallSignature, ScalarType,
    BodyType, ScalarCallableForm, ScalarCallableKind, Statement, AST_ENCODING_VERSION,
};
use crate::{invalid, Result, Tables};
use serde_json::Value;

pub struct Site {
    pub reference: DirectCall,
    pub argument: u8,
    pub limit: u8,
    pub result: u8,
    argument_tree: Expression,
}

impl Site {
    /// Compare after nested calls have been projected in the same order.
    pub fn matches_argument(&self, argument: &syn::Expr) -> bool {
        crate::named_function_text::closed_argument(argument).as_ref() == Some(&self.argument_tree)
    }
}

fn unsupported() -> crate::Error {
    invalid("unsupported closed constructor helper or precondition")
}

enum Step {
    Input,
    Literal(u8),
    Binary(CheckedArithmetic),
    Invoke(DirectCall),
}

struct Definition {
    limit: u8,
    expected: Vec<Step>,
    // Postorder preserves both operands and every intermediate operation.
    steps: Vec<Step>,
}

// Compile only pure scalar expressions. Keep the original operand order
// even for commutative operators so each call retains its own premises.
fn lower(expr: &Expression, steps: &mut Vec<Step>) -> Option<()> {
    let step = match expr {
        Expression::Binding { id: 0 } => Step::Input,
        Expression::Integer { ty: ScalarType::U8, .. } => {
            Step::Literal(u8::try_from(super::closed_unsigned(expr)?.1).ok()?)
        }
        Expression::CheckedArithmetic { operator, left, right } => {
            lower(left, steps)?;
            lower(right, steps)?;
            Step::Binary(*operator)
        }
        Expression::DirectCall { reference, signature, arguments } => {
            let [argument] = arguments.as_slice() else { return None };
            let ty = ScalarCallSignature {
                parameters: vec![ScalarType::U8],
                result: ScalarType::U8,
            };
            if *signature != ty.into() {
                return None;
            }
            reference.validate().ok()?;
            lower(argument, steps)?;
            Step::Invoke(reference.clone())
        }
        _ => return None,
    };
    steps.push(step);
    Some(())
}

// A conservative subset of integer contract terms. Every intermediate
// must fit U8, so evaluation agrees with mathematical integer arithmetic.
// No calls, division, casts, qualified names or executable syntax in rules.
fn guarantee(text: &str, name: &str) -> Option<Vec<Step>> {
    fn term(expr: &syn::Expr, name: &str, out: &mut Vec<Step>) -> Option<()> {
        let step = match expr {
            syn::Expr::Paren(p) if p.attrs.is_empty() => return term(&p.expr, name, out),
            syn::Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none()
                && p.path.is_ident(name) => Step::Input,
            syn::Expr::Lit(syn::ExprLit { attrs, lit: syn::Lit::Int(lit) })
                if attrs.is_empty() && lit.suffix().is_empty() => {
                let n = lit.base10_parse::<u8>().ok()?;
                if n.to_string() != lit.to_string() { return None; }
                Step::Literal(n)
            }
            syn::Expr::Binary(b) if b.attrs.is_empty() => {
                let op = match b.op {
                    syn::BinOp::Add(_) => CheckedArithmetic::Add,
                    syn::BinOp::Sub(_) => CheckedArithmetic::Subtract,
                    syn::BinOp::Mul(_) => CheckedArithmetic::Multiply,
                    _ => return None,
                };
                term(&b.left, name, out)?;
                term(&b.right, name, out)?;
                Step::Binary(op)
            }
            _ => return None,
        };
        out.push(step);
        Some(())
    }
    let rhs = text.strip_prefix("result == ")?;
    // Bound recursive parsing before constructing a syntax tree.
    if rhs.len() > 512 || !rhs.bytes().all(|b| b.is_ascii_alphanumeric() || b"_ ()+-*".contains(&b)) {
        return None;
    }
    let mut steps = Vec::new();
    term(&syn::parse_str(rhs).ok()?, name, &mut steps)?;
    Some(steps)
}

fn check(
    reference: &DirectCall,
    signature: &str,
    provided: &str,
    arch: &str,
    os: &str,
    body: &Value,
    rules: Vec<(&str, &str)>,
) -> Option<Definition> {
    if provided != reference.required_contract_hash
        || (arch, os) != ("", "")
        || rules.len() != 2
    {
        return None;
    }
    let typed = crate::named_function_text::stored_scalar_signature(signature)
        .ok()?.into_unified_scalar().ok()?.typed;
    let [parameter] = typed["params"].as_array()?.as_slice() else {
        return None;
    };
    let name = parameter[0].as_str()?;
    crate::canonical_ast::lexical::binding_ident(name)?;
    if name == "result" || parameter[1] != "u8" || typed["result"] != "u8" {
        return None;
    }

    let bound = rules.iter().find(|(kind, _)| *kind == "requires")?.1;
    let (subject, number) = bound.split_once(" <= ")?;
    let limit = number.parse::<u8>().ok()?;
    if subject != name || limit.to_string() != number {
        return None;
    }
    let expected = guarantee(rules.iter().find(|(kind, _)| *kind == "ensures")?.1, name)?;

    let ast: AstEnvelope = serde_json::from_value(body.clone()).ok()?;
    let byte = BodyType::Scalar(ScalarType::U8);
    if ast.encoding_version != AST_ENCODING_VERSION
        || ast.body.callable_form != ScalarCallableForm::Ordinary
        || ast.body.callable_kind != ScalarCallableKind::Synchronous
        || ast.body.parameters != [byte.clone()]
        || ast.body.result != byte
        || serde_json::to_value(&ast).ok()? != *body
    {
        return None;
    }
    let [Statement::Return { value }] = ast.body.statements.as_slice() else {
        return None;
    };
    let mut steps = Vec::new();
    lower(value, &mut steps)?;
    Some(Definition {
        limit,
        expected,
        steps,
    })
}

// Retain only values computed from the body and checked against the
// guarantee over the complete domain. Each memo belongs to one resolution.
#[derive(Default)]
struct Dag {
    complete: std::collections::BTreeMap<String, (String, Vec<u8>)>,
}

impl Dag {
    fn lookup(&self, r: &DirectCall) -> Option<&[u8]> {
        let (pin, values) = self.complete.get(&r.impl_hash)?;
        (pin == &r.required_contract_hash).then_some(values.as_slice())
    }

    // The domain is exactly 0..=limit. Check the complete finite function,
    // including interior points where a divisor can vanish or a callee's
    // bound can fail. Each stack entry has one byte per admitted input.
    fn evaluate(&self, limit: u8, steps: Vec<Step>) -> Option<Vec<u8>> {
        let mut stack: Vec<Vec<u8>> = Vec::new();
        for step in steps {
            match step {
                Step::Input => stack.push((0..=limit).collect()),
                Step::Literal(n) => stack.push(vec![n; usize::from(limit) + 1]),
                Step::Binary(op) => {
                    let right = stack.pop()?;
                    for (a, b) in stack.last_mut()?.iter_mut().zip(right) {
                        let n = super::unsigned_operation(op, (*a).into(), b.into())?;
                        *a = u8::try_from(n).ok()?;
                    }
                }
                Step::Invoke(child) => {
                    let values = self.lookup(&child)?;
                    for arg in stack.last_mut()? {
                        *arg = *values.get(usize::from(*arg))?;
                    }
                }
            }
        }
        let result = stack.pop()?;
        stack.is_empty().then_some(result)
    }

    fn verify(&self, def: Definition) -> Option<Vec<u8>> {
        let result = self.evaluate(def.limit, def.steps)?;
        (result == self.evaluate(def.limit, def.expected)?).then_some(result)
    }

    fn prove(
        &mut self,
        root: &DirectCall,
        resolve: &impl Fn(&DirectCall) -> Option<Definition>,
    ) -> Option<&[u8]> {
        // Explicit postorder stack: graph depth is not Rust stack depth.
        // Reuse completed nodes in diamonds, but check every call site.
        let mut active = std::collections::BTreeSet::new();
        let mut work = vec![(root.clone(), None::<Definition>)];
        while let Some((r, pending)) = work.pop() {
            if let Some(def) = pending {
                let values = self.verify(def)?;
                active.remove(&r.impl_hash);
                self.complete
                    .insert(r.impl_hash, (r.required_contract_hash, values));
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
                        Step::Input | Step::Literal(_) | Step::Binary(_) => None,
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
        resolve: &mut impl FnMut(&DirectCall) -> Option<Vec<u8>>,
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
                let values = resolve(reference).ok_or_else(unsupported)?;
                let limit = u8::try_from(values.len().checked_sub(1).ok_or_else(unsupported)?)
                    .map_err(|_| unsupported())?;
                let n = u8::try_from(n).map_err(|_| unsupported())?;
                let result = *values.get(usize::from(n))
                    .ok_or_else(|| invalid("closed constructor helper precondition is false"))?;
                sites.push(Site {
                    reference: reference.clone(),
                    argument: n,
                    argument_tree: argument.clone(),
                    limit,
                    result,
                });
                *expr = E::Integer { ty: ScalarType::U8, value: result.to_string() };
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
                &mut |r| dag.prove(r, &resolve).map(<[u8]>::to_vec),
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

    #[test]
    fn constructor_helper_binds_both_predicates_and_the_exact_typed_return() {
        use serde_json::json;
        let r = pin(1);
        let body = json!({"encoding_version":1,"body":{"parameters":["u8"],"result":"u8",
            "statements":[{"kind":"return","value":{"kind":"checked_arithmetic","operator":"add",
                "left":{"kind":"binding","id":0},"right":{"kind":"integer","ty":"u8","value":"3"}}}]}});
        let accepts = |signature: &str, bound: &str, claim: &str, ast: &Value| {
            check(&r, signature, &r.required_contract_hash, "", "", ast,
                vec![("ensures", claim), ("requires", bound)]).is_some()
        };
        let signature = "(level: U8) -> U8";
        let bound = "level <= 252";
        let claim = "result == level + 3";
        assert!(accepts(signature, bound, claim, &body));
        assert!(!accepts(signature, "x <= 252", claim, &body));
        assert!(!accepts(signature, bound, "result == x + 3", &body));
        assert!(!accepts(signature, bound, "result == level + 03", &body));
        for wrong in [
            "(level: U16) -> U8",
            "(level: U8) -> U16",
            "(level: U8, other: U8) -> U8",
            "unsafe (level: U8) -> U8",
            "async (level: U8) -> U8",
        ] {
            assert!(!accepts(wrong, bound, claim, &body));
        }
        for (path, replacement) in [
            ("/body/statements/0/value/left/id", json!(1)),
            ("/body/parameters/0", json!("i8")),
            ("/encoding_version", json!(2)),
            ("/body/statements", json!([body["body"]["statements"][0], body["body"]["statements"][0]])),
        ] {
            let mut changed = body.clone();
            *changed.pointer_mut(path).unwrap() = replacement;
            assert!(!accepts(signature, bound, claim, &changed));
        }
    }

    #[test]
    fn arithmetic_projection_checks_interior_values_and_masked_failures() {
        use CheckedArithmetic::{Add, Divide, Multiply, Subtract};
        use Step::{Binary, Input, Invoke, Literal};
        let mut dag = Dag::default();
        let callee = pin(1);
        dag.complete.insert(callee.impl_hash.clone(), (callee.required_contract_hash.clone(), vec![0, 1, 2, 3]));
        let valid = |steps| dag.verify(Definition { limit: 4, expected: vec![Step::Input], steps }).is_some();

        // Both endpoints agree, but the extra term x * (4 - x) changes
        // the result in between. Multiplication by zero cannot hide an
        // invalid call at x = 2, where that same term reaches four.
        assert!(!valid(vec![Input, Input, Literal(4), Input, Binary(Subtract),
            Binary(Multiply), Binary(Add)]));
        assert!(!valid(vec![Input, Input, Literal(4), Input, Binary(Subtract),
            Binary(Multiply), Invoke(callee), Literal(0), Binary(Multiply), Binary(Add)]));
        // 0 / (x*x + 4 - 4*x) is undefined only at the interior point 2.
        assert!(!valid(vec![Input, Literal(0), Input, Input, Binary(Multiply), Literal(4),
            Binary(Add), Literal(4), Input, Binary(Multiply), Binary(Subtract),
            Binary(Divide), Binary(Add)]));
        assert!(!valid(vec![Input, Literal(252), Binary(Add), Literal(252), Binary(Subtract)]));
        assert!(!valid(vec![Input, Literal(1), Binary(Subtract), Literal(1), Binary(Add)]));
        assert!(valid(vec![Literal(3), Input, Binary(Multiply), Literal(3), Binary(Divide)]));
    }

    #[test]
    fn constructor_results_follow_each_bound_argument_and_exact_contract() {
        use Step::{Binary, Input, Invoke, Literal};
        let mut dag = Dag::default();
        let child = pin(1);
        let values = dag.verify(Definition {
            limit: 10,
            expected: guarantee("result == 10 - x", "x").unwrap(),
            steps: vec![Literal(10), Input, Binary(CheckedArithmetic::Subtract)],
        }).unwrap();
        dag.complete.insert(child.impl_hash.clone(), (child.required_contract_hash.clone(), values));
        let compose = |claim| dag.verify(Definition {
            limit: 5,
            expected: guarantee(claim, "x")?,
            steps: vec![Input, Input, Binary(CheckedArithmetic::Add), Invoke(child.clone())],
        });
        assert_eq!(compose("result == 2 * (5 - x)"), Some(vec![10, 8, 6, 4, 2, 0]));
        assert_eq!(compose("result == 10 - x"), None);
        for wrong in ["result == x / 2", "result == y + 1", "result == x + 1u8",
                      "result == x + 03", "result == f(x)", "result == x /* ignored */"] {
            assert!(guarantee(wrong, "x").is_none(), "{wrong}");
        }
        let site = Site {
            reference: child,
            argument: 2,
            argument_tree: Expression::Integer { ty: ScalarType::U8, value: "2".into() },
            limit: 10,
            result: 8,
        };
        assert!(site.matches_argument(&syn::parse_quote!(2u8)));
        assert!(!site.matches_argument(&syn::parse_quote!(3u8)));
        assert!(!site.matches_argument(&syn::parse_quote!(2u16)));
        assert!(!site.matches_argument(&syn::parse_quote!(1u8 + 1u8)));
    }

    fn identity(mut steps: Vec<Step>) -> Option<Definition> {
        steps.insert(0, Step::Input);
        Some(Definition {
            limit: 255,
            expected: vec![Step::Input],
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
                    return identity(vec![]);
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
                return identity(vec![]);
            }
            identity(vec![Step::Invoke(pin(id - 1)), Step::Invoke(pin(id - 1))])
        });
        assert!(result.unwrap().iter().copied().eq(0..=255));
        assert_eq!(visits.get(), 4097);

        // Calling the same helper a second time crosses its entry bound.
        let twice = |limit| {
            Dag::default().prove(&pin(0), &|r| {
                if *r == pin(1) {
                    return Some(Definition {
                        limit: 41,
                        expected: guarantee("result == x + 1", "x")?,
                        steps: vec![Step::Input, Step::Literal(1), Step::Binary(CheckedArithmetic::Add)],
                    });
                }
                Some(Definition {
                    limit,
                    expected: guarantee("result == x + 2", "x")?,
                    steps: vec![Step::Input, Step::Invoke(pin(1)), Step::Invoke(pin(1))],
                })
            }).map(<[u8]>::to_vec)
        };
        assert!(twice(40).unwrap().into_iter().eq(2..=42));
        assert_eq!(twice(41), None);
    }
}
