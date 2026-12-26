//! Resolve joined component leaves against bounded inputs only. No assertion
//! assumes either branch or any other component's invariant.
use super::*;
use llmlang_spg::{
    canonical_ast::Comparison,
    named_function_text::parent_record::{Operand, Test},
};

struct Inputs<'a> {
    ordered: &'a [Value],
    parameters: &'a Value,
    symbols: &'a BTreeMap<String, String>,
}
impl Inputs<'_> {
    fn input(&self, i: usize) -> Result<(String, bool)> {
        let name = text(
            self.ordered
                .get(i)
                .ok_or_else(|| invalid("unknown component input"))?,
        )?;
        Ok((
            value_at(self.symbols, name)?,
            self.parameters[name] == "Bool",
        ))
    }
    fn guard(&self, test: Test) -> Result<String> {
        match test {
            Test::Flag(slot) => self.input(slot).map(|v| v.0),
            Test::Compare { left, op, right } => {
                let left = self.input(left)?.0;
                let right = match right {
                    Operand::Slot(i) => self.input(i)?.0,
                    Operand::Signed(n) => constant(&json!(n))?,
                };
                let op = match op {
                    Comparison::Equal => "=",
                    Comparison::NotEqual => "distinct",
                    Comparison::Less => "<",
                    Comparison::LessOrEqual => "<=",
                    Comparison::Greater => ">",
                    Comparison::GreaterOrEqual => ">=",
                };
                Ok(format!("({op} {left} {right})"))
            }
        }
    }
    fn leaf(&self, v: &Value, safety: &mut Vec<String>) -> Result<(String, bool)> {
        if let Some(kind) = v.get("integer") {
            let op = match text(&v["op"])? {
                op @ ("+" | "-" | "*") => op,
                _ => return Err(invalid("invalid component arithmetic")),
            };
            let (a,false) = self.leaf(&v["left"], safety)? else { return Err(invalid("integer expected")); };
            let (b,false) = self.leaf(&v["right"], safety)? else { return Err(invalid("integer expected")); };
            let term = format!("({op} {a} {b})");
            let (low,high) = integer_bounds(text(kind)?)?;
            safety.push(format!("(<= {low} {term} {high})"));
            return Ok((term,false));
        }
        if let Some([test, a, b]) = v.as_array().map(Vec::as_slice) {
            let test = self.guard(serde_json::from_value(test.clone())?)?;
            let (yes, sort) = self.leaf(a, safety)?;
            let (no, other) = self.leaf(b, safety)?;
            if sort != other {
                return Err(invalid("inconsistent conditional field types"));
            }
            Ok((format!("(ite {test} {yes} {no})"), sort))
        } else if let Some(slot) = v.get("slot") {
            self.input(serde_json::from_value(slot.clone())?)
        } else {
            Ok((constant(v)?, v.is_boolean()))
        }
    }
}

pub(crate) fn values(
    script: &mut String,
    job: &Value,
    safety: &mut Vec<String>,
    arguments: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    let c = &job["construction"];
    let inputs = Inputs {
        ordered: list(&c["component_inputs"])?,
        parameters: &c["parameters"],
        symbols: arguments,
    };
    let mut premise = digest(json!([
        "guarded-component/v1",
        job["implementation_hash"],
        job["root_type_hash"],
        job["root_layout_hash"],
        job["struct_impl_hash"],
        job["type_hash"],
        job["layout_hash"],
        job["contract_hash"],
        c["component_path"]
    ]))?;
    if let Some(source) = job.get("projected_input") {
        premise = digest(json!(["projected-parent/v1", premise, source]))?;
    }
    obj(&c["fields"])?
        .iter()
        .enumerate()
        .map(|(i, (name, leaf))| {
            let (term, boolean) = inputs.leaf(leaf, safety)?;
            let symbol = format!("component_{premise}_{i}");
            let sort = if boolean { "Bool" } else { "Int" };
            writeln!(script, "(define-fun {symbol} () {sort} {term})").unwrap();
            Ok((name.clone(), symbol))
        })
        .collect()
}

