//! Generate a total, closed verification condition. Both arms of every
//! conditional are lowered. Only the guards select their proof obligations.
//! Calls use their pinned summaries, never the callee's implementation.
use super::{list, text, Id, Terms};
use crate::{scalar_backend::integer_type, validation, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Scalar<'a> {
    term: Id,
    ty: &'a str,
}

// Scalar lowering has checked mutability and resolved each array length.
// Each cell is an SSA term. No concrete subscript is read from a solver model.
#[derive(Clone)]
struct LocalArray<'a> {
    ty: &'a str,
    cells: Vec<Id>,
}

#[derive(Clone, Default)]
struct Names<'a> {
    scalars: BTreeMap<&'a str, Scalar<'a>>,
    arrays: BTreeMap<&'a str, LocalArray<'a>>,
}

pub(super) struct Vc<'a> {
    pub terms: Terms,
    contracts: &'a Value,
    tags: &'a BTreeMap<String, usize>,
    guard: Id,
    expected: &'a Value,
    coverage: Vec<Id>,
    mixed_calls: bool,
    conclusions: Vec<Id>,
    pub dependencies: Vec<Value>,
}

fn formula(t: &mut Terms, expr: &Value, vars: &BTreeMap<&str, Id>) -> Result<Id> {
    match text(&expr["op"])? {
        "literal" => t.literal(&expr["value"]),
        "variable" => vars
            .get(text(&expr["name"])?)
            .copied()
            .ok_or_else(|| validation("missing function_case contract symbol")),
        op => {
            let args = list(&expr["args"])?
                .iter()
                .map(|x| formula(t, x, vars))
                .collect::<Result<Vec<_>>>()?;
            t.op(op, &args)
        }
    }
}

fn clauses(t: &mut Terms, predicates: &Value, vars: &BTreeMap<&str, Id>) -> Result<Id> {
    let args = list(predicates)?
        .iter()
        .map(|x| formula(t, x, vars))
        .collect::<Result<Vec<_>>>()?;
    t.op("and", &args)
}

fn bounds(t: &mut Terms, n: Id, ty: &str) -> Result<Id> {
    if ty == "bool" {
        return t.literal(&json!(true));
    }
    let (lo, hi) =
        integer_type(ty).ok_or_else(|| validation("invalid function_case integer type"))?;
    let lo = t.literal(&json!(lo.to_string()))?;
    let hi = t.literal(&json!(hi.to_string()))?;
    let low = t.op("<=", &[lo, n])?;
    let high = t.op("<=", &[n, hi])?;
    t.op("and", &[low, high])
}

fn variables<'a>(ir: &'a Value, args: &[Id]) -> Result<BTreeMap<&'a str, Id>> {
    let params = list(&ir["parameters"])?;
    if params.len() != args.len() {
        return Err(validation("function_case arity mismatch"));
    }
    params
        .iter()
        .zip(args)
        .map(|(p, &v)| Ok((text(&p["name"])?, v)))
        .collect()
}

// Diagnostic only. Negating this implication asks for another permitted
// result, including a declared error, over the typed finite domain.
pub(super) fn uniqueness(ir: &Value, ty: &str, case: &Value) -> Result<String> {
    let mut t = Terms::default();
    let args = list(&case["args"])?
        .iter()
        .map(|v| t.literal(v))
        .collect::<Result<Vec<_>>>()?;
    let mut vars = variables(ir, &args)?;
    let result = t.symbol(ty == "bool")?;
    vars.insert("result", result);
    let range = bounds(&mut t, result, ty)?;
    let success = clauses(&mut t, &ir["ensures"], &vars)?;
    let mut others = vec![range, success];
    if let Some(ok) = case["expect"].get("ok") {
        let v = t.literal(ok)?;
        others.push(t.op("!=", &[result, v])?);
    }
    let mut alternatives = vec![t.op("and", &others)?];
    for (label, guards) in ir["errors"]
        .as_object()
        .ok_or_else(|| validation("missing error guards"))?
    {
        if case["expect"]["error"] != *label {
            alternatives.push(clauses(&mut t, guards, &vars)?);
        }
    }
    let other = t.op("or", &alternatives)?;
    let unique = t.op("not", &[other])?;
    t.query(unique)
}

