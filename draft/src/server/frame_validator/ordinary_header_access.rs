//! Exact pre-layout header accesses on the ordinary validator's returning prefix.

use crate::{
    frame_validator::{checked_provider_facts, resolve_providers},
    hash, native,
    sequence_proof::{solve, validator_length::CheckedLength},
    validation,
    z3_solver::Solver,
    Package, Result,
};
use llmlang_spg::canonical_ast::{
    frame_validator::memory::{Access, AccessKind, Extent, Index},
    BodyType, Comparison, ConversionMode, DirectCall, DirectCallSignature, Expression as E,
    ScalarBody, ScalarCallSignature,
    ScalarType::{self, Usize, I32},
    Statement as S, BOOTSTRAP_LENGTH_CONTRACT,
};
use serde_json::{json, Value};

const BODY_HASH: &str = "8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65";
const CAPACITY_END: usize = 7;

struct Header {
    input: u32,
    length: u32,
    narrowed: u32,
    lower: i32,
    upper: i32,
    layout: usize,
    reads: Vec<Access>,
}

fn binding(id: u32) -> E {
    E::Binding { id }
}

fn i32_literal(value: i32) -> E {
    E::Integer {
        ty: I32,
        value: value.to_string(),
    }
}

fn reject_condition(statement: &S) -> Option<&E> {
    match statement {
        S::If {
            condition,
            then_branch,
            else_branch,
        } if then_branch.as_slice()
            == [S::Return {
                value: E::Bool { value: false },
            }]
            && else_branch.is_empty() =>
        {
            Some(condition)
        }
        _ => None,
    }
}

fn capacity(statement: &S, pin: &DirectCall, size: u32, lower_bound: bool) -> Option<(u32, i32)> {
    let S::Let {
        id,
        ty: BodyType::Scalar(I32),
        initializer:
            E::DirectCall {
                reference,
                signature: DirectCallSignature::Scalar(ScalarCallSignature { parameters, result }),
                arguments,
            },
    } = statement
    else {
        return None;
    };
    let [first, second] = arguments.as_slice() else {
        return None;
    };
    let (bound, actual_size) = if lower_bound {
        (first, second)
    } else {
        (second, first)
    };
    let E::Integer { ty: I32, value } = bound else {
        return None;
    };
    if reference != pin
        || parameters != &[I32, I32]
        || *result != I32
        || *actual_size != binding(size)
    {
        return None;
    }
    Some((*id, value.parse().ok()?))
}

