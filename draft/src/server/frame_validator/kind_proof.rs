//! Conditional provenance and prior-slot checks for the exact frame validator.

use super::{resolve_providers, Result};
use crate::{callable_source::project_named_byte_body, hash, validation, Package};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{
            checked_calls,
            dispatch::checked_dispatch,
            memory::{Access, AccessKind, Extent, Index},
            path_facts::checked_memory_paths,
            state::checked_state,
            SIGNATURE,
        },
        DirectCall, Expression as E, ScalarType, Statement as S, BOOTSTRAP_LENGTH_CONTRACT,
    },
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const SCHEMA: &str = "llmlang-frame-validator-prior-kind/v1";
const EXTENT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
enum Guard {
    Left,
    Right,
    MutableFirst,
    ThirdD,
    ThirdG,
    ThirdW,
    ThirdCallArityTwo,
}

impl Guard {
    const ALL: [Self; 7] = [
        Self::Left,
        Self::Right,
        Self::MutableFirst,
        Self::ThirdD,
        Self::ThirdG,
        Self::ThirdW,
        Self::ThirdCallArityTwo,
    ];

    /// The selected result for the five arms with their own prior-table lookup.
    fn result(self) -> Option<(&'static str, u8)> {
        match self {
            Self::Left | Self::Right => None,
            Self::MutableFirst => Some(("s", 0)),
            Self::ThirdD => Some(("d", b'i')),
            Self::ThirdG => Some(("G", b'i')),
            Self::ThirdW => Some(("W", 0)),
            Self::ThirdCallArityTwo => Some(("C", b'i')),
        }
    }
}

#[derive(Clone, Serialize)]
struct Lookup {
    guard: Guard,
    site: Access,
    array: u32,
    index_binding: u32,
    output: Option<u8>,
}

#[derive(Clone, Serialize)]
struct Query {
    source_hash: String,
    named_source_hash: String,
    body_hash: String,
    language_version: String,
    registry: String,
    signature: &'static str,
    contract: &'static str,
    target_scope: (&'static str, &'static str),
    ordered_calls: [DirectCall; 5],
    providers: Vec<Value>,
    state_hash: String,
    dispatch_hash: String,
    count_limit: usize,
    record_loop: String,
    kinds_initialization: String,
    mutable_initialization: String,
    clear_kind: Access,
    record_kind: Access,
    record_mutable: Access,
    lookups: Vec<Lookup>,
    premises: [&'static str; 3],
}

#[derive(Clone, Serialize)]
struct Certificate {
    query_hash: String,
    admissible_lookup_indices: usize,
    rejected_lookup_indices: usize,
    pointwise_transitions: usize,
}

fn binding_at(wire: &Value, site: &str, field: &str) -> Result<u32> {
    let value = wire.pointer(site).and_then(|node| node.get(field));
    match value {
        Some(binding) if binding["kind"] == "binding" => binding["id"]
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| validation("missing prior-kind binding identity")),
        _ => Err(validation("prior-kind access needs a local binding")),
    }
}

