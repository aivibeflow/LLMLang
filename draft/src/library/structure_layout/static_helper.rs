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

// Match the entire helper, including its unqualified signature, body and
// both clauses. For every x <= limit, x + increment <= 255. A helper
// cannot itself call another function, read storage or fail to return.
fn check(
    reference: &DirectCall,
    signature: &str,
    provided: &str,
    arch: &str,
    os: &str,
    body: &Value,
    rules: Vec<(&str, &str)>,
) -> Option<(u8, u8)> {
    if signature != "(x: U8) -> U8"
        || provided != reference.required_contract_hash
        || (arch, os) != ("", "")
        || rules.len() != 2
    {
        return None;
    }
    let value = body["body"]["statements"][0]["value"]["right"]["value"].as_str()?;
    let increment = value.parse::<u8>().ok()?;
    if *body
        != json!({"encoding_version":1,"body":{"parameters":["u8"],"result":"u8",
        "statements":[{"kind":"return","value":{"kind":"checked_arithmetic","operator":"add",
        "left":{"kind":"binding","id":0},"right":{"kind":"integer","ty":"u8","value":increment.to_string()}}}]}})
    {
        return None;
    }
    let bound = rules.iter().find(|(k, _)| *k == "requires")?.1;
    let limit = bound.strip_prefix("x <= ")?.parse::<u8>().ok()?;
    if bound != format!("x <= {limit}")
        || !rules.contains(&("ensures", &format!("result == x + {increment}")))
    {
        return None;
    }
    limit.checked_add(increment)?;
    Some((limit, increment))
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
    resolve: impl Fn(&DirectCall) -> Option<(u8, u8)>,
) -> Result<Vec<Site>> {
    fn visit(
        expr: &mut Expression,
        resolve: &impl Fn(&DirectCall) -> Option<(u8, u8)>,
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
    let mut sites = Vec::new();
    if let [Statement::Return {
        value: Expression::RecordLiteral { fields, .. },
    }] = ast.body.statements.as_mut_slice()
    {
        for field in fields {
            visit(&mut field.value, &resolve, &mut sites)?;
        }
    }
    if !sites.is_empty() && !ast.body.parameters.is_empty() {
        return Err(unsupported());
    }
    Ok(sites)
}
