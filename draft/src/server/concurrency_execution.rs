//! Evaluate the bounded straight-line I64 execution extracted by concurrency_verification.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const MODEL_PROFILE: &str = "llmlang.adr-052.bounded.v1";
const MAX_SOURCE_EVENTS: usize = 6;
const MAX_LOCATIONS: usize = 12;
const MAX_EVENTS: usize = MAX_SOURCE_EVENTS + MAX_LOCATIONS;
const MAX_CANDIDATES: usize = 20_000;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Order {
    Relaxed,
    Acquire,
    Release,
    AcqRel,
    SeqCst,
}

impl Order {
    fn acquires(self) -> bool {
        matches!(self, Self::Acquire | Self::AcqRel | Self::SeqCst)
    }

    fn releases(self) -> bool {
        matches!(self, Self::Release | Self::AcqRel | Self::SeqCst)
    }
}

#[derive(Deserialize)]
struct Operation {
    name: String,
    location: Option<String>,
    order: Option<Order>,
    #[serde(flatten)]
    kind: Access,
}

#[derive(Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Access {
    Load,
    Store {
        value: StoreOperand,
    },
    #[serde(skip)]
    ComputedStore {
        read: usize,
        arithmetic: StoreArithmetic,
    },
    FetchAdd {
        value: i64,
    },
    Fence,
    CompareExchange(Comparison),
}

#[derive(Clone, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum StoreOperand {
    Literal(i64),
    Add { read: String, add: i64 },
    Subtract { read: String, subtract: i64 },
}

#[derive(Clone, Copy)]
enum StoreArithmetic {
    Add(i64),
    Subtract(i64),
}

impl StoreArithmetic {
    fn candidate_value(self, value: u64) -> u64 {
        match self {
            Self::Add(delta) => value.wrapping_add(delta as u64),
            Self::Subtract(delta) => value.wrapping_sub(delta as u64),
        }
    }

    fn checked_value(self, value: i64) -> Option<i64> {
        match self {
            Self::Add(delta) => value.checked_add(delta),
            Self::Subtract(delta) => value.checked_sub(delta),
        }
    }
}

impl Access {
    fn is_read(&self) -> bool {
        matches!(
            self,
            Self::Load | Self::FetchAdd { .. } | Self::CompareExchange(_)
        )
    }

    fn is_write(&self) -> bool {
        matches!(
            self,
            Self::Store { .. }
                | Self::ComputedStore { .. }
                | Self::FetchAdd { .. }
                | Self::CompareExchange(_)
        )
    }

    fn is_rmw(&self) -> bool {
        matches!(self, Self::FetchAdd { .. } | Self::CompareExchange(_))
    }
}

#[derive(Clone, Copy, Deserialize)]
struct Comparison {
    expected: i64,
    desired: i64,
    success: Order,
    failure: Order,
    weak: bool,
}

