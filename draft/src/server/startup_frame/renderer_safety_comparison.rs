//! Independent local safety check for the exact guarded renderer comparison.

use crate::{native, obligations::ResolvedCall, validation, Result};
use llmlang_spg::canonical_ast::{
    CheckedArithmetic as Op, Comparison as Cmp, ConversionMode, Expression as E, LoopDirection,
    PackageCall, PackageCallSignature, Place, ScalarBody, ScalarType as Ty, Statement as S,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

use llmlang_spg::canonical_ast::ByteVectorOperation as VectorOp;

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
    records: u32,
    requirements: [&'a PackageCall; 2],
    signatures: [PackageCallSignature; 2],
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
                if self.signatures[slot] != *signature {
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
                    let induction = induction(self.records, condition, body, measure)?;
                    let bound = &measure.bound;
                    let (start_ty, start) = number(lookup(&env, measure.counter)?)?;
                    let (bound_ty, limit) =
                        number(self.expression(bound, &env, &format!("{path}/measure/bound"))?)?;
                    let expected_start = u128::from(induction.first);
                    if start_ty != Ty::Usize
                        || bound_ty != Ty::Usize
                        || start != Range::exact(expected_start)
                        || limit.0 != limit.1
                        || !(1..=u128::from(induction.trips)).contains(&limit.0)
                    {
                        return Err(validation("renderer loop has changed induction endpoints"));
                    }
                    let exit = limit.0 + expected_start;
                    if changes_loop_facts(&body[..body.len() - 1], &env, measure.counter) {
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
                    self.record(&path, induction.kind, Range(expected_start, exit - 1), None)?;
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

// A proven record count and a positive constant are the supported loop
// bounds. Classify the iteration space from the guard, never a local slot.
const MAX_RECORDS: u64 = 256;

pub(super) struct Induction {
    pub(super) kind: &'static str,
    pub(super) first: u64,
    pub(super) trips: u64,
}

pub(super) fn record_binding(body: &ScalarBody) -> Result<u32> {
    match body.statements.get(2) {
        Some(S::Let { id, ty: llmlang_spg::canonical_ast::BodyType::Scalar(Ty::Usize), .. })
            if (*id as usize) >= body.parameters.len() => Ok(*id),
        _ => Err(validation("missing guarded renderer record count")),
    }
}

pub(super) fn induction(
    records: u32,
    condition: &E,
    body: &[S],
    measure: &llmlang_spg::canonical_ast::LoopMeasure,
) -> Result<Induction> {
    let E::Compare { operator, left, right } = condition else {
        return Err(validation("missing renderer induction guard"));
    };
    let counter = binding(measure.counter);
    if measure.direction != LoopDirection::IncrementToBound
        || measure.counter == records || **left != counter || **right != measure.bound
    {
        return Err(validation("renderer loop guard differs from its measure"));
    }
    let Some(S::Assign {
        place: Place::Local { id },
        value: E::CheckedArithmetic { operator: Op::Add, left, right },
    }) = body.last() else {
        return Err(validation("missing checked renderer loop update"));
    };
    let unit = word(Ty::Usize, 1);
    if *id != measure.counter
        || !(**left == counter && **right == unit || **right == counter && **left == unit)
    {
        return Err(validation("renderer loop must advance its measured counter by one"));
    }
    match (operator, &measure.bound) {
        (Cmp::Less, E::Binding { id }) if *id == records =>
            Ok(Induction { kind: "record_loop", first: 0, trips: MAX_RECORDS }),
        (Cmp::LessOrEqual, E::Integer { ty: Ty::Usize, value }) => {
            let trips = value.parse::<u64>().map_err(validation)?;
            if trips == 0 || trips == u64::MAX || trips.to_string() != *value {
                return Err(validation("invalid inclusive renderer loop bound"));
            }
            Ok(Induction { kind: "byte_loop", first: 1, trips })
        }
        _ => Err(validation("unsupported renderer induction bound")),
    }
}

#[test]
fn induction_tracks_the_measured_binding_and_checked_step() {
    use llmlang_spg::canonical_ast::LoopMeasure;
    let size = |n| word(Ty::Usize, n);
    let check = |id, op, bound: E, next| {
        let measure = LoopMeasure {
            counter: id, bound: bound.clone(), direction: LoopDirection::IncrementToBound,
        };
        let step = S::Assign { place: Place::Local { id }, value: next };
        induction(7, &compare(op, binding(id), bound), &[step], &measure)
    };
    let step = |id| binary(Op::Add, binding(id), size(1));
    assert_eq!(check(9, Cmp::Less, binding(7), step(9)).unwrap().first, 0);
    let reverse = binary(Op::Add, size(1), binding(12));
    assert_eq!(check(12, Cmp::LessOrEqual, size(17), reverse).unwrap().trips, 17);
    assert!(check(9, Cmp::Less, binding(6), step(9)).is_err());
    assert!(check(9, Cmp::Less, binding(7), step(8)).is_err());
    assert!(check(9, Cmp::Less, binding(7), binary(Op::Add, binding(9), size(2))).is_err());
    assert!(check(9, Cmp::LessOrEqual, size(u64::MAX.into()), step(9)).is_err());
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
        id: record_id,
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
        binary(Op::Add, size(4), binary(Op::Multiply, binding(*record_id), size(5))),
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
    if count != Abstract::Scalar(Ty::Usize, Range(1, MAX_RECORDS.into())) {
        return Err(validation(
            "renderer geometry does not derive 1 through 256 records",
        ));
    }
    env.insert(*record_id, count);
    boolean(proof.expression(layout, &env, "/statements/3/condition")?)?;
    proof.block(reject_layout, env, "/statements/3/then_branch")?;
    Ok(())
}

// Walk the canonical tree independently of abstract execution. A skipped
// branch and an unrelated extra site must not cancel each other out.
fn check_coverage(
    statements: &Value,
    parameters: usize,
    sites: &BTreeMap<String, Site>,
) -> Result<()> {
    fn visit(
        node: &Value,
        path: &str,
        parameters: usize,
        pending: &mut BTreeMap<&str, &str>,
    ) -> Result<()> {
        match node {
            Value::Object(fields) => {
                let expected = match node["kind"].as_str() {
                    Some("index") => {
                        let id = node["base"]["id"]
                            .as_u64()
                            .ok_or_else(|| validation("missing renderer index binding"))?;
                        Some(if id < parameters as u64 {
                            "input_index"
                        } else {
                            "hex_index"
                        })
                    }
                    Some("range_slice") => Some("view"),
                    Some("integer_conversion") => Some("u8_to_usize"),
                    Some("checked_arithmetic") => Some("checked"),
                    Some("package_call") => match node["arguments"].as_array().map(Vec::len) {
                        Some(1) => Some("clone"),
                        Some(2) => Some("append"),
                        _ => return Err(validation("unsupported renderer vector arity")),
                    },
                    Some("while") => {
                        let op = &node["condition"]["operator"];
                        if *op == json!(Cmp::Less) {
                            Some("record_loop")
                        } else if *op == json!(Cmp::LessOrEqual) {
                            Some("byte_loop")
                        } else {
                            return Err(validation("unsupported renderer comparison"));
                        }
                    }
                    _ => None,
                };
                if let Some(kind) = expected {
                    if pending.remove(path) != Some(kind) {
                        return Err(validation(format!(
                            "{path}: missing or wrong renderer {kind} site"
                        )));
                    }
                }
                for (field, child) in fields {
                    visit(child, &format!("{path}/{field}"), parameters, pending)?;
                }
            }
            Value::Array(children) => {
                for (index, child) in children.iter().enumerate() {
                    visit(child, &format!("{path}/{index}"), parameters, pending)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    // Arithmetic widths are checked against the operand types in expression().
    let mut pending = sites
        .iter()
        .map(|(path, site)| {
            let kind = match site.kind {
                "checked_u8" | "checked_usize" => "checked",
                kind => kind,
            };
            (path.as_str(), kind)
        })
        .collect();
    visit(statements, "/statements", parameters, &mut pending)?;
    if !pending.is_empty() {
        return Err(validation("unexpected guarded renderer safety site"));
    }
    Ok(())
}

#[test]
fn coverage_rejects_misplaced_and_stale_sites() {
    let statements = json!([{"kind":"range_slice"}, {"kind":"index","base":{"id":1}}]);
    let site = |kind| Site {
        kind,
        interval: Range::exact(0),
        minimum_slack: None,
    };
    let mut sites = BTreeMap::from([
        ("/statements/0".to_owned(), site("view")),
        ("/statements/1".to_owned(), site("input_index")),
    ]);
    check_coverage(&statements, 2, &sites).unwrap();
    assert!(check_coverage(&statements, 1, &sites).is_err());
    assert!(check_coverage(&json!([]), 2, &sites).is_err());
    sites.insert("/statements/0".into(), site("input_index"));
    sites.insert("/statements/1".into(), site("view"));
    assert!(check_coverage(&statements, 2, &sites).is_err());
    sites.clear();
    assert!(check_coverage(&statements, 2, &sites).is_err());
}

fn prove_local(
    body: &ScalarBody,
    requirements: [&PackageCall; 2],
) -> Result<BTreeMap<String, Site>> {
    // Each pass rechecks the exact requirement and operand roles. The two
    // selected prototypes are invariant across all record counts and sites.
    let [clone, append] = requirements.map(PackageCallSignature::byte_vector);
    let mut proof = Proof {
        records: record_binding(body)?,
        requirements,
        signatures: [clone.map_err(validation)?, append.map_err(validation)?],
        sites: BTreeMap::new(),
    };
    check_geometry(&mut proof, &body.statements)?;
    for count in 1..=u128::from(MAX_RECORDS) {
        // The second early guard establishes this equality, preserving
        // extent and record count correlation for every indexed load.
        let length = Range::exact(4 + 5 * count);
        let mut env = initial(length);
        env.insert(3, Abstract::Scalar(Ty::Usize, length));
        env.insert(proof.records, Abstract::Scalar(Ty::Usize, Range::exact(count)));
        if proof
            .block_at(&body.statements[4..], env, "/statements", 4)?
            .is_some()
        {
            return Err(validation("guarded renderer has a falling-through path"));
        }
    }
    let statements = serde_json::to_value(&body.statements).map_err(validation)?;
    check_coverage(&statements, body.parameters.len(), &proof.sites)?;
    Ok(proof.sites)
}

/// Bind the exact selected vector inputs without discharging provider
/// semantics. This comparison never grants a production admission.
pub(super) fn check(
    body: &ScalarBody,
    requirements: [&PackageCall; 2],
    receipts: [&ResolvedCall; 2],
) -> Result<Value> {
    llmlang_spg::canonical_ast::byte_renderer_source::reserved::check_reference(body)
        .map_err(validation)?;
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
    for ((required, receipt), role) in requirements.iter().zip(receipts).zip([VectorOp::Clone, VectorOp::Extend]) {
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
        if required.package_slot != requirements[0].package_slot
            || VectorOp::resolve(required).map_err(validation)? != role
            || selected.interface.name != required.qualified_interface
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
        "body_hash": body.body_hash().map_err(validation)?, "target": native::LINUX_X86_64, "native_index_bits": 64,
        "record_counts": [1, MAX_RECORDS], "sites": sites,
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
