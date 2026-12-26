//! Expand checked floating source and exact call contracts into SMT obligations.

use super::{
    floating_predicate,
    floating_terms::{invalid, Expr, Formula, Kind, Literal, Sort, Symbol, Term},
    Result, ServerError,
};
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

mod limbs;

pub(super) type Environment = BTreeMap<String, Term>;
pub(super) type VerifiedBodies = BTreeMap<String, String>;
pub(super) type VerifiedRefinements = BTreeSet<(String, String)>;

pub(super) struct PremiseEvidence<'a> {
    pub bodies: &'a VerifiedBodies,
    pub public_bodies: &'a VerifiedBodies,
    pub refinements: &'a VerifiedRefinements,
    pub allow_public_contracts: bool,
}

impl PremiseEvidence<'_> {
    pub(super) fn admits_binding(&self, provider: &str, provided: &str, public: &str) -> bool {
        self.allow_public_contracts
            && self.public_bodies.get(provider).map(String::as_str) == Some(provided)
            && (provided == public || self.refinements.contains(&(provider.into(), public.into())))
    }
}

fn text(node: &Json) -> Result<&str> {
    node.as_str()
        .ok_or_else(|| invalid("invalid floating source operand"))
}

pub(super) fn list(node: &Json) -> Result<&[Json]> {
    node.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("invalid floating source list"))
}

pub(super) fn clauses<'a>(
    formula: &mut Formula,
    rules: &'a Json,
    kind: &str,
    environment: &Environment,
) -> Result<Vec<(&'a Json, Symbol)>> {
    list(rules)?
        .iter()
        .filter(|rule| rule["kind"] == kind)
        .map(|rule| {
            Ok((
                rule,
                floating_predicate::compile(formula, &rule["predicate"], environment)?,
            ))
        })
        .collect()
}

#[derive(Clone)]
pub(super) struct Observation {
    pub site: Json,
    pub path: Symbol,
    pub value: Term,
}

pub(super) struct Precondition<'a> {
    pub path: Symbol,
    pub guarantee: Symbol,
    pub rule: &'a Json,
    pub arguments: Environment,
    pub site: Json,
}

pub(super) struct Body<'a> {
    evidence: &'a PremiseEvidence<'a>,
    functions: &'a Json,
    proof_scope: &'a Json,
    contracts: &'a Json,
    deadline: Instant,
    active: Vec<String>,
    pub constraints: Vec<Symbol>,
    pub limb_lemmas: BTreeSet<Symbol>,
    pub definedness: BTreeMap<Symbol, BTreeSet<Symbol>>,
    pub summarized_bodies: VerifiedBodies,
    pub direct_summaries: VerifiedBodies,
    pub bound_premises: BTreeSet<(String, String, String)>,
    pub exact_calls: BTreeSet<(String, String)>,
    pub primitive_assumptions: BTreeSet<String>,
    pub preconditions: Vec<Precondition<'a>>,
    pub observations: Vec<Observation>,
}

impl<'a> Body<'a> {
    pub fn new(job: &'a Json, deadline: Instant, evidence: &'a PremiseEvidence<'a>) -> Self {
        Self {
            evidence,
            functions: &job["functions"],
            proof_scope: &job["proof_scope"],
            contracts: &job["contracts"],
            deadline,
            active: Vec::new(),
            constraints: Vec::new(),
            limb_lemmas: BTreeSet::new(),
            definedness: BTreeMap::new(),
            summarized_bodies: BTreeMap::new(),
            direct_summaries: BTreeMap::new(),
            bound_premises: BTreeSet::new(),
            exact_calls: BTreeSet::new(),
            primitive_assumptions: BTreeSet::new(),
            preconditions: Vec::new(),
            observations: Vec::new(),
        }
    }

    fn bounded(&self, depth: usize) -> Result<()> {
        if depth > 192 || self.active.len() > 64 || Instant::now() >= self.deadline {
            return Err(ServerError::new(
                "FloatingDeadline",
                "floating-point call expansion exceeded the verification deadline",
            ));
        }
        Ok(())
    }