fn operand(v: &Value, symbols: &BTreeMap<String, String>, call: &Value) -> Result<String> {
    let actuals = list(&call["arguments"])?;
    if let Some(op) = v.get("operator") {
        let op = match text(op)? {
            "==" => "=",
            "!=" => "distinct",
            "negate" => "-",
            t @ ("<" | "<=" | ">" | ">=" | "and" | "or" | "not") => t,
            _ => return Err(invalid("unknown projected contract operator")),
        };
        let args = list(&v["args"])?
            .iter()
            .map(|a| operand(a, symbols, call))
            .collect::<Result<Vec<_>>>()?;
        return Ok(format!("({op} {})", args.join(" ")));
    }
    if let Some(op) = v.get("arithmetic") {
        let a = operand(&v["left"], symbols, call)?;
        let b = operand(&v["right"], symbols, call)?;
        return match text(op)? {
            t @ ("+"|"-"|"*")=>Ok(format!("({t} {a} {b})")),
            // Contract quotient is total and truncates toward zero. The
            // independent checked provider must still exclude division by
            // zero and MIN/-1. Bind operands once, even for nested terms.
            "quotient"=>Ok(format!("(let ((qa {a}) (qb {b})) (ite (= qb 0) 0 (let ((q (div (ite (< qa 0) (- qa) qa) (ite (< qb 0) (- qb) qb)))) (ite (= (< qa 0) (< qb 0)) q (- q)))))")),
            _=>Err(invalid("invalid projected arithmetic")),
        };
    }
    if let Some(n) = v.get("constant") {
        return constant(n);
    }
    if let Some(i) = v["formal"].as_u64() {
        return value_at(
            symbols,
            text(
                actuals
                    .get(i as usize)
                    .ok_or_else(|| invalid("missing projected actual"))?,
            )?,
        );
    }
    if v["result"] == true {
        return value_at(symbols, text(&call["result"])?);
    }
    Err(invalid("invalid projected call predicate operand"))
}

// Weakest precondition for the executed call sequence. Fresh, bounded
// results are universally quantified by the outer counterexample query.
// A call's guarantee may only discharge goals after its own precondition.
pub(super) fn call_conditions(
    construction: &Value,
    calls: &Value,
    symbols: &BTreeMap<String, String>,
    mut goal: String,
) -> Result<String> {
    for call in list(calls)?.iter().rev() {
        let mut guard = String::from("true");
        for flag in list(&call["guards"])? {
            let (symbol, take) = if let Some(key) = flag.get("result") {
                (value_at(symbols, text(key)?)?, &flag["take"])
            } else {
                (
                    value_at(symbols, text(&construction["component_inputs"][1])?)?,
                    flag,
                )
            };
            let cond = if take == true {
                symbol
            } else {
                format!("(not {symbol})")
            };
            guard = format!("(and {guard} {cond})");
        }
        let mut pre = String::from("true");
        let mut post = String::from("true");
        for rule in list(&call["rules"])? {
            let term = if let Some(predicate) = rule.get("predicate") {
                operand(predicate, symbols, call)?
            } else {
                let op = match text(&rule["op"])? {
                    "==" => "=",
                    "!=" => "distinct",
                    t @ ("<" | "<=" | ">" | ">=") => t,
                    _ => return Err(invalid("invalid projected scalar comparison")),
                };
                format!(
                    "({op} {} {})",
                    operand(&rule["left"], symbols, call)?,
                    operand(&rule["right"], symbols, call)?
                )
            };
            let out = if rule["post"] == true {
                &mut post
            } else {
                &mut pre
            };
            *out = format!("(and {out} {term})");
        }
        goal = format!("(and (=> {guard} {pre}) (=> (=> {guard} {post}) {goal}))");
    }
    Ok(goal)
}
