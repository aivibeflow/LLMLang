//! Direct record, clearing and final indexed bounds for the exact ordinary body.

use super::ordinary_prefix_bounds::CheckedPrefix;
use crate::{
    frame_validator::header_proof::{
        check_record_bounds, closed_tail_bounds, exact_layout_ends, loop_progress,
        observed_tail_bounds, record_bounds, AccessGeometry, LoopProgress, Survivor,
    },
    hash, native, validation, Result,
};
use llmlang_spg::canonical_ast::{
    frame_validator::{
        dispatch::{checked_dispatch, checked_ordinary_dispatch},
        memory::{checked_accesses, checked_ordinary_accesses, Access, AccessKind, Extent, Index},
        state::{checked_ordinary_state, checked_state},
    },
    Expression as E, ScalarBody, Statement as S,
};
use serde_json::json;

struct Locations {
    record: String,
    clearing: String,
    final_return: String,
    record_step: LoopProgress,
    clearing_step: LoopProgress,
}

fn locations(body: &ScalarBody, prefix: &CheckedPrefix) -> Result<Locations> {
    let fail = || validation("changed ordinary validator record or clearing guard");
    let [S::Return { .. }] = body.statements.get(prefix.record + 1..).ok_or_else(fail)? else {
        return Err(fail());
    };
    let record_path = format!("/body/statements/{}", prefix.record);
    let Some(S::While {
        body: records,
        measure,
        ..
    }) = body.statements.get(prefix.record)
    else {
        return Err(fail());
    };
    prefix.check_record_loop(measure)?;
    let close = records.len().checked_sub(3).ok_or_else(fail)?;
    let [S::If {
        then_branch,
        else_branch,
        ..
    }, S::Assign { .. }, S::Assign { .. }] = &records[close..]
    else {
        return Err(fail());
    };
    let [S::While { .. }, S::Assign { .. }, S::Assign { .. }] = then_branch.as_slice() else {
        return Err(fail());
    };
    if !else_branch.is_empty() || prefix.layout >= prefix.record {
        return Err(fail());
    }
    let clearing_path = format!("{record_path}/body/{close}/then_branch/0");
    let wire = json!({"body": body});
    // Reuse the strict typed '<' and final unit-update checks on the new paths.
    // The access proof uses bounds whenever the indexed sites are reached.
    let record_step = loop_progress(&wire, &record_path)?;
    let clearing_step = loop_progress(&wire, &clearing_path)?;
    if clearing_step.bound != measure.counter {
        return Err(fail());
    }
    Ok(Locations {
        record: record_path,
        clearing: clearing_path,
        final_return: format!("/body/statements/{}", prefix.record + 1),
        record_step,
        clearing_step,
    })
}

fn site_paths<'a>(
    accesses: &'a [Access],
    locations: &Locations,
) -> Result<(Vec<Access>, &'a Access, &'a Access)> {
    let fail = || validation("ordinary indexed site does not follow its typed guard");
    let mut record = Vec::new();
    let mut tail = (None, None);
    let record_prefix = format!("{}/body/", locations.record);
    let clearing_place = format!("{}/body/0/place", locations.clearing);
    let final_prefix = format!("{}/value/", locations.final_return);
    for site in accesses {
        match site.index {
            Index::Header(_) => {}
            Index::Operand(_) | Index::OperandByte | Index::Record
                if site
                    .path
                    .strip_prefix(&record_prefix)
                    .and_then(|suffix| suffix.split('/').next())
                    .and_then(|position| position.parse::<usize>().ok())
                    .is_some_and(|position| position > 8) =>
            {
                record.push(site.clone())
            }
            Index::ClearCursor
                if site.kind == AccessKind::Write
                    && site.extent == Extent::Array(256)
                    && site.path == clearing_place
                    && tail.0.is_none() =>
            {
                tail.0 = Some(site)
            }
            Index::LastRecord
                if site.kind == AccessKind::Read
                    && site.extent == Extent::Array(256)
                    && site.path.starts_with(&final_prefix)
                    && tail.1.is_none() =>
            {
                tail.1 = Some(site)
            }
            _ => return Err(fail()),
        }
    }
    let (Some(clearing), Some(final_read)) = tail else {
        return Err(fail());
    };
    Ok((record, clearing, final_read))
}