fn derive(source: &str, signature: &FunctionSignature, package: &Package) -> Result<Query> {
    let reject = || validation("changed exact prior-kind source or table access");
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != SIGNATURE {
        return Err(reject());
    }
    let syntax: syn::Block = syn::parse_str(source).map_err(validation)?;
    let body = project_named_byte_body(package, signature.clone(), &syntax)?;
    let ordered_calls = checked_calls(&body).map_err(validation)?;
    let named = NamedFunctionText::render_frame_validator_candidate(&syntax).map_err(validation)?;
    let canonical: syn::Block = syn::parse_str(&named).map_err(validation)?;
    if project_named_byte_body(package, signature.clone(), &canonical)? != body {
        return Err(reject());
    }
    let calls = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, &ordered_calls)?;
    let providers = calls.iter().map(|call| {
        let row = &package.tables["functions"][&call.callee_impl_hash];
        json!({"impl_hash": call.callee_impl_hash, "body_hash": row["body_hash"],
               "signature_hash": row["function_signature_hash"], "contract_hash": call.required_contract_hash})
    }).collect();
    let state = checked_state(&body).map_err(validation)?;
    let dispatch = checked_dispatch(&body).map_err(validation)?;
    let (accesses, paths) = checked_memory_paths(&body).map_err(validation)?;
    let outer = paths
        .record_loop
        .rsplit('/')
        .next()
        .and_then(|n| n.parse::<usize>().ok())
        .ok_or_else(reject)?;
    let [.., S::Let { id: kinds, .. }, S::Let { id: mutable, .. }, _, _, _, _, _] =
        &body.statements[..outer]
    else {
        return Err(reject());
    };
    let kinds_initialization = format!("/body/statements/{}", outer - 7);
    let mutable_initialization = format!("/body/statements/{}", outer - 6);
    let wire = json!({"body": body});
    let array_write = |index, array| -> Result<Access> {
        let matching = accesses
            .iter()
            .filter(|site| site.kind == AccessKind::Write && site.index == index)
            .filter(|site| binding_at(&wire, &site.path, "base").is_ok_and(|id| id == array))
            .collect::<Vec<_>>();
        let [site] = matching.as_slice() else {
            return Err(reject());
        };
        if site.extent != Extent::Array(EXTENT as u64) {
            return Err(reject());
        }
        Ok((**site).clone())
    };
    let clear_kind = array_write(Index::ClearCursor, *kinds)?;
    let record_kind = array_write(Index::Record, *kinds)?;
    let record_mutable = array_write(Index::Record, *mutable)?;

    let mut lookups = Vec::new();
    for guard in Guard::ALL {
        let (prefix, array, output) = match guard.result() {
            None => {
                // checked_dispatch checks both complete, typed guarded choices and their zero fallbacks.
                let position = if guard == Guard::Left { 11 } else { 13 };
                (
                    format!("{}/body/{position}/then_branch/", paths.record_loop),
                    *kinds,
                    None,
                )
            }
            Some((tag, expected)) => {
                let arm = dispatch
                    .arms
                    .iter()
                    .find(|arm| arm.opcodes == tag)
                    .ok_or_else(reject)?;
                let S::If { then_branch, .. } = serde_json::from_value::<S>(
                    wire.pointer(&arm.path).ok_or_else(reject)?.clone(),
                )?
                else {
                    return Err(reject());
                };
                let [.., S::Assign {
                    value:
                        E::Integer {
                            ty: ScalarType::U8,
                            value,
                        },
                    ..
                }, _] = then_branch.as_slice()
                else {
                    return Err(reject());
                };
                if value.parse::<u8>().ok() != Some(expected) {
                    return Err(reject());
                }
                let array = if guard == Guard::MutableFirst {
                    *mutable
                } else {
                    *kinds
                };
                (format!("{}/", arm.path), array, Some(expected))
            }
        };
        let matching: Vec<_> = accesses
            .iter()
            .filter(|site| site.path.starts_with(&prefix) && site.index == Index::OperandByte)
            .collect();
        let [site] = matching.as_slice() else {
            return Err(reject());
        };
        if site.kind != AccessKind::Read
            || site.extent != Extent::Array(EXTENT as u64)
            || binding_at(&wire, &site.path, "base")? != array
        {
            return Err(reject());
        }
        lookups.push(Lookup {
            guard,
            site: (**site).clone(),
            array,
            index_binding: binding_at(&wire, &site.path, "index")?,
            output,
        });
    }
    if lookups
        .iter()
        .map(|site| &site.site.path)
        .collect::<BTreeSet<_>>()
        .len()
        != 7
        || lookups[0].index_binding != lookups[2].index_binding
        || lookups[3..]
            .iter()
            .any(|site| site.index_binding != lookups[3].index_binding)
    {
        return Err(reject());
    }
    Ok(Query {
        source_hash: hash(&("llmlang-validator-source/v1", source))?,
        named_source_hash: hash(&("llmlang-validator-named/v1", named))?,
        body_hash: body.body_hash().map_err(validation)?,
        language_version: package.manifest.language_version.clone(),
        registry: package.manifest.language_component_registry_digest.clone(),
        signature: SIGNATURE,
        contract: BOOTSTRAP_LENGTH_CONTRACT,
        target_scope: ("", ""),
        ordered_calls,
        providers,
        state_hash: hash(&("llmlang-validator-state-fact/v1", state))?,
        dispatch_hash: hash(&("llmlang-validator-typed-dispatch/v1", dispatch))?,
        count_limit: EXTENT,
        record_loop: paths.record_loop,
        kinds_initialization,
        mutable_initialization,
        clear_kind,
        record_kind,
        record_mutable,
        lookups,
        premises: [
            "the checked length, capacity and layout path yields 1 <= count <= 256",
            "continuing records use the checked block-state path and checked arithmetic",
            "guard evaluation is short-circuiting and helpers return with their checked shared-input semantics",
        ],
    })
}

