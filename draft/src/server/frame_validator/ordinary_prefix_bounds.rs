//! Numeric and shared-input bounds for the ordinary validator record prefix.
//! The claim starts at the returning layout check and ends at opcode narrowing.

use super::{ordinary_header_access::CheckedHeader, ordinary_layout_totality::CheckedLayout};
use crate::{
    frame_validator::{checked_provider_facts, resolve_providers},
    hash, native,
    sequence_proof::solve,
    validation,
    z3_solver::Solver,
    Package, Result,
};
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, ConversionMode, DirectCall,
    DirectCallSignature, Expression as E, LoopDirection, ScalarBody, ScalarCallSignature,
    ScalarType::{self, Usize, I32, U8},
    Statement as S, BOOTSTRAP_LENGTH_CONTRACT,
};
use serde::Serialize;
use serde_json::{json, Value};

const BODY_HASH: &str = "8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65";
const TARGET_WIDTHS: [u32; 3] = [64, 32, 8];

#[derive(Serialize)]
struct RecordBindings {
    input: u32,
    length: u32,
    count: u32,
    index: u32,
    ordinal: u32,
    signed_ordinal: u32,
    signed_stride: u32,
    offset: u32,
    selected: u32,
    opcode: u32,
}

#[derive(Serialize)]
struct Paths {
    bindings: RecordBindings,
    count: usize,
    layout: usize,
    record: usize,
    header_bytes: i64,
    record_bytes: i64,
}

impl Paths {
    fn query_locations(&self) -> Value {
        let top = |index| format!("/body/statements/{index}");
        let prefix = |index| format!("{}/body/{index}", top(self.record));
        json!({
            "length_guard": top(1),
            "count": top(self.count),
            "layout_rejection": top(self.layout),
            "record_loop": top(self.record),
            "ordinal_guard": prefix(1),
            "ordinal_conversion": prefix(2),
            "stride": prefix(3),
            "negative_stride_rejection": prefix(4),
            "offset_widening": prefix(5),
            "shared_signed_read": prefix(6),
            "negative_reader_rejection": prefix(7),
            "opcode_conversion": prefix(8),
        })
    }
}

fn binding(id: u32) -> E {
    E::Binding { id }
}

fn integer(ty: ScalarType, value: i64) -> E {
    E::Integer {
        ty,
        value: value.to_string(),
    }
}

fn conversion(source: ScalarType, target: ScalarType, id: u32) -> E {
    E::IntegerConversion {
        source,
        target,
        mode: ConversionMode::Proof,
        operand: Box::new(binding(id)),
    }
}