/// Classify only direct shared-input reads with literal offsets after both capacity guards.
fn collect_reads(
    value: &Value,
    path: &str,
    top: usize,
    input: u32,
    reads: &mut Vec<Access>,
) -> Result<()> {
    let fail = || validation("ordinary header uses an unguarded or unclassified access");
    match value {
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                collect_reads(item, &format!("{path}/{index}"), top, input, reads)?;
            }
        }
        Value::Object(fields) => {
            match value["kind"].as_str() {
                Some("index") => {
                    let E::Index { base, index } = serde_json::from_value(value.clone())? else {
                        return Err(fail());
                    };
                    let E::Integer { ty: Usize, value } = index.as_ref() else {
                        return Err(fail());
                    };
                    if top < CAPACITY_END || *base != binding(input) {
                        return Err(fail());
                    }
                    reads.push(Access {
                        path: path.into(),
                        kind: AccessKind::Read,
                        extent: Extent::Input,
                        index: Index::Header(value.parse::<u64>().map_err(validation)?),
                    });
                }
                Some("element" | "range_slice" | "assign" | "package_call" | "interface_call") => {
                    return Err(fail())
                }
                Some("direct_call") if !matches!(top, 3 | 4) => return Err(fail()),
                _ => {}
            }
            for (field, entry) in fields {
                collect_reads(entry, &format!("{path}/{field}"), top, input, reads)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn inspect(body: &ScalarBody, sites: &[DirectCall; 5]) -> Result<Header> {
    let fail = || validation("changed ordinary validator length or capacity guards");
    let [S::Let {
        id: length,
        ty: BodyType::Scalar(Usize),
        initializer: E::SliceLen { operand },
    }, length_guard, S::Let {
        id: size,
        ty: BodyType::Scalar(I32),
        initializer:
            E::IntegerConversion {
                source: Usize,
                target: I32,
                mode: ConversionMode::Proof,
                operand: from_length,
            },
    }, min_call, max_call, min_guard, max_guard, ..] = body.statements.as_slice()
    else {
        return Err(fail());
    };
    let E::Binding { id: input } = operand.as_ref() else {
        return Err(fail());
    };
    if *input != 0
        || body.parameters.first()
            != Some(
                &llmlang_spg::canonical_ast::parse_body_type_annotation("ByteSlice")
                    .map_err(validation)?,
            )
        || **from_length != binding(*length)
        || !matches!(reject_condition(length_guard),
            Some(E::Compare { operator: Comparison::Greater, left, right })
                if **left == binding(*length) && matches!(right.as_ref(),
                    E::Integer { ty: Usize, value } if value == "2147483647"))
    {
        return Err(fail());
    }
    let (minimum, lower) = capacity(min_call, &sites[0], *size, true).ok_or_else(fail)?;
    let (maximum, upper) = capacity(max_call, &sites[1], *size, false).ok_or_else(fail)?;
    for (guard, expected) in [(min_guard, minimum), (max_guard, maximum)] {
        if !matches!(reject_condition(guard), Some(E::Compare { operator: Comparison::NotEqual, left, right })
            if **left == binding(expected) && **right == i32_literal(1))
        {
            return Err(fail());
        }
    }
    let layout = body
        .statements
        .iter()
        .enumerate()
        .skip(CAPACITY_END)
        .find_map(|(path, statement)| match reject_condition(statement) {
            Some(E::Compare {
                operator: Comparison::NotEqual,
                left,
                right,
            }) if **right == i32_literal(1)
                && matches!(left.as_ref(), E::DirectCall {
                    reference, arguments, signature: DirectCallSignature::Borrowed { .. },
                } if *reference == sites[2] && arguments.first() == Some(&binding(*input))) =>
            {
                Some(path)
            }
            _ => None,
        })
        .ok_or_else(|| validation("missing ordinary layout boundary"))?;
    let mut reads = Vec::new();
    for (top, statement) in body.statements[..layout].iter().enumerate() {
        collect_reads(
            &serde_json::to_value(statement)?,
            &format!("/body/statements/{top}"),
            top,
            *input,
            &mut reads,
        )?;
    }
    Ok(Header {
        input: *input,
        length: *length,
        narrowed: *size,
        lower,
        upper,
        layout,
        reads,
    })
}

/// Evaluate the independent capacity relation using checked target-width conversions.
fn accepts_length(length: u64, lower: i32, upper: i32) -> bool {
    i32::try_from(length).is_ok_and(|length| (lower..=upper).contains(&length))
}

fn replay(header: &Header, capacity: &Value) -> Result<Value> {
    let fail = || validation("ordinary header capacity or direct-read bounds do not hold");
    if capacity["relation"] != "lower_less_or_equal_upper"
        || capacity["lower_argument"] != 0
        || capacity["upper_argument"] != 1
        || capacity["accepted_result"] != 1
        || capacity["rejected_result"] != 0
        || capacity["arithmetic_can_fail"] != false
        || (header.lower, header.upper) != (9, 1284)
    {
        return Err(fail());
    }
    // The exact provider relation restricts a normally returning survivor
    // to lower <= length <= upper after the preceding I32 conversion guard.
    let lower = u64::try_from(header.lower).map_err(validation)?;
    let upper = u64::try_from(header.upper).map_err(validation)?;
    let boundary = [
        0,
        lower - 1,
        lower,
        upper,
        upper + 1,
        i32::MAX as u64,
        i32::MAX as u64 + 1,
        u64::MAX,
    ];
    let expected = [false, false, true, true, false, false, false, false];
    if boundary.map(|length| accepts_length(length, header.lower, header.upper)) != expected {
        return Err(fail());
    }

    let mut histogram = [0; 4];
    let mut per_site = Vec::new();
    for access in &header.reads {
        let (AccessKind::Read, Extent::Input, Index::Header(offset)) =
            (access.kind, access.extent, access.index)
        else {
            return Err(fail());
        };
        let entry = histogram
            .get_mut(usize::try_from(offset).map_err(validation)?)
            .ok_or_else(fail)?;
        *entry += 1;
        let slack = lower
            .checked_sub(offset)
            .filter(|distance| *distance > 0)
            .ok_or_else(fail)?;
        let mut observed = u64::MAX;
        for length in lower..=upper {
            if !accepts_length(length, header.lower, header.upper) || offset >= length {
                return Err(fail());
            }
            observed = observed.min(length - offset);
        }
        if slack != observed {
            return Err(fail());
        }
        per_site.push(json!({"access": access, "minimum_extent_minus_index": slack}));
    }
    if histogram != [1, 1, 6, 3] {
        return Err(fail());
    }
    Ok(json!({
        "path_scope": "direct input reads after both capacity guards and before layout",
        "surviving_lengths": [lower, upper],
        "lengths_checked_per_site": upper - lower + 1,
        "boundary_controls": boundary.into_iter().zip(expected).collect::<Vec<_>>(),
        "per_site": per_site,
    }))
}

fn mutation_controls(
    body: &ScalarBody,
    sites: &[DirectCall; 5],
    header: &Header,
    capacity: &Value,
) {
    let mut reordered = body.clone();
    reordered.statements.swap(3, 4);
    assert!(inspect(&reordered, sites).is_err());

    let early_access = serde_json::to_value(&body.statements[CAPACITY_END]).unwrap();
    let mut reads = Vec::new();
    assert!(collect_reads(
        &early_access,
        "/body/statements/6",
        CAPACITY_END - 1,
        0,
        &mut reads
    )
    .is_err());
    assert!(reads.is_empty());

    let mut changed_length = body.clone();
    let S::Let {
        initializer: E::DirectCall { arguments, .. },
        ..
    } = &mut changed_length.statements[3]
    else {
        panic!("expected first ordinary capacity call");
    };
    arguments[1] = i32_literal(header.lower);
    assert!(inspect(&changed_length, sites).is_err());

    let mut changed_guard = body.clone();
    let S::If {
        condition: E::Compare { right, .. },
        ..
    } = &mut changed_guard.statements[CAPACITY_END - 1]
    else {
        panic!("expected ordinary capacity rejection");
    };
    **right = i32_literal(0);
    assert!(inspect(&changed_guard, sites).is_err());

    let mut wrong_extent = body.clone();
    let S::Let {
        initializer: E::Compare { left, .. },
        ..
    } = &mut wrong_extent.statements[CAPACITY_END]
    else {
        panic!("expected first ordinary header read");
    };
    let E::Index { index, .. } = left.as_mut() else {
        panic!("expected direct index");
    };
    **index = E::Integer {
        ty: Usize,
        value: "9".into(),
    };
    let damaged = inspect(&wrong_extent, sites).expect("still a classified literal access");
    assert!(replay(&damaged, capacity).is_err());

    let mut stale_capacity = capacity.clone();
    stale_capacity["arithmetic_can_fail"] = json!(true);
    assert!(replay(header, &stale_capacity).is_err());
}

pub(super) struct CheckedHeader<'a> {
    header: Header,
    body_hash: String,
    pub(super) query: String,
    pub(super) length: &'a CheckedLength,
}

impl CheckedHeader<'_> {
    pub(super) fn check_subject(
        &self,
        body_hash: &str,
        input: u32,
        length: u32,
        layout: usize,
    ) -> Result<()> {
        if self.body_hash != body_hash
            || self.header.input != input
            || self.header.length != length
            || self.header.layout != layout
        {
            return Err(validation(
                "ordinary record prefix uses a different header subject",
            ));
        }
        Ok(())
    }

    pub(super) fn surviving_lengths(&self) -> [i32; 2] {
        [self.header.lower, self.header.upper]
    }
}