impl Comparison {
    fn valid_orders(self) -> bool {
        match self.failure {
            Order::Relaxed => true,
            Order::Acquire => self.success.acquires(),
            Order::SeqCst => self.success == Order::SeqCst,
            Order::Release | Order::AcqRel => false,
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Expression {
    Constant {
        constant: i64,
    },
    Read {
        read: String,
    },
    Select {
        condition: ComparisonCondition,
        then: Box<Expression>,
        #[serde(rename = "else")]
        otherwise: Box<Expression>,
    },
    Arithmetic {
        op: Arithmetic,
        left: Box<Expression>,
        right: Box<Expression>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Arithmetic {
    Add,
    Multiply,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum ComparisonCondition {
    Success { comparison: String },
    Not { not: Box<ComparisonCondition> },
}

impl ComparisonCondition {
    fn evaluate(&self, comparisons: &[(&str, bool)]) -> Result<bool, String> {
        match self {
            Self::Success { comparison } => comparisons
                .iter()
                .find_map(|&(name, succeeded)| (name == comparison).then_some(succeeded))
                .ok_or_else(|| format!("unknown worker result comparison {comparison}")),
            Self::Not { not } => not.evaluate(comparisons).map(|succeeded| !succeeded),
        }
    }
}

impl Expression {
    fn evaluate(
        &self,
        observations: &[(&str, u64)],
        comparisons: &[(&str, bool)],
        execution: &Execution,
    ) -> Result<i64, String> {
        match self {
            Self::Constant { constant } => Ok(*constant),
            Self::Read { read } => observations
                .iter()
                .find_map(|&(name, bits)| {
                    (name == read).then(|| {
                        if execution.cell_bits == 32 && !execution.cell_unsigned {
                            bits as i32 as i64
                        } else {
                            bits as i64
                        }
                    })
                })
                .ok_or_else(|| format!("unknown worker result read {read}")),
            Self::Select {
                condition,
                then,
                otherwise,
            } => {
                let selected = if condition.evaluate(comparisons)? {
                    then
                } else {
                    otherwise
                };
                selected.evaluate(observations, comparisons, execution)
            }
            Self::Arithmetic { op, left, right } => {
                let left = left.evaluate(observations, comparisons, execution)?;
                let right = right.evaluate(observations, comparisons, execution)?;
                match op {
                    Arithmetic::Add => left.checked_add(right),
                    Arithmetic::Multiply => left.checked_mul(right),
                }
                .ok_or_else(|| "the worker result arithmetic can overflow I64".into())
            }
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Execution {
    #[serde(default = "i64_cell_bits")]
    cell_bits: u8,
    #[serde(default)]
    cell_unsigned: bool,
    locations: BTreeMap<String, i64>,
    threads: Vec<Vec<Operation>>,
    result: Expression,
    start_failure_result: i64,
}

fn i64_cell_bits() -> u8 {
    64
}

#[derive(Clone, Serialize)]
pub(super) struct Witness {
    mo: Vec<(String, Vec<String>)>,
    rf: Vec<(String, String)>,
    sb: Vec<(String, String)>,
    sw: Vec<(String, String)>,
    hb: Vec<(String, String)>,
    sc: Vec<String>,
    observations: Vec<(String, u64)>,
    comparisons: Vec<(String, bool)>,
    races: [(); 0],
}

struct Event {
    name: String,
    location: Option<usize>,
    order: Option<Order>,
    access: Access,
}

#[derive(Clone, Default)]
struct Relation([u32; MAX_EVENTS]);

fn event_indices(mask: u32) -> impl Iterator<Item = usize> {
    (0..MAX_EVENTS).filter(move |&event| mask & (1 << event) != 0)
}

impl Relation {
    fn insert(&mut self, before: usize, after: usize) {
        self.0[before] |= 1 << after;
    }

    fn contains(&self, before: usize, after: usize) -> bool {
        self.0[before] & (1 << after) != 0
    }

    fn union(&mut self, other: &Self) {
        for (row, &other_row) in self.0.iter_mut().zip(&other.0) {
            *row |= other_row;
        }
    }

    fn closure(&mut self) {
        for middle in 0..MAX_EVENTS {
            let successors = self.0[middle];
            for row in &mut self.0 {
                if *row & (1 << middle) != 0 {
                    *row |= successors;
                }
            }
        }
    }

    fn named_edges(&self, events: &[Event]) -> Vec<(String, String)> {
        let mut edges = Vec::new();
        for (first, &successors) in self.0.iter().enumerate() {
            for second in event_indices(successors) {
                edges.push((events[first].name.clone(), events[second].name.clone()));
            }
        }
        edges.sort_unstable();
        edges
    }
}

struct Explorer<'a> {
    execution: &'a Execution,
    events: Vec<Event>,
    sb: Relation,
    initialized_and_sequenced: Relation,
    reads: Vec<usize>,
    comparisons: Vec<(usize, Comparison)>,
    successes: u32,
    release_fences: u32,
    acquire_fences: u32,
    remaining_writes: Vec<u32>,
    mo: Vec<Vec<usize>>,
    candidates: usize,
    found_schedule: bool,
    results: BTreeMap<i64, Option<Witness>>,
}

pub(super) fn outcomes(execution: &Execution) -> Result<BTreeMap<i64, Option<Witness>>, String> {
    let count = execution.threads.iter().map(Vec::len).sum::<usize>();
    if count > MAX_SOURCE_EVENTS {
        return Err("the straight-line source profile admits at most six atomic events".into());
    }
    if execution.locations.len() > MAX_LOCATIONS {
        return Err("execution fixture exceeds the event or location bound".into());
    }
    if !matches!(execution.cell_bits, 32 | 64)
        || (execution.cell_unsigned && execution.cell_bits != 32)
    {
        return Err("unsupported atomic cell width".into());
    }
    let narrow_cells = execution.cell_bits == 32;
    let unsigned = execution.cell_unsigned;
    if narrow_cells {
        let valid_result = match &execution.result {
            Expression::Read { .. } => true,
            Expression::Arithmetic {
                op: Arithmetic::Add,
                left,
                right,
            } => {
                matches!(left.as_ref(), Expression::Read { .. })
                    && matches!(right.as_ref(), Expression::Read { .. })
            }
            _ => false,
        };
        if !valid_result {
            let cell_type = if unsigned { "U32" } else { "I32" };
            return Err(format!(
                "{cell_type} profile requires a widened read or the sum of two widened reads"
            ));
        }
    }
    let mut sb = Relation::default();
    let mut initialized_and_sequenced = Relation::default();
    let mut events = Vec::new();
    let mut locations = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut reads = Vec::new();
    let mut comparisons = Vec::new();
    let mut release_fences = 0;
    let mut acquire_fences = 0;
    for (location, (name, &value)) in execution.locations.iter().enumerate() {
        if name.is_empty() {
            return Err("invalid location ".into());
        }
        if unsigned && u32::try_from(value).is_err() {
            return Err(format!("U32 initial value out of range: {name}"));
        }
        if narrow_cells && !unsigned && i32::try_from(value).is_err() {
            return Err(format!("I32 initial value out of range: {name}"));
        }
        locations.insert(name.as_str(), location);
        events.push(Event {
            name: format!("init:{name}"),
            location: Some(location),
            order: None,
            access: Access::Store {
                value: StoreOperand::Literal(value),
            },
        });
    }
    let initial_count = events.len();
    let mut remaining_writes = vec![0; initial_count];
    for thread in &execution.threads {
        let first = events.len();
        for op in thread {
            if op.name.is_empty() || op.name.starts_with("init:") || !names.insert(&op.name) {
                return Err("event names must be distinct and cannot use the init: prefix".into());
            }
            if unsigned {
                match &op.kind {
                    Access::Load => {}
                    Access::Store {
                        value: StoreOperand::Literal(value),
                    } => {
                        if u32::try_from(*value).is_err() {
                            return Err(format!("U32 store literal out of range: {}", op.name));
                        }
                    }
                    Access::FetchAdd { value } => {
                        if op.order != Some(Order::Relaxed) {
                            return Err("U32 fetch-add requires Relaxed ordering".into());
                        }
                        if u32::try_from(*value).is_err() {
                            return Err(format!("U32 fetch-add delta out of range: {}", op.name));
                        }
                    }
                    _ => {
                        return Err("U32 profile admits only named loads, literal stores, and Relaxed literal fetch-add".into());
                    }
                }
            } else if narrow_cells {
                match &op.kind {
                    Access::Load => {}
                    Access::Store {
                        value: StoreOperand::Literal(value),
                    } => {
                        if i32::try_from(*value).is_err() {
                            return Err(format!("I32 store literal out of range: {}", op.name));
                        }
                    }
                    Access::FetchAdd { value } => {
                        if i32::try_from(*value).is_err() {
                            return Err(format!("I32 fetch-add delta out of range: {}", op.name));
                        }
                    }
                    _ => {
                        return Err("I32 profile admits only named loads, literal stores, and literal fetch-add".into())
                    }
                }
            }
            let current = events.len();
            let (access, order) = match op.kind.clone() {
                Access::CompareExchange(comparison) if comparison.valid_orders() => {
                    comparisons.push((current, comparison));
                    (Access::Load, comparison.failure)
                }
                Access::CompareExchange(_) => {
                    return Err(format!("invalid comparison order pair for {}", op.name));
                }
                access => match (&access, op.order) {
                    (
                        Access::Load,
                        Some(order @ (Order::Relaxed | Order::Acquire | Order::SeqCst)),
                    )
                    | (
                        Access::Store { .. },
                        Some(order @ (Order::Relaxed | Order::Release | Order::SeqCst)),
                    )
                    | (Access::FetchAdd { .. }, Some(order))
                    | (Access::Fence, Some(order @ (Order::Release | Order::Acquire))) => {
                        (access, order)
                    }
                    _ => return Err(format!("invalid access order for {}", op.name)),
                },
            };
            let computed = match &access {
                Access::Store {
                    value: StoreOperand::Add { read, add },
                } => Some((read, StoreArithmetic::Add(*add))),
                Access::Store {
                    value: StoreOperand::Subtract { read, subtract },
                } => Some((read, StoreArithmetic::Subtract(*subtract))),
                _ => None,
            };
            let access = if let Some((read, arithmetic)) = computed {
                let source = (first..current)
                    .find(|&id| {
                        events[id].name == *read
                            && matches!(events[id].access, Access::Load)
                            && !comparisons.iter().any(|&(comparison, _)| comparison == id)
                    })
                    .ok_or_else(|| {
                        format!("computed store requires an earlier named load: {read}")
                    })?;
                Access::ComputedStore {
                    read: source,
                    arithmetic,
                }
            } else {
                access
            };
            let location = if matches!(access, Access::Fence) {
                if order == Order::Release {
                    release_fences |= 1 << current;
                } else {
                    acquire_fences |= 1 << current;
                }
                None
            } else {
                let name = op
                    .location
                    .as_deref()
                    .ok_or_else(|| format!("missing location for {}", op.name))?;
                let location = *locations
                    .get(name)
                    .ok_or_else(|| format!("unknown location {name} for {}", op.name))?;
                if access.is_read() {
                    reads.push(current);
                }
                if access.is_write() {
                    remaining_writes[location] |= 1 << current;
                }
                Some(location)
            };
            for prior in first..current {
                sb.insert(prior, current);
            }
            for init in 0..initial_count {
                initialized_and_sequenced.insert(init, current);
            }
            events.push(Event {
                name: op.name.clone(),
                location,
                order: Some(order),
                access,
            });
        }
    }
    initialized_and_sequenced.union(&sb);
    let mut explorer = Explorer {
        execution,
        events,
        sb,
        initialized_and_sequenced,
        reads,
        comparisons,
        successes: 0,
        release_fences,
        acquire_fences,
        remaining_writes,
        mo: (0..initial_count).map(|location| vec![location]).collect(),
        candidates: 0,
        found_schedule: false,
        results: BTreeMap::from([(execution.start_failure_result, None)]),
    };
    explorer.choose_comparisons(0)?;
    if !explorer.found_schedule {
        return Err("the extracted execution has no modeled schedule".into());
    }
    Ok(explorer.results)
}

impl Explorer<'_> {
    fn write_value(
        &self,
        write: usize,
        source_by_read: &[usize; MAX_EVENTS],
        writes: &mut [Option<u64>; MAX_EVENTS],
        visiting: u32,
    ) -> Option<u64> {
        if let Some(value) = writes[write] {
            return Some(value);
        }
        let flag = 1 << write;
        if visiting & flag != 0 {
            return None;
        }
        let pending = visiting | flag;
        // Resolve operands through read-from. Check signed overflow after
        // rejecting candidates with inconsistent comparisons.
        let value = match &self.events[write].access {
            Access::Store {
                value: StoreOperand::Literal(value),
            } => {
                if self.execution.cell_bits == 32 {
                    *value as u32 as u64
                } else {
                    *value as u64
                }
            }
            Access::ComputedStore { read, arithmetic } => {
                let source_value =
                    self.write_value(source_by_read[*read], source_by_read, writes, pending)?;
                arithmetic.candidate_value(source_value)
            }
            Access::FetchAdd { value } => {
                let old =
                    self.write_value(source_by_read[write], source_by_read, writes, pending)?;
                if self.execution.cell_bits == 32 {
                    u64::from((old as u32).wrapping_add(*value as u32))
                } else {
                    old.wrapping_add(*value as u64)
                }
            }
            Access::CompareExchange(comparison) => {
                // Equality with the observed value justifies the existence
                // of this write, even though its value is a literal.
                self.write_value(source_by_read[write], source_by_read, writes, pending)?;
                comparison.desired as u64
            }
            _ => unreachable!("modification order contains only validated writes"),
        };
        writes[write] = Some(value);
        Some(value)
    }

    fn choose_comparisons(&mut self, choice: usize) -> Result<(), String> {
        let Some(&(id, comparison)) = self.comparisons.get(choice) else {
            return if self.mo.is_empty() {
                self.choose_sources(&[0; MAX_EVENTS], &mut Vec::new())
            } else {
                self.choose_order(0, self.remaining_writes[0])
            };
        };
        let location = self.events[id].location.expect("comparison has a location");
        let flag = 1 << id;
        // The reference visits a load-only failure before the successful RMW.
        self.events[id].access = Access::Load;
        self.events[id].order = Some(comparison.failure);
        self.successes &= !flag;
        self.choose_comparisons(choice + 1)?;

        self.events[id].access = Access::CompareExchange(comparison);
        self.events[id].order = Some(comparison.success);
        self.successes |= flag;
        self.remaining_writes[location] |= flag;
        self.choose_comparisons(choice + 1)?;
        self.remaining_writes[location] &= !flag;
        Ok(())
    }

    fn choose_order(&mut self, location: usize, remaining: u32) -> Result<(), String> {
        if remaining == 0 {
            let next = location + 1;
            if next < self.mo.len() {
                return self.choose_order(next, self.remaining_writes[next]);
            }
            let mut ranks = [0; MAX_EVENTS];
            for order in &self.mo {
                for (rank, &write) in order.iter().enumerate() {
                    ranks[write] = rank;
                }
            }
            return self.choose_sources(&ranks, &mut Vec::new());
        }
        // Choose sequenced writes in thread order. Among available writes,
        // visit the same input order as the reference to preserve first witnesses.
        for write in event_indices(remaining) {
            if event_indices(remaining).any(|prior| self.sb.contains(prior, write)) {
                continue;
            }
            self.mo[location].push(write);
            self.choose_order(location, remaining & !(1 << write))?;
            self.mo[location].pop();
        }
        Ok(())
    }

    fn choose_sources(
        &mut self,
        ranks: &[usize; MAX_EVENTS],
        sources: &mut Vec<usize>,
    ) -> Result<(), String> {
        if let Some(&read) = self.reads.get(sources.len()) {
            let event = &self.events[read];
            let location = event.location.expect("read has a location");
            let choices = if event.access.is_rmw() {
                // A read-modify-write reads the immediately preceding modification.
                ranks[read] - 1..ranks[read]
            } else {
                0..self.mo[location].len()
            };
            for rank in choices {
                sources.push(self.mo[location][rank]);
                self.choose_sources(ranks, sources)?;
                sources.pop();
            }
            return Ok(());
        }
        self.candidates += 1;
        if self.candidates > MAX_CANDIDATES {
            return Err("execution fixture exceeds the candidate bound".into());
        }
        self.check_candidate(ranks, sources)
    }

    fn check_candidate(
        &mut self,
        ranks: &[usize; MAX_EVENTS],
        sources: &[usize],
    ) -> Result<(), String> {
        let mut sw = Relation::default();
        let mut read_rank = [0; MAX_EVENTS];
        let mut source_by_read = [0; MAX_EVENTS];
        for (&read, &source) in self.reads.iter().zip(sources) {
            read_rank[read] = ranks[source];
            source_by_read[read] = source;
            // The read-from link also couples release fences sequenced before
            // its source to acquire fences sequenced after the read.
            let mut sinks = self.sb.0[read] & self.acquire_fences;
            if self.events[read].order.is_some_and(Order::acquires) {
                sinks |= 1 << read;
            }
            if sinks == 0 {
                continue;
            }
            let location = self.events[read].location.expect("read has a location");
            let order = &self.mo[location];
            for &head in order[..=ranks[source]].iter().rev() {
                for fence in event_indices(self.release_fences) {
                    if self.sb.contains(fence, head) {
                        sw.0[fence] |= sinks;
                    }
                }
                if self.events[head].order.is_some_and(Order::releases) {
                    sw.0[head] |= sinks;
                }
                // A plain store ends the walk even if it wrote the same value.
                if !self.events[head].access.is_rmw() {
                    break;
                }
            }
        }
        let mut hb = self.initialized_and_sequenced.clone();
        hb.union(&sw);
        hb.closure();
        for (event, &successors) in hb.0.iter().enumerate() {
            if hb.contains(event, event) {
                return Ok(());
            }
            let Some(location) = self.events.get(event).and_then(|event| event.location) else {
                continue;
            };
            for after in event_indices(successors) {
                if self.events[after].location != Some(location) {
                    continue;
                }
                // For an RMW, the write rank comes after its read source, so it
                // gives the stronger bound on every happens-before successor.
                let prior = if self.events[event].access.is_write() {
                    ranks[event]
                } else {
                    read_rank[event]
                };
                let next = &self.events[after].access;
                if next.is_write() && prior >= ranks[after]
                    || next.is_read() && prior > read_rank[after]
                {
                    return Ok(());
                }
            }
        }
        let Some(sc) = self.sequential_order(&sw, &hb, sources, ranks) else {
            return Ok(());
        };
        let mut writes = [None; MAX_EVENTS];
        for &write in self.mo.iter().flatten() {
            if self
                .write_value(write, &source_by_read, &mut writes, 0)
                .is_none()
            {
                // This read-from selection would make a write justify itself.
                return Ok(());
            }
        }
        for &(id, comparison) in &self.comparisons {
            let old = writes[source_by_read[id]].expect("comparison source has a value");
            let equal = old == comparison.expected as u64;
            let succeeded = self.successes & (1 << id) != 0;
            if succeeded && !equal || !succeeded && equal && !comparison.weak {
                return Ok(());
            }
        }
        for event in self.events.iter() {
            if let Access::ComputedStore { read, arithmetic } = event.access {
                let old = writes[source_by_read[read]].expect("computed store source has a value");
                if arithmetic.checked_value(old as i64).is_none() {
                    return Err("the computed store operand can overflow I64".into());
                }
            }
        }
        let observed = self
            .reads
            .iter()
            .zip(sources)
            .map(|(&read, &source)| {
                (
                    self.events[read].name.as_str(),
                    writes[source].expect("read source has a value"),
                )
            })
            .collect::<Vec<_>>();
        let comparisons = self
            .comparisons
            .iter()
            .map(|&(id, _)| {
                (
                    self.events[id].name.as_str(),
                    self.successes & (1 << id) != 0,
                )
            })
            .collect::<Vec<_>>();
        self.found_schedule = true;
        let result =
            self.execution
                .result
                .evaluate(&observed, &comparisons, self.execution)?;
        self.results.entry(result).or_insert_with(|| {
            Some(Witness {
                mo: self
                    .execution
                    .locations
                    .keys()
                    .cloned()
                    .zip(self.mo.iter().map(|order| {
                        order
                            .iter()
                            .map(|&id| self.events[id].name.clone())
                            .collect()
                    }))
                    .collect(),
                rf: self
                    .reads
                    .iter()
                    .zip(sources)
                    .map(|(&read, &source)| {
                        (
                            self.events[read].name.clone(),
                            self.events[source].name.clone(),
                        )
                    })
                    .collect(),
                sb: self.sb.named_edges(&self.events),
                sw: sw.named_edges(&self.events),
                hb: hb.named_edges(&self.events),
                sc,
                observations: observed
                    .into_iter()
                    .map(|(name, bits)| (name.to_owned(), bits))
                    .collect(),
                comparisons: comparisons
                    .into_iter()
                    .map(|(name, succeeded)| (name.to_owned(), succeeded))
                    .collect(),
                races: [],
            })
        });
        Ok(())
    }

    fn sequential_order(
        &self,
        sw: &Relation,
        hb: &Relation,
        sources: &[usize],
        ranks: &[usize; MAX_EVENTS],
    ) -> Option<Vec<String>> {
        let sequential = self
            .events
            .iter()
            .enumerate()
            .filter(|(_, event)| event.order == Some(Order::SeqCst))
            .fold(0, |mask, (id, _)| mask | (1 << id));
        if sequential == 0 {
            return Some(Vec::new());
        }
        // Strong happens-before includes sequencing, direct SC synchronization,
        // and any happens-before link with a sequencing edge on both sides.
        let mut strong = self.sb.clone();
        for first in event_indices(sequential) {
            strong.0[first] |= sw.0[first] & sequential;
        }
        for (first, &successors) in self.sb.0.iter().enumerate() {
            for intermediate in event_indices(successors) {
                for after in event_indices(hb.0[intermediate]) {
                    strong.0[first] |= self.sb.0[after];
                }
            }
        }
        strong.closure();

        let mut coherence = Relation::default();
        for order in &self.mo {
            for (index, &write) in order.iter().enumerate() {
                for &later in &order[index + 1..] {
                    coherence.insert(write, later);
                }
            }
        }
        for (&read, &source) in self.reads.iter().zip(sources) {
            coherence.insert(source, read);
            let location = self.events[read].location.expect("read has a location");
            for &later in &self.mo[location][ranks[source] + 1..] {
                if read != later {
                    coherence.insert(read, later);
                }
            }
        }
        coherence.closure();
        strong.union(&coherence);
        let mut remaining = sequential;
        let mut order = Vec::new();
        while remaining != 0 {
            let next = event_indices(remaining)
                .filter(|&id| !event_indices(remaining).any(|prior| strong.contains(prior, id)))
                .min_by_key(|&id| self.events[id].name.as_str())?;
            order.push(self.events[next].name.clone());
            remaining &= !(1 << next);
        }
        Some(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn execution(value: Value) -> Execution {
        serde_json::from_value(value).unwrap()
    }

    fn publication(order: &str) -> Value {
        json!({
            "locations": {"flag": 0, "data": 0},
            "threads": [
                [
                    {"kind": "load", "name": "ready", "order": order, "location": "flag"},
                    {"kind": "load", "name": "value", "order": "relaxed", "location": "data"},
                ],
                [
                    {"kind": "store", "name": "write", "order": "relaxed", "location": "data", "value": 1},
                    {"kind": "store", "name": "publish", "order": "release", "location": "flag", "value": 1},
                ],
            ],
            "result": {
                "op": "add",
                "left": {"read": "value"},
                "right": {"op": "multiply", "left": {"constant": 2}, "right": {"read": "ready"}},
            },
            "start_failure_result": -1,
        })
    }

    #[test]
    fn i32_load_sign_extends_its_result_and_preserves_witness_bits() {
        let mut fixture = json!({
            "cell_bits": 32,
            "locations": {"value": i32::MIN},
            "threads": [
                [{"kind": "load", "name": "read", "location": "value", "order": "acquire"}],
                [{"kind": "store", "name": "publish", "location": "value", "order": "release",
                  "value": i32::MAX}],
            ],
            "result": {"read": "read"},
            "start_failure_result": -7,
        });
        let result = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(
            result.keys().copied().collect::<Vec<_>>(),
            [i32::MIN as i64, -7, i32::MAX as i64]
        );
        let negative = result[&(i32::MIN as i64)].as_ref().unwrap();
        assert_eq!(negative.observations, [("read".into(), 1 << 31)]);
        assert_eq!(negative.rf, [("read".into(), "init:value".into())]);
        fixture["threads"][1][0]["value"] = json!(i32::MAX as i64 + 1);
        assert!(matches!(outcomes(&execution(fixture)), Err(reason) if
            reason == "I32 store literal out of range: publish"));
    }

    #[test]
    fn i32_relaxed_fetch_add_wraps_to_width_and_keeps_unsigned_observation_bits() {
        let mut fixture = json!({
            "cell_bits": 32,
            "locations": {"value": i32::MAX},
            "threads": [[
                {"kind": "fetch_add", "name": "old", "location": "value", "order": "relaxed", "value": 1},
                {"kind": "load", "name": "new", "location": "value", "order": "relaxed"},
            ], []],
            "result": {"read": "new"},
            "start_failure_result": -1,
        });
        let result = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(
            result.keys().copied().collect::<Vec<_>>(),
            [i32::MIN as i64, -1]
        );
        let negative = result[&(i32::MIN as i64)].as_ref().unwrap();
        assert_eq!(
            negative.observations,
            [("old".into(), i32::MAX as u64), ("new".into(), 1 << 31)]
        );
        assert_eq!(
            negative.rf,
            [
                ("old".into(), "init:value".into()),
                ("new".into(), "old".into())
            ]
        );
        fixture["result"]["read"] = json!("old");
        let old = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(
            old.keys().copied().collect::<Vec<_>>(),
            [-1, i32::MAX as i64]
        );
        fixture["threads"][0][0]["order"] = json!("seq_cst");
        fixture["result"]["read"] = json!("new");
        let ordered = outcomes(&execution(fixture)).unwrap();
        let wrapped = ordered[&(i32::MIN as i64)].as_ref().unwrap();
        assert_eq!(wrapped.observations, negative.observations);
        assert_eq!(wrapped.sc, ["old"]);
    }

    #[test]
    fn i32_sum_widens_both_values_before_addition() {
        let minimum = i32::MIN as i64;
        let mut fixture = json!({
            "cell_bits": 32, "locations": {"x": minimum, "y": minimum},
            "threads": [[
                {"kind": "load", "name": "a", "location": "x", "order": "relaxed"},
                {"kind": "load", "name": "b", "location": "y", "order": "relaxed"},
            ], []],
            "result": {"op": "add", "left": {"read": "a"}, "right": {"read": "b"}},
            "start_failure_result": -1,
        });
        let result = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(
            result.keys().copied().collect::<Vec<_>>(),
            [2 * minimum, -1]
        );
        assert_eq!(
            result[&(2 * minimum)].as_ref().unwrap().observations,
            [("a".into(), 1 << 31), ("b".into(), 1 << 31)]
        );
        fixture["result"]["right"] = json!({"constant": 1});
        assert!(matches!(outcomes(&execution(fixture)), Err(reason) if
            reason == "I32 profile requires a widened read or the sum of two widened reads"));
    }

    #[test]
    fn i32_fetch_add_uses_its_acquire_and_release_halves() {
        let mut fixture = publication("acquire");
        fixture["cell_bits"] = json!(32);
        fixture["result"] =
            json!({"op": "add", "left": {"read": "ready"}, "right": {"read": "value"}});
        fixture["threads"][1][1]["value"] = json!(2);

        let mut reader = fixture.clone();
        reader["threads"][0][0]["kind"] = json!("fetch_add");
        reader["threads"][0][0]["value"] = json!(1);
        for order in ["acquire", "acq_rel"] {
            reader["threads"][0][0]["order"] = json!(order);
            let acquired = outcomes(&execution(reader.clone())).unwrap();
            assert_eq!(acquired.keys().copied().collect::<Vec<_>>(), [-1, 0, 1, 3]);
            assert_eq!(
                json!(acquired[&3].as_ref().unwrap().sw),
                json!([["publish", "ready"]])
            );
        }
        for order in ["relaxed", "release"] {
            reader["threads"][0][0]["order"] = json!(order);
            let one_sided = outcomes(&execution(reader.clone())).unwrap();
            assert!(one_sided[&2].as_ref().unwrap().sw.is_empty());
        }

        fixture["threads"][1][1]["kind"] = json!("fetch_add");
        for order in ["relaxed", "acquire"] {
            fixture["threads"][1][1]["order"] = json!(order);
            let publisher = outcomes(&execution(fixture.clone())).unwrap();
            let stale = publisher[&2].as_ref().unwrap();
            assert!(stale.sw.is_empty());
            assert_eq!(
                json!(stale.rf),
                json!([
                    ["ready", "publish"],
                    ["value", "init:data"],
                    ["publish", "init:flag"]
                ])
            );
        }
        for order in ["release", "acq_rel"] {
            fixture["threads"][1][1]["order"] = json!(order);
            let publisher = outcomes(&execution(fixture.clone())).unwrap();
            assert_eq!(publisher.keys().copied().collect::<Vec<_>>(), [-1, 0, 1, 3]);
            assert_eq!(
                json!(publisher[&3].as_ref().unwrap().sw),
                json!([["publish", "ready"]])
            );
        }
    }

    #[test]
    fn i32_seq_cst_fetch_add_respects_coherence_through_a_relaxed_marker() {
        let mut fixture = json!({
            "cell_bits": 32, "locations": {"x": 0, "y": 0},
            "threads": [
                [
                    {"kind": "load", "name": "marker", "location": "x", "order": "seq_cst"},
                    {"kind": "fetch_add", "name": "old", "location": "y", "value": 1, "order": "seq_cst"},
                ],
                [
                    {"kind": "store", "name": "publish", "location": "y", "value": 1, "order": "seq_cst"},
                    {"kind": "store", "name": "anchor", "location": "x", "value": 2, "order": "seq_cst"},
                    {"kind": "store", "name": "signal", "location": "x", "value": 4, "order": "relaxed"},
                ],
            ],
            "result": {"op": "add", "left": {"read": "marker"}, "right": {"read": "old"}},
            "start_failure_result": -1,
        });
        let result = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(result.keys().copied().collect::<Vec<_>>(), [-1, 0, 1, 3, 5]);
        assert_eq!(
            result[&5].as_ref().unwrap().sc,
            ["publish", "anchor", "marker", "old"]
        );

        fixture["threads"][0][1]["order"] = json!("acq_rel");
        let control = outcomes(&execution(fixture)).unwrap();
        let marker_with_initial = control[&4].as_ref().unwrap();
        assert_eq!(
            json!(marker_with_initial.rf),
            json!([["marker", "signal"], ["old", "init:y"]])
        );
        assert!(marker_with_initial.sw.is_empty());
    }

    #[test]
    fn release_acquire_orders_the_data_and_relaxed_retains_the_stale_witness() {
        let acquire = outcomes(&execution(publication("acquire"))).unwrap();
        assert_eq!(acquire.keys().copied().collect::<Vec<_>>(), [-1, 0, 1, 3]);
        assert!(acquire[&-1].is_none());
        let published = acquire[&3].as_ref().unwrap();
        assert_eq!(json!(published.sw), json!([["publish", "ready"]]));
        let relaxed = outcomes(&execution(publication("relaxed"))).unwrap();
        let stale = relaxed[&2].as_ref().unwrap();
        assert!(stale.sw.is_empty());
        assert_eq!(
            json!(stale.rf),
            json!([["ready", "publish"], ["value", "init:data"]])
        );
    }

    #[test]
    fn paired_fences_synchronize_through_the_flag_only_in_the_correct_order() {
        let mut fixture = publication("relaxed");
        fixture["threads"][1][1]["order"] = json!("relaxed");
        let release = json!({"kind": "fence", "name": "release-fence", "order": "release"});
        let acquire = json!({"kind": "fence", "name": "acquire-fence", "order": "acquire"});
        for (writer_index, reader_index) in [(1, 1), (2, 1), (1, 0)] {
            let mut placed = fixture.clone();
            placed["threads"][1]
                .as_array_mut()
                .unwrap()
                .insert(writer_index, release.clone());
            placed["threads"][0]
                .as_array_mut()
                .unwrap()
                .insert(reader_index, acquire.clone());
            let results = outcomes(&execution(placed)).unwrap();
            if (writer_index, reader_index) == (1, 1) {
                assert_eq!(results.keys().copied().collect::<Vec<_>>(), [-1, 0, 1, 3]);
                let witness = results[&3].as_ref().unwrap();
                assert_eq!(
                    json!(witness.sw),
                    json!([["release-fence", "acquire-fence"]])
                );
                assert!(witness.hb.contains(&("write".into(), "value".into())));
            } else {
                let stale = results[&2].as_ref().unwrap();
                assert!(stale.sw.is_empty());
                assert_eq!(
                    json!(stale.rf),
                    json!([["ready", "publish"], ["value", "init:data"]])
                );
            }
        }
    }

    #[test]
    fn relaxed_fetch_add_relays_release_until_a_plain_store_breaks_the_sequence() {
        let mut fixture = publication("acquire");
        let writer = fixture["threads"][1].as_array_mut().unwrap();
        writer.push(json!({
            "kind": "fetch_add", "name": "relay", "order": "relaxed", "location": "flag", "value": 1,
        }));
        let results = outcomes(&execution(fixture.clone())).unwrap();
        assert!(!results.contains_key(&4));
        let relayed = results[&5].as_ref().unwrap();
        assert_eq!(json!(relayed.sw), json!([["publish", "ready"]]));
        assert_eq!(
            json!(relayed.rf),
            json!([["ready", "relay"], ["value", "write"], ["relay", "publish"]])
        );

        fixture["threads"][1].as_array_mut().unwrap().insert(
            2,
            json!({"kind": "store", "name": "break", "order": "relaxed", "location": "flag", "value": 1}),
        );
        let results = outcomes(&execution(fixture)).unwrap();
        let stale = results[&4].as_ref().unwrap();
        assert!(stale.sw.is_empty());
        assert_eq!(
            json!(stale.rf),
            json!([
                ["ready", "relay"],
                ["value", "init:data"],
                ["relay", "break"]
            ])
        );
    }

    #[test]
    fn fetch_add_uses_the_acquire_and_release_halves_of_its_order() {
        for (thread, index, without_half) in [(0, 0, "release"), (1, 1, "acquire")] {
            let mut fixture = publication("acquire");
            let operation = &mut fixture["threads"][thread][index];
            operation["kind"] = json!("fetch_add");
            operation["order"] = json!("acq_rel");
            operation["value"] = json!(1);
            let ordered = outcomes(&execution(fixture.clone())).unwrap();
            assert_eq!(ordered.keys().copied().collect::<Vec<_>>(), [-1, 0, 1, 3]);
            let witness = ordered[&3].as_ref().unwrap();
            assert_eq!(json!(witness.sw), json!([["publish", "ready"]]));
            assert!(witness.hb.contains(&("write".into(), "value".into())));

            fixture["threads"][thread][index]["order"] = json!(without_half);
            let one_sided = outcomes(&execution(fixture)).unwrap();
            let stale = one_sided[&2].as_ref().unwrap();
            assert!(stale.sw.is_empty());
            assert!(stale.rf.contains(&("value".into(), "init:data".into())));
        }
    }

    #[test]
    fn seq_cst_fetch_add_orders_both_components_as_one_event() {
        let mut fixture = json!({
            "locations": {"x": 0, "y": 0},
            "threads": [
                [
                    {"kind": "store", "name": "write-x", "location": "x", "order": "seq_cst", "value": 1},
                    {"kind": "fetch_add", "name": "add-y", "location": "y", "order": "seq_cst", "value": 1},
                ],
                [
                    {"kind": "store", "name": "write-y", "location": "y", "order": "seq_cst", "value": 1},
                    {"kind": "load", "name": "read-x", "location": "x", "order": "seq_cst"},
                ],
            ],
            "result": {"read": "add-y"},
            "start_failure_result": -1,
        });
        let result = outcomes(&execution(fixture.clone())).unwrap();
        let zero = result[&0].as_ref().unwrap();
        assert_eq!(
            json!(zero.rf),
            json!([["add-y", "init:y"], ["read-x", "write-x"]])
        );
        assert_eq!(
            json!(zero.sc),
            json!(["write-x", "add-y", "write-y", "read-x"])
        );

        fixture["threads"][0][1]["order"] = json!("acq_rel");
        let control = outcomes(&execution(fixture)).unwrap();
        let both_initial = control[&0].as_ref().unwrap();
        assert_eq!(
            json!(both_initial.rf),
            json!([["add-y", "init:y"], ["read-x", "init:x"]])
        );
        assert_eq!(
            json!(both_initial.sc),
            json!(["write-y", "read-x", "write-x"])
        );
    }

    #[test]
    fn fetch_add_returns_the_old_value_and_wraps_the_write() {
        let results = outcomes(&execution(json!({
            "locations": {"x": i64::MAX},
            "threads": [[
                {"kind": "fetch_add", "name": "old", "order": "relaxed", "location": "x", "value": 1},
                {"kind": "load", "name": "wrapped", "order": "seq_cst", "location": "x"},
            ]],
            "result": {"read": "old"},
            "start_failure_result": -1,
        }))).unwrap();
        assert_eq!(results.keys().copied().collect::<Vec<_>>(), [-1, i64::MAX]);
        let success = results[&i64::MAX].as_ref().unwrap();
        assert_eq!(
            json!(success.observations),
            json!([["old", i64::MAX as u64], ["wrapped", i64::MIN as u64]])
        );
    }

    #[test]
    fn comparison_success_writes_and_both_failure_paths_only_read() {
        for (weak, expected, allowed) in [
            (false, -2, vec![-3, -1]),
            (false, 7, vec![-2, -1]),
            (true, -2, vec![-3, -2, -1]),
        ] {
            let results = outcomes(&execution(json!({
                "locations": {"x": -2},
                "threads": [[
                    {"kind": "compare_exchange", "name": "compare", "location": "x", "weak": weak,
                     "expected": expected, "desired": -3, "success": "acq_rel", "failure": "acquire"},
                    {"kind": "load", "name": "observe", "location": "x", "order": "acquire"},
                ]],
                "result": {"read": "observe"},
                "start_failure_result": -1,
            }))).unwrap();
            assert_eq!(results.keys().copied().collect::<Vec<_>>(), allowed);
            for (value, succeeded, order) in [
                (-2, false, vec!["init:x"]),
                (-3, true, vec!["init:x", "compare"]),
            ] {
                if let Some(Some(witness)) = results.get(&value) {
                    assert_eq!(json!(witness.comparisons), json!([["compare", succeeded]]));
                    assert_eq!(json!(witness.mo), json!([["x", order]]));
                    assert_eq!(witness.observations[0], ("compare".into(), -2i64 as u64));
                }
            }
        }
    }

    #[test]
    fn seq_cst_comparison_failures_participate_in_the_global_order() {
        let mut fixture = json!({
            "locations": {"x": 0, "y": 0},
            "threads": [
                [
                    {"kind": "store", "name": "write-x", "location": "x", "order": "seq_cst", "value": 1},
                    {"kind": "compare_exchange", "name": "read-y", "location": "y",
                     "expected": 7, "desired": 2, "success": "seq_cst", "failure": "seq_cst", "weak": false},
                ],
                [
                    {"kind": "store", "name": "write-y", "location": "y", "order": "seq_cst", "value": 1},
                    {"kind": "compare_exchange", "name": "read-x", "location": "x",
                     "expected": 7, "desired": 2, "success": "seq_cst", "failure": "seq_cst", "weak": false},
                ],
            ],
            "result": {"read": "read-y"},
            "start_failure_result": -1,
        });
        let result = outcomes(&execution(fixture.clone())).unwrap();
        let zero = result[&0].as_ref().unwrap();
        assert_eq!(
            json!(zero.comparisons),
            json!([["read-y", false], ["read-x", false]])
        );
        assert_eq!(
            json!(zero.rf),
            json!([["read-y", "init:y"], ["read-x", "write-x"]])
        );
        assert_eq!(
            json!(zero.sc),
            json!(["write-x", "read-y", "write-y", "read-x"])
        );

        fixture["threads"][0][1]["failure"] = json!("acquire");
        fixture["threads"][1][1]["failure"] = json!("acquire");
        let control = outcomes(&execution(fixture)).unwrap();
        let both_initial = control[&0].as_ref().unwrap();
        assert_eq!(
            json!(both_initial.rf),
            json!([["read-y", "init:y"], ["read-x", "init:x"]])
        );
        assert_eq!(json!(both_initial.sc), json!(["write-x", "write-y"]));
    }

    #[test]
    fn failure_acquire_orders_payload_after_observing_the_release() {
        let mut fixture = publication("relaxed");
        fixture["threads"][0].as_array_mut().unwrap().insert(
            1,
            json!({"kind": "compare_exchange", "name": "compare", "location": "flag",
                   "expected": 2, "desired": 3, "success": "acq_rel", "failure": "acquire", "weak": false}),
        );
        let acquire = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(acquire.keys().copied().collect::<Vec<_>>(), [-1, 0, 1, 3]);
        let synchronized = acquire[&3].as_ref().unwrap();
        assert_eq!(json!(synchronized.sw), json!([["publish", "compare"]]));
        assert_eq!(json!(synchronized.comparisons), json!([["compare", false]]));

        fixture["threads"][0][1]["failure"] = json!("relaxed");
        let relaxed = outcomes(&execution(fixture)).unwrap();
        assert!(relaxed[&2].as_ref().unwrap().sw.is_empty());
    }

    fn compare_projection(weak: bool) -> Value {
        json!({
            "locations": {"x": -7, "y": 0},
            "threads": [
                [{"kind": "compare_exchange", "name": "attempt", "location": "x", "weak": weak,
                  "expected": -7, "desired": 11, "success": "acq_rel", "failure": "acquire"}],
                [{"kind": "store", "name": "publish", "location": "x", "order": "release", "value": -2}],
            ],
            "result": {
                "condition": {"not": {"comparison": "attempt"}},
                "then": {"op": "add", "left": {"constant": 100}, "right": {"read": "attempt"}},
                "else": {"read": "attempt"},
            },
            "start_failure_result": -1,
        })
    }

    #[test]
    fn projections_share_the_exact_comparison_witness() {
        let strong = outcomes(&execution(compare_projection(false))).unwrap();
        assert_eq!(strong.keys().copied().collect::<Vec<_>>(), [-7, -1, 98]);
        let mismatch = strong[&98].as_ref().unwrap();
        assert_eq!(json!(mismatch.comparisons), json!([["attempt", false]]));
        assert_eq!(json!(mismatch.rf), json!([["attempt", "publish"]]));

        let weak = outcomes(&execution(compare_projection(true))).unwrap();
        assert_eq!(weak.keys().copied().collect::<Vec<_>>(), [-7, -1, 93, 98]);
        let spurious = weak[&93].as_ref().unwrap();
        assert_eq!(json!(spurious.comparisons), json!([["attempt", false]]));
        assert_eq!(json!(spurious.rf), json!([["attempt", "init:x"]]));
        assert_eq!(spurious.observations[0], ("attempt".into(), -7i64 as u64));
    }

    #[test]
    fn comparison_select_only_checks_arithmetic_in_its_selected_arm() {
        let mut fixture = compare_projection(false);
        fixture["threads"][1][0]["location"] = json!("y");
        fixture["result"]["then"] = json!({
            "op": "add", "left": {"constant": i64::MAX}, "right": {"constant": 1},
        });
        let strong = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(strong.keys().copied().collect::<Vec<_>>(), [-7, -1]);
        fixture["threads"][0][0]["weak"] = json!(true);
        assert!(matches!(outcomes(&execution(fixture)), Err(reason) if
            reason == "the worker result arithmetic can overflow I64"));
    }

    #[test]
    fn computed_store_copies_a_source_value_and_disallows_self_justifying_cycles() {
        let mut fixture = json!({
            "locations": {"x": 7, "y": 4},
            "threads": [
                [
                    {"kind": "load", "name": "read-x", "location": "x", "order": "relaxed"},
                    {"kind": "store", "name": "write-y", "location": "y", "order": "relaxed",
                     "value": {"read": "read-x", "add": 0}},
                    {"kind": "load", "name": "observe", "location": "y", "order": "relaxed"},
                ],
                [
                    {"kind": "load", "name": "read-y", "location": "y", "order": "relaxed"},
                    {"kind": "store", "name": "write-x", "location": "x", "order": "relaxed",
                     "value": {"read": "read-y", "add": 0}},
                ],
            ],
            "result": {"read": "observe"},
            "start_failure_result": -1,
        });
        let cycle = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(cycle.keys().copied().collect::<Vec<_>>(), [-1, 4, 7]);
        fixture["threads"][1][1]["value"] = json!(9);
        let independent = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(independent.keys().copied().collect::<Vec<_>>(), [-1, 7, 9]);
        let sources = &independent[&9].as_ref().unwrap().rf;
        assert!(sources.contains(&("read-x".into(), "write-x".into())));
        assert!(sources.contains(&("observe".into(), "write-y".into())));

        fixture["threads"][0][1]["value"]["add"] = json!(1);
        let offset = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(offset.keys().copied().collect::<Vec<_>>(), [-1, 8, 10]);
        assert_eq!(offset[&10].as_ref().unwrap().rf, *sources);

        fixture["threads"][1][1]["value"] = json!(i64::MAX);
        assert!(matches!(
            outcomes(&execution(fixture)), Err(reason) if
            reason == "the computed store operand can overflow I64"
        ));
    }

    #[test]
    fn subtracts_the_minimum_literal_only_when_the_result_fits() {
        let mut fixture = json!({
            "locations": {"x": i64::MIN, "y": 0},
            "threads": [[
                {"kind": "load", "name": "old", "location": "x", "order": "relaxed"},
                {"kind": "store", "name": "write", "location": "y", "order": "relaxed",
                 "value": {"read": "old", "subtract": i64::MIN}},
                {"kind": "load", "name": "new", "location": "y", "order": "relaxed"},
            ], []],
            "result": {"read": "new"},
            "start_failure_result": -1,
        });
        let result = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(result.keys().copied().collect::<Vec<_>>(), [-1, 0]);
        assert_eq!(
            result[&0].as_ref().unwrap().rf,
            [
                ("old".into(), "init:x".into()),
                ("new".into(), "write".into())
            ]
        );

        fixture["locations"]["x"] = json!(0);
        assert!(matches!(
            outcomes(&execution(fixture)), Err(reason) if
            reason == "the computed store operand can overflow I64"
        ));
    }

    #[test]
    fn successful_comparison_cannot_justify_its_own_expected_value() {
        let mut fixture = json!({
            "locations": {"x": 0, "y": 0},
            "threads": [
                [
                    {"kind": "load", "name": "r", "location": "y", "order": "relaxed"},
                    {"kind": "store", "name": "wx", "location": "x", "order": "relaxed",
                     "value": {"read": "r", "add": 0}},
                ],
                [
                    {"kind": "compare_exchange", "name": "cas", "location": "x",
                     "success": "relaxed", "failure": "relaxed", "weak": false,
                     "expected": 1, "desired": 1},
                    {"kind": "load", "name": "s", "location": "x", "order": "relaxed"},
                    {"kind": "store", "name": "wy", "location": "y", "order": "relaxed",
                     "value": {"read": "s", "add": 0}},
                ],
            ],
            "result": {"read": "r"},
            "start_failure_result": -1,
        });
        let cyclic = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(cyclic.keys().copied().collect::<Vec<_>>(), [-1, 0]);
        assert_eq!(
            cyclic[&0].as_ref().unwrap().comparisons,
            [("cas".into(), false)]
        );

        fixture["locations"]["x"] = json!(1);
        let seeded = outcomes(&execution(fixture)).unwrap();
        assert_eq!(seeded.keys().copied().collect::<Vec<_>>(), [-1, 0, 1]);
        let first = seeded[&1].as_ref().unwrap();
        assert_eq!(first.comparisons, [("cas".into(), true)]);
        assert!(first.rf.contains(&("cas".into(), "init:x".into())));
    }

    #[test]
    fn preserves_start_failure_precedence_and_rejects_overflow_and_event_bound() {
        let mut fixture = publication("acquire");
        fixture["result"] = json!({"constant": -1});
        let results = outcomes(&execution(fixture.clone())).unwrap();
        assert_eq!(results.len(), 1);
        assert!(results[&-1].is_none());

        fixture["result"] = json!({
            "op": "add", "left": {"constant": i64::MAX}, "right": {"read": "value"},
        });
        assert!(matches!(
            outcomes(&execution(fixture.clone())), Err(reason) if
            reason == "the worker result arithmetic can overflow I64"
        ));

        let store = fixture["threads"][1][0].clone();
        fixture["threads"][1]
            .as_array_mut()
            .unwrap()
            .extend([store.clone(), store.clone(), store]);
        assert!(matches!(
            outcomes(&execution(fixture)), Err(reason) if
            reason == "the straight-line source profile admits at most six atomic events"
        ));
    }

    #[test]
    #[ignore = "requires Python to run the reference model"]
    fn agrees_with_the_production_python_model() {
        use std::{path::Path, process::Command};

        use super::super::run_timing;

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let output = run_timing::measure("command", "Python reference and serialization", || {
            Command::new("python3")
                .arg("-B")
                .arg("-c")
                .arg(include_str!(
                    "../../build/server/tests/concurrency_execution_reference.py"
                ))
                .current_dir(root)
                .output()
        })
        .expect("start the reference model");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );

        let reference = String::from_utf8(output.stdout).unwrap();
        let count = run_timing::measure("command", "Rust evaluator and witness comparison", || {
            let mut count = 0;
            for line in reference.lines() {
                let (fixture, expected): (Value, Value) = serde_json::from_str(line)?;
                let actual = match outcomes(&execution(fixture.clone())) {
                    Ok(results) => json!(results.into_iter().collect::<Vec<_>>()),
                    Err(reason) => json!(reason),
                };
                assert_eq!(actual, expected, "fixture {fixture}");
                count += 1;
            }
            Ok::<_, serde_json::Error>(count)
        })
        .unwrap();
        assert_eq!(
            count,
            38_416 + 16 + 78 + 6 + 8 + 177 + 8 + 59 + 2 + 9 + 10 + 9 + 6 + 9 + 15 + 2
        );
        println!("Compared {count} executions and exact first witnesses");
    }
}