fn comparison(operator: Comparison, left: E, right: E) -> E {
    E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn rejects(statement: &S, expected: E) -> bool {
    matches!(statement, S::If { condition, then_branch, else_branch }
        if *condition == expected && then_branch.as_slice() == [S::Return { value: E::Bool { value: false } }]
            && else_branch.is_empty())
}

fn local(statement: &S, expected: ScalarType) -> Result<(u32, &E)> {
    match statement {
        S::Let {
            id,
            ty: BodyType::Scalar(ty),
            initializer,
        } if *ty == expected => Ok((*id, initializer)),
        _ => Err(validation("changed ordinary validator typed binding")),
    }
}

fn rejects_value(statement: &S, operator: Comparison, id: u32, ty: ScalarType, value: i64) -> bool {
    rejects(
        statement,
        comparison(operator, binding(id), integer(ty, value)),
    )
}

fn shared_call(reference: &DirectCall, shared: &BodyType, input: E, offset: E) -> Result<E> {
    Ok(E::DirectCall {
        reference: reference.clone(),
        signature: DirectCallSignature::borrowed(
            vec![shared.clone(), BodyType::Scalar(I32)],
            BodyType::Scalar(I32),
        )
        .map_err(validation)?,
        arguments: vec![input, offset],
    })
}

/// Recover the checked frame geometry and dominating bounds from the actual ordinary body.
fn inspect(body: &ScalarBody, sites: &[DirectCall; 5]) -> Result<Paths> {
    let fail = || validation("changed ordinary validator typed bounds prefix");
    let shared = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(U8)),
        role: BorrowRole::Shared,
    };
    if body.parameters != [shared.clone(), BodyType::Scalar(U8)]
        || body.result != BodyType::Scalar(ScalarType::Bool)
    {
        return Err(fail());
    }
    let [length, length_guard, ..] = body.statements.as_slice() else {
        return Err(fail());
    };
    let (length, initializer) = local(length, Usize)?;
    if *initializer
        != (E::SliceLen {
            operand: Box::new(binding(0)),
        })
        || !rejects_value(
            length_guard,
            Comparison::Greater,
            length,
            Usize,
            i64::from(i32::MAX),
        )
    {
        return Err(fail());
    }

    let (record, record_loop) = body
        .statements
        .iter()
        .enumerate()
        .find(|(_, statement)| matches!(statement, S::While { .. }))
        .ok_or_else(fail)?;
    let S::While {
        condition,
        body: record_body,
        measure,
    } = record_loop
    else {
        return Err(fail());
    };
    let E::Binding { id: count_id } = measure.bound else {
        return Err(fail());
    };
    let index = measure.counter;
    if measure.direction != LoopDirection::IncrementToBound
        || *condition != comparison(Comparison::Less, binding(index), binding(count_id))
    {
        return Err(fail());
    }
    let (count, initializer) = body.statements[..record]
        .iter()
        .enumerate()
        .find_map(|(path, statement)| match statement {
            S::Let {
                id,
                ty: BodyType::Scalar(Usize),
                initializer,
            } if *id == count_id => Some((path, initializer)),
            _ => None,
        })
        .ok_or_else(fail)?;
    let E::CheckedArithmetic {
        operator: CheckedArithmetic::Divide,
        left,
        right: width,
    } = initializer
    else {
        return Err(fail());
    };
    let E::CheckedArithmetic {
        operator: CheckedArithmetic::Subtract,
        left: count_base,
        right: header,
    } = left.as_ref()
    else {
        return Err(fail());
    };
    let read_usize = |value: &E| match value {
        E::Integer { ty: Usize, value } => value.parse::<i64>().map_err(validation),
        _ => Err(fail()),
    };
    let (header_bytes, record_bytes) = (read_usize(header)?, read_usize(width)?);
    // On this returning path the subtraction succeeded and division is by
    // positive record width. The count is no larger than the guarded length.
    let layout = count + 1;
    let layout_call = shared_call(
        &sites[2],
        &shared,
        binding(0),
        conversion(Usize, I32, count_id),
    )?;
    if **count_base != binding(length)
        || layout >= record
        || !rejects(
            &body.statements[layout],
            comparison(Comparison::NotEqual, layout_call, integer(I32, 1)),
        )
        || !body.statements[layout + 1..record]
            .iter()
            .all(|statement| matches!(statement, S::Let { .. }))
    {
        return Err(fail());
    }

    let [ordinal, ordinal_guard, signed_ordinal, stride, stride_guard, offset, selected, reader_guard, opcode, ..] =
        record_body.as_slice()
    else {
        return Err(fail());
    };
    let (ordinal, ordinal_copy) = local(ordinal, Usize)?;
    let (signed_ordinal, narrowed) = local(signed_ordinal, I32)?;
    let (stride, stride_call) = local(stride, I32)?;
    let (offset, widened) = local(offset, Usize)?;
    let (selected, reader) = local(selected, I32)?;
    let (opcode_id, opcode) = local(opcode, U8)?;
    let stride_expected = E::DirectCall {
        reference: sites[3].clone(),
        signature: DirectCallSignature::Scalar(ScalarCallSignature {
            parameters: vec![I32],
            result: I32,
        }),
        arguments: vec![binding(signed_ordinal)],
    };
    if *ordinal_copy != binding(index)
        || !rejects_value(
            ordinal_guard,
            Comparison::Greater,
            ordinal,
            Usize,
            i64::from(i32::MAX),
        )
        || *narrowed != conversion(Usize, I32, ordinal)
        || *stride_call != stride_expected
        || !rejects_value(stride_guard, Comparison::Less, stride, I32, 0)
        || *widened != conversion(I32, Usize, stride)
        || *reader != shared_call(&sites[4], &shared, binding(0), binding(stride))?
        || !rejects_value(reader_guard, Comparison::Less, selected, I32, 0)
        || *opcode != conversion(I32, U8, selected)
    {
        return Err(fail());
    }
    Ok(Paths {
        bindings: RecordBindings {
            input: 0,
            length,
            count: count_id,
            index,
            ordinal,
            signed_ordinal,
            signed_stride: stride,
            offset,
            selected,
            opcode: opcode_id,
        },
        count,
        layout,
        record,
        header_bytes,
        record_bytes,
    })
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Bounds {
    count: [i64; 2],
    ordinal: [i64; 2],
    input_length: [i64; 2],
    signed_reader_offset: [i64; 2],
    remaining_input_minimum: i64,
    reader_byte: [i64; 2],
}