/// Recompute the eleven paths and their independent checks for the exact ordinary identity.
pub(super) fn check_controls<'a>(
    body: &ScalarBody,
    sites: &[DirectCall; 5],
    package: &Package,
    length: &'a CheckedLength,
) -> Result<CheckedHeader<'a>> {
    let header = inspect(body, sites)?;
    let body_hash = body.body_hash().map_err(validation)?;
    if body_hash != BODY_HASH {
        return Err(validation(
            "ordinary header proof uses a different typed body",
        ));
    }
    length.check_subject(&body_hash, header.input, header.length, header.narrowed)?;
    let providers = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, sites)?;
    let provider_facts = checked_provider_facts(package, &providers)?;
    let capacity = &provider_facts["capacity"];
    let capacity_row = &package.tables["functions"][&providers[0].callee_impl_hash];
    if capacity["body_hash"] != capacity_row["body_hash"]
        || !capacity["body_hash"].is_string()
        || capacity_row["provided_contract_hash"] != BOOTSTRAP_LENGTH_CONTRACT
    {
        return Err(validation(
            "ordinary header capacity theorem has a different subject",
        ));
    }
    let evidence = replay(&header, capacity)?;
    mutation_controls(body, sites, &header, capacity);
    let query = hash(&(
        "llmlang-ordinary-validator-header-reads/v1",
        native::LINUX_X86_64,
        &body_hash,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        BOOTSTRAP_LENGTH_CONTRACT,
        sites,
        &provider_facts,
        json!({
            "length_rejection": "/body/statements/1",
            "length_conversion": "/body/statements/2",
            "capacity_calls": ["/body/statements/3", "/body/statements/4"],
            "capacity_rejections": ["/body/statements/5", "/body/statements/6"],
            "layout_boundary": format!("/body/statements/{}", header.layout),
        }),
        evidence,
    ))?;
    println!("Exact ordinary validator header access bounds {query}; 11 reads, 1276 lengths each");
    let query = compose(
        &body_hash, &header, length, &query, capacity, &sites[0], package,
    )?;
    Ok(CheckedHeader {
        header,
        body_hash,
        query,
        length,
    })
}

