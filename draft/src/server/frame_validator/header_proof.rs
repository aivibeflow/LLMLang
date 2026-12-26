//! Executable bounds evidence for the exact validator prefix and record accesses.

use super::{resolve_providers, Result};
use crate::{callable_source::project_named_byte_body, hash, unified_source, validation, Package};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{
            checked_calls,
            layout_facts::checked_layout,
            memory::{Access, AccessKind, Extent, Index},
            numeric::checked_numeric_sites,
            path_facts::{checked_memory_paths, MemoryPathFacts},
            reader_facts::checked_reader,
            scalar_facts::{checked_capacity, checked_stride},
            state::checked_state,
            SIGNATURE,
        },
        CheckedArithmetic, Comparison, DirectCall, Expression as E, LoopDirection, Place,
        ScalarBody, ScalarType, Statement as S, BOOTSTRAP_LENGTH_CONTRACT,
    },
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use serde::Serialize;
use std::collections::BTreeSet;
use syn::Block;

const SCHEMA: &str = "llmlang-frame-validator-header-prefix/v1";
const RECORD_SCHEMA: &str = "llmlang-frame-validator-record-access/v1";
const TAIL_SCHEMA: &str = "llmlang-frame-validator-clearing-and-final-access/v1";
const PROGRESS_SCHEMA: &str = "llmlang-frame-validator-continuing-edge-progress/v1";

#[derive(Serialize)]
struct Provider {
    implementation: String,
    body_hash: String,
    signature_hash: String,
    contract_hash: String,
}

/// Typed query over the lengths that can reach the header and record layout.
///
/// The complete source and body determine the prefix. Only normal-return
/// bounds through the layout decision are checked here.
#[derive(Serialize)]
struct Query {
    source_hash: String,
    named_source_hash: String,
    body_hash: String,
    language_version: String,
    registry_digest: String,
    target: (&'static str, &'static str),
    signature: &'static str,
    provided_contract_hash: &'static str,
    ordered_calls: [DirectCall; 5],
    providers: [Provider; 4],
    length_guard_path: String,
    capacity_rejection_path: String,
    layout_rejection_path: String,
    header_reads: Vec<Access>,
    length_guard_upper: u64,
    capacity_lower: u64,
    capacity_upper: u64,
    count_header_bytes: u64,
    count_divisor: u64,
    layout_count_upper: u64,
}

#[derive(Clone, Serialize)]
pub(super) struct Survivor {
    pub(super) length: u64,
    pub(super) count: u64,
    pub(super) exact_layout_length: bool,
}

#[derive(Clone, Copy, Serialize)]
pub(super) struct AccessGeometry {
    pub(super) header: u64,
    pub(super) width: u64,
    pub(super) max_count: u64,
}

impl Query {
    fn geometry(&self) -> AccessGeometry {
        AccessGeometry { header: self.count_header_bytes, width: self.count_divisor,
            max_count: self.layout_count_upper }
    }
}

#[derive(Clone, Serialize)]
struct Certificate {
    query_hash: String,
    survivors: Vec<Survivor>,
}

#[derive(Serialize)]
pub(crate) struct HeaderEvidence {
    scope: &'static str,
    query: Query,
    certificate: Certificate,
    record_query: RecordQuery,
    record_certificate: RecordCertificate,
    tail_query: TailQuery,
    tail_certificate: TailCertificate,
    progress_query: ProgressQuery,
    progress_certificate: ProgressCertificate,
}

#[derive(Clone, Serialize)]
struct RecordQuery {
    prefix_query_hash: String,
    state_fact_hash: String,
    record_loop: String,
    stride_match: String,
    negative_reader_rejection: String,
    sites: Vec<Access>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(super) struct SiteBounds {
    minimum_index: u64,
    maximum_index: u64,
    minimum_extent_minus_index: u64,
    cases: usize,
}

impl SiteBounds {
    fn unobserved() -> Self {
        Self {
            minimum_index: u64::MAX,
            maximum_index: 0,
            minimum_extent_minus_index: u64::MAX,
            cases: 0,
        }
    }

