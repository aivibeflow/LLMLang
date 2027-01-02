//! Compositional interval checks for the ordinary validator's source VIR.

use super::{entry_composition, ranges::Range, FrameVir, Instruction, Operation, Rank, Term};
use crate::{
    canonical_ast::{
        frame_validator::{layout_totality, reader_facts, scalar_facts, vir_prefix},
        BodyType, CheckedArithmetic, Comparison, ConversionMode, DirectCall, DirectCallSignature,
        Expression, ScalarBody, ScalarType, portable_frame_capacity,
        portable_frame_layout, portable_frame_signed_read, portable_frame_stride,
        empty_length_contract,
    },
    invalid, Result,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use ScalarType::{Bool, Usize, I32, U8};

// The exact record body reads its opcode and four operands before dispatch.
const RECORD_GEOMETRY_END: usize = 15;

#[derive(Clone, Copy)]
enum Value {
    Scalar(Range),
    Input(Range),
    // Forget cell contents. Every read must be safe for any element value.
    Array { element: ScalarType, length: u64 },
}

impl Value {
    fn scalar(self) -> Result<Range> {
        match self {
            Self::Scalar(range) => Ok(range),
            _ => Err(invalid("validator verification expected a scalar")),
        }
    }

    fn input(self) -> Result<Range> {
        match self {
            Self::Input(length) => Ok(length),
            _ => Err(invalid(
                "validator provider must use the original borrowed input",
            )),
        }
    }

    fn join(self, other: Self) -> Result<Self> {
        match (self, other) {
            (Self::Scalar(a), Self::Scalar(b)) => Ok(Self::Scalar(a.join(b)?)),
            (Self::Input(a), Self::Input(b)) => Ok(Self::Input(a.join(b)?)),
            (
                Self::Array { element, length },
                Self::Array {
                    element: el,
                    length: len,
                },
            ) if element == el && length == len => Ok(self),
            _ => Err(invalid("validator branch changed a binding's storage type")),
        }
    }
}

#[derive(Clone, Default)]
struct State(BTreeMap<u32, Value>);

impl State {
    fn get(&self, id: u32) -> Result<Value> {
        self.0
            .get(&id)
            .copied()
            .ok_or_else(|| invalid(format!("validator read unbound local {id}")))
    }

    fn join(mut self, other: Self) -> Result<Self> {
        // A branch-local name is unavailable at the join. Typed join
        // temporaries produced by both branches retain the union of values.
        self.0.retain(|id, _| other.0.contains_key(id));
        for (id, value) in &mut self.0 {
            *value = value.join(other.0[id])?;
        }
        Ok(self)
    }

    fn set_scalar(&mut self, id: u32, value: Range) -> Result<()> {
        if self.get(id)?.scalar()?.ty != value.ty {
            return Err(invalid(
                "validator assignment changed a binding's scalar type",
            ));
        }
        self.0.insert(id, Value::Scalar(value));
        Ok(())
    }
}

struct Providers {
    capacity: scalar_facts::CapacityFact,
    layout: layout_totality::SourceTotality,
    stride: scalar_facts::StrideFact,
    reader: reader_facts::ReaderFact,
}

impl Providers {
    fn call(
        &self,
        reference: &DirectCall,
        signature: &DirectCallSignature,
        args: &[Value],
    ) -> Result<Range> {
        let fail = || invalid("validator call differs from a checked provider application");
        if reference.required_contract_hash != empty_length_contract() {
            return Err(fail());
        }
        let call_types = match signature {
            DirectCallSignature::Scalar(signature)
                if signature.result == I32 && signature.parameters.iter().all(|ty| *ty == I32) =>
            {
                signature.parameters.len()
            }
            DirectCallSignature::Borrowed { .. } => 2, // Checked shared role and exact signature below.
            _ => return Err(fail()),
        };
        if args.len() != call_types {
            return Err(fail());
        }
        match (reference.impl_hash.as_str(), signature, args) {
            (pin, DirectCallSignature::Scalar(_), [lower, upper]) if pin == portable_frame_capacity() => {
                let args = [lower.scalar()?, upper.scalar()?];
                if args.iter().any(|arg| arg.ty != I32) || self.capacity.arithmetic_can_fail {
                    return Err(fail());
                }
                let lower = args[usize::from(self.capacity.lower_argument)];
                let upper = args[usize::from(self.capacity.upper_argument)];
                let (may_accept, may_reject) =
                    lower.compare(Comparison::LessOrEqual, upper)?.truth()?;
                Range::checked(
                    I32,
                    if may_reject {
                        self.capacity.rejected_result
                    } else {
                        self.capacity.accepted_result
                    }
                    .into(),
                    if may_accept {
                        self.capacity.accepted_result
                    } else {
                        self.capacity.rejected_result
                    }
                    .into(),
                )
            }
            (pin,
                DirectCallSignature::Borrowed { .. },
                [input, count],
            ) if pin == portable_frame_layout() => {
                check_shared_signature(signature)?;
                let length = input.input()?.point()?;
                let count = exact_i32(count.scalar()?)?;
                Range::constant(
                    I32,
                    self.layout
                        .result(count, u64::try_from(length).map_err(|_| fail())?),
                )
            }
            (pin, DirectCallSignature::Scalar(_), [index]) if pin == portable_frame_stride() => {
                let index = exact_i32(index.scalar()?)?;
                let stride = &self.stride;
                let result = if (stride.index_min..=stride.index_max).contains(&index) {
                    if stride.arithmetic_can_fail {
                        return Err(fail());
                    }
                    index
                        .checked_mul(stride.stride)
                        .and_then(|part| part.checked_add(stride.base))
                        .ok_or_else(fail)?
                } else {
                    stride.rejected_result
                };
                Range::constant(I32, result)
            }
            (pin,
                DirectCallSignature::Borrowed { .. },
                [input, offset],
            ) if pin == portable_frame_signed_read() => {
                check_shared_signature(signature)?;
                let length = input.input()?.point()?;
                let offset = i128::from(exact_i32(offset.scalar()?)?);
                let reader = &self.reader;
                if reader.input_writes != 0 || offset > i128::from(reader.maximum_converted_index) {
                    return Err(fail());
                }
                if 0 <= offset && offset < length {
                    Range::checked(
                        I32,
                        reader.minimum_valid_result.into(),
                        reader.maximum_valid_result.into(),
                    )
                } else {
                    Range::constant(I32, reader.invalid_result)
                }
            }
            _ => Err(fail()),
        }
    }
}

fn check_shared_signature(signature: &DirectCallSignature) -> Result<()> {
    use crate::canonical_ast::BorrowRole;
    let shared = BodyType::Sequence {
        role: BorrowRole::Shared,
        element: Box::new(BodyType::Scalar(U8)),
    };
    if *signature
        != DirectCallSignature::borrowed(
            vec![shared, BodyType::Scalar(I32)],
            BodyType::Scalar(I32),
        )?
    {
        return Err(invalid(
            "validator provider changed the shared-input call signature",
        ));
    }
    Ok(())
}

fn exact_i32(value: Range) -> Result<i32> {
    if value.ty != I32 {
        return Err(invalid("validator provider expected an I32 argument"));
    }
    i32::try_from(value.point()?).map_err(|_| invalid("validator provider operand exceeds I32"))
}

#[derive(Default)]
struct CheckedSites {
    calls: BTreeSet<String>,
    returns: BTreeSet<String>,
    stores: BTreeSet<String>,
}

struct Checker<'a> {
    providers: Providers,
    clearing: &'a str,
    sites: CheckedSites,
    exact_branches: bool,
    entry_return: Option<EntryReturn>,
}

