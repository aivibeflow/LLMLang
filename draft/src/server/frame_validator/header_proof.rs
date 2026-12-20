//! Executable proof for the exact validator prefix through the layout decision.

use super::{resolve_providers, Result};
use crate::{callable_source::project_named_byte_body, hash, unified_source, validation, Package};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{
            checked_calls,
            layout_facts::checked_layout,
            memory::{Access, AccessKind, Extent, Index},
            path_facts::checked_memory_paths,
            reader_facts::checked_reader,
            scalar_facts::{checked_capacity, checked_stride},
            SIGNATURE,
        },
        CheckedArithmetic, Comparison, DirectCall, Expression as E, ScalarBody, ScalarType,
        Statement as S, BOOTSTRAP_LENGTH_CONTRACT,
    },
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use serde::Serialize;
use syn::Block;

const SCHEMA: &str = "llmlang-frame-validator-header-prefix/v1";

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
struct Survivor {
    length: u64,
    count: u64,
    exact_layout_length: bool,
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
fn derive(source: &str, signature: &FunctionSignature, package: &Package) -> Result<Query> {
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
        .into_iter()
        .filter(|access| matches!(access.index, Index::Header(_)))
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
    Ok(Query {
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
        length_guard_path: paths.length_guard,
        capacity_rejection_path: paths.capacity_rejection,
        layout_rejection_path: paths.layout_rejection,
        header_reads,
        length_guard_upper,
        capacity_lower,
        capacity_upper,
        count_header_bytes: header,
        count_divisor: width,
        layout_count_upper: u64::try_from(stride.index_max).map_err(validation)? + 1,
    })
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
    let exact_ends = (0..query.layout_count_upper)
        .scan(query.count_header_bytes, |end, _| {
            *end = end.checked_add(query.count_divisor)?;
            Some(*end)
        })
        .collect::<Vec<_>>();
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

/// Certify this prefix using the exact portable validator, with no full-body or native claim.
pub(crate) fn check(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<HeaderEvidence> {
    let query = derive(source, signature, package)?;
    let certificate = issue(&query)?;
    replay(&query, &certificate)?;
    Ok(HeaderEvidence {
        scope: "CHECKED_VALIDATOR_HEADER_PREFIX",
        query,
        certificate,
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

    let formatted = derive(&format!("{source}\n"), signature, package)?;
    assert_eq!(formatted.body_hash, evidence.query.body_hash);
    assert_eq!(
        formatted.named_source_hash,
        evidence.query.named_source_hash
    );
    assert_ne!(formatted.source_hash, evidence.query.source_hash);
    assert!(replay(&formatted, &evidence.certificate).is_err());
    println!(
        "Exact validator prefix proof {}",
        evidence.certificate.query_hash
    );
    Ok(())
}