    fn observe(&mut self, index: u64, extent: u64) -> Result<()> {
        let remaining = extent
            .checked_sub(index)
            .filter(|left| *left > 0)
            .ok_or_else(|| validation("validator access is outside its checked extent"))?;
        self.minimum_index = self.minimum_index.min(index);
        self.maximum_index = self.maximum_index.max(index);
        self.minimum_extent_minus_index = self.minimum_extent_minus_index.min(remaining);
        self.cases += 1;
        Ok(())
    }
}

#[derive(Clone, Serialize)]
struct RecordCertificate {
    query_hash: String,
    bounds: Vec<SiteBounds>,
}

#[derive(Clone, Serialize)]
struct TailQuery {
    prefix_query_hash: String,
    record_query_hash: String,
    state_fact_hash: String,
    clearing_loop: String,
    final_return: String,
    clearing_write: Access,
    final_read: Access,
}

#[derive(Clone, Serialize)]
struct TailCertificate {
    query_hash: String,
    clearing: SiteBounds,
    final_read: SiteBounds,
}

#[derive(Clone, Serialize)]
pub(super) struct LoopProgress {
    path: String,
    step_path: String,
    counter: u32,
    pub(super) bound: u32,
    guard: E,
    step: S,
}

#[derive(Clone, Serialize)]
struct ProgressQuery {
    prefix_query_hash: String,
    record_query_hash: String,
    tail_query_hash: String,
    state_fact_hash: String,
    numeric_fact_hash: String,
    maximum_count: u64,
    representation: ScalarType,
    record: LoopProgress,
    clearing: LoopProgress,
    exits: Vec<String>,
    condition: &'static str,
}

#[derive(Clone, Serialize)]
struct ProgressCertificate {
    query_hash: String,
    record_steps: usize,
    clearing_steps: usize,
}

fn integer(value: &E, ty: ScalarType) -> Option<u64> {
    match value {
        E::Integer { ty: actual, value } if *actual == ty => value.parse().ok(),
        _ => None,
    }
}

/// Recover the two ordered capacity constants, the length guard and the count computation.
fn prefix_constants(body: &ScalarBody) -> Result<(u64, u64, u64, u64, u64)> {
    let mismatch = || validation("changed typed validator prefix constants");
    let [S::Let { id: length, .. }, S::If {
        condition:
            E::Compare {
                operator: Comparison::Greater,
                right: upper,
                ..
            },
        ..
    }, _, S::Block {
        statements: capacity,
    }, ..] = body.statements.as_slice()
    else {
        return Err(mismatch());
    };
    let capacity_literal = |position: usize, argument: usize| -> Option<u64> {
        let S::Match {
            scrutinee: E::DirectCall { arguments, .. },
            ..
        } = capacity.get(position)?
        else {
            return None;
        };
        integer(arguments.get(argument)?, ScalarType::I32)
    };
    let count_id = body
        .statements
        .iter()
        .find_map(|statement| {
            let S::While { measure, .. } = statement else {
                return None;
            };
            let E::Binding { id } = measure.bound else {
                return None;
            };
            Some(id)
        })
        .ok_or_else(mismatch)?;
    let (header, width) = body
        .statements
        .iter()
        .find_map(|statement| {
            let S::Let {
                id,
                initializer:
                    E::CheckedArithmetic {
                        operator: CheckedArithmetic::Divide,
                        left,
                        right,
                    },
                ..
            } = statement
            else {
                return None;
            };
            let E::CheckedArithmetic {
                operator: CheckedArithmetic::Subtract,
                left: base,
                right: header,
            } = left.as_ref()
            else {
                return None;
            };
            if *id != count_id || !matches!(base.as_ref(), E::Binding { id } if id == length) {
                return None;
            }
            Some((
                integer(header, ScalarType::Usize)?,
                integer(right, ScalarType::Usize)?,
            ))
        })
        .ok_or_else(mismatch)?;
    Ok((
        integer(upper, ScalarType::Usize).ok_or_else(mismatch)?,
        capacity_literal(0, 0).ok_or_else(mismatch)?,
        capacity_literal(2, 1).ok_or_else(mismatch)?,
        header,
        width,
    ))
}

/// Derive the prefix query from the source and rechecked provider bodies.
fn derive(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<(Query, ScalarBody, Vec<Access>, MemoryPathFacts)> {
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != SIGNATURE {
        return Err(validation("changed exact typed validator signature"));
    }
    let syntax: Block = syn::parse_str(source).map_err(validation)?;
    let body = project_named_byte_body(package, signature.clone(), &syntax)?;
    let ordered_calls = checked_calls(&body).map_err(validation)?;
    let normalized =
        NamedFunctionText::render_frame_validator_candidate(&syntax).map_err(validation)?;
    let replay: Block = syn::parse_str(&normalized).map_err(validation)?;
    if project_named_byte_body(package, signature.clone(), &replay)? != body {
        return Err(validation(
            "named validator prefix changes its resolved typed body",
        ));
    }

    let calls = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, &ordered_calls)?;
    let bodies = calls.each_ref().map(|call| {
        unified_source::decode_row(
            package,
            &package.tables["functions"][&call.callee_impl_hash],
        )
    });
    let [capacity, layout, stride, reader] = bodies;
    let capacity = checked_capacity(&capacity?.body).map_err(validation)?;
    let layout = checked_layout(&layout?.body).map_err(validation)?;
    let stride = checked_stride(&stride?.body).map_err(validation)?;
    let reader = checked_reader(&reader?.body).map_err(validation)?;
    layout
        .check_leaf_ranges(&stride, &reader)
        .map_err(validation)?;

    let (length_guard_upper, capacity_lower, capacity_upper, header, width) =
        prefix_constants(&body)?;
    if length_guard_upper != i32::MAX as u64
        || capacity_lower > capacity_upper
        || capacity_upper > length_guard_upper
        || capacity_lower <= header
        || width == 0
        || capacity.arithmetic_can_fail
        || capacity.accepted_result != 1
        || capacity.rejected_result != 0
        || (stride.base, stride.stride) != (header as i32, width as i32)
        || stride.index_max != 255
    {
        return Err(validation(
            "unsupported validator bounds or provider conventions",
        ));
    }
    let (accesses, paths) = checked_memory_paths(&body).map_err(validation)?;
    let header_reads: Vec<_> = accesses
        .iter()
        .filter(|access| matches!(access.index, Index::Header(_)))
        .cloned()
        .collect();
    if header_reads.len() != 11 {
        return Err(validation("validator does not retain eleven header reads"));
    }
    let provider = |index: usize| -> Result<Provider> {
        let call = &calls[index];
        let row = &package.tables["functions"][&call.callee_impl_hash];
        let field = |key: &str| {
            row[key]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| validation("missing validator provider identity"))
        };
        Ok(Provider {
            implementation: call.callee_impl_hash.clone(),
            body_hash: field("body_hash")?,
            signature_hash: field("function_signature_hash")?,
            contract_hash: call.required_contract_hash.clone(),
        })
    };
    let query = Query {
        source_hash: hash(&("llmlang-validator-source/v1", source))?,
        named_source_hash: hash(&("llmlang-validator-named/v1", normalized))?,
        body_hash: body.body_hash().map_err(validation)?,
        language_version: package.manifest.language_version.clone(),
        registry_digest: package.manifest.language_component_registry_digest.clone(),
        target: ("", ""),
        signature: SIGNATURE,
        provided_contract_hash: BOOTSTRAP_LENGTH_CONTRACT,
        ordered_calls,
        providers: [provider(0)?, provider(1)?, provider(2)?, provider(3)?],
        length_guard_path: paths.length_guard.clone(),
        capacity_rejection_path: paths.capacity_rejection.clone(),
        layout_rejection_path: paths.layout_rejection.clone(),
        header_reads,
        length_guard_upper,
        capacity_lower,
        capacity_upper,
        count_header_bytes: header,
        count_divisor: width,
        layout_count_upper: u64::try_from(stride.index_max).map_err(validation)? + 1,
    };
    Ok((query, body, accesses, paths))
}