fn refers_to_result(node: &Value) -> bool {
    node["op"] == "variable" && node["name"] == "result"
        || node["args"]
            .as_array()
            .into_iter()
            .flatten()
            .any(refers_to_result)
}

// A defining equality is a constructive uniqueness proof when the other
// clauses and bounds hold. Never guess a value from a weak inequality.
fn definition(node: &Value) -> Option<&Value> {
    let args = node["args"].as_array()?;
    if node["op"] == "and" {
        return args.iter().find_map(definition);
    }
    if node["op"] == "==" && args.len() == 2 {
        for i in 0..2 {
            if args[i]["op"] == "variable"
                && args[i]["name"] == "result"
                && !refers_to_result(&args[1 - i])
            {
                return Some(&args[1 - i]);
            }
        }
    }
    None
}

impl<'a> Vc<'a> {
    pub fn new(
        contracts: &'a Value,
        tags: &'a BTreeMap<String, usize>,
        expected: &'a Value,
    ) -> Result<Self> {
        let mut terms = Terms::default();
        let guard = terms.literal(&json!(true))?;
        Ok(Self {
            terms,
            contracts,
            tags,
            guard,
            expected,
            coverage: vec![],
            mixed_calls: false,
            conclusions: vec![],
            dependencies: vec![],
        })
    }
    pub fn membership(&mut self, pair: &Value, case: &Value) -> Result<Id> {
        let t = &mut self.terms;
        let args = list(&case["args"])?
            .iter()
            .map(|v| t.literal(v))
            .collect::<Result<Vec<_>>>()?;
        let mut claims = Vec::new();
        for role in ["provided", "public"] {
            let ir = &pair[role]["ir"];
            let mut vars = variables(ir, &args)?;
            claims.push(clauses(t, &ir["requires"], &vars)?);
            if let Some(ok) = self.expected.get("ok") {
                vars.insert("result", t.literal(ok)?);
                claims.push(clauses(t, &ir["ensures"], &vars)?);
            } else {
                let label = text(&self.expected["error"])?;
                if let Some(guards) = ir["errors"].get(label) {
                    claims.push(clauses(t, guards, &vars)?);
                } else {
                    claims.push(t.literal(&json!(false))?);
                }
            }
        }
        t.op("and", &claims)
    }
    fn require(&mut self, goal: Id) -> Result<()> {
        let off = self.terms.op("not", &[self.guard])?;
        self.coverage.push(self.terms.op("or", &[off, goal])?);
        Ok(())
    }
    fn tag(&mut self, label: &str) -> Result<Id> {
        let code = self
            .tags
            .get(label)
            .ok_or_else(|| validation("unknown function_case error label"))?;
        self.terms.literal(&json!(code))
    }
    fn conclude(&mut self, matched: Id) -> Result<()> {
        let off = self.terms.op("not", &[self.guard])?;
        self.conclusions.push(self.terms.op("or", &[off, matched])?);
        Ok(())
    }
    fn error(&mut self, condition: Id, tag: Id) -> Result<()> {
        let base = self.guard;
        self.guard = self.terms.op("and", &[base, condition])?;
        let matched = if let Some(label) = self.expected["error"].as_str() {
            let expected = self.tag(label)?;
            self.terms.op("==", &[tag, expected])?
        } else {
            self.terms.literal(&json!(false))?
        };
        self.conclude(matched)?;
        let normal = self.terms.op("not", &[condition])?;
        self.guard = self.terms.op("and", &[base, normal])?;
        Ok(())
    }
    fn call(&mut self, alias: &'a str, args: &[Id]) -> Result<Scalar<'a>> {
        let ir = &self.contracts[alias]["public"]["ir"];
        let mut vars = variables(ir, args)?;
        let pre = clauses(&mut self.terms, &ir["requires"], &vars)?;
        self.require(pre)?;
        let ty = super::result_type(text(&ir["returns"])?)?;
        let zero = self.terms.literal(&json!(0))?;
        let mut tag = zero;
        let mut value = if ty == "bool" {
            self.terms.literal(&json!(false))?
        } else {
            zero
        };
        let mut exact = self.terms.literal(&json!(false))?;
        let defs = list(&ir["ensures"])?;
        let def = defs.iter().find_map(definition);
        if let Some(expr) = def {
            value = formula(&mut self.terms, expr, &vars)?;
        }
        vars.insert("result", value);
        let mut allowed = clauses(&mut self.terms, &ir["ensures"], &vars)?;
        let in_range = bounds(&mut self.terms, value, ty)?;
        allowed = self.terms.op("and", &[allowed, in_range])?;
        let mut unique_success = allowed;
        if ty == "bool" && def.is_none() {
            let yes = self.terms.literal(&json!(true))?;
            vars.insert("result", yes);
            let other = clauses(&mut self.terms, &ir["ensures"], &vars)?;
            value = other;
            unique_success = self.terms.op("!=", &[allowed, other])?;
            allowed = self.terms.op("or", &[allowed, other])?;
        } else if def.is_none() {
            unique_success = exact;
            // Without a definition, only a false input-only clause
            // suffices here to rule out every success.
            let mut guards = vec![];
            for pred in defs.iter().filter(|p| !refers_to_result(p)) {
                guards.push(formula(&mut self.terms, pred, &vars)?);
            }
            allowed = self.terms.op("and", &guards)?;
        }
        let mut any_error = exact;
        let mut multiple = exact;
        for (name, guards) in ir["errors"]
            .as_object()
            .ok_or_else(|| validation("invalid call error set"))?
        {
            let active = clauses(&mut self.terms, guards, &vars)?;
            let overlap = self.terms.op("and", &[active, any_error])?;
            multiple = self.terms.op("or", &[multiple, overlap])?;
            any_error = self.terms.op("or", &[any_error, active])?;
            let code = self.tag(name)?;
            tag = self.terms.op("ite", &[active, code, tag])?;
        }
        let ambiguous = self.terms.op("or", &[allowed, multiple])?;
        let one_error = self.terms.op("not", &[ambiguous])?;
        exact = self
            .terms
            .op("ite", &[any_error, one_error, unique_success])?;
        for case in ir["function_cases"].as_array().into_iter().flatten() {
            let mut equal = Vec::new();
            if list(&case["args"])?.len() != args.len() {
                return Err(validation("function_case summary arity mismatch"));
            }
            for (&arg, literal) in args.iter().zip(list(&case["args"])?) {
                let term = self.terms.literal(literal)?;
                equal.push(self.terms.op("==", &[arg, term])?);
            }
            let matches = self.terms.op("and", &equal)?;
            let outcome = if let Some(ok) = case["expect"].get("ok") {
                let term = self.terms.literal(ok)?;
                value = self.terms.op("ite", &[matches, term, value])?;
                zero
            } else {
                self.tag(text(&case["expect"]["error"])?)?
            };
            tag = self.terms.op("ite", &[matches, outcome, tag])?;
            exact = self.terms.op("or", &[matches, exact])?;
        }
        self.dependencies
            .push(json!({"callee":alias,"summary":crate::hash(ir)?}));
        self.require(exact)?;
        let failed = self.terms.op("!=", &[tag, zero])?;
        self.error(failed, tag)?;
        Ok(Scalar { term: value, ty })
    }
    // Evaluate the index expression once, before a store's RHS, as in the
    // scalar backend. Bounds are a safety condition under the surviving
    // guard, never an assumption or a catchable error.
    fn position(&mut self, name: &str, index: &'a Value, names: &Names<'a>) -> Result<Id> {
        let array = names
            .arrays
            .get(name)
            .ok_or_else(|| validation("unknown function_case local array"))?;
        let i = self.expr(index, names)?;
        if i.ty != "usize" {
            return Err(validation("function_case array index must be USize"));
        }
        let zero = self.terms.literal(&json!(0))?;
        let length = self.terms.literal(&json!(array.cells.len()))?;
        let lower = self.terms.op("<=", &[zero, i.term])?;
        let upper = self.terms.op("<", &[i.term, length])?;
        let valid = self.terms.op("and", &[lower, upper])?;
        self.require(valid)?;
        Ok(i.term)
    }

    fn select_cell(&mut self, i: Id, offset: usize, selected: Id, other: Id) -> Result<Id> {
        let slot = self.terms.literal(&json!(offset))?;
        let matches = self.terms.op("==", &[i, slot])?;
        self.terms.op("ite", &[matches, selected, other])
    }

    fn expr(&mut self, e: &'a Value, names: &Names<'a>) -> Result<Scalar<'a>> {
        let ty = text(&e[0])?;
        match list(e)? {
            [_, v] if ty == "bool" || integer_type(ty).is_some() => Ok(Scalar {
                term: self.terms.literal(v)?,
                ty,
            }),
            [_, name, index] if ty == "index" => {
                let name = text(name)?;
                let i = self.position(name, index, names)?;
                let array = &names.arrays[name];
                // The separate bound entails that the fallback is slot zero.
                let mut term = array.cells[0];
                for (offset, &cell) in array.cells.iter().enumerate().skip(1) {
                    term = self.select_cell(i, offset, cell, term)?;
                }
                Ok(Scalar { term, ty: array.ty })
            }
            [_, v] if ty == "var" => names
                .scalars
                .get(text(v)?)
                .copied()
                .ok_or_else(|| validation("unknown function_case binding")),
            [_, callee, values, _] if ty == "call" => {
                let args = list(values)?
                    .iter()
                    .map(|arg| Ok(self.expr(arg, names)?.term))
                    .collect::<Result<Vec<_>>>()?;
                self.call(text(callee)?, &args)
            }
            [_, target, mode, _, _, value] if ty == "integer_conversion" => {
                let ty = text(target)?;
                let mut term = self.expr(value, names)?.term;
                let fits = bounds(&mut self.terms, term, ty)?;
                match text(mode)? {
                    "proof" => self.require(fits)?,
                    "runtime" => self.overflow(fits)?,
                    "disable" => {
                        let (lo, hi) =
                            integer_type(ty).ok_or_else(|| validation("bad conversion"))?;
                        let size = self.terms.literal(&json!((hi - lo + 1).to_string()))?;
                        let low = self.terms.literal(&json!(lo.to_string()))?;
                        let diff = self.terms.op("-", &[term, low])?;
                        let rem = self.terms.op("mod", &[diff, size])?;
                        term = self.terms.op("+", &[rem, low])?;
                    }
                    _ => return Err(validation("unknown conversion")),
                }
                Ok(Scalar { term, ty })
            }
            [_, op, left, right] if ty == "bin" => {
                let op = text(op)?;
                let l = self.expr(left, names)?;
                let a = l.term;
                if matches!(op, "&&" | "||") {
                    let neg = self.terms.op("not", &[a])?;
                    let (take, skip, operator) = if op == "&&" {
                        (a, neg, "and")
                    } else {
                        (neg, a, "or")
                    };
                    let off = self.terms.op("and", &[self.guard, skip])?;
                    self.guard = self.terms.op("and", &[self.guard, take])?;
                    let b = self.expr(right, names)?.term;
                    self.guard = self.terms.op("or", &[off, self.guard])?;
                    return Ok(Scalar {
                        term: self.terms.op(operator, &[a, b])?,
                        ty: "bool",
                    });
                }
                let b = self.expr(right, names)?.term;
                if op == "/" {
                    let zero = self.terms.literal(&json!(0))?;
                    let divzero = self.terms.op("==", &[b, zero])?;
                    let code = self.tag("DivisionByZero")?;
                    self.error(divzero, code)?;
                }
                let term = self
                    .terms
                    .op(if op == "/" { "quotient" } else { op }, &[a, b])?;
                let ty = if matches!(op, "+" | "-" | "*" | "/") {
                    let fits = bounds(&mut self.terms, term, l.ty)?;
                    self.overflow(fits)?;
                    l.ty
                } else {
                    "bool"
                };
                Ok(Scalar { term, ty })
            }
            _ => Err(validation("unsupported expression in function_case")),
        }
    }
    fn overflow(&mut self, fits: Id) -> Result<()> {
        let failed = self.terms.op("not", &[fits])?;
        let code = self.tag("ArithmeticOverflow")?;
        self.error(failed, code)
    }
    fn block(&mut self, body: &'a Value, names: &mut Names<'a>) -> Result<()> {
        for stmt in list(body)? {
            match list(stmt)? {
                [tag, name, kind, entries] if tag == "array" => {
                    let name = text(name)?;
                    let ty = text(kind)?;
                    let entries = list(entries)?;
                    if !(1..=256).contains(&entries.len())
                        || names.arrays.contains_key(name)
                        || names.scalars.contains_key(name)
                        || (ty != "bool" && integer_type(ty).is_none())
                    {
                        return Err(validation("invalid function_case local array"));
                    }
                    let mut cells = Vec::with_capacity(entries.len());
                    for entry in entries {
                        let value = self.expr(entry, names)?;
                        if value.ty != ty {
                            return Err(validation(
                                "function_case array initializer type mismatch",
                            ));
                        }
                        cells.push(value.term);
                    }
                    names.arrays.insert(name, LocalArray { ty, cells });
                }
                [tag, name, index, expr] if tag == "store" => {
                    let name = text(name)?;
                    let i = self.position(name, index, names)?;
                    let value = self.expr(expr, names)?;
                    let array = names
                        .arrays
                        .get_mut(name)
                        .ok_or_else(|| validation("unknown function_case store target"))?;
                    if value.ty != array.ty {
                        return Err(validation("function_case array store type mismatch"));
                    }
                    for (offset, cell) in array.cells.iter_mut().enumerate() {
                        *cell = self.select_cell(i, offset, value.term, *cell)?;
                    }
                }
                [tag, name, expr] if tag == "let" || tag == "assign" => {
                    let scalar = self.expr(expr, names)?;
                    if self.mixed_calls && text(name)?.starts_with("case_covered_") {
                        self.require(scalar.term)?;
                    }
                    names.scalars.insert(text(name)?, scalar);
                }
                [tag, cond, yes, no] if tag == "if" => {
                    let pred = self.expr(cond, names)?.term;
                    let base = self.guard;
                    let mut l = names.clone();
                    let mut r = names.clone();
                    self.guard = self.terms.op("and", &[base, pred])?;
                    self.block(yes, &mut l)?;
                    let then_live = self.guard;
                    let neg = self.terms.op("not", &[pred])?;
                    self.guard = self.terms.op("and", &[base, neg])?;
                    self.block(no, &mut r)?;
                    self.guard = self.terms.op("or", &[then_live, self.guard])?;
                    // Only bindings in scope before the branch survive.
                    for (name, binding) in &mut names.scalars {
                        let (yes, no) = (l.scalars[name].term, r.scalars[name].term);
                        if yes != no {
                            binding.term = self.terms.op("ite", &[pred, yes, no])?;
                        }
                    }
                    for (name, array) in &mut names.arrays {
                        for (slot, cell) in array.cells.iter_mut().enumerate() {
                            let yes = l.arrays[name].cells[slot];
                            let no = r.arrays[name].cells[slot];
                            if yes != no {
                                *cell = self.terms.op("ite", &[pred, yes, no])?;
                            }
                        }
                    }
                }
                [tag, expr] if tag == "return" => {
                    let result = self.expr(expr, names)?.term;
                    let matched = if let Some(v) = self.expected.get("ok") {
                        let expected = self.terms.literal(v)?;
                        self.terms.op("==", &[result, expected])?
                    } else {
                        self.terms.literal(&json!(false))?
                    };
                    self.conclude(matched)?;
                    self.guard = self.terms.literal(&json!(false))?;
                }
                [tag, label] if tag == "fail" => {
                    let matched = self
                        .terms
                        .literal(&json!(self.expected["error"] == *label))?;
                    self.conclude(matched)?;
                    self.guard = self.terms.literal(&json!(false))?;
                }
                _ => return Err(validation("unsupported statement in function_case")),
            }
        }
        Ok(())
    }

    pub fn generate(&mut self, f: &'a Value, args: &Value) -> Result<(Id, Id)> {
        let mut names = Names::default();
        if list(&f["params"])?.len() != list(args)?.len() {
            return Err(validation("function_case input arity mismatch"));
        }
        for (param, v) in list(&f["params"])?.iter().zip(list(args)?) {
            names.scalars.insert(
                text(&param[0])?,
                Scalar {
                    term: self.terms.literal(v)?,
                    ty: text(&param[1])?,
                },
            );
        }
        self.mixed_calls = f["record_case"]["calls"].is_array();
        if let Some(interfaces) = f["record_case"].get("interfaces") {
            self.mixed_calls = true;
            self.dependencies.extend_from_slice(list(interfaces)?);
        }
        self.block(&f["body"], &mut names)?;
        self.coverage.push(self.terms.op("not", &[self.guard])?);
        let covered = self.terms.op("and", &self.coverage)?;
        self.conclusions.push(covered);
        Ok((covered, self.terms.op("and", &self.conclusions)?))
    }
}
