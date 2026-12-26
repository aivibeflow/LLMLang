//! Independent local safety check for the exact guarded renderer comparison.

use crate::{native, obligations::ResolvedCall, validation, Result};
use llmlang_spg::canonical_ast::{
    CheckedArithmetic as Op, Comparison as Cmp, ConversionMode, Expression as E, LoopDirection,
    PackageCall, PackageCallSignature, Place, ScalarBody, ScalarType as Ty, Statement as S,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const BODY_HASH: &str = "18400befa664def4887f32158bb9fa020392c85ce1a53b5d4faf75ee945cc291";
const VECTORS: [&str; 2] = ["stdlib.to_vec", "stdlib.extend_from_slice"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Range(u128, u128);

impl Range {
    fn exact(word: u128) -> Self {
        Self(word, word)
    }

    fn union(self, other: Self) -> Self {
        Self(self.0.min(other.0), self.1.max(other.1))
    }

    fn within(self, maximum: u128) -> bool {
        self.0 <= self.1 && self.1 <= maximum
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Abstract {
    Scalar(Ty, Range),
    View(Range),
    Bool,
    Owner,
    Unit,
}

type Environment = BTreeMap<u32, Abstract>;

fn unsigned_limit(ty: Ty) -> Result<u128> {
    match ty {
        Ty::U8 => Ok(u8::MAX.into()),
        Ty::Usize => Ok(u64::MAX.into()),
        _ => Err(validation("unsupported guarded renderer arithmetic type")),
    }
}

fn number(value: Abstract) -> Result<(Ty, Range)> {
    match value {
        Abstract::Scalar(ty, range) => Ok((ty, range)),
        _ => Err(validation("expected a guarded renderer numeric operand")),
    }
}

fn sequence(value: Abstract) -> Result<Range> {
    match value {
        Abstract::View(extent) => Ok(extent),
        _ => Err(validation(
            "expected a complete shared renderer view or byte array",
        )),
    }
}

fn boolean(value: Abstract) -> Result<()> {
    if value != Abstract::Bool {
        return Err(validation("expected a guarded renderer Boolean"));
    }
    Ok(())
}

fn word(ty: Ty, value: u128) -> E {
    E::Integer {
        ty,
        value: value.to_string(),
    }
}

fn binding(id: u32) -> E {
    E::Binding { id }
}

fn compare(operator: Cmp, left: E, right: E) -> E {
    E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn binary(operator: Op, left: E, right: E) -> E {
    E::CheckedArithmetic {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn arithmetic(operator: Op, left: Range, right: Range) -> Result<Range> {
    let (min, max) = match operator {
        Op::Add => (left.0.checked_add(right.0), left.1.checked_add(right.1)),
        Op::Subtract => (left.0.checked_sub(right.1), left.1.checked_sub(right.0)),
        Op::Multiply => (left.0.checked_mul(right.0), left.1.checked_mul(right.1)),
        Op::Divide if right.0 > 0 => (left.0.checked_div(right.1), left.1.checked_div(right.0)),
        Op::Divide => return Err(validation("guarded renderer division can reach zero")),
        Op::Remainder => return Err(validation("raw remainder in guarded renderer comparison")),
    };
    min.zip(max)
        .map(|(min, max)| Range(min, max))
        .ok_or_else(|| validation("guarded renderer interval exceeds widened arithmetic"))
}

/// The exact quotient lowering may subtract correlated values: for an
/// unsigned x, 16 * floor(x/16) <= x and their difference is below 16.
fn low_digit(left: &E, right: &E, ty: Ty) -> bool {
    fn pure(value: &E, ty: Ty) -> bool {
        matches!(value, E::Binding { .. })
            || matches!(value, E::CheckedArithmetic { operator: Op::Divide, left, right }
               if matches!(left.as_ref(), E::Binding { .. }) && **right == word(ty, 16))
    }
    pure(left, ty)
        && *right
            == binary(
                Op::Multiply,
                binary(Op::Divide, left.clone(), word(ty, 16)),
                word(ty, 16),
            )
}

fn lookup(environment: &Environment, id: u32) -> Result<Abstract> {
    environment
        .get(&id)
        .copied()
        .ok_or_else(|| validation(format!("missing renderer binding {id}")))
}

fn join(left: Abstract, right: Abstract) -> Result<Abstract> {
    Ok(match (left, right) {
        (Abstract::Scalar(a, x), Abstract::Scalar(b, y)) if a == b => {
            Abstract::Scalar(a, x.union(y))
        }
        (Abstract::View(x), Abstract::View(y)) => Abstract::View(x.union(y)),
        (a, b) if a == b => a,
        _ => return Err(validation("incompatible renderer join ranges")),
    })
}

fn merge(left: Option<Environment>, right: Option<Environment>) -> Result<Option<Environment>> {
    let (left, right) = match (left, right) {
        (Some(left), Some(right)) => (left, right),
        (None, other) | (other, None) => return Ok(other),
    };
    let mut result = Environment::new();
    for (id, value) in left {
        if let Some(other) = right.get(&id) {
            result.insert(id, join(value, *other)?);
        }
    }
    Ok(Some(result))
}

#[derive(Clone, Copy, Debug)]
struct Site {
    kind: &'static str,
    interval: Range,
    minimum_slack: Option<u128>,
}

struct Proof<'a> {
    requirements: [&'a PackageCall; 2],
    sites: BTreeMap<String, Site>,
}

impl Proof<'_> {
    fn record(
        &mut self,
        path: &str,
        kind: &'static str,
        interval: Range,
        slack: Option<u128>,
    ) -> Result<()> {
        let entry = self.sites.entry(path.to_owned()).or_insert(Site {
            kind,
            interval,
            minimum_slack: slack,
        });
        if entry.kind != kind || entry.minimum_slack.is_some() != slack.is_some() {
            return Err(validation(
                "renderer site changes classification across lengths",
            ));
        }
        entry.interval = entry.interval.union(interval);
        if let (Some(old), Some(current)) = (&mut entry.minimum_slack, slack) {
            *old = (*old).min(current);
        }
        Ok(())
    }

    fn expression(&mut self, expr: &E, env: &Environment, path: &str) -> Result<Abstract> {
        let value = match expr {
            E::Binding { id } => lookup(env, *id)?,
            E::Bool { .. } => Abstract::Bool,
            E::Integer { ty, value } => {
                let range = Range::exact(value.parse().map_err(validation)?);
                if !range.within(unsigned_limit(*ty)?) {
                    return Err(validation(format!(
                        "{path}: renderer literal exceeds its type"
                    )));
                }
                Abstract::Scalar(*ty, range)
            }
            E::ByteString { bytes, length }
                if usize::try_from(*length).ok() == Some(bytes.len()) =>
            {
                Abstract::View(Range::exact((*length).into()))
            }
            E::ArrayLiteral { elements, length }
                if usize::try_from(*length).ok() == Some(elements.len()) =>
            {
                for (index, element) in elements.iter().enumerate() {
                    if number(self.expression(
                        element,
                        env,
                        &format!("{path}/elements/{index}"),
                    )?)?
                    .0 != Ty::U8
                    {
                        return Err(validation("nonbyte renderer array element"));
                    }
                }
                Abstract::View(Range::exact((*length).into()))
            }
            E::SliceLen { operand } => Abstract::Scalar(
                Ty::Usize,
                sequence(self.expression(operand, env, &format!("{path}/operand"))?)?,
            ),
            E::LogicalAnd { left, right } | E::LogicalOr { left, right } => {
                // Checking both operands with the same facts is conservative
                // for the conditional evaluation of the second operand.
                boolean(self.expression(left, env, &format!("{path}/left"))?)?;
                boolean(self.expression(right, env, &format!("{path}/right"))?)?;
                Abstract::Bool
            }
            E::LogicalNot { operand } => {
                boolean(self.expression(operand, env, &format!("{path}/operand"))?)?;
                Abstract::Bool
            }
            E::Compare { left, right, .. } => {
                let left = self.expression(left, env, &format!("{path}/left"))?;
                let right = self.expression(right, env, &format!("{path}/right"))?;
                if !matches!((left, right), (Abstract::Bool, Abstract::Bool))
                    && number(left)?.0 != number(right)?.0
                {
                    return Err(validation("renderer comparison changes numeric type"));
                }
                Abstract::Bool
            }
            E::CheckedArithmetic {
                operator,
                left,
                right,
            } => {
                let (ty, lhs) = number(self.expression(left, env, &format!("{path}/left"))?)?;
                let (right_ty, rhs) =
                    number(self.expression(right, env, &format!("{path}/right"))?)?;
                let range = if *operator == Op::Subtract && low_digit(left, right, ty) {
                    Range(0, lhs.1.min(15))
                } else {
                    arithmetic(*operator, lhs, rhs)
                        .map_err(|error| validation(format!("{path}: {error}")))?
                };
                if ty != right_ty || !range.within(unsigned_limit(ty)?) {
                    return Err(validation(format!(
                        "{path}: renderer arithmetic exceeds its type"
                    )));
                }
                let kind = if ty == Ty::U8 {
                    "checked_u8"
                } else {
                    "checked_usize"
                };
                self.record(path, kind, range, None)?;
                Abstract::Scalar(ty, range)
            }
            E::IntegerConversion {
                source: Ty::U8,
                target: Ty::Usize,
                mode: ConversionMode::Proof,
                operand,
            } => {
                let (ty, range) =
                    number(self.expression(operand, env, &format!("{path}/operand"))?)?;
                if ty != Ty::U8 || !range.within(unsigned_limit(Ty::U8)?) {
                    return Err(validation("renderer widening source does not fit U8"));
                }
                self.record(path, "u8_to_usize", range, None)?;
                Abstract::Scalar(Ty::Usize, range)
            }
            E::Index { base, index } => {
                let size = sequence(self.expression(base, env, &format!("{path}/base"))?)?;
                let (ty, index) = number(self.expression(index, env, &format!("{path}/index"))?)?;
                let kind = match base.as_ref() {
                    E::Binding { id: 0 } => "input_index",
                    E::Binding { id: 5 } if size == Range::exact(16) => "hex_index",
                    _ => return Err(validation("unexpected guarded renderer index operand")),
                };
                if ty != Ty::Usize || !index.within(unsigned_limit(Ty::Usize)?) || index.1 >= size.0
                {
                    return Err(validation(format!(
                        "{path}: renderer index reaches its extent"
                    )));
                }
                self.record(path, kind, index, Some(size.0 - index.1))?;
                Abstract::Scalar(Ty::U8, Range(0, u8::MAX.into()))
            }
            E::RangeSlice { base, start, end } => {
                let size = sequence(self.expression(base, env, &format!("{path}/base"))?)?;
                let (ty, start) = number(self.expression(start, env, &format!("{path}/start"))?)?;
                let end = end
                    .as_ref()
                    .ok_or_else(|| validation("unexpected dynamic renderer view"))?;
                let (end_ty, end) = number(self.expression(end, env, &format!("{path}/end"))?)?;
                if ty != Ty::Usize
                    || end_ty != Ty::Usize
                    || start != Range::exact(0)
                    || end.0 != end.1
                    || end.1 > size.0
                {
                    return Err(validation(format!("{path}: invalid renderer byte view")));
                }
                self.record(path, "view", end, Some(size.0 - end.1))?;
                Abstract::View(end)
            }
            E::PackageCall {
                reference,
                signature,
                arguments,
            } => {
                let slot = self
                    .requirements
                    .iter()
                    .position(|item| *item == reference)
                    .ok_or_else(|| validation("unselected guarded renderer vector call"))?;
                if PackageCallSignature::byte_vector(reference).map_err(validation)? != *signature {
                    return Err(validation("guarded renderer vector role changed"));
                }
                match (slot, arguments.as_slice()) {
                    (0, [source]) => {
                        let extent = sequence(self.expression(
                            source,
                            env,
                            &format!("{path}/arguments/0"),
                        )?)?;
                        self.record(path, "clone", extent, None)?;
                        Abstract::Owner
                    }
                    (1, [E::Binding { id }, source]) if lookup(env, *id)? == Abstract::Owner => {
                        let extent = sequence(self.expression(
                            source,
                            env,
                            &format!("{path}/arguments/1"),
                        )?)?;
                        self.record(path, "append", extent, None)?;
                        Abstract::Unit
                    }
                    _ => {
                        return Err(validation(
                            "unsupported guarded renderer vector call operands",
                        ))
                    }
                }
            }
            _ => {
                return Err(validation(format!(
                    "{path}: unsupported guarded renderer expression"
                )))
            }
        };
        Ok(value)
    }

    fn block(
        &mut self,
        statements: &[S],
        env: Environment,
        path: &str,
    ) -> Result<Option<Environment>> {
        self.block_at(statements, env, path, 0)
    }

    fn block_at(
        &mut self,
        statements: &[S],
        mut env: Environment,
        path: &str,
        start: usize,
    ) -> Result<Option<Environment>> {
        for (index, statement) in statements.iter().enumerate() {
            let path = format!("{path}/{}", start + index);
            match statement {
                S::Let {
                    id, initializer, ..
                }
                | S::TempLet {
                    id, initializer, ..
                } => {
                    let value =
                        self.expression(initializer, &env, &format!("{path}/initializer"))?;
                    env.insert(*id, value);
                }
                S::Block { statements } => {
                    let Some(next) = self.block(statements, env, &format!("{path}/statements"))?
                    else {
                        return Ok(None);
                    };
                    env = next;
                }
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    boolean(self.expression(condition, &env, &format!("{path}/condition"))?)?;
                    let then_env =
                        self.block(then_branch, env.clone(), &format!("{path}/then_branch"))?;
                    let else_input = if then_env.is_none() {
                        fallthrough(condition, env)?
                    } else {
                        Some(env)
                    };
                    let else_env = if let Some(input) = else_input {
                        self.block(else_branch, input, &format!("{path}/else_branch"))?
                    } else {
                        None
                    };
                    let Some(next) = merge(then_env, else_env)? else {
                        return Ok(None);
                    };
                    env = next;
                }
                S::Match {
                    scrutinee,
                    arms,
                    temporary: None,
                } => {
                    if number(self.expression(scrutinee, &env, &format!("{path}/scrutinee"))?)?.0
                        != Ty::U8
                    {
                        return Err(validation("guarded renderer match scrutinee is not a byte"));
                    }
                    let mut joined = None;
                    for (index, arm) in arms.iter().enumerate() {
                        if !matches!(
                            &arm.pattern,
                            llmlang_spg::canonical_ast::Pattern::ByteRanges { .. }
                                | llmlang_spg::canonical_ast::Pattern::Wildcard
                        ) {
                            return Err(validation("unexpected renderer match pattern"));
                        }
                        let branch = self.block(
                            &arm.statements,
                            env.clone(),
                            &format!("{path}/arms/{index}/statements"),
                        )?;
                        joined = merge(joined, branch)?;
                    }
                    let Some(next) = joined else {
                        return Ok(None);
                    };
                    env = next;
                }
                S::While {
                    condition,
                    body,
                    measure,
                } => {
                    let bound = match measure.counter {
                        11 => binding(4),
                        25 => word(Ty::Usize, 4),
                        _ => return Err(validation("unexpected guarded renderer loop counter")),
                    };
                    let inclusive = measure.counter == 25;
                    let comparison = if inclusive {
                        Cmp::LessOrEqual
                    } else {
                        Cmp::Less
                    };
                    if measure.bound != bound
                        || measure.direction != LoopDirection::IncrementToBound
                        || *condition
                            != compare(comparison, binding(measure.counter), bound.clone())
                    {
                        return Err(validation(
                            "renderer loop differs from the exact induction header",
                        ));
                    }
                    let (start_ty, start) = number(lookup(&env, measure.counter)?)?;
                    let (bound_ty, limit) =
                        number(self.expression(&bound, &env, &format!("{path}/measure/bound"))?)?;
                    let expected_start = u128::from(inclusive);
                    if start_ty != Ty::Usize
                        || bound_ty != Ty::Usize
                        || start != Range::exact(expected_start)
                        || limit.0 != limit.1
                        || !(1..=256).contains(&limit.0)
                    {
                        return Err(validation("renderer loop has changed induction endpoints"));
                    }
                    let exit = limit.0 + expected_start;
                    let step = S::Assign {
                        place: Place::Local {
                            id: measure.counter,
                        },
                        value: binary(Op::Add, binding(measure.counter), word(Ty::Usize, 1)),
                    };
                    let Some((last, prefix)) = body.split_last() else {
                        return Err(validation("missing renderer loop update"));
                    };
                    if *last != step || changes_loop_facts(prefix, &env, measure.counter) {
                        return Err(validation("renderer loop body changes its induction facts"));
                    }
                    // The exact tail step executes on every continuing body path.
                    // An early return does not reach the loop exit.
                    let mut iteration = env.clone();
                    iteration.insert(
                        measure.counter,
                        Abstract::Scalar(Ty::Usize, Range(expected_start, exit - 1)),
                    );
                    boolean(self.expression(
                        condition,
                        &iteration,
                        &format!("{path}/condition"),
                    )?)?;
                    self.block(body, iteration, &format!("{path}/body"))?;
                    env.insert(
                        measure.counter,
                        Abstract::Scalar(Ty::Usize, Range::exact(exit)),
                    );
                    let class = if inclusive {
                        "byte_loop"
                    } else {
                        "record_loop"
                    };
                    self.record(&path, class, Range(expected_start, exit - 1), None)?;
                }
                S::Assign {
                    place: Place::Local { id },
                    value,
                } => {
                    let existing = lookup(&env, *id)?;
                    let value = self.expression(value, &env, &format!("{path}/value"))?;
                    join(existing, value)?;
                    env.insert(*id, value);
                }
                S::Return { value } => {
                    if self.expression(value, &env, &format!("{path}/value"))? != Abstract::Owner {
                        return Err(validation("guarded renderer returns a non-owned value"));
                    }
                    return Ok(None);
                }
                S::Discard { value } => {
                    if self.expression(value, &env, &format!("{path}/value"))? != Abstract::Unit {
                        return Err(validation("guarded renderer discard is not an append"));
                    }
                }
                _ => {
                    return Err(validation(format!(
                        "{path}: unsupported guarded renderer statement"
                    )))
                }
            }
        }
        Ok(Some(env))
    }
}

fn fallthrough(condition: &E, mut env: Environment) -> Result<Option<Environment>> {
    let E::Compare {
        operator,
        left,
        right,
    } = condition
    else {
        return Ok(Some(env));
    };
    let (E::Binding { id }, E::Integer { ty, value }) = (left.as_ref(), right.as_ref()) else {
        return Ok(Some(env));
    };
    let value: u128 = value.parse().map_err(validation)?;
    let upper_bound = match operator {
        Cmp::Greater => value,
        Cmp::GreaterOrEqual => match value.checked_sub(1) {
            Some(bound) => bound,
            None => return Ok(None),
        },
        _ => return Ok(Some(env)),
    };
    let (actual_ty, range) = number(lookup(&env, *id)?)?;
    if actual_ty != *ty {
        return Err(validation("renderer fallthrough changes the guard type"));
    }
    if upper_bound < range.0 {
        return Ok(None);
    }
    env.insert(
        *id,
        Abstract::Scalar(*ty, Range(range.0, range.1.min(upper_bound))),
    );
    Ok(Some(env))
}

fn changes_loop_facts(statements: &[S], before: &Environment, counter: u32) -> bool {
    statements.iter().any(|statement| match statement {
        S::Assign {
            place: Place::Local { id },
            ..
        } => *id == counter || before.get(id).is_some_and(|value| *value != Abstract::Bool),
        S::Assign { .. } | S::Break | S::Continue => true,
        S::Block { statements }
        | S::While {
            body: statements, ..
        } => changes_loop_facts(statements, before, counter),
        S::If {
            then_branch,
            else_branch,
            ..
        } => {
            changes_loop_facts(then_branch, before, counter)
                || changes_loop_facts(else_branch, before, counter)
        }
        S::Match { arms, .. } => arms
            .iter()
            .any(|arm| changes_loop_facts(&arm.statements, before, counter)),
        _ => false,
    })
}

fn initial(length: Range) -> Environment {
    Environment::from([
        (0, Abstract::View(length)),
        (1, Abstract::Bool),
        (2, Abstract::Scalar(Ty::U8, Range(0, u8::MAX.into()))),
    ])
}

fn check_geometry(proof: &mut Proof<'_>, statements: &[S]) -> Result<()> {
    let [S::Let {
        id: 3, initializer, ..
    }, S::If {
        condition: domain,
        then_branch: reject_domain,
        else_branch: domain_else,
    }, S::Let {
        id: 4,
        initializer: records,
        ..
    }, S::If {
        condition: layout,
        then_branch: reject_layout,
        else_branch: layout_else,
    }, ..] = statements
    else {
        return Err(validation("missing guarded renderer geometry prefix"));
    };
    let size = |value| word(Ty::Usize, value);
    let length = E::SliceLen {
        operand: Box::new(binding(0)),
    };
    let domain_check = E::LogicalOr {
        left: Box::new(compare(Cmp::Less, binding(3), size(9))),
        right: Box::new(compare(Cmp::Greater, binding(3), size(1284))),
    };
    let record_count = binary(
        Op::Divide,
        binary(Op::Subtract, binding(3), size(4)),
        size(5),
    );
    let layout_check = compare(
        Cmp::NotEqual,
        binary(Op::Add, size(4), binary(Op::Multiply, binding(4), size(5))),
        binding(3),
    );
    if *initializer != length
        || *domain != domain_check
        || *records != record_count
        || *layout != layout_check
        || !domain_else.is_empty()
        || !layout_else.is_empty()
    {
        return Err(validation("guarded renderer geometry prefix differs"));
    }
    let empty_return = |branch: &[S]| {
        matches!(branch, [S::Return { value:
        E::PackageCall { reference, arguments, .. }
    }] if reference == proof.requirements[0]
        && matches!(arguments.as_slice(), [E::ByteString { length: 0, bytes }] if bytes.is_empty()))
    };
    if !empty_return(reject_domain) || !empty_return(reject_layout) {
        return Err(validation(
            "renderer geometry refusal must return an empty vector",
        ));
    }
    let mut env = initial(Range(0, u64::MAX.into()));
    let length = proof.expression(initializer, &env, "/statements/0/initializer")?;
    env.insert(3, length);
    boolean(proof.expression(domain, &env, "/statements/1/condition")?)?;
    proof.block(reject_domain, env, "/statements/1/then_branch")?;
    // The exact guard is a disjunction of the two excluded intervals.
    let admitted = Range(9, 1284);
    let mut env = initial(admitted);
    env.insert(3, Abstract::Scalar(Ty::Usize, admitted));
    let count = proof.expression(records, &env, "/statements/2/initializer")?;
    if count != Abstract::Scalar(Ty::Usize, Range(1, 256)) {
        return Err(validation(
            "renderer geometry does not derive 1 through 256 records",
        ));
    }
    env.insert(4, count);
    boolean(proof.expression(layout, &env, "/statements/3/condition")?)?;
    proof.block(reject_layout, env, "/statements/3/then_branch")?;
    Ok(())
}

fn prove_local(
    body: &ScalarBody,
    requirements: [&PackageCall; 2],
) -> Result<BTreeMap<String, Site>> {
    let mut proof = Proof {
        requirements,
        sites: BTreeMap::new(),
    };
    check_geometry(&mut proof, &body.statements)?;
    for count in 1..=256 {
        // The second early guard establishes this equality, preserving
        // extent and record count correlation for every indexed load.
        let length = Range::exact(4 + 5 * count);
        let mut env = initial(length);
        env.insert(3, Abstract::Scalar(Ty::Usize, length));
        env.insert(4, Abstract::Scalar(Ty::Usize, Range::exact(count)));
        if proof
            .block_at(&body.statements[4..], env, "/statements", 4)?
            .is_some()
        {
            return Err(validation("guarded renderer has a falling-through path"));
        }
    }
    let mut counts = BTreeMap::<&str, usize>::new();
    for item in proof.sites.values() {
        *counts.entry(item.kind).or_default() += 1;
    }
    if counts.get("input_index") != Some(&10)
        || counts.get("hex_index") != Some(&23)
        || counts.get("view") != Some(&34)
        || counts.get("u8_to_usize") != Some(&14)
        || counts.get("checked_u8").unwrap_or(&0) + counts.get("checked_usize").unwrap_or(&0) != 69
        || counts.get("record_loop") != Some(&1)
        || counts.get("byte_loop") != Some(&1)
        || counts.get("clone") != Some(&7)
        || counts.get("append") != Some(&96)
    {
        return Err(validation(format!(
            "incomplete guarded renderer safety inventory: {counts:?}"
        )));
    }
    Ok(proof.sites)
}

/// Bind the exact selected vector inputs without discharging provider
/// semantics. This comparison never grants a production admission.
pub(super) fn check(
    body: &ScalarBody,
    requirements: [&PackageCall; 2],
    receipts: [&ResolvedCall; 2],
) -> Result<Value> {
    body.validate().map_err(validation)?;
    if body.body_hash().map_err(validation)? != BODY_HASH {
        return Err(validation("wrong guarded renderer safety body"));
    }
    let bindings = receipts.map(|receipt| receipt.binding.as_ref());
    let [Some(clone), Some(append)] = bindings else {
        return Err(validation(
            "guarded renderer requires both exact active vector receipts",
        ));
    };
    if clone.interface.version_hash != append.interface.version_hash
        || clone.provider_inputs_hash != append.provider_inputs_hash
        || receipts[0].callee_impl_hash == receipts[1].callee_impl_hash
        || clone.interface.interface_hash == append.interface.interface_hash
    {
        return Err(validation(
            "guarded renderer vector receipts do not name two providers in one selection",
        ));
    }
    for ((required, receipt), name) in requirements.iter().zip(receipts).zip(VECTORS) {
        let selected = receipt.binding.as_ref().expect("receipt presence checked");
        let provider_inputs = selected
            .provider_inputs_hash
            .as_deref()
            .ok_or_else(|| validation("guarded renderer vector receipt omits provider inputs"))?;
        for identity in [
            receipt.callee_impl_hash.as_str(),
            selected.interface.version_hash.as_str(),
            provider_inputs,
        ] {
            llmlang_spg::check_hash(identity).map_err(validation)?;
        }
        PackageCallSignature::byte_vector(required).map_err(validation)?;
        if required.package_slot != "stdlib"
            || required.qualified_interface != name
            || selected.interface.name != name
            || selected.interface.interface_hash != required.required_interface_hash
            || selected.interface.required_contract_hash != required.required_contract_hash
            || receipt.required_contract_hash != required.required_contract_hash
            || (selected.target_arch.as_str(), selected.target_os.as_str()) != native::LINUX_X86_64
            || !matches!(
                (selected.binding_arch.as_str(), selected.binding_os.as_str()),
                ("", "") | native::LINUX_X86_64
            )
        {
            return Err(validation(
                "guarded renderer vector receipt differs from its exact requirement or scope",
            ));
        }
    }
    let sites = prove_local(body, requirements)?;
    let sites: Vec<_> = sites.into_iter().map(|(path, site)| json!({
        "path": path, "kind": site.kind, "minimum": site.interval.0, "maximum": site.interval.1,
        "minimum_slack": site.minimum_slack,
    })).collect();
    let mut report = json!({
        "status": "CHECKED_LOCAL_SAFETY_UNDER_VECTOR_PREMISES",
        "method": "exact_guarded_geometry_and_closed_typed_unsigned_interval_checks",
        "body_hash": BODY_HASH, "target": native::LINUX_X86_64, "native_index_bits": 64,
        "record_counts": [1, 256], "sites": sites,
        "conditional_vector_premises": [
            {"requirement": requirements[0], "receipt": receipts[0], "claims": ["fresh_owned_exact_copy", "returns"]},
            {"requirement": requirements[1], "receipt": receipts[1], "claims": ["exclusive_sequence_append", "returns"]},
        ],
    });
    report["query_hash"] = json!(crate::hash(&(
        "llmlang-guarded-renderer-local-safety/v1",
        &report
    ))?);
    Ok(report)
}

#[cfg(test)]
pub(super) fn check_negative_controls(
    body: &ScalarBody,
    requirements: [&PackageCall; 2],
) -> Result<()> {
    fn alter_guard(statements: &mut [S], old: &E, new: &E) -> usize {
        let mut replacements = 0;
        for statement in statements {
            match statement {
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    if condition == old {
                        *condition = new.clone();
                        replacements += 1;
                    }
                    replacements +=
                        alter_guard(then_branch, old, new) + alter_guard(else_branch, old, new);
                }
                S::Match { arms, .. } => {
                    replacements += arms
                        .iter_mut()
                        .map(|arm| alter_guard(&mut arm.statements, old, new))
                        .sum::<usize>();
                }
                S::While {
                    body: statements, ..
                }
                | S::Block { statements } => {
                    replacements += alter_guard(statements, old, new);
                }
                _ => {}
            }
        }
        replacements
    }
    let mut dropped_layout = body.clone();
    dropped_layout.statements.remove(3);
    assert!(prove_local(&dropped_layout, requirements).is_err());

    for (id, ty, op, threshold) in [
        (15, Ty::U8, Cmp::Greater, 207),
        (30, Ty::Usize, Cmp::GreaterOrEqual, 4096),
    ] {
        let mut weaker = body.clone();
        let old = compare(op, binding(id), word(ty, threshold));
        let new = compare(op, binding(id), word(ty, threshold + 1));
        assert_eq!(alter_guard(&mut weaker.statements, &old, &new), 1);
        let error = prove_local(&weaker, requirements).expect_err("weakened guard is unsafe");
        let expected = if id == 15 {
            "renderer arithmetic exceeds its type"
        } else {
            "renderer index reaches its extent"
        };
        assert!(error.message.contains(expected), "{error}");
    }
    assert!(prove_local(body, [requirements[1], requirements[0]]).is_err());
    Ok(())
}

#[cfg(test)]
pub(super) fn check_receipt_controls(
    body: &ScalarBody,
    requirements: [&PackageCall; 2],
    receipts: [&ResolvedCall; 2],
) {
    assert!(check(body, requirements, [receipts[1], receipts[0]]).is_err());
    assert!(check(body, requirements, [receipts[0], receipts[0]]).is_err());
    let mut stale = receipts[0].clone();
    stale
        .binding
        .as_mut()
        .expect("first active vector receipt")
        .provider_inputs_hash = None;
    assert!(check(body, requirements, [&stale, receipts[1]]).is_err());
}