/// Enumerate every length left after the I32 guard and both capacity results of one.
fn issue(query: &Query) -> Result<Certificate> {
    let survivors = (query.capacity_lower..=query.capacity_upper)
        .map(|length| {
            let payload = length - query.count_header_bytes;
            Survivor {
                length,
                count: payload / query.count_divisor,
                exact_layout_length: payload % query.count_divisor == 0,
            }
        })
        .collect();
    Ok(Certificate {
        query_hash: hash(&(SCHEMA, query))?,
        survivors,
    })
}

/// Replay using the quotient inequality and an independent enumeration of exact layout ends.
fn replay(query: &Query, witness: &Certificate) -> Result<()> {
    let reject = || validation("invalid validator header-prefix certificate");
    if witness.query_hash != hash(&(SCHEMA, query))?
        || query.length_guard_upper != i32::MAX as u64
        || query.capacity_lower > query.capacity_upper
        || query.capacity_upper > query.length_guard_upper
        || query.count_divisor == 0
        || query.capacity_lower < query.count_header_bytes
        || query.layout_count_upper != 256
    {
        return Err(reject());
    }
    // Every nonnegative length outside this interval exits at the narrowing
    // guard or fails one of the exact capacity comparisons. The enumerated
    // interval must be contiguous and include both boundary lengths.
    let expected_lengths = query.capacity_lower..=query.capacity_upper;
    if witness
        .survivors
        .iter()
        .map(|case| case.length)
        .ne(expected_lengths)
    {
        return Err(reject());
    }
    let exact_ends = exact_layout_ends(query.geometry());
    if exact_ends.len() as u64 != query.layout_count_upper
        || exact_ends.first() != Some(&query.capacity_lower)
        || exact_ends.last() != Some(&query.capacity_upper)
    {
        return Err(reject());
    }
    if query.header_reads.iter().any(|access| {
        !matches!(access.index, Index::Header(index) if index < query.count_header_bytes && index < query.capacity_lower)
            || access.kind != AccessKind::Read
            || access.extent != Extent::Input
    }) {
        return Err(reject());
    }
    for case in &witness.survivors {
        if !(1..=query.layout_count_upper).contains(&case.count) {
            return Err(reject());
        }
        let end = exact_ends[(case.count - 1) as usize];
        let next = end.checked_add(query.count_divisor).ok_or_else(reject)?;
        if !(end..next).contains(&case.length) || case.exact_layout_length != (end == case.length) {
            return Err(reject());
        }
    }
    Ok(())
}

/// Independently reconstruct every exact layout end by advancing one record.
pub(super) fn exact_layout_ends(geometry: AccessGeometry) -> Vec<u64> {
    (0..geometry.max_count)
        .scan(geometry.header, |end, _| {
            *end = end.checked_add(geometry.width)?;
            Some(*end)
        })
        .collect()
}

/// Bind record-memory evidence to the checked loop state and the same prefix, providers and input.
fn record_query(
    body: &ScalarBody,
    accesses: &[Access],
    paths: &MemoryPathFacts,
    prefix_query_hash: String,
) -> Result<RecordQuery> {
    let state = checked_state(body).map_err(validation)?;
    let sites = accesses
        .iter()
        .filter(|site| {
            matches!(
                site.index,
                Index::Operand(_) | Index::OperandByte | Index::Record
            )
        })
        .cloned()
        .collect();
    Ok(RecordQuery {
        prefix_query_hash,
        state_fact_hash: hash(&("llmlang-validator-state-fact/v1", state))?,
        record_loop: paths.record_loop.clone(),
        stride_match: paths.stride_match.clone(),
        negative_reader_rejection: paths.negative_reader_rejection.clone(),
        sites,
    })
}