fn same_access_roles(original: &[Access], ordinary: &[Access]) -> bool {
    original.len() == ordinary.len()
        && original.iter().zip(ordinary).all(|(old, new)| {
            old.path != new.path
                && (old.kind, old.extent, old.index) == (new.kind, new.extent, new.index)
        })
}

pub(super) struct CheckedRecordQueries {
    pub(super) bounds: String,
    pub(super) state: String,
    pub(super) dispatch: String,
}

/// Recompute ordinary access bounds using the original arithmetic kernels.
pub(super) fn check_controls(
    original: &ScalarBody,
    ordinary: &ScalarBody,
    prefix: &CheckedPrefix,
) -> Result<CheckedRecordQueries> {
    let body_hash = ordinary.body_hash().map_err(validation)?;
    if prefix.body_hash != body_hash {
        return Err(validation(
            "ordinary indexed bounds require their own typed prefix",
        ));
    }
    let old_accesses = checked_accesses(original).map_err(validation)?;
    let ordinary_accesses = checked_ordinary_accesses(ordinary).map_err(validation)?;
    assert!(checked_accesses(ordinary).is_err());
    assert!(checked_ordinary_accesses(original).is_err());
    assert!(same_access_roles(&old_accesses, &ordinary_accesses));

    let paths = locations(ordinary, prefix)?;
    let (record, clearing, final_read) = site_paths(&ordinary_accesses, &paths)?;
    let geometry = AccessGeometry {
        header: prefix.header_bytes,
        width: prefix.record_bytes,
        max_count: prefix.max_count,
    };
    let survivors: Vec<_> = exact_layout_ends(geometry)
        .into_iter()
        .zip(1..=geometry.max_count)
        .map(|(length, count)| Survivor {
            length,
            count,
            exact_layout_length: true,
        })
        .collect();
    if survivors.len() as u64 != geometry.max_count {
        return Err(validation(
            "ordinary record evidence lost a checked layout extent",
        ));
    }
    let record_witness = record_bounds(geometry, &record)?;
    check_record_bounds(
        geometry,
        &survivors,
        &paths.record,
        &record,
        &record_witness,
    )?;
    let tail_witness = closed_tail_bounds(geometry.max_count);
    assert_eq!(observed_tail_bounds(&survivors)?, tail_witness);

    let mut stale = ordinary_accesses.clone();
    let site_index = stale
        .iter()
        .position(|site| site.index == Index::Operand(1))
        .expect("ordinary first record operand");
    stale[site_index].path = old_accesses[site_index].path.clone();
    assert!(site_paths(&stale, &paths).is_err());
    stale[site_index].path = format!("{}/body/4/initializer", paths.record);
    assert!(site_paths(&stale, &paths).is_err());
    let mut stale = ordinary_accesses.clone();
    let site = stale
        .iter_mut()
        .find(|site| site.index == Index::ClearCursor)
        .expect("ordinary clearing write");
    site.path = clearing.path.replace("/body/0/place", "/body/1/place");
    assert!(site_paths(&stale, &paths).is_err());
    let mut changed_guard = ordinary.clone();
    let S::While {
        body: statements, ..
    } = &mut changed_guard.statements[prefix.record]
    else {
        unreachable!();
    };
    let close = statements.len() - 3;
    let S::If { then_branch, .. } = &mut statements[close] else {
        unreachable!();
    };
    let S::While { condition, .. } = &mut then_branch[0] else {
        unreachable!();
    };
    *condition = llmlang_spg::canonical_ast::Expression::Bool { value: true };
    assert!(locations(&changed_guard, prefix).is_err());

    let query = hash(&(
        "llmlang-ordinary-validator-record-and-tail-bounds/v1",
        native::LINUX_X86_64,
        &body_hash,
        &prefix.query_hash,
        geometry,
        prefix.layout,
        &paths.record_step,
        &paths.clearing_step,
        &paths.final_return,
        record,
        clearing,
        final_read,
        record_witness,
        tail_witness,
    ))?;
    println!("Exact ordinary validator record and tail bounds {query}; 15 direct indexed sites");

    let state = serde_json::to_value(checked_ordinary_state(ordinary).map_err(validation)?)?;
    let record_write = state["paths"]["record_write"]
        .as_str()
        .ok_or_else(|| validation("missing ordinary validator state write path"))?;
    if state["body_hash"] != body_hash
        || state["paths"]["clear_loop"] != paths.clearing
        || !ordinary_accesses.iter().any(|site| {
            site.kind == AccessKind::Write
                && site.index == Index::Record
                && site.path == format!("{record_write}/place")
        })
    {
        return Err(validation(
            "ordinary validator state and access paths differ",
        ));
    }
    assert!(checked_ordinary_state(original).is_err());
    assert!(checked_state(ordinary).is_err());

    let mut changed_clear = ordinary.clone();
    let S::While { body: records, .. } = &mut changed_clear.statements[prefix.record] else {
        unreachable!();
    };
    let close = records.len() - 3;
    let S::If { then_branch, .. } = &mut records[close] else {
        unreachable!();
    };
    let S::While { body: clearing, .. } = &mut then_branch[0] else {
        unreachable!();
    };
    let S::Assign {
        value: E::Integer { value, .. },
        ..
    } = &mut clearing[0]
    else {
        unreachable!();
    };
    *value = "1".into();
    assert_ne!(changed_clear.body_hash().map_err(validation)?, body_hash);
    assert!(checked_ordinary_state(&changed_clear).is_err());

    let state_query = hash(&(
        "llmlang-ordinary-validator-block-state/v1",
        native::LINUX_X86_64,
        &prefix.query_hash,
        &query,
        state,
    ))?;
    println!("Exact ordinary validator block state {state_query}; 256 supported counts");
    let dispatch = check_dispatch_controls(original, ordinary, &state_query)?;
    Ok(CheckedRecordQueries { bounds: query, state: state_query, dispatch })
}