fn capacity_fallthrough(header: &Header, length: &CheckedLength, extent: u64) -> bool {
    let Some(narrowed) = length.classify_length(extent) else {
        return false;
    };
    // The selected source theorem compares its two signed operands and only
    // yields 1 when its lower argument is no greater than its upper one.
    let compare = |lower, upper| i32::from(lower <= upper);
    compare(header.lower, narrowed) == 1 && compare(narrowed, header.upper) == 1
}

fn composition_conditions(
    header: &Header,
    extent: &CheckedLength,
    capacity_length: &str,
    minimum_reject: &str,
) -> Result<String> {
    let mut index_claims = Vec::with_capacity(header.reads.len());
    for read in &header.reads {
        let (AccessKind::Read, Extent::Input, Index::Header(offset)) =
            (read.kind, read.extent, read.index)
        else {
            return Err(validation("unclassified ordinary header access"));
        };
        index_claims.push(format!("(<= 0 {offset}) (< {offset} len)"));
    }
    let terms = extent.extent_terms();
    let lower = header.lower;
    let upper = header.upper;
    let index_claims = index_claims.join(" ");
    Ok(format!(
        "{terms}
         (define-fun capacity ((lower Int) (upper Int)) Int (ite (< upper lower) 0 1))
         (define-fun signed_size () Int {capacity_length})
         (define-fun min_call () Int (capacity {lower} signed_size))
         (define-fun max_call () Int (capacity signed_size {upper}))
         (define-fun min_reject () Bool {minimum_reject})
         (define-fun max_reject () Bool (not (= max_call 1)))
         (assert (<= len max_usize))
         (assert (and (not returns_false) (not min_reject) (not max_reject)
               (not (and (= signed_size len) (<= {lower} len {upper}) {index_claims}))))"
    ))
}

fn compose(
    body_hash: &str,
    header: &Header,
    length: &CheckedLength,
    header_query: &str,
    capacity: &Value,
    reference: &DirectCall,
    package: &Package,
) -> Result<String> {
    let lower = u64::try_from(header.lower).map_err(validation)?;
    let upper = u64::try_from(header.upper).map_err(validation)?;
    let extents = (0..=upper + 1).chain([i32::MAX as u64, i32::MAX as u64 + 1, u64::MAX]);
    let count = extents.clone().count();
    for extent in extents {
        let admitted = capacity_fallthrough(header, length, extent);
        if admitted != (lower..=upper).contains(&extent) {
            return Err(validation(
                "composed capacity fallthrough disagrees with the independent length interval",
            ));
        }
    }

    let positive = composition_conditions(header, length, "len", "(not (= min_call 1))")?;
    let detached_source =
        composition_conditions(header, length, "(+ len 1)", "(not (= min_call 1))")?;
    let dropped_minimum = composition_conditions(header, length, "len", "false")?;
    let query = hash(&(
        "llmlang-ordinary-validator-capacity-header-composition/v1",
        native::LINUX_X86_64,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &body_hash,
        &length.query,
        header_query,
        reference,
        capacity,
        &header.reads,
        count,
        &positive,
    ))?;
    if length.solver_checked {
        let mut checks = [
            json!({
                "kind": "validator_prefix_capacity_header",
                "body_hash": body_hash,
                "prefix_query": length.query,
                "query_hash": query,
                "conditions": positive,
            }),
            json!({
                "kind": "validator_prefix_detached_capacity_length",
                "conditions": format!("{detached_source}
            (assert (= len {}))", lower - 1),
            }),
            json!({
                "kind": "validator_prefix_dropped_minimum_guard",
                "conditions": format!("{dropped_minimum}
            (assert (= len 0))"),
            }),
        ];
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
        println!("Checked ordinary capacity fallthrough and header reads {query}");
    } else {
        println!("Exact ordinary capacity/header projection {query}");
    }
    Ok(query)
}