    fn invoke(
        &mut self,
        formula: &mut Formula,
        implementation: &str,
        required: &str,
        through_binding: bool,
        arguments: Vec<Expr>,
        path: Symbol,
        site: &Json,
        depth: usize,
    ) -> Result<Term> {
        self.bounded(depth)?;
        let function = &self.functions[implementation];
        if function.is_null() || self.active.iter().any(|active| active == implementation) {
            return Err(invalid(format!(
                "unsupported or recursive floating-point call to {implementation}"
            )));
        }
        let parameters = list(&function["signature"]["parameters"])?;
        if parameters.len() != arguments.len() {
            return Err(invalid(
                "floating-point call argument count does not match its signature",
            ));
        }
        let mut inputs = Environment::new();
        for (parameter, value) in parameters.iter().zip(arguments) {
            let name = text(&parameter["name"])?;
            let kind = Kind::parse(text(&parameter["type"])?)?;
            inputs.insert(name.to_owned(), formula.typed(value, kind)?);
        }
        let mut site = site.clone();
        site["caller_impl_hash"] = json!(self.active.last());
        site["callee_impl_hash"] = json!(implementation);
        site["required_contract_hash"] = json!(required);
        let provided = text(&function["provided_contract"])?;
        let public_summary = through_binding
            && self.evidence.admits_binding(implementation, provided, required)
            && list(&self.contracts[required])?.iter().any(|rule| rule["kind"] == "ensures");
        let mut contracts = vec![required];
        if !public_summary && provided != required {
            contracts.push(provided);
        }
        let first_precondition = self.preconditions.len();
        for contract in contracts {
            let rules = &self.contracts[contract];
            if rules.is_null() {
                return Err(invalid(format!(
                    "unresolved floating-point call contract {contract}"
                )));
            }
            if list(rules)?
                .iter()
                .any(|rule| !matches!(rule["kind"].as_str(), Some("requires" | "ensures")))
            {
                return Err(invalid(
                    "floating-point calls support requires and ensures rules",
                ));
            }
            for (rule, guarantee) in clauses(formula, rules, "requires", &inputs)? {
                self.preconditions.push(Precondition {
                    path,
                    guarantee,
                    rule,
                    arguments: inputs.clone(),
                    site: site.clone(),
                });
            }
        }
        if !public_summary {
            self.exact_calls.insert((implementation.into(), required.into()));
        }
        let direct_summary = !through_binding && self.evidence.bodies.get(implementation).map(String::as_str) == Some(provided)
            && required == provided;
        if public_summary || direct_summary {
            let result = formula.input(Kind::parse(text(&function["signature"]["result"])?)?)?;
            let mut with_result = inputs.clone();
            with_result.insert("result".into(), result);
            // Formal contracts may inspect a NaN payload that is unspecified
            // in the caller's expression. Retain the inline route in that case.
            if let Ok(ensures) = clauses(formula, &self.contracts[required], "ensures", &with_result) {
                if !ensures.is_empty() {
                    let mut conditions = vec![path];
                    conditions.extend(self.preconditions[first_precondition..].iter().map(|pre| pre.guarantee));
                    let applicable = formula.and(&conditions);
                    self.constraints.extend(ensures.into_iter().map(|(_, guarantee)| {
                        formula.apply(Sort::Bool, "=>", &[applicable, guarantee])
                    }));
                    self.summarized_bodies.insert(implementation.into(), provided.into());
                    if public_summary {
                        self.bound_premises.insert((implementation.into(), provided.into(), required.into()));
                    } else {
                        self.direct_summaries.insert(implementation.into(), provided.into());
                    }
                    return Ok(result);
                }
            }
        }
        if public_summary {
            return Err(invalid("cannot express the public floating-point call guarantees"));
        }
        self.evaluate_at(formula, implementation, &inputs, path, depth + 1)
    }

    fn require_f16c_target(&self) -> Result<()> {
        let scope = llmlang_spg::target_scope(self.proof_scope).map_err(super::validation)?;
        if let Some(reason) = super::proof_platform::Fact::LinuxX86_64GuardedFloating.gap(scope) {
            return Err(ServerError::new("UnsupportedPlatformPremise", reason));
        }
        let current = self.active.last().ok_or_else(|| invalid("missing active function"))?;
        let function = &self.functions[current];
        if function["arch"] != "x86_64" || function["os"] != "linux" || function["simd"] != true {
            return Err(invalid("F16C requires Linux x86-64 and a SIMD edition"));
        }
        Ok(())
    }