/// Use affine endpoints to derive the offset interval and its minimum distance to the end.
fn derive(paths: &Paths, facts: &Value, widths: [u32; 3]) -> Result<Bounds> {
    let fail =
        || validation("ordinary validator bounds changed a provider or representation premise");
    let [usize_bits, signed_bits, byte_bits] = widths;
    if widths != TARGET_WIDTHS {
        return Err(fail());
    }
    let [layout, stride, reader] = ["layout", "stride", "read"].map(|field| &facts[field]);
    let number = |value: &Value| value.as_i64().ok_or_else(fail);
    let [minimum, maximum] = [number(&layout["count_min"])?, number(&layout["count_max"])?];
    let [base, step] = [paths.header_bytes, paths.record_bytes];
    if !(1..=256).contains(&minimum)
        || !(minimum..=256).contains(&maximum)
        || base < 0
        || step <= 0
        || facts["layout_premises_supported"] != true
        || layout["success_implies_exact_length"] != true
        || layout["header_bytes"] != base
        || layout["record_bytes"] != step
        || stride["base"] != base
        || stride["stride"] != step
        || stride["index_min"] != 0
        || stride["index_max"] != maximum - 1
        || stride["arithmetic_can_fail"] != false
        || reader["input_writes"] != 0
        || reader["valid_input_reads"] != 1
        || reader["minimum_valid_result"] != 0
        || reader["maximum_valid_result"] != 255
        || reader["invalid_result"] != -1
    {
        return Err(fail());
    }
    let affine = |ordinal: i64| {
        ordinal
            .checked_mul(step)
            .and_then(|part| part.checked_add(base))
            .ok_or_else(fail)
    };
    let unsigned_max = |bits| (1_i128 << bits) - 1;
    let signed_max = (1_i128 << (signed_bits - 1)) - 1;
    let offset_max = affine(maximum - 1)?;
    let length_max = affine(maximum)?;
    let length_min = affine(minimum)?;
    let byte_max = number(&reader["maximum_valid_result"])?;
    if i128::from(maximum - 1) > signed_max
        || i128::from(offset_max) > signed_max
        || i128::from(length_max) > unsigned_max(usize_bits)
        || i128::from(byte_max) > unsigned_max(byte_bits)
        || layout["input_length_min"] != length_min
        || layout["input_length_max"] != length_max
        || stride["result_min"] != base
        || stride["result_max"] != offset_max
        || number(&reader["minimum_converted_index"])? != 0
        || number(&reader["maximum_converted_index"])? < offset_max
    {
        return Err(fail());
    }
    // For every reached record, length minus offset is step*(count-index).
    // The strict typed loop guard makes this at least one positive step.
    Ok(Bounds {
        count: [minimum, maximum],
        ordinal: [0, maximum - 1],
        input_length: [length_min, length_max],
        signed_reader_offset: [base, offset_max],
        remaining_input_minimum: step,
        reader_byte: [0, byte_max],
    })
}