/// Produce closed-form bounds for each classified record access.
fn issue_records(prefix: &Query, query: &RecordQuery) -> Result<RecordCertificate> {
    Ok(RecordCertificate {
        query_hash: hash(&(RECORD_SCHEMA, query))?,
        bounds: record_bounds(prefix.geometry(), &query.sites)?,
    })
}

pub(super) fn record_bounds(geometry: AccessGeometry, sites: &[Access]) -> Result<Vec<SiteBounds>> {
    let AccessGeometry { header, width, max_count: n } = geometry;
    let record_cases = (n * (n + 1) / 2) as usize;
    sites.iter()
        .map(|site| {
            let (minimum_index, maximum_index, minimum_extent_minus_index, cases) = match site.index
            {
                Index::Operand(slot) if (1..width).contains(&slot) => (
                    header + slot,
                    header + width * (n - 1) + slot,
                    width - slot,
                    record_cases,
                ),
                Index::OperandByte => (0, u64::from(u8::MAX), 1, usize::from(u8::MAX) + 1),
                Index::Record => (0, n - 1, 1, record_cases),
                _ => return Err(validation("unexpected validator record-certificate site")),
            };
            Ok(SiteBounds {
                minimum_index,
                maximum_index,
                minimum_extent_minus_index,
                cases,
            })
        })
        .collect()
}

/// Replay bounds over all record positions admitted by the checked prefix and loop invariant.
fn replay_records(
    prefix: &Query,
    lengths: &Certificate,
    query: &RecordQuery,
    witness: &RecordCertificate,
) -> Result<()> {
    replay(prefix, lengths)?;
    let reject = || validation("invalid validator record-access certificate");
    if query.prefix_query_hash != lengths.query_hash
        || witness.query_hash != hash(&(RECORD_SCHEMA, query))?
    {
        return Err(reject());
    }
    check_record_bounds(prefix.geometry(), &lengths.survivors, &query.record_loop,
        &query.sites, &witness.bounds)
}

pub(super) fn check_record_bounds(
    geometry: AccessGeometry,
    lengths: &[Survivor],
    record_loop: &str,
    sites: &[Access],
    bounds: &[SiteBounds],
) -> Result<()> {
    let reject = || validation("invalid validator record-access certificate");
    if sites.len() != 13 || bounds.len() != sites.len() || geometry.width == 0 {
        return Err(reject());
    }
    let mut paths = BTreeSet::new();
    let mut operands = BTreeSet::new();
    let mut byte_reads = 0;
    let mut record_writes = 0;
    for (site, expected) in sites.iter().zip(bounds) {
        if !paths.insert(&site.path)
            || !site.path.starts_with(&format!("{record_loop}/body/"))
        {
            return Err(reject());
        }
        let mut observed = SiteBounds::unobserved();
        match (site.kind, site.extent, site.index) {
            (AccessKind::Read, Extent::Input, Index::Operand(slot)) => {
                if !operands.insert(slot) {
                    return Err(reject());
                }
                for layout in lengths.iter().filter(|case| case.exact_layout_length) {
                    let offsets = (geometry.header..layout.length).step_by(geometry.width as usize);
                    for offset in offsets {
                        let index = offset.checked_add(slot).ok_or_else(reject)?;
                        observed.observe(index, layout.length)?;
                    }
                }
            }
            (AccessKind::Read, Extent::Array(256), Index::OperandByte) => {
                byte_reads += 1;
                // The value comes from an unsigned byte in the same input, widened to USize.
                for byte in u8::MIN..=u8::MAX {
                    observed.observe(u64::from(byte), 256)?;
                }
            }
            (AccessKind::Write, Extent::Array(256), Index::Record) => {
                record_writes += 1;
                for layout in lengths.iter().filter(|case| case.exact_layout_length) {
                    for record in 0..layout.count {
                        observed.observe(record, 256)?;
                    }
                }
            }
            _ => return Err(reject()),
        }
        if &observed != expected {
            return Err(reject());
        }
    }
    if operands != BTreeSet::from([1, 2, 3, 4]) || byte_reads != 7 || record_writes != 2 {
        return Err(reject());
    }
    Ok(())
}

/// Bind the two remaining direct accesses to the same checked loop, state and prefix.
fn tail_query(
    accesses: &[Access],
    paths: &MemoryPathFacts,
    records: &RecordQuery,
) -> Result<TailQuery> {
    let sites: Vec<_> = accesses
        .iter()
        .filter(|site| matches!(site.index, Index::ClearCursor | Index::LastRecord))
        .collect();
    let [clearing_write, final_read] = sites.as_slice() else {
        return Err(validation("missing validator clearing or final access"));
    };
    Ok(TailQuery {
        prefix_query_hash: records.prefix_query_hash.clone(),
        record_query_hash: hash(&(RECORD_SCHEMA, records))?,
        state_fact_hash: records.state_fact_hash.clone(),
        clearing_loop: paths.clearing_loop.clone(),
        final_return: paths.final_return.clone(),
        clearing_write: (**clearing_write).clone(),
        final_read: (**final_read).clone(),
    })
}

