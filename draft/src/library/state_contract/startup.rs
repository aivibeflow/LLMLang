//! Closed ADR-062 literals must also be safe on cold graph admission,
//! where neither an authoring workspace nor a solver receipt is available.
use super::*;
use crate::structure_layout::StaticPart;
use serde_json::Value;

#[derive(Debug)]
pub struct StaticConstruction {
    pub key: String,
    pub ordinal: usize,
    pub structure: String,
    pub root_structure: String,
    pub path: Vec<String>,
    pub contract: String,
    pub fields: BTreeMap<String, Value>,
}

#[derive(PartialEq)]
enum Literal {
    Bool(bool),
    Int(i128),
}

fn evaluate(predicate: &Predicate, fields: &BTreeMap<String, Value>) -> Result<Literal> {
    use Literal::{Bool, Int};
    use Operator::*;
    let unsupported = || invalid("unsupported static invariant expression");
    Ok(match predicate {
        Predicate::Bool { value } => Bool(*value),
        Predicate::Int { value } => Int((*value).into()),
        Predicate::Field { role, state: State::Current, path } if role == "self" && !path.is_empty() => {
            let v = fields.get(&path.join(".")).ok_or_else(unsupported)?;
            if let Some(b) = v.as_bool() { Bool(b) }
            else if let Some(n) = v.as_i64() { Int(n.into()) }
            else { Int(v.as_u64().ok_or_else(unsupported)?.into()) }
        }
        Predicate::Not { operand } => {
            let Bool(b) = evaluate(operand, fields)? else { return Err(unsupported()) };
            Bool(!b)
        }
        Predicate::Binary { operator, left, right } => {
            match (operator, evaluate(left, fields)?, evaluate(right, fields)?) {
                (Eq, x, y) => Bool(x == y),
                (Ne, x, y) => Bool(x != y),
                (And, Bool(x), Bool(y)) => Bool(x && y),
                (Or, Bool(x), Bool(y)) => Bool(x || y),
                (Lt, Int(x), Int(y)) => Bool(x < y),
                (Le, Int(x), Int(y)) => Bool(x <= y),
                (Gt, Int(x), Int(y)) => Bool(x > y),
                (Ge, Int(x), Int(y)) => Bool(x >= y),
                (Add, Int(x), Int(y)) => Int(x.checked_add(y).ok_or_else(unsupported)?),
                (Sub, Int(x), Int(y)) => Int(x.checked_sub(y).ok_or_else(unsupported)?),
                _ => return Err(unsupported()),
            }
        }
        _ => return Err(unsupported()),
    })
}

impl Graph {
    /// Project each contracted occurrence separately. Paths are relative
    /// to its own view. A second occurrence of a parent or field has a
    /// distinct root path and postorder ordinal even for identical values.
    pub fn static_constructions(&self) -> Result<Vec<StaticConstruction>> {
        let mut checks = Vec::new();
        if self.objects_in_tables(&["static_variables"]).next().is_none() {
            return Ok(checks);
        }
        let mut rules = BTreeMap::<&str, Vec<&crate::ContractRule>>::new();
        for node in self.objects_in_tables(&["contract_rules"]) {
            if let Row::ContractRule(rule) = &node.object().row {
                rules.entry(&rule.contract_hash).or_default().push(rule);
            }
        }
        for (key, parts) in self.static_literals()? {
            let mut stack = Vec::new();
            let mut children = vec![Vec::new(); parts.len()];
            let mut parent = vec![None; parts.len()];
            for (index, part) in parts.iter().enumerate() {
                if let StaticPart::Record { declaration: pin, members } = part {
                    let record = declaration(self, pin)?;
                    let names = record.parents.iter().map(|p| &p.name)
                        .chain(record.fields.iter().map(|f| &f.name));
                    let base = stack.len().checked_sub(*members)
                        .ok_or_else(|| invalid("incomplete static component"))?;
                    for (name, child) in names.zip(stack.drain(base..)) {
                        parent[child] = Some((index, name.clone()));
                        children[index].push((child, name.clone()));
                    }
                }
                stack.push(index);
            }
            let [root] = stack.as_slice() else {return Err(invalid("invalid static root"))};
            let StaticPart::Record { declaration: root_structure, .. } = &parts[*root] else {
                return Err(invalid("expected static record"));
            };
            for (ordinal, part) in parts.iter().enumerate() {
                let StaticPart::Record { declaration: pin, members } = part else { continue };
                let record = declaration(self, pin)?;
                let Some(contract) = record.contract_hash else { continue };
                let node = self.get("contracts", &[&contract]).ok_or_else(|| invalid("missing static contract"))?;
                let Row::Contract(row) = &node.object().row else { unreachable!() };
                if !supports_declarations(&self.manifest.language_version)
                    || row.contract_kind != "structure"
                    || !row.state_signature.as_ref().is_some_and(|s| s["compatibility"] == "static")
                    || !matches!(record.copy_policy, structure::CopyPolicy::Copyable)
                    || *members == 0 || !rules.contains_key(contract.as_str())
                {
                    return Err(invalid("unsupported static construction contract"));
                }
                let mut path = Vec::new();
                let mut cursor = ordinal;
                while let Some((outer, name)) = &parent[cursor] {
                    path.push(name.clone());
                    cursor = *outer;
                }
                path.reverse();
                let mut fields = BTreeMap::new();
                let mut pending = children[ordinal].clone();
                while let Some((index, name)) = pending.pop() {
                    match &parts[index] {
                        StaticPart::Scalar { literal, .. } => {
                            let value: Value = serde_json::from_str(literal)?;
                            if !value.is_boolean() && !value.is_i64() && !value.is_u64() {
                                return Err(invalid("unsupported static invariant integer width"));
                            }
                            fields.insert(name, value);
                        }
                        StaticPart::Record { .. } => {
                            pending.extend(children[index].iter().map(|(child, field)|
                                (*child, format!("{name}.{field}"))));
                        }
                    }
                }
                for rule in &rules[contract.as_str()] {
                    if rule.kind != "invariant" || !matches!(rule.check_boundary.as_ref().and_then(Value::as_str), Some("write" | "operation_exit")) {
                        return Err(invalid("unsupported static invariant boundary or transition"));
                    }
                    if evaluate(&serde_json::from_value(json!(rule.predicate))?, &fields)? != Literal::Bool(true) {
                        return Err(invalid(format!("static initializer violates invariant {}", rule.rule_hash)));
                    }
                }
                checks.push(StaticConstruction { key: key.clone(), ordinal, structure: pin.clone(), root_structure: root_structure.clone(), path, contract, fields });
            }
        }
        Ok(checks)
    }
}