/// Independently enumerate ordinal/length geometry with running sums and real conversions.
fn check_oracle(paths: &Paths, bounds: &Bounds) -> Result<u64> {
    let fail = || validation("independent ordinary validator range oracle disagrees");
    let [min_count, max_count] = bounds.count;
    let step = usize::try_from(paths.record_bytes).map_err(validation)?;
    let base = paths.header_bytes;
    let (mut max_ordinal, mut max_offset, mut length, mut min_length, mut min_remaining, mut pairs) =
        (0, 0, base, None, i64::MAX, 0);
    for count in 1..=max_count {
        length = length.checked_add(paths.record_bytes).ok_or_else(fail)?;
        if count < min_count {
            continue;
        }
        min_length.get_or_insert(length);
        for (ordinal, offset) in (base..length).step_by(step).enumerate() {
            let signed_ordinal = i32::try_from(ordinal).map_err(validation)?;
            let signed_offset = i32::try_from(offset).map_err(validation)?;
            if i64::from(signed_ordinal) >= count
                || u64::try_from(signed_offset).ok() != u64::try_from(offset).ok()
            {
                return Err(fail());
            }
            max_ordinal = max_ordinal.max(i64::from(signed_ordinal));
            max_offset = max_offset.max(offset);
            min_remaining = min_remaining.min(length.checked_sub(offset).ok_or_else(fail)?);
            pairs += 1;
        }
    }
    for byte in u8::MIN..=u8::MAX {
        if u8::try_from(i32::from(byte)).ok() != Some(byte) {
            return Err(fail());
        }
    }
    let observed = Bounds {
        count: bounds.count,
        ordinal: [0, max_ordinal],
        input_length: [min_length.ok_or_else(fail)?, length],
        signed_reader_offset: [base, max_offset],
        remaining_input_minimum: min_remaining,
        reader_byte: [i64::from(u8::MIN), i64::from(u8::MAX)],
    };
    if observed != *bounds {
        return Err(fail());
    }
    Ok(pairs)
}

fn mutation_controls(
    package: &Package,
    body: &ScalarBody,
    paths: &Paths,
    sites: &[DirectCall; 5],
    facts: &Value,
) {
    for (position, change_role) in [(1, false), (2, false), (6, false), (6, true)] {
        let mut changed = body.clone();
        let S::While { body, .. } = &mut changed.statements[paths.record] else {
            unreachable!()
        };
        match &mut body[position] {
            S::If {
                condition: E::Compare { right, .. },
                ..
            } if position == 1 => {
                **right = integer(Usize, i64::from(i32::MAX) + 1);
            }
            S::Let {
                initializer: E::IntegerConversion { target, .. },
                ..
            } if position == 2 => {
                *target = U8;
            }
            S::Let {
                initializer:
                    E::DirectCall {
                        reference,
                        signature,
                        ..
                    },
                ..
            } if position == 6 => {
                if change_role {
                    let DirectCallSignature::Borrowed { argument_roles, .. } = signature else {
                        unreachable!()
                    };
                    argument_roles[0] = llmlang_spg::canonical_ast::ArgumentRole::Exclusive;
                } else {
                    *reference = sites[2].clone();
                }
            }
            _ => panic!("expected ordinary validator mutation site"),
        }
        assert!(inspect(&changed, sites).is_err());
    }
    let mut wrong_length = body.clone();
    let S::If {
        condition: E::Compare { left, .. },
        ..
    } = &mut wrong_length.statements[paths.layout]
    else {
        panic!("expected exact layout rejection");
    };
    let E::DirectCall { arguments, .. } = left.as_mut() else {
        panic!("expected exact layout call");
    };
    arguments[1] = conversion(Usize, I32, paths.bindings.length);
    assert!(inspect(&wrong_length, sites).is_err());

    let mut reordered = body.clone();
    let S::While { body, .. } = &mut reordered.statements[paths.record] else {
        unreachable!();
    };
    body.swap(4, 6);
    assert!(inspect(&reordered, sites).is_err());

    let mut wrong_site = sites.clone();
    wrong_site.swap(3, 4);
    assert!(resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, &wrong_site).is_err());
    let mut wrong_reader = facts.clone();
    wrong_reader["read"]["input_writes"] = json!(1);
    assert!(derive(paths, &wrong_reader, TARGET_WIDTHS).is_err());
    let mut wrong_stride = facts.clone();
    wrong_stride["stride"]["stride"] = json!(paths.record_bytes + 1);
    assert!(derive(paths, &wrong_stride, TARGET_WIDTHS).is_err());
    assert!(derive(paths, facts, [32, 32, 8]).is_err());
}