/// Produce extrema for the active inner guard and the immutable post-layout record count.
fn issue_tail(prefix: &Query, query: &TailQuery) -> Result<TailCertificate> {
    let (clearing, final_read) = closed_tail_bounds(prefix.layout_count_upper);
    Ok(TailCertificate { query_hash: hash(&(TAIL_SCHEMA, query))?, clearing, final_read })
}

pub(super) fn closed_tail_bounds(count: u64) -> (SiteBounds, SiteBounds) {
    (
        SiteBounds {
            minimum_index: 0,
            maximum_index: count - 2,
            minimum_extent_minus_index: 256 - (count - 2),
            cases: (count * (count - 1) * (count + 1) / 6) as usize,
        },
        SiteBounds {
            minimum_index: 0,
            maximum_index: count - 1,
            minimum_extent_minus_index: 256 - (count - 1),
            cases: count as usize,
        },
    )
}

/// Check bounds whenever the two sites are reached. Include every state allowed by the
/// guards without assuming that all such states occur or that execution reaches the return.
fn replay_tail(
    prefix: &Query,
    lengths: &Certificate,
    records: &RecordQuery,
    query: &TailQuery,
    witness: &TailCertificate,
) -> Result<()> {
    replay(prefix, lengths)?;
    let reject = || validation("invalid validator clearing or final-access certificate");
    if query.prefix_query_hash != lengths.query_hash
        || query.prefix_query_hash != records.prefix_query_hash
        || query.record_query_hash != hash(&(RECORD_SCHEMA, records))?
        || query.state_fact_hash != records.state_fact_hash
        || witness.query_hash != hash(&(TAIL_SCHEMA, query))?
        || !query
            .clearing_loop
            .starts_with(&format!("{}/body/", records.record_loop))
        || !query
            .clearing_write
            .path
            .starts_with(&format!("{}/body/", query.clearing_loop))
        || !query
            .final_read
            .path
            .starts_with(&format!("{}/value/", query.final_return))
    {
        return Err(reject());
    }
    let Access {
        kind: AccessKind::Write,
        extent: Extent::Array(256),
        index: Index::ClearCursor,
        ..
    } = &query.clearing_write
    else {
        return Err(reject());
    };
    let Access {
        kind: AccessKind::Read,
        extent: Extent::Array(256),
        index: Index::LastRecord,
        ..
    } = &query.final_read
    else {
        return Err(reject());
    };

    let (clearing, final_read) = observed_tail_bounds(&lengths.survivors)?;
    if clearing != witness.clearing || final_read != witness.final_read {
        return Err(reject());
    }
    Ok(())
}

pub(super) fn observed_tail_bounds(lengths: &[Survivor]) -> Result<(SiteBounds, SiteBounds)> {
    let reject = || validation("invalid validator clearing or final-access certificate");
    let mut clearing = SiteBounds::unobserved();
    let mut final_read = SiteBounds::unobserved();
    for layout in lengths.iter().filter(|case| case.exact_layout_length) {
        // At the clearing store the typed strict guard places the cursor below the current record.
        for record in 0..layout.count {
            for cursor in 0..record {
                clearing.observe(cursor, 256)?;
            }
        }
        final_read.observe(layout.count.checked_sub(1).ok_or_else(reject)?, 256)?;
    }
    Ok((clearing, final_read))
}

/// Recover the typed strict guard and the last unit update that reaches the loop backedge.
pub(super) fn loop_progress(wire: &serde_json::Value, path: &str) -> Result<LoopProgress> {
    let reject = || validation("changed validator continuing-edge loop shape");
    let S::While {
        condition,
        body,
        measure,
    } = serde_json::from_value::<S>(wire.pointer(path).ok_or_else(reject)?.clone())?
    else {
        return Err(reject());
    };
    let E::Binding { id: bound } = measure.bound else {
        return Err(reject());
    };
    let counter = measure.counter;
    let step = body.last().ok_or_else(reject)?;
    let result = LoopProgress {
        path: path.into(),
        step_path: format!("{path}/body/{}", body.len() - 1),
        counter,
        bound,
        guard: condition,
        step: step.clone(),
    };
    if measure.direction != LoopDirection::IncrementToBound || !progress_shape(&result) {
        return Err(reject());
    }
    Ok(result)
}

fn progress_shape(step: &LoopProgress) -> bool {
    let counter = E::Binding { id: step.counter };
    let bound = E::Binding { id: step.bound };
    matches!(&step.guard, E::Compare { operator: Comparison::Less, left, right }
        if **left == counter && **right == bound)
        && matches!(&step.step, S::Assign {
            place: Place::Local { id }, value: E::CheckedArithmetic {
                operator: CheckedArithmetic::Add, left, right,
            },
        } if *id == step.counter && **left == counter && integer(right, ScalarType::Usize) == Some(1))
}