/// Compare the ordinary typed paths with the checked rule table.
fn check_dispatch_controls(
    original: &ScalarBody,
    ordinary: &ScalarBody,
    state_query: &str,
) -> Result<String> {
    let previous = checked_dispatch(original).map_err(validation)?;
    let current = checked_ordinary_dispatch(ordinary).map_err(validation)?;
    let fail = || validation("ordinary validator dispatch differs from the checked rule table");
    if previous.body_hash == current.body_hash
        || previous.header_rejection == current.header_rejection
        || previous.arms.len() != current.arms.len()
        || !previous.arms.iter().zip(&current.arms).all(|(old, new)| {
            old.opcodes == new.opcodes && old.path != new.path
        })
    {
        return Err(fail());
    }
    assert!(checked_dispatch(ordinary).is_err());
    assert!(checked_ordinary_dispatch(original).is_err());

    let mut changed = json!({"body": ordinary});
    let first_arm = &current.arms.first().ok_or_else(fail)?.path;
    let condition = changed.pointer_mut(&format!("{first_arm}/condition")).ok_or_else(fail)?;
    *condition = json!({"kind": "bool", "value": true});
    let changed: ScalarBody = serde_json::from_value(changed["body"].take())?;
    assert!(checked_ordinary_dispatch(&changed).is_err());

    let query = hash(&(
        "llmlang-ordinary-validator-dispatch/v1",
        native::LINUX_X86_64,
        state_query,
        &current,
    ))?;
    println!(
        "Exact ordinary validator dispatch {query}; {} ordered rule arms",
        current.arms.len()
    );
    Ok(query)
}