fn issue(query: &Query) -> Result<Certificate> {
    let slots = query.count_limit;
    let admitted = slots * (slots - 1) / 2;
    Ok(Certificate {
        query_hash: hash(&(SCHEMA, query))?,
        admissible_lookup_indices: admitted,
        rejected_lookup_indices: slots * slots - admitted,
        pointwise_transitions: slots * (slots * (slots + 1) / 2 + slots),
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Origin {
    Unvisited,
    PriorWrite,
    Cleared,
    CurrentWrite,
}

/// Replay source-order assignments against slot provenance for every conservative interval.
fn transition_cases() -> Result<usize> {
    use Origin::*;
    let mut cases = 0;
    for record in 0..EXTENT {
        // A prior cell may itself already have been cleared. The two arrays model each
        // possible origin pointwise, so untouched cells must preserve either value.
        let before = [PriorWrite, Cleared].map(|kind| {
            let mut table = [Unvisited; EXTENT];
            table[..record].fill(kind);
            table
        });
        for clear_start in std::iter::once(None).chain((0..=record).map(Some)) {
            let after = before.map(|mut table| {
                if let Some(start) = clear_start {
                    table[start..record].fill(Cleared);
                }
                table[record] = CurrentWrite;
                table
            });
            for slot in 0..EXTENT {
                let expected = |previous| {
                    if slot > record {
                        Unvisited
                    } else if slot == record {
                        CurrentWrite
                    } else if clear_start.is_some_and(|start| start <= slot) {
                        Cleared
                    } else {
                        previous
                    }
                };
                if after[0][slot] != expected(PriorWrite) || after[1][slot] != expected(Cleared) {
                    return Err(validation("validator clear/store violates slot provenance"));
                }
                cases += 1;
            }
        }
    }
    Ok(cases)
}

/// Recount all byte indices for every current record. For the mutable read, even a
/// hypothetical nonzero prior value must be masked to zero if the index is not prior.
fn lookup_cases(guard: Guard) -> (usize, usize) {
    let mut admitted = 0;
    let mut rejected = 0;
    for record in 0..EXTENT {
        for index in 0..EXTENT {
            let prior_cell = (0..record).contains(&index);
            let can_read = match guard {
                Guard::MutableFirst => prior_cell.then_some(1_u8).unwrap_or(0) != 0,
                Guard::Left
                | Guard::Right
                | Guard::ThirdD
                | Guard::ThirdG
                | Guard::ThirdW
                | Guard::ThirdCallArityTwo => index < record,
            };
            if can_read {
                admitted += 1;
            } else {
                rejected += 1;
            }
        }
    }
    (admitted, rejected)
}

fn replay(expected: &Query, candidate: &Query, witness: &Certificate) -> Result<()> {
    let reject = || validation("invalid validator prior-kind certificate");
    let exact = hash(&(SCHEMA, expected))?;
    if exact != hash(&(SCHEMA, candidate))?
        || exact != witness.query_hash
        || candidate.count_limit != EXTENT
        || !candidate
            .lookups
            .iter()
            .map(|site| site.guard)
            .eq(Guard::ALL)
    {
        return Err(reject());
    }
    for lookup in &candidate.lookups {
        let (admitted, rejected) = lookup_cases(lookup.guard);
        if (admitted, rejected)
            != (
                witness.admissible_lookup_indices,
                witness.rejected_lookup_indices,
            )
            || lookup.output != lookup.guard.result().map(|(_, output)| output)
        {
            return Err(reject());
        }
    }
    if transition_cases()? != witness.pointwise_transitions {
        return Err(reject());
    }
    Ok(())
}

/// Exercise the exact projected source and reject re-keyed dependency and guard changes.
pub(crate) fn check_controls(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<()> {
    let query = derive(source, signature, package)?;
    let certificate = issue(&query)?;
    replay(&query, &query, &certificate)?;
    assert_eq!(certificate.admissible_lookup_indices, 32_640);
    assert_eq!(certificate.rejected_lookup_indices, 32_896);
    assert_eq!(certificate.pointwise_transitions, 8_486_912);

    for (previous, replacement) in [
        (
            "if first < index { kinds[first] }",
            "if first <= index { kinds[first] }",
        ),
        (
            "left != 0 && left == right && mutable[first]",
            "left == right && mutable[first]",
        ),
        (
            "third < index && kinds[third] == b'u'",
            "third <= index && kinds[third] == b'u'",
        ),
        ("kinds[block_start] = 0", "kinds[block_start] = b'i'"),
        ("kinds[index] = kind", "kinds[index] = 0"),
    ] {
        let changed = source.replacen(previous, replacement, 1);
        assert_ne!(source, changed, "missing control source {previous}");
        assert!(derive(&changed, signature, package).is_err());
    }
    let mut missing_lookup = query.clone();
    missing_lookup.lookups.pop();
    assert!(replay(&query, &missing_lookup, &issue(&missing_lookup)?).is_err());
    let mut changed_output = query.clone();
    changed_output.lookups[3].output = Some(b'b');
    assert!(replay(&query, &changed_output, &issue(&changed_output)?).is_err());
    let mut stale_state = query.clone();
    stale_state.state_hash = "ff".repeat(32);
    assert!(replay(&query, &stale_state, &issue(&stale_state)?).is_err());
    let mut stale_provider = query.clone();
    stale_provider.providers[0]["body_hash"] = json!("ff".repeat(32));
    assert!(replay(&query, &stale_provider, &issue(&stale_provider)?).is_err());
    let mut bad_witness = certificate.clone();
    bad_witness.admissible_lookup_indices += 1;
    assert!(replay(&query, &query, &bad_witness).is_err());
    let formatted = derive(&format!("{source}\n"), signature, package)?;
    assert_eq!(query.body_hash, formatted.body_hash);
    assert_eq!(query.named_source_hash, formatted.named_source_hash);
    assert!(replay(&formatted, &query, &certificate).is_err());
    println!(
        "Exact validator prior-kind proof {}",
        certificate.query_hash
    );
    Ok(())
}