/// Include every source return and reject control edges that could skip the last update.
fn collect_progress_paths(
    node: &serde_json::Value,
    path: &str,
    loops: &mut BTreeSet<String>,
    exits: &mut Vec<String>,
) -> Result<()> {
    match node {
        serde_json::Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                collect_progress_paths(item, &format!("{path}/{index}"), loops, exits)?;
            }
        }
        serde_json::Value::Object(fields) => {
            match node["kind"].as_str() {
                Some("while") => {
                    loops.insert(path.into());
                }
                Some("return") => exits.push(path.into()),
                Some("break" | "continue" | "for" | "loop") => {
                    return Err(validation("unsupported control edge in validator progress"));
                }
                _ => {}
            }
            for (field, value) in fields {
                collect_progress_paths(value, &format!("{path}/{field}"), loops, exits)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn progress_query(
    body: &ScalarBody,
    prefix: &Query,
    records: &RecordQuery,
    tail: &TailQuery,
) -> Result<ProgressQuery> {
    if body.body_hash().map_err(validation)? != prefix.body_hash
        || hash(&(SCHEMA, prefix))? != tail.prefix_query_hash
    {
        return Err(validation(
            "validator progress must replay the checked source body and prefix",
        ));
    }
    let wire = serde_json::json!({ "body": body });
    let record = loop_progress(&wire, &records.record_loop)?;
    let clearing = loop_progress(&wire, &tail.clearing_loop)?;
    let mut loops = BTreeSet::new();
    let mut exits = Vec::new();
    collect_progress_paths(&wire, "", &mut loops, &mut exits)?;
    if loops != BTreeSet::from([record.path.clone(), clearing.path.clone()])
        || clearing.bound != record.counter
        || !exits.contains(&tail.final_return)
    {
        return Err(validation("changed validator loop or exit inventory"));
    }
    let numeric = checked_numeric_sites(body).map_err(validation)?;
    let numeric_bounds = super::numeric::check(&numeric)?;
    Ok(ProgressQuery {
        prefix_query_hash: tail.prefix_query_hash.clone(),
        record_query_hash: tail.record_query_hash.clone(),
        tail_query_hash: hash(&(TAIL_SCHEMA, tail))?,
        state_fact_hash: records.state_fact_hash.clone(),
        numeric_fact_hash: hash(&("llmlang-validator-numeric-facts/v1", &numeric, numeric_bounds))?,
        maximum_count: prefix.layout_count_upper,
        representation: ScalarType::Usize,
        record,
        clearing,
        exits,
        condition: "conditional continuing-edge progress under returning helpers and checked arithmetic premises",
    })
}

fn issue_progress(query: &ProgressQuery) -> Result<ProgressCertificate> {
    let n = query.maximum_count;
    Ok(ProgressCertificate {
        query_hash: hash(&(PROGRESS_SCHEMA, query))?,
        record_steps: (n * (n + 1) / 2) as usize,
        clearing_steps: (n * (n - 1) * (n + 1) / 6) as usize,
    })
}

fn replay_progress(
    body: &ScalarBody,
    prefix: &Query,
    lengths: &Certificate,
    records: &RecordQuery,
    tail: &TailQuery,
    query: &ProgressQuery,
    witness: &ProgressCertificate,
) -> Result<()> {
    let reject = || validation("invalid validator continuing-edge progress certificate");
    let actual = progress_query(body, prefix, records, tail)?;
    let actual_hash = hash(&(PROGRESS_SCHEMA, actual))?;
    if actual_hash != hash(&(PROGRESS_SCHEMA, query))?
        || actual_hash != witness.query_hash
        || query.prefix_query_hash != lengths.query_hash
        || query.record_query_hash != hash(&(RECORD_SCHEMA, records))?
        || query.tail_query_hash != hash(&(TAIL_SCHEMA, tail))?
        || query.state_fact_hash != records.state_fact_hash
        || query.maximum_count != 256
        || query.representation != ScalarType::Usize
        || !progress_shape(&query.record)
        || !progress_shape(&query.clearing)
        || query.record.path != records.record_loop
        || query.clearing.path != tail.clearing_loop
        || query.clearing.bound != query.record.counter
    {
        return Err(reject());
    }
    let check = |limit: u64, cursor: u64| -> Result<()> {
        let before = u128::from(limit)
            .checked_sub(u128::from(cursor))
            .ok_or_else(reject)?;
        let next = cursor.checked_add(1).ok_or_else(reject)?;
        let after = u128::from(limit)
            .checked_sub(u128::from(next))
            .ok_or_else(reject)?;
        if before.checked_sub(1) != Some(after) {
            return Err(reject());
        }
        Ok(())
    };
    let mut record_steps = 0;
    let mut clearing_steps = 0;
    for layout in lengths
        .survivors
        .iter()
        .filter(|case| case.exact_layout_length)
    {
        if !(1..=query.maximum_count).contains(&layout.count) {
            return Err(reject());
        }
        for index in 0..layout.count {
            check(layout.count, index)?;
            record_steps += 1;
            for cursor in 0..index {
                check(index, cursor)?;
                clearing_steps += 1;
            }
        }
    }
    if record_steps != witness.record_steps || clearing_steps != witness.clearing_steps {
        return Err(reject());
    }
    Ok(())
}

/// Certify the direct indexed memory bounds of the exact portable validator.
pub(crate) fn check(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<HeaderEvidence> {
    let (query, body, accesses, paths) = derive(source, signature, package)?;
    let certificate = issue(&query)?;
    let record_query = record_query(&body, &accesses, &paths, certificate.query_hash.clone())?;
    let record_certificate = issue_records(&query, &record_query)?;
    replay_records(&query, &certificate, &record_query, &record_certificate)?;
    let tail_query = tail_query(&accesses, &paths, &record_query)?;
    let tail_certificate = issue_tail(&query, &tail_query)?;
    replay_tail(
        &query,
        &certificate,
        &record_query,
        &tail_query,
        &tail_certificate,
    )?;
    let progress_query = progress_query(&body, &query, &record_query, &tail_query)?;
    let progress_certificate = issue_progress(&progress_query)?;
    replay_progress(
        &body,
        &query,
        &certificate,
        &record_query,
        &tail_query,
        &progress_query,
        &progress_certificate,
    )?;
    Ok(HeaderEvidence {
        scope: "CHECKED_VALIDATOR_DIRECT_INDEXED_BOUNDS_AND_CONDITIONAL_PROGRESS",
        query,
        certificate,
        record_query,
        record_certificate,
        tail_query,
        tail_certificate,
        progress_query,
        progress_certificate,
    })
}

/// Test the real validator prefix, proof replay and exact identity boundaries.
pub(crate) fn check_controls(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<()> {
    let evidence = check(source, signature, package)?;
    let cases = &evidence.certificate.survivors;
    assert_eq!(evidence.query.header_reads.len(), 11);
    assert_eq!(cases.len(), 1276);
    assert_eq!(
        cases.iter().filter(|case| case.exact_layout_length).count(),
        256
    );
    assert!(cases
        .iter()
        .filter(|case| case.exact_layout_length)
        .map(|case| case.length)
        .eq((9..=1284).step_by(5)));

    let mut missing = evidence.certificate.clone();
    missing.survivors.remove(0);
    assert!(replay(&evidence.query, &missing).is_err());
    let mut changed_count = evidence.certificate.clone();
    changed_count.survivors[0].count = 2;
    assert!(replay(&evidence.query, &changed_count).is_err());
    let mut changed_layout = evidence.certificate.clone();
    changed_layout.survivors[1].exact_layout_length = true;
    assert!(replay(&evidence.query, &changed_layout).is_err());

    for (original, changed) in [
        ("9_i32", "8_i32"),
        ("1284_i32", "1285_i32"),
        ("count as I32) != 1", "count as I32) == 1"),
        ("2_147_483_647", "2_147_483_648"),
        ("while index < count", "while index <= count"),
        ("input[offset + 4]", "input[offset + 5]"),
        ("kinds[first]", "kinds[count]"),
        ("mutable[index] = true", "mutable[count] = true"),
        ("kinds[index] = kind", "kinds[count] = kind"),
        ("while block_start < index", "while block_start <= index"),
        ("kinds[block_start] = 0", "kinds[index] = 0"),
        ("kinds[count - 1]", "kinds[count]"),
        ("index += 1", "index += 2"),
        ("block_start += 1", "block_start += 2"),
    ] {
        let mutated = source.replacen(original, changed, 1);
        assert_ne!(mutated, source, "missing mutation marker {original}");
        assert!(check(&mutated, signature, package).is_err());
    }
    let mut different_provider = package.clone();
    let capacity = &evidence.query.ordered_calls[0].impl_hash;
    different_provider
        .tables
        .get_mut("functions")
        .unwrap()
        .get_mut(capacity)
        .unwrap()["body_hash"] = serde_json::json!("ff".repeat(32));
    assert!(check(source, signature, &different_provider).is_err());

    let (formatted, body, accesses, paths) = derive(&format!("{source}\n"), signature, package)?;
    assert_eq!(formatted.body_hash, evidence.query.body_hash);
    assert_eq!(
        formatted.named_source_hash,
        evidence.query.named_source_hash
    );
    assert_ne!(formatted.source_hash, evidence.query.source_hash);
    assert!(replay(&formatted, &evidence.certificate).is_err());
    let formatted_prefix = issue(&formatted)?;
    let formatted_records = record_query(
        &body,
        &accesses,
        &paths,
        formatted_prefix.query_hash.clone(),
    )?;
    assert!(replay_records(
        &formatted,
        &formatted_prefix,
        &formatted_records,
        &evidence.record_certificate
    )
    .is_err());
    let formatted_tail = tail_query(&accesses, &paths, &formatted_records)?;
    assert!(replay_tail(
        &formatted,
        &formatted_prefix,
        &formatted_records,
        &formatted_tail,
        &evidence.tail_certificate,
    )
    .is_err());

    let query = &evidence.record_query;
    let records = &evidence.record_certificate;
    let replay = |query: &RecordQuery, certificate: &RecordCertificate| {
        replay_records(&evidence.query, &evidence.certificate, query, certificate)
    };
    assert_eq!(query.sites.len(), 13);
    for (site, bounds) in query.sites.iter().zip(&records.bounds) {
        let expected = match site.index {
            Index::Operand(slot) => (4 + slot, 1279 + slot, 5 - slot, 32_896),
            Index::OperandByte => (0, 255, 1, 256),
            Index::Record => (0, 255, 1, 32_896),
            _ => panic!("unexpected record-memory site {site:?}"),
        };
        assert_eq!(
            (
                bounds.minimum_index,
                bounds.maximum_index,
                bounds.minimum_extent_minus_index,
                bounds.cases
            ),
            expected
        );
    }

    let mut changed_bound = records.clone();
    changed_bound.bounds[0].maximum_index += 1;
    assert!(replay(query, &changed_bound).is_err());
    let mut dropped_site = query.clone();
    dropped_site.sites.pop();
    assert!(replay(
        &dropped_site,
        &issue_records(&evidence.query, &dropped_site)?
    )
    .is_err());
    let mut duplicated_site = query.clone();
    duplicated_site.sites[0] = duplicated_site.sites[1].clone();
    assert!(replay(
        &duplicated_site,
        &issue_records(&evidence.query, &duplicated_site)?
    )
    .is_err());
    let mut stale_state = query.clone();
    stale_state.state_fact_hash = "ff".repeat(32);
    assert!(replay(&stale_state, records).is_err());
    let mut too_short = query.clone();
    let record_store = too_short
        .sites
        .iter_mut()
        .find(|site| site.kind == AccessKind::Write)
        .unwrap();
    record_store.extent = Extent::Array(255);
    assert!(replay(&too_short, &issue_records(&evidence.query, &too_short)?).is_err());
    let tail = &evidence.tail_query;
    let tail_certificate = &evidence.tail_certificate;
    let replay = |tail: &TailQuery, certificate: &TailCertificate| {
        replay_tail(
            &evidence.query,
            &evidence.certificate,
            query,
            tail,
            certificate,
        )
    };
    let direct_paths: BTreeSet<_> = evidence
        .query
        .header_reads
        .iter()
        .chain(&query.sites)
        .chain([&tail.clearing_write, &tail.final_read])
        .map(|site| &site.path)
        .collect();
    assert_eq!(direct_paths.len(), 26);
    assert_eq!(
        tail_certificate.clearing,
        SiteBounds {
            minimum_index: 0,
            maximum_index: 254,
            minimum_extent_minus_index: 2,
            cases: 2_796_160
        }
    );
    assert_eq!(
        tail_certificate.final_read,
        SiteBounds {
            minimum_index: 0,
            maximum_index: 255,
            minimum_extent_minus_index: 1,
            cases: 256
        }
    );
    let mut stale_state = tail.clone();
    stale_state.state_fact_hash = "ff".repeat(32);
    assert!(replay(&stale_state, &issue_tail(&evidence.query, &stale_state)?).is_err());
    let mut wrong_branch = tail.clone();
    wrong_branch.clearing_write.path = tail.final_read.path.clone();
    assert!(replay(&wrong_branch, &issue_tail(&evidence.query, &wrong_branch)?).is_err());
    let mut wrong_extent = tail.clone();
    wrong_extent.final_read.extent = Extent::Array(255);
    assert!(replay(&wrong_extent, &issue_tail(&evidence.query, &wrong_extent)?).is_err());
    let mut changed_bounds = tail_certificate.clone();
    changed_bounds.clearing.maximum_index += 1;
    assert!(replay(tail, &changed_bounds).is_err());

    let progress = &evidence.progress_query;
    let progress_certificate = &evidence.progress_certificate;
    let replay = |progress: &ProgressQuery, certificate: &ProgressCertificate| {
        replay_progress(
            &body,
            &evidence.query,
            &evidence.certificate,
            query,
            tail,
            progress,
            certificate,
        )
    };
    assert_eq!(progress_certificate.record_steps, 32_896);
    assert_eq!(progress_certificate.clearing_steps, 2_796_160);
    let mut unchanged_step = progress.clone();
    unchanged_step.record.step = S::Assign {
        place: Place::Local {
            id: progress.record.counter,
        },
        value: E::Binding {
            id: progress.record.counter,
        },
    };
    assert!(replay(&unchanged_step, &issue_progress(&unchanged_step)?).is_err());
    let mut wrong_count = progress.clone();
    wrong_count.maximum_count = 255;
    assert!(replay(&wrong_count, &issue_progress(&wrong_count)?).is_err());
    let mut changed_invariant = progress.clone();
    changed_invariant.state_fact_hash = "ff".repeat(32);
    assert!(replay(&changed_invariant, &issue_progress(&changed_invariant)?).is_err());
    let mut stale_numeric = progress.clone();
    stale_numeric.numeric_fact_hash = "ff".repeat(32);
    assert!(replay(&stale_numeric, &issue_progress(&stale_numeric)?).is_err());
    let mut missing_exit = progress.clone();
    missing_exit.exits.remove(0);
    assert!(replay(&missing_exit, &issue_progress(&missing_exit)?).is_err());
    let mut skipped_steps = progress_certificate.clone();
    skipped_steps.clearing_steps -= 1;
    assert!(replay(progress, &skipped_steps).is_err());

    assert_eq!(
        evidence.certificate.query_hash,
        "eb03c6abfd05a86735903606102694f8525942717947a408fbc279b01e710a3e"
    );
    assert_eq!(
        records.query_hash,
        "f0c3c2d6c618ce4eeec42aa2ade899b9ec4bf373803f2dbe82fcaabc6331af87"
    );
    println!(
        "Exact validator prefix proof {}",
        evidence.certificate.query_hash
    );
    println!("Exact validator record-access proof {}", records.query_hash);
    println!(
        "Exact validator clearing and final-access proof {}",
        tail_certificate.query_hash
    );
    println!(
        "Exact validator conditional progress proof {}",
        progress_certificate.query_hash
    );
    Ok(())
}