pub(super) struct CheckedPrefix {
    pub(super) query_hash: String,
    pub(super) body_hash: String,
    pub(super) layout: usize,
    pub(super) record: usize,
    pub(super) header_bytes: u64,
    pub(super) record_bytes: u64,
    pub(super) max_count: u64,
    bindings: RecordBindings,
}

impl CheckedPrefix {
    pub(super) fn check_record_loop(
        &self,
        measure: &llmlang_spg::canonical_ast::LoopMeasure,
    ) -> Result<()> {
        if measure.counter != self.bindings.index || measure.bound != binding(self.bindings.count) {
            return Err(validation(
                "ordinary record loop does not consume the checked prefix bindings",
            ));
        }
        Ok(())
    }
}

/// Bind the exact typed prefix, borrowed provider and checked arithmetic evidence.
pub(super) fn check_controls(
    body: &ScalarBody,
    sites: &[DirectCall; 5],
    package: &Package,
    header: &CheckedHeader<'_>,
    layout: &CheckedLayout,
) -> Result<CheckedPrefix> {
    let paths = inspect(body, sites)?;
    let body_hash = body.body_hash().map_err(validation)?;
    if body_hash != BODY_HASH {
        return Err(validation(
            "ordinary validator bounds use a different typed body",
        ));
    }
    let providers = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, sites)?;
    let facts = checked_provider_facts(package, &providers)?;
    header.check_subject(
        &body_hash,
        paths.bindings.input,
        paths.bindings.length,
        paths.layout,
    )?;
    layout.check_subject(&providers, &facts)?;
    let bounds = derive(&paths, &facts, TARGET_WIDTHS)?;
    let pairs = check_oracle(&paths, &bounds)?;
    assert_eq!(pairs, 32_896);
    mutation_controls(package, body, &paths, sites, &facts);
    let max_count = u64::try_from(bounds.count[1]).map_err(validation)?;
    let evidence = hash(&(
        "llmlang-ordinary-validator-signed-prefix-bounds/v1",
        native::LINUX_X86_64,
        TARGET_WIDTHS,
        &body_hash,
        paths.query_locations(),
        [
            "successful exact layout on the same input and count",
            "returning exact typed providers",
        ],
        sites,
        facts,
        &bounds,
        pairs,
    ))?;
    println!("Exact ordinary validator signed-prefix bounds {evidence}; {pairs} ordinal pairs, 256 reader bytes");
    let query_hash = compose_record_cut(
        package, &body_hash, header, layout, &paths, &bounds, sites, &evidence,
    )?;
    Ok(CheckedPrefix {
        query_hash,
        body_hash,
        layout: paths.layout,
        record: paths.record,
        header_bytes: u64::try_from(paths.header_bytes).map_err(validation)?,
        record_bytes: u64::try_from(paths.record_bytes).map_err(validation)?,
        max_count,
        bindings: paths.bindings,
    })
}

#[derive(Clone, Copy)]
enum CutControl {
    Exact,
    WrongLength,
    WrongReaderOffset,
    OmittedLayoutGuard,
}