    fn expression(
        &mut self,
        formula: &mut Formula,
        node: &Json,
        locals: &Environment,
        path: Symbol,
        depth: usize,
    ) -> Result<Expr> {
        self.bounded(depth)?;
        match list(node)? {
            [tag, name] if tag == "name" && name == "None" => {
                let implementation = self.active.last()
                    .ok_or_else(|| invalid("None requires a floating proof function result"))?;
                let kind = Kind::parse(text(&self.functions[implementation]["signature"]["result"])?)?;
                Ok(formula.none_integer(kind)?.into())
            }
            [tag, operand] if tag == "some_integer" => {
                let operand = self.expression(formula, operand, locals, path, depth + 1)?.term()?;
                Ok(formula.some_integer(operand)?.into())
            }
            [tag, name] if tag == "name" => {
                let name = text(name)?;
                Ok(locals
                    .get(name)
                    .copied()
                    .ok_or_else(|| invalid(format!("unresolved floating local {name:?}")))?
                    .into())
            }
            [tag, value] if tag == "bool" => {
                let value = value
                    .as_bool()
                    .ok_or_else(|| invalid("expected a Bool literal"))?;
                Ok(Term::new(Kind("Bool"), formula.boolean(value)).into())
            }
            [tag, kind, value] if tag == "integer" => {
                let spelling = text(value)?;
                if let Some(kind) = kind.as_str().filter(|kind| !kind.is_empty()) {
                    Ok(formula.word(Kind::parse(kind)?, spelling)?.into())
                } else {
                    Ok(Expr::Literal(Literal {
                        spelling: spelling.into(),
                        integer: true,
                        source: true,
                    }))
                }
            }
            [tag, kind, value] if tag == "float" => {
                let literal = Expr::Literal(Literal::decimal(text(value)?, true)?);
                if let Some(kind) = kind.as_str().filter(|kind| !kind.is_empty()) {
                    Ok(formula.typed(literal, Kind::parse(kind)?)?.into())
                } else {
                    Ok(literal)
                }
            }
            [tag, source, target, child] if tag == "bitcast" => {
                let pair = super::bitcast::Pair::new(text(source)?, text(target)?)?;
                let child = self.expression(formula, child, locals, path, depth + 1)?;
                let operand = formula.typed(child, Kind::parse(pair.source)?)?;
                Ok(Term {
                    kind: Kind::parse(pair.target)?,
                    bits: operand.bits,
                    observable: operand.observable,
                }.into())
            }
            [tag, name, args] if tag == "f80_words" => {
                let name = text(name)?;
                let (method, kinds) = super::native::f80_words_operation(name)
                    .ok_or_else(|| invalid("unknown F80 word operation"))?;
                let args = list(args)?;
                if args.len() != kinds.len() {
                    return Err(invalid("wrong F80 word operation arity"));
                }
                let operands = args.iter().zip(kinds).map(|(arg, kind)| {
                    let child = self.expression(formula, arg, locals, path, depth + 1)?;
                    formula.typed(child, Kind::parse(kind)?)
                }).collect::<Result<Vec<_>>>()?;
                Ok(formula.f80_words(method, &operands)?.into())
            }
            [tag, feature] if tag == "cpu_supports" && feature == "f16c" => {
                self.require_f16c_target()?;
                Ok(Term::new(Kind("Bool"), formula.f16c()).into())
            }
            [tag, op, child] if tag == "guarded_float" => {
                use llmlang_spg::canonical_ast::GuardedFloat::*;
                let op = serde_json::from_value(op.clone())
                    .map_err(|_| invalid("unknown guarded float operation"))?;
                if !matches!(op, ExactF32ToI32 | ExactF64ToI64) {
                    self.require_f16c_target()?;
                }
                let input = self.expression(formula, child, locals, path, depth + 1)?.term()?;
                let (output, safe) = formula.guarded_float(op, input)?;
                self.definedness.entry(path).or_default().insert(safe);
                Ok(output.into())
            }
            [tag, kind, child] if tag == "word_cast" => {
                let kind = Kind::parse(text(kind)?)?;
                let child = self.expression(formula, child, locals, path, depth + 1)?.term()?;
                Ok(formula.cast_word(kind, child)?.into())
            }
            [tag, left_shift, child, count] if tag == "word_shift" => {
                let left_shift = left_shift.as_bool().ok_or_else(|| invalid("expected shift direction"))?;
                let count = count.as_u64().and_then(|count| u32::try_from(count).ok())
                    .ok_or_else(|| invalid("expected a nonnegative literal shift count"))?;
                let child = self.expression(formula, child, locals, path, depth + 1)?.term()?;
                Ok(formula.shift_word(child, left_shift, count)?.into())
            }
            [tag, left_shift, child, count] if tag == "dynamic_word_shift" => {
                let left_shift = left_shift.as_bool().ok_or_else(|| invalid("expected shift direction"))?;
                let child = self.expression(formula, child, locals, path, depth + 1)?.term()?;
                let count = self.expression(formula, count, locals, path, depth + 1)?.term()?;
                let (shifted, safe) = formula.dynamic_word_shift(child, left_shift, count)?;
                self.definedness.entry(path).or_default().insert(safe);
                Ok(shifted.into())
            }
            [tag, kind, child] if tag == "float_cast" => {
                let kind = Kind::parse(text(kind)?)?;
                let child = self
                    .expression(formula, child, locals, path, depth + 1)?
                    .term()?;
                if !matches!(kind.0, "F32" | "F64") || !matches!(child.kind.0, "F32" | "F64") {
                    return Err(invalid("floating casts require an F32 or F64 operand"));
                }
                Ok(formula
                    .source_cast(kind, child, &mut self.constraints)?
                    .into())
            }
            [tag, site, child] if tag == "observe" => {
                let value = self
                    .expression(formula, child, locals, path, depth + 1)?
                    .term()?;
                let mut site = site.clone();
                if self.active.len() > 1 {
                    site["implementation_hash"] = json!(self.active.last());
                }
                if value.kind.float() {
                    self.observations.push(Observation { site, path, value });
                }
                Ok(value.into())
            }
            [tag, model, site] if tag == "primitive" => {
                if model.get("platform_premise").is_some() {
                    let scope = llmlang_spg::target_scope(self.proof_scope).map_err(super::validation)?;
                    if let Some(reason) = super::proof_platform::Fact::LinuxX86_64GuardedFloating.gap(scope) {
                        return Err(ServerError::new("UnsupportedPlatformPremise", reason));
                    }
                }
                let outcome = &model["outcome"];
                let implementation = self
                    .active
                    .last()
                    .ok_or_else(|| invalid("missing floating implementation"))?;
                let kind = Kind::parse(text(
                    &self.functions[implementation]["signature"]["result"],
                )?)?;
                let operation = if outcome["kind"] == "floating_square_root" {
                    "sqrt"
                } else {
                    text(&outcome["operation"])?
                };
                let value = formula.primitive(
                    operation,
                    outcome["parameter"].as_str(),
                    kind,
                    locals,
                    &mut self.constraints,
                )?;
                self.primitive_assumptions
                    .insert(text(&model["contract_hash"])?.to_owned());
                if operation == "sqrt"
                    || operation.starts_with("from_f32_")
                    || operation.starts_with("from_f64_")
                    || (operation.ends_with("_f80")
                        && value.kind.float()
                        && (operation.starts_with("from_") || operation.starts_with("to_")))
                {
                    let mut site = site.clone();
                    site["operation"] = json!(operation);
                    site["implementation_hash"] = json!(implementation);
                    self.observations.push(Observation { site, path, value });
                }
                Ok(value.into())
            }
            [tag, block] if tag == "block" => self.block(formula, block, locals, path, depth + 1),
            [tag, test, yes, no] if tag == "if" => {
                let test = self
                    .expression(formula, test, locals, path, depth + 1)?
                    .condition()?;
                let yes_path = formula.and(&[path, test]);
                let false_test = formula.not(test);
                let no_path = formula.and(&[path, false_test]);
                let yes = self.expression(formula, yes, locals, yes_path, depth + 1)?;
                let no = self.expression(formula, no, locals, no_path, depth + 1)?;
                Ok(formula.merge(test, yes, no)?.into())
            }
            [tag, operator, left, right] if tag == "binary" => {
                let operator = text(operator)?;
                let left = self.expression(formula, left, locals, path, depth + 1)?;
                let right_path = if matches!(operator, "and" | "or") {
                    let condition = left.clone().condition()?;
                    let condition = if operator == "and" {
                        condition
                    } else {
                        formula.not(condition)
                    };
                    formula.and(&[path, condition])
                } else {
                    path
                };
                let right = self.expression(formula, right, locals, right_path, depth + 1)?;
                if matches!(operator, "+" | "-") {
                    let (left, right) = formula.operands(left, right)?;
                    if left.kind.word() && !left.kind.signed() {
                        let (value, safe) = formula.checked_unsigned_arithmetic(operator, left, right)?;
                        self.definedness.entry(path).or_default().insert(safe);
                        return Ok(value.into());
                    }
                    return Ok(formula.binary(operator, left.into(), right.into(), Some(&mut self.constraints))?.into());
                }
                Ok(formula
                    .binary(operator, left, right, Some(&mut self.constraints))?
                    .into())
            }
            [tag, operand] if tag == "negate" => {
                if let [tag, kind, value] = list(operand)? {
                    if tag == "integer" {
                        if let Some(kind) = kind.as_str().filter(|kind| kind.starts_with('I')) {
                            return Ok(formula
                                .word(Kind::parse(kind)?, &format!("-{}", text(value)?))?
                                .into());
                        }
                    }
                }
                let value = self.expression(formula, operand, locals, path, depth + 1)?;
                formula.negate(value)
            }
            [tag, operand] if tag == "not" => {
                let value = self
                    .expression(formula, operand, locals, path, depth + 1)?
                    .term()?;
                Ok(formula.complement(value)?.into())
            }
            [tag, implementation, contract, arguments, site] if tag == "direct_call" => {
                let args = list(arguments)?
                    .iter()
                    .map(|argument| self.expression(formula, argument, locals, path, depth + 1))
                    .collect::<Result<Vec<_>>>()?;
                Ok(self
                    .invoke(
                        formula,
                        text(implementation)?,
                        text(contract)?,
                        false,
                        args,
                        path,
                        site,
                        depth + 1,
                    )?
                    .into())
            }
            [tag, name, arguments, site] if tag == "call" => {
                let caller = self
                    .active
                    .last()
                    .ok_or_else(|| invalid("missing floating caller"))?;
                let pin = &self.functions[caller]["named_calls"][text(name)?];
                let [implementation, contract] = list(pin)? else {
                    return Err(invalid("unresolved floating named call"));
                };
                let (implementation, contract) =
                    (text(implementation)?.to_owned(), text(contract)?.to_owned());
                let args = list(arguments)?
                    .iter()
                    .map(|argument| self.expression(formula, argument, locals, path, depth + 1))
                    .collect::<Result<Vec<_>>>()?;
                Ok(self
                    .invoke(
                        formula,
                        &implementation,
                        &contract,
                        true,
                        args,
                        path,
                        site,
                        depth + 1,
                    )?
                    .into())
            }
            _ => Err(invalid(
                "the source uses an expression outside the floating-point proof fragment",
            )),
        }
    }

