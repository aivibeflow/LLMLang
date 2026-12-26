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
    frame_validator::{
        memory::{Access, AccessKind, Extent, Index},
        vir_prefix::{
            header::{project_header, LAYOUT},
            header_bounds::{self, HeaderBoundsVc},
            project_capacity, CapacityOperand, CAPACITY_END,
        },
    },
    DirectCall, DirectCallSignature, Expression as E, ScalarBody,
    ScalarType::{Usize, I32},
    Statement as S, BOOTSTRAP_LENGTH_CONTRACT,
};
use serde_json::{json, Value};

const BODY_HASH: &str = "8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65";

struct Header {
    input: u32,
    length: u32,
    narrowed: u32,
    lower: i32,
    upper: i32,
    layout: usize,
    reads: Vec<Access>,
    bounds: HeaderBoundsVc,
}

fn i32_literal(value: i32) -> E {
    E::Integer {
        ty: I32,
        value: value.to_string(),
    }
}

fn inspect(body: &ScalarBody, sites: &[DirectCall; 5]) -> Result<Header> {
    let projected = project_header(body).map_err(validation)?;
    let bounds = header_bounds::generate(&projected).map_err(validation)?;
    let capacity = projected.capacity;
    let [minimum, maximum] = &capacity.calls;
    let ([CapacityOperand::LiteralI32 { value: lower }, _],
        [_, CapacityOperand::LiteralI32 { value: upper }]) = (&minimum.arguments, &maximum.arguments)
    else {
        return Err(validation("ordinary header capacity bounds are not I32 literals"));
    };
    if minimum.reference != sites[0]
        || maximum.reference != sites[1]
        || projected.layout.reference != sites[2]
    {
        return Err(validation("ordinary header uses different selected providers"));
    }
    let extent = capacity.extent;
    Ok(Header {
        input: extent.argument,
        length: extent.length_binding,
        narrowed: extent.narrowed_binding,
        lower: *lower,
        upper: *upper,
        layout: LAYOUT,
        reads: projected.reads.into_iter().map(|read| read.access).collect(),
        bounds,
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

    let mut early_access = body.clone();
    early_access.statements.swap(CAPACITY_END - 1, CAPACITY_END);
    assert!(project_header(&early_access).is_err());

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

    let mut checked_result = body.clone();
    let S::Let {
        initializer: E::DirectCall { signature: call_signature, .. },
        ..
    } = &mut checked_result.statements[3]
    else {
        panic!("expected first capacity call");
    };
    let DirectCallSignature::Scalar(scalar) = call_signature else {
        panic!("expected ordinary scalar call");
    };
    *call_signature = DirectCallSignature::Checked { checked_scalar: scalar.clone() };
    assert!(project_capacity(&checked_result).is_err());

    let mut wrong_pin = body.clone();
    let S::Let {
        initializer: E::DirectCall { reference, .. },
        ..
    } = &mut wrong_pin.statements[4]
    else {
        panic!("expected second capacity call");
    };
    reference.required_contract_hash = "f".repeat(64);
    assert!(project_capacity(&wrong_pin).is_err());

    let mut crosswired_guard = body.clone();
    crosswired_guard.statements.swap(5, 6);
    assert!(project_capacity(&crosswired_guard).is_err());

    let mut wrong_extent = body.clone();
    let S::Let {
        initializer: E::Compare { left, .. },
        ..
    } = &mut wrong_extent.statements[CAPACITY_END]
    else {
        panic!("expected first ordinary header read");
    };
    let E::Index { base, .. } = left.as_mut() else {
        panic!("expected direct index");
    };
    **base = E::Binding { id: 1 };
    assert!(project_header(&wrong_extent).is_err());

    let mut moved_byte = body.clone();
    let S::Let { initializer: E::Compare { left, .. }, .. } = &mut moved_byte.statements[CAPACITY_END] else {
        panic!("expected first ordinary header read");
    };
    let E::Index { index, .. } = left.as_mut() else {
        panic!("expected direct index");
    };
    **index = E::Integer { ty: Usize, value: "9".into() };
    assert!(project_header(&moved_byte).is_err());

    let mut reordered = body.clone();
    let S::If { condition: E::LogicalOr { left, right }, .. } = &mut reordered.statements[LAYOUT - 3] else {
        panic!("expected short-circuit header rejection");
    };
    std::mem::swap(left, right);
    assert!(project_header(&reordered).is_err());

    let mut wrong_layout = body.clone();
    let S::If { condition: E::Compare { left, .. }, .. } = &mut wrong_layout.statements[LAYOUT] else {
        panic!("expected layout decision boundary");
    };
    let E::DirectCall { reference, .. } = left.as_mut() else {
        panic!("expected exact layout pin");
    };
    reference.required_contract_hash = "f".repeat(64);
    assert!(project_header(&wrong_layout).is_err());

    fn layout_arguments(body: &mut ScalarBody) -> (&mut DirectCallSignature, &mut [E]) {
        let S::If {
            condition: E::Compare { left, .. },
            ..
        } = &mut body.statements[LAYOUT]
        else {
            panic!("expected layout decision");
        };
        let E::DirectCall { signature, arguments, .. } = left.as_mut() else {
            panic!("expected the ordered borrowed layout call");
        };
        (signature, arguments)
    }

    let mut wrong_role = body.clone();
    let (signature, _) = layout_arguments(&mut wrong_role);
    let DirectCallSignature::Borrowed { argument_roles, .. } = signature else {
        panic!("expected the shared layout input role");
    };
    argument_roles.swap(0, 1);
    assert!(project_header(&wrong_role).is_err());

    let mut wrong_order = body.clone();
    layout_arguments(&mut wrong_order).1.swap(0, 1);
    assert!(project_header(&wrong_order).is_err());

    let mut wrong_length = body.clone();
    let (_, arguments) = layout_arguments(&mut wrong_length);
    let E::IntegerConversion { operand, .. } = &mut arguments[1] else {
        panic!("expected a typed count conversion");
    };
    let saved = operand.clone();
    **operand = E::Binding { id: header.length };
    assert!(project_header(&wrong_length).is_err());

    let E::IntegerConversion { operand, mode, .. } =
        &mut layout_arguments(&mut wrong_length).1[1]
    else {
        panic!("expected a typed count conversion");
    };
    *operand = saved;
    *mode = llmlang_spg::canonical_ast::ConversionMode::Runtime;
    assert!(project_header(&wrong_length).is_err());

    // Retain the independent exact extent oracle even though the earlier
    // structural check now rejects this changed index.
    let mut damaged = inspect(body, sites).expect("exact ordinary header");
    damaged.reads[0].index = Index::Header(9);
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
    let minimum = u64::try_from(header.lower).map_err(validation)?;
    let checked = header_bounds::check(body, &header.bounds, minimum).map_err(validation)?;
    let expected = evidence["per_site"].as_array()
        .ok_or_else(|| validation("missing independent ordinary header bound observations"))?;
    if checked.len() != expected.len()
        || !checked.iter().zip(expected).all(|(slack, site)|
            site["minimum_extent_minus_index"].as_u64() == Some(*slack))
    {
        return Err(validation("typed ordinary header bounds differ from the independent oracle"));
    }
    header_bounds::check_mutations(body, &header.bounds, minimum).map_err(validation)?;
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
    let typed_query = hash(&(
        header_bounds::RULE,
        header_bounds::PREMISE,
        native::LINUX_X86_64,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &body_hash,
        &length.query,
        &query,
        &header.bounds,
        &checked,
    ))?;
    println!("Exact ordinary validator typed header bounds {typed_query}");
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