fn cut_conditions(
    header: &CheckedHeader<'_>,
    paths: &Paths,
    bounds: &Bounds,
    control: CutControl,
) -> String {
    let terms = header.length.extent_terms();
    let [header_lower, header_upper] = header.surviving_lengths();
    let [count_lower, count_upper] = bounds.count;
    let [offset_lower, offset_upper] = bounds.signed_reader_offset;
    let [byte_lower, byte_upper] = bounds.reader_byte;
    let input = paths.bindings.input;
    let base = paths.header_bytes;
    let step = paths.record_bytes;
    let layout_extent = match control {
        CutControl::WrongLength => "(- len 1)",
        _ => "len",
    };
    let read_offset = match control {
        CutControl::WrongReaderOffset => "ordinal",
        _ => "stride_result",
    };
    let layout_return = match control {
        CutControl::OmittedLayoutGuard => "true",
        _ => "(= layout_result 1)",
    };
    // These fixture pins are independent of the generated success predicate.
    // They force small countermodels without allocating enormous sequences.
    let control_inputs = match control {
        CutControl::Exact => "",
        CutControl::WrongLength | CutControl::OmittedLayoutGuard => "(assert (= len 10))",
        CutControl::WrongReaderOffset => "(assert (and (= len 9) (= ordinal 0)))",
    };
    format!(
        "{terms}
         (declare-const ordinal Int)
         (define-fun count () Int (div (- len {base}) {step}))
         (define-fun layout_extent () Int {layout_extent})
         (define-fun layout_result () Int
            (ite (and (<= {count_lower} count {count_upper}) (= layout_extent (+ {base} (* {step} count)))) 1 0))
         (define-fun stride_result () Int (ite (<= 0 ordinal {}) (+ {base} (* {step} ordinal)) (- 1)))
         (define-fun read_offset () Int {read_offset})
         (define-fun readable () Bool (<= 0 read_offset (- len 1)))
         (define-fun source_byte () Int (seq.nth input_{input} read_offset))
         (define-fun selected () Int (ite readable source_byte (- 1)))
         (assert (<= {header_lower} len {header_upper}))
         (assert (not returns_false))
         (assert {layout_return})
         (assert (and (<= 0 ordinal) (< ordinal count)))
         (assert (=> readable (<= {byte_lower} source_byte {byte_upper})))
         {control_inputs}
         (assert (not (and
             (<= {count_lower} count {count_upper})
             (= len (+ {base} (* {step} count)))
             (<= 0 ordinal {})
             (<= {offset_lower} stride_result {offset_upper})
             (= read_offset stride_result)
             (<= {} (- len read_offset))
             readable
             (= selected (seq.nth input_{input} stride_result))
             (<= {byte_lower} selected {byte_upper}))))",
        bounds.ordinal[1],
        bounds.ordinal[1],
        bounds.remaining_input_minimum,
    )
}

fn compose_record_cut(
    package: &Package,
    body_hash: &str,
    header: &CheckedHeader<'_>,
    layout: &CheckedLayout,
    paths: &Paths,
    bounds: &Bounds,
    sites: &[DirectCall; 5],
    prefix_query: &str,
) -> Result<String> {
    let [length_min, length_max] = bounds.input_length;
    let [header_min, header_max] = header.surviving_lengths();
    if length_min != i64::from(header_min) || length_max != i64::from(header_max) {
        return Err(validation(
            "ordinary layout and capacity disagree about the same input extent",
        ));
    }
    let conditions = cut_conditions(header, paths, bounds, CutControl::Exact);
    let evidence = hash(&(
        "llmlang-ordinary-validator-capacity-layout-record-cut/v1",
        native::LINUX_X86_64,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        body_hash,
        &header.length.query,
        &header.query,
        &layout.query,
        prefix_query,
        &paths.bindings,
        paths.query_locations(),
        sites,
        bounds,
        &conditions,
    ))?;
    if header.length.solver_checked {
        let mut checks = vec![json!({
            "kind": "validator_record_cut",
            "body_hash": body_hash,
            "header_query": header.query,
            "layout_query": layout.query,
            "query_hash": evidence,
            "conditions": conditions,
        })];
        for (kind, control) in [
            ("validator_layout_wrong_extent", CutControl::WrongLength),
            (
                "validator_reader_wrong_offset",
                CutControl::WrongReaderOffset,
            ),
            (
                "validator_record_layout_guard_omission",
                CutControl::OmittedLayoutGuard,
            ),
        ] {
            checks.push(
                json!({"kind": kind, "conditions": cut_conditions(header, paths, bounds, control)}),
            );
        }
        let mut solver = Solver::spawn()?;
        let directory = tempfile::tempdir()?;
        solve(
            &mut checks,
            &mut solver,
            directory.path(),
            &serde_json::to_value(&package.manifest)?,
            None,
        )?;
        assert_eq!(checks[0]["status"], "VERIFIED");
        assert_eq!(checks[0]["solver_check"], true);
        for control in &checks[1..] {
            assert_eq!(control["status"], "UNKNOWN");
            assert_eq!(
                control["reason"],
                "a verification condition has a countermodel"
            );
        }
        println!("Checked ordinary layout and signed record cut {evidence}");
    } else {
        println!("Exact ordinary layout and signed record cut projection {evidence}");
    }
    Ok(evidence)
}