    fn block(
        &mut self,
        formula: &mut Formula,
        body: &Json,
        inputs: &Environment,
        mut path: Symbol,
        depth: usize,
    ) -> Result<Expr> {
        self.bounded(depth)?;
        let [statements, result] = list(body)? else {
            return Err(invalid("invalid floating-point block"));
        };
        if let Some(result) = self.restoring_limbs(formula, body, inputs, path, depth)? {
            return Ok(result);
        }
        let mut locals = inputs.clone();
        let mut returns = Vec::new();
        for statement in list(statements)? {
            match list(statement)? {
                [tag, name, annotation, initializer] if tag == "let" => {
                    let value = self.expression(formula, initializer, &locals, path, depth + 1)?;
                    let value = if let Some(annotation) = annotation.as_str() {
                        formula.typed(value, Kind::parse(annotation)?)?
                    } else {
                        value.term().map_err(|_| {
                            invalid(format!(
                                "binding {name} needs a floating-point type annotation"
                            ))
                        })?
                    };
                    locals.insert(text(name)?.to_owned(), value);
                }
                [tag, test, block] if tag == "guard" => {
                    let taken = self
                        .expression(formula, test, &locals, path, depth + 1)?
                        .condition()?;
                    let yes = formula.and(&[path, taken]);
                    returns.push((taken, self.block(formula, block, &locals, yes, depth + 1)?));
                    let no = formula.not(taken);
                    path = formula.and(&[path, no]);
                }
                [tag, expression] if tag == "discard" => {
                    self.expression(formula, expression, &locals, path, depth + 1)?;
                }
                _ => return Err(invalid("unsupported floating-point statement")),
            }
        }
        let mut result = self.expression(formula, result, &locals, path, depth + 1)?;
        for (taken, value) in returns.into_iter().rev() {
            result = formula.merge(taken, value, result)?.into();
        }
        Ok(result)
    }

    fn evaluate_at(
        &mut self,
        formula: &mut Formula,
        implementation: &str,
        inputs: &Environment,
        path: Symbol,
        depth: usize,
    ) -> Result<Term> {
        let function = &self.functions[implementation];
        if function["body"].is_null() {
            return Err(invalid(
                "the source is outside the floating-point proof fragment",
            ));
        }
        let kind = Kind::parse(text(&function["signature"]["result"])?)?;
        if let Some(assumptions) = function["source_assumptions"].as_array() {
            for assumption in assumptions {
                self.primitive_assumptions.insert(text(assumption)?.to_owned());
            }
        }
        self.active.push(implementation.into());
        let value = self.block(formula, &function["body"], inputs, path, depth + 1);
        self.active.pop();
        formula.typed(value?, kind)
    }

    pub fn evaluate(
        &mut self,
        formula: &mut Formula,
        implementation: &str,
        inputs: &Environment,
        path: Symbol,
    ) -> Result<Term> {
        self.evaluate_at(formula, implementation, inputs, path, 0)
    }
}