impl Checker<'_> {
    fn term(&mut self, term: &Term<'_>, state: &State, path: &str) -> Result<Value> {
        let fail = || {
            invalid(format!(
                "unsupported validator verification expression at {path}"
            ))
        };
        let mut child = |term, suffix| self.term(term, state, &format!("{path}/{suffix}"));
        let range = match term {
            Term::Atom {
                value: Expression::Binding { id },
            } => return state.get(*id),
            Term::Atom {
                value: Expression::Bool { value },
            } => Range::constant(Bool, *value)?,
            Term::Atom {
                value: Expression::Integer { ty, value },
            } => Range::constant(*ty, value.parse::<i128>().map_err(|_| fail())?)?,
            Term::EntryLength { loan } => state.get(loan.argument())?.input()?,
            Term::Read { base, index } => {
                let (element, minimum_length) = match child(base, "base")? {
                    Value::Input(length) => (U8, length.lo),
                    Value::Array { element, length } => (element, length.into()),
                    _ => return Err(fail()),
                };
                check_index(child(index, "index")?.scalar()?, minimum_length)?;
                Range::domain(element)?
            }
            Term::Convert {
                source,
                target,
                operand,
                ..
            } => {
                let value = child(operand, "operand")?.scalar()?;
                if value.ty != *source {
                    return Err(fail());
                }
                Range::checked(*target, value.lo, value.hi)?
            }
            Term::Compare {
                operator,
                left,
                right,
            } => child(left, "left")?
                .scalar()?
                .compare(*operator, child(right, "right")?.scalar()?)?,
            Term::Arithmetic {
                operator,
                left,
                right,
            } => child(left, "left")?
                .scalar()?
                .arithmetic(*operator, child(right, "right")?.scalar()?)?,
            Term::Select {
                condition,
                on_true,
                on_false,
            } => {
                let (can_true, can_false) = child(condition, "condition")?.scalar()?.truth()?;
                return match (can_true, can_false) {
                    (true, false) => child(on_true, "on_true"),
                    (false, true) => child(on_false, "on_false"),
                    (true, true) => child(on_true, "on_true")?.join(child(on_false, "on_false")?),
                    (false, false) => Err(fail()),
                };
            }
            Term::Call {
                reference,
                signature,
                arguments,
            } => {
                let args = arguments
                    .iter()
                    .enumerate()
                    .map(|(index, term)| {
                        self.term(term, state, &format!("{path}/arguments/{index}"))
                    })
                    .collect::<Result<Vec<_>>>()?;
                let result = self.providers.call(reference, signature, &args)?;
                self.sites.calls.insert(path.into());
                result
            }
            _ => return Err(fail()),
        };
        Ok(Value::Scalar(range))
    }

    fn execute(
        &mut self,
        instructions: &[Instruction<'_>],
        mut state: State,
    ) -> Result<Option<State>> {
        for step in instructions {
            let value_path = || format!("{}/value", step.source);
            match &step.operation {
                Operation::Bind {
                    id,
                    ty,
                    value: Term::Array { elements },
                    ..
                } => {
                    let BodyType::Array { element, length } = ty else {
                        return Err(invalid(
                            "validator array initializer must use its declared array type",
                        ));
                    };
                    let BodyType::Scalar(element) = **element else {
                        return Err(invalid(
                            "validator array initializer requires scalar elements",
                        ));
                    };
                    if u64::try_from(elements.len()).ok() != Some(*length) {
                        return Err(invalid("validator array initializer has the wrong width"));
                    }
                    for term in elements {
                        if self.term(term, &state, &step.source)?.scalar()?.ty != element {
                            return Err(invalid(
                                "validator array initializer changed element type",
                            ));
                        }
                    }
                    state.0.insert(
                        *id,
                        Value::Array {
                            element,
                            length: *length,
                        },
                    );
                }
                Operation::Bind {
                    id,
                    ty: BodyType::Scalar(ty),
                    value,
                    ..
                } => {
                    let value = self
                        .term(value, &state, &format!("{}/initializer", step.source))?
                        .scalar()?;
                    if value.ty != *ty {
                        return Err(invalid("validator initializer changed scalar type"));
                    }
                    state.0.insert(*id, Value::Scalar(value));
                }
                Operation::SetLocal { id, value } => {
                    let value = self.term(value, &state, &value_path())?.scalar()?;
                    state.set_scalar(*id, value)?;
                }
                Operation::SetElement { base, index, value } => {
                    let value = self.term(value, &state, &value_path())?.scalar()?;
                    let Value::Array { element, length } = self.term(base, &state, &step.source)?
                    else {
                        return Err(invalid("validator store must target an owned local array"));
                    };
                    check_index(
                        self.term(index, &state, &step.source)?.scalar()?,
                        length.into(),
                    )?;
                    if value.ty != element {
                        return Err(invalid(
                            "validator store changed the local array element type",
                        ));
                    }
                    self.sites.stores.insert(step.source.clone());
                }
                Operation::Scope { body } => {
                    let Some(joined) = self.execute(body, state)? else {
                        return Ok(None);
                    };
                    state = joined;
                }
                Operation::Branch {
                    condition,
                    on_true,
                    on_false,
                } => {
                    let (can_true, can_false) = self
                        .term(condition, &state, &format!("{}/condition", step.source))?
                        .scalar()?
                        .truth()?;
                    if self.exact_branches && can_true && can_false {
                        return Err(invalid(
                            "validator entry partition failed to resolve a capacity guard",
                        ));
                    }
                    let yes = if can_true {
                        self.execute(on_true, state.clone())?
                    } else {
                        None
                    };
                    let no = if can_false {
                        self.execute(on_false, state)?
                    } else {
                        None
                    };
                    state = match (yes, no) {
                        (Some(yes), Some(no)) => yes.join(no)?,
                        (Some(next), None) | (None, Some(next)) => next,
                        (None, None) => return Ok(None),
                    };
                }
                Operation::While {
                    condition,
                    body,
                    rank,
                } if step.source == self.clearing => {
                    self.clear(condition, body, rank, &mut state)?;
                }
                Operation::Return { value } => {
                    let result = self.term(value, &state, &value_path())?.scalar()?;
                    result.truth()?;
                    if self.exact_branches {
                        self.entry_return = Some(EntryReturn {
                            source: step.source.clone(),
                            value: result.point()? == 1,
                        });
                    }
                    self.sites.returns.insert(step.source.clone());
                    return Ok(None);
                }
                _ => {
                    return Err(invalid(format!(
                        "unsupported validator verification operation at {}",
                        step.source
                    )))
                }
            }
        }
        Ok(Some(state))
    }

    fn clear(
        &mut self,
        condition: &Term<'_>,
        body: &[Instruction<'_>],
        rank: &Rank,
        state: &mut State,
    ) -> Result<()> {
        check_rank(condition, body, rank)?;
        if !matches!(
            body,
            [
                Instruction {
                    operation: Operation::SetElement { .. },
                    ..
                },
                _
            ]
        ) {
            return Err(invalid(
                "clearing induction must only update an array and its counter",
            ));
        }
        let bound = state.get(rank.bound)?.scalar()?;
        let initial = state.get(rank.counter)?.scalar()?;
        if bound.ty != Usize || initial.ty != Usize {
            return Err(invalid("clearing rank must use USize bindings"));
        }
        if initial.lo < bound.hi {
            let mut iteration = state.clone();
            // On the strict guard, a USize counter is at most bound - 1.
            // One checked increment preserves the rank domain and lowers it
            // by one with the bound unchanged.
            iteration.set_scalar(rank.counter, Range::checked(Usize, 0, bound.hi - 1)?)?;
            self.execute(body, iteration)?
                .ok_or_else(|| invalid("clearing iteration unexpectedly returns"))?;
            state.set_scalar(rank.counter, initial.join(bound)?)?;
        }
        Ok(())
    }
}

fn check_index(index: Range, minimum_extent: i128) -> Result<()> {
    if index.ty != Usize || index.lo < 0 || index.hi >= minimum_extent {
        return Err(invalid(
            "validator indexed access exceeds its verified extent",
        ));
    }
    Ok(())
}

fn is_binding(term: &Term<'_>, expected: u32) -> bool {
    matches!(term, Term::Atom { value: Expression::Binding { id } } if *id == expected)
}

fn check_rank(condition: &Term<'_>, body: &[Instruction<'_>], rank: &Rank) -> Result<()> {
    let final_step = body.last().map(|step| &step.operation);
    if rank.width != 64
        || rank.bound == rank.counter
        || !matches!(condition, Term::Compare { operator: Comparison::Less, left, right }
            if is_binding(left, rank.counter) && is_binding(right, rank.bound))
        || !matches!(final_step, Some(Operation::SetLocal {
            id, value: Term::Arithmetic { operator: CheckedArithmetic::Add, left, right }
        }) if *id == rank.counter && is_binding(left, rank.counter) && is_usize_one(right))
    {
        return Err(invalid(
            "validator rank lacks its strict guard and final unit step",
        ));
    }
    let mut writes = BTreeSet::new();
    local_writes(&body[..body.len() - 1], &mut writes);
    if writes.contains(&rank.bound) || writes.contains(&rank.counter) {
        return Err(invalid(
            "validator rank bindings change before the continuing step",
        ));
    }
    Ok(())
}

fn is_usize_one(term: &Term<'_>) -> bool {
    matches!(term, Term::Atom { value: Expression::Integer { ty: Usize, value } } if value == "1")
}

fn local_writes(body: &[Instruction<'_>], ids: &mut BTreeSet<u32>) {
    for step in body {
        match &step.operation {
            Operation::Bind { id, .. } | Operation::SetLocal { id, .. } => {
                ids.insert(*id);
            }
            Operation::Branch {
                on_true, on_false, ..
            } => {
                local_writes(on_true, ids);
                local_writes(on_false, ids);
            }
            Operation::While { body, .. } | Operation::Scope { body } => local_writes(body, ids),
            Operation::SetElement { .. } | Operation::Return { .. } => {}
        }
    }
}

fn merge(existing: &mut Option<State>, next: State) -> Result<()> {
    *existing = Some(match existing.take() {
        Some(previous) => previous.join(next)?,
        None => next,
    });
    Ok(())
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct EntryReturn {
    pub(super) source: String,
    pub(super) value: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct Partition {
    pub(super) length: [u64; 2],
    pub(super) continues: bool,
    pub(super) ordered_capacity_results: Option<[i32; 2]>,
    pub(super) returned: Option<EntryReturn>,
}

fn capacity_results(state: &State, steps: &[Instruction<'_>]) -> Result<[i32; 2]> {
    let read = |step: &Instruction<'_>| match &step.operation {
        Operation::Bind {
            id,
            value: Term::Call { .. },
            ..
        } => exact_i32(state.get(*id)?.scalar()?),
        _ => Err(invalid(
            "validator capacity result requires its direct-call binding",
        )),
    };
    let [first, second] = steps else {
        return Err(invalid(
            "validator requires both capacity calls before their guards",
        ));
    };
    Ok([read(first)?, read(second)?])
}

/// A source-level safety and totality result for the typed ordinary VIR.
#[derive(Serialize)]
pub struct CheckedSource {
    scope: &'static str,
    premise: &'static str,
    pub(super) entry_partitions: Vec<Partition>,
    layout: layout_totality::SourceTotality,
    #[serde(skip)]
    pub(super) layout_points: Vec<[i128; 2]>,
    pub(super) layout_continuations: usize,
    pub(super) record_entries: usize,
    source_calls_replayed: BTreeSet<String>,
    possible_returns: BTreeSet<String>,
    possible_stores: BTreeSet<String>,
}

impl FrameVir<'_> {
    /// Check the same typed VIR using independently checked provider bodies.
    /// These deductions concern source execution, including normal Boolean
    /// return. They do not admit a publication or validate emitted code.
    pub fn check_source(
        &self,
        [capacity, layout, stride, reader]: [&ScalarBody; 4],
    ) -> Result<CheckedSource> {
        let layout = layout_totality::checked_source_totality(layout, stride, reader)?;
        self.check_relations(capacity, layout, stride, reader)
    }

    // Ordered original call occurrences stay intact. Only the selected
    // member layout can discharge the layout relation on this route.
    pub(crate) fn check_member_source(
        &self,
        member: &str,
        [capacity, layout, stride, reader]: [&ScalarBody; 4],
    ) -> Result<CheckedSource> {
        let layout = layout_totality::checked_member_totality(member, layout, stride, reader)?;
        self.check_relations(capacity, layout, stride, reader)
    }

    fn check_relations(
        &self,
        capacity: &ScalarBody,
        layout: layout_totality::SourceTotality,
        stride: &ScalarBody,
        reader: &ScalarBody,
    ) -> Result<CheckedSource> {
        let mut checker = Checker {
            providers: Providers {
                capacity: scalar_facts::checked_capacity(capacity)?,
                layout,
                stride: scalar_facts::checked_stride(stride)?,
                reader: reader_facts::checked_reader(reader)?,
            },
            clearing: &self.state.clearing.statement,
            sites: CheckedSites::default(),
            exact_branches: true,
            entry_return: None,
        };
        let mut entry_partitions = Vec::new();
        let mut survivors = None;
        // The exact VIR first checks the I32 ceiling and applies its two
        // ordered capacity relations. Partition the complete USize domain
        // at those three boundaries. The transfer checker must derive each
        // outcome; a changed guard can leave a partition unsplit.
        for (lo, hi, continues) in [
            (0, 8, false),
            (9, 1284, true),
            (1285, i32::MAX as u64, false),
            (i32::MAX as u64 + 1, u64::MAX, false),
        ] {
            let state = State(BTreeMap::from([
                (
                    0,
                    Value::Input(Range::checked(Usize, lo.into(), hi.into())?),
                ),
                (1, Value::Scalar(Range::domain(U8)?)),
            ]));
            let (prefix, guards) = self.entry[..vir_prefix::CAPACITY_END].split_at(5);
            let (next, ordered_capacity_results) = match checker.execute(prefix, state)? {
                Some(state) => {
                    let results = capacity_results(&state, &prefix[3..])?;
                    (checker.execute(guards, state)?, Some(results))
                }
                None => (None, None),
            };
            let returned = checker.entry_return.take();
            if next.is_some() != continues {
                return Err(invalid(
                    "ordered capacity guards did not establish the verified slice interval",
                ));
            }
            if let Some(next) = next {
                survivors = Some(next);
            }
            entry_partitions.push(Partition {
                length: [lo, hi],
                continues,
                ordered_capacity_results,
                returned,
            });
        }
        checker.exact_branches = false;
        let length_binding = self.entry_length_binding()?;
        let narrowed_binding = match &self.entry[2].operation {
            Operation::Bind {
                id,
                value:
                    Term::Convert {
                        source: Usize,
                        target: I32,
                        mode: ConversionMode::Proof,
                        operand,
                    },
                ..
            } if is_binding(operand, length_binding) => *id,
            _ => {
                return Err(invalid(
                    "validator proof requires the checked narrowing of the original extent",
                ))
            }
        };
        let survivors = survivors.ok_or_else(|| invalid("validator has no capacity survivor"))?;
        let [prefix @ .., Instruction {
            operation:
                Operation::While {
                    condition,
                    body,
                    rank,
                },
            ..
        }, end] = self.entry.as_slice()
        else {
            return Err(invalid(
                "validator verification requires the record loop and final Boolean",
            ));
        };
        check_rank(condition, body, rank)?;
        let mut written = BTreeSet::new();
        local_writes(body, &mut written);
        if [0, length_binding, narrowed_binding]
            .iter()
            .any(|id| written.contains(id))
        {
            return Err(invalid(
                "validator loop changed the shared slice or its derived extent",
            ));
        }
        let prefix = &prefix[vir_prefix::CAPACITY_END..];
        let (geometry, dispatch) = body
            .split_at_checked(RECORD_GEOMETRY_END)
            .ok_or_else(|| invalid("validator loop lacks its checked record operand prefix"))?;
        let offset = entry_composition::offset_binding(
            geometry
                .get(5)
                .ok_or_else(|| invalid("validator record has no stride conversion"))?,
        )?;
        let mut record_entries = 0;
        let mut layout_points = Vec::new();
        let mut dispatch_entry = None;
        let mut loop_exit = None;
        let range = survivors.get(0)?.input()?;
        for length in range.lo..=range.hi {
            let mut input = survivors.clone();
            // Refine the same input extent and its proved equal scalar values.
            let exact = Range::constant(Usize, length)?;
            input.0.insert(0, Value::Input(exact));
            input.set_scalar(length_binding, exact)?;
            input.set_scalar(narrowed_binding, Range::constant(I32, length)?)?;
            let Some(mut entered) = checker.execute(prefix, input)? else {
                continue;
            };
            let count = entered.get(rank.bound)?.scalar()?;
            let count_value = count.point()?;
            if count.ty != Usize
                || !(1..=256).contains(&count_value)
                || entered.get(rank.counter)?.scalar()? != Range::constant(Usize, 0)?
            {
                return Err(invalid(
                    "validator layout survivor does not initialize the checked record loop",
                ));
            }
            layout_points.push([length, count_value]);
            // Forget precisely the mutable scalar state a prior record may
            // have changed. The loop's bound, shared input and header locals
            // retain their path facts. Array element types are the invariant.
            for &id in &written {
                if let Some(Value::Scalar(value)) = entered.0.get(&id) {
                    let domain = Range::domain(value.ty)?;
                    entered.set_scalar(id, domain)?;
                }
            }
            for index in 0..count_value {
                let mut record = entered.clone();
                record.set_scalar(rank.counter, Range::constant(Usize, index)?)?;
                let guard = checker
                    .term(condition, &record, "/record/guard")?
                    .scalar()?
                    .truth()?;
                if guard != (true, false) {
                    return Err(invalid(
                        "validator record case does not satisfy the loop guard",
                    ));
                }
                // Each continuing step is checked again in the suffix.
                // Over mathematical integers the unit step at index < count
                // reduces count - index by one and leaves it nonnegative.
                if index + 1 > count_value {
                    return Err(invalid("validator record rank would become negative"));
                }
                let record = checker.execute(geometry, record)?.ok_or_else(|| {
                    invalid("validator rejected before dispatch on a checked record")
                })?;
                let offset = record.get(offset)?.scalar()?.point()?;
                entry_composition::check_record_offset(length, count_value, index, offset)?;
                merge(&mut dispatch_entry, record)?;
                record_entries += 1;
            }
            // The strict guard, stable bound and unit step imply index =
            // count on a normal exit. Early Boolean returns exit the function.
            entered.set_scalar(rank.counter, count)?;
            merge(&mut loop_exit, entered)?;
        }
        let dispatch_entry =
            dispatch_entry.ok_or_else(|| invalid("validator has no checked dispatch state"))?;
        checker
            .execute(dispatch, dispatch_entry)?
            .ok_or_else(|| invalid("validator source checker found no continuing record state"))?;
        let loop_exit = loop_exit.ok_or_else(|| invalid("validator has no checked loop exit"))?;
        if checker
            .execute(std::slice::from_ref(end), loop_exit)?
            .is_some()
            || !checker.sites.returns.contains(&end.source)
        {
            return Err(invalid("validator loop exit must return a checked Boolean"));
        }
        Ok(CheckedSource {
            scope: "typed source safety and normal Boolean return",
            premise: vir_prefix::extent::PREMISE,
            entry_partitions,
            layout: checker.providers.layout,
            layout_continuations: layout_points.len(),
            layout_points,
            record_entries,
            source_calls_replayed: checker.sites.calls,
            possible_returns: checker.sites.returns,
            possible_stores: checker.sites.stores,
        })
    }

    fn entry_length_binding(&self) -> Result<u32> {
        match &self.entry[0].operation {
            Operation::Bind {
                id,
                value: Term::EntryLength { loan },
                ..
            } if loan.argument() == 0 && loan.result_binding() == *id => Ok(*id),
            _ => Err(invalid(
                "validator geometry must refine the original slice length binding",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_potential_one_past_end_access() {
        assert!(check_index(Range::checked(Usize, 0, 255).unwrap(), 256).is_ok());
        assert!(check_index(Range::checked(Usize, 0, 256).unwrap(), 256).is_err());
        assert!(check_index(Range::constant(I32, 0).unwrap(), 256).is_err());
    }

    #[test]
    fn rank_requires_a_unit_step_and_stable_bound() {
        let counter = Expression::Binding { id: 2 };
        let bound = Expression::Binding { id: 3 };
        let one = Expression::Integer {
            ty: Usize,
            value: "1".into(),
        };
        let two = Expression::Integer {
            ty: Usize,
            value: "2".into(),
        };
        let atom = |value| Term::Atom { value };
        let condition = Term::Compare {
            operator: Comparison::Less,
            left: Box::new(atom(&counter)),
            right: Box::new(atom(&bound)),
        };
        let rank = Rank {
            counter: 2,
            bound: 3,
            width: 64,
        };
        let step = |id, amount| Instruction {
            source: String::new(),
            operation: Operation::SetLocal {
                id,
                value: Term::Arithmetic {
                    operator: CheckedArithmetic::Add,
                    left: Box::new(atom(&counter)),
                    right: Box::new(atom(amount)),
                },
            },
        };
        assert!(check_rank(&condition, &[step(2, &one)], &rank).is_ok());
        assert!(check_rank(&condition, &[step(2, &two)], &rank).is_err());
        assert!(check_rank(&condition, &[step(3, &one), step(2, &one)], &rank).is_err());
        assert!(check_rank(&condition, &[step(2, &one), step(2, &one)], &rank).is_err());
    }
}
