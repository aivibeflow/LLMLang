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
        dispatch::{branch_open, checked_dispatch, checked_ordinary_dispatch, loop_open},
        memory::{checked_accesses, checked_ordinary_accesses, Access, AccessKind, Extent, Index},
        state::{checked_ordinary_state, checked_state, project_loop_state, LoopState},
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
    structure: LoopState,
}

fn locations(body: &ScalarBody, prefix: &CheckedPrefix) -> Result<Locations> {
    let fail = || validation("changed ordinary validator record or clearing guard");
    let [S::Return { .. }] = body.statements.get(prefix.record + 1..).ok_or_else(fail)? else {
        return Err(fail());
    };
    let structure = project_loop_state(body).map_err(validation)?;
    let record_path = format!("/body/statements/{}", prefix.record);
    let Some(S::While { measure, .. }) = body.statements.get(prefix.record) else {
        return Err(fail());
    };
    prefix.check_record_loop(measure)?;
    if structure.record.statement != record_path || prefix.layout >= prefix.record {
        return Err(fail());
    }
    let clearing_path = structure.clearing.statement.clone();
    let wire = json!({"body": body});
    // Reuse the strict typed '<' and final unit-update checks on the new paths.
    // The access proof uses bounds whenever the indexed sites are reached.
    let record_step = loop_progress(&wire, &record_path)?;
    let clearing_step = loop_progress(&wire, &clearing_path)?;
    if clearing_step.bound != structure.clearing.bound
        || record_step.bound != structure.record.bound
    {
        return Err(fail());
    }
    Ok(Locations {
        record: record_path,
        clearing: clearing_path,
        final_return: format!("/body/statements/{}", prefix.record + 1),
        record_step,
        clearing_step,
        structure,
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
    bounds: String,
    state: String,
    dispatch: String,
    body_hash: String,
    prefix_query: String,
    structure: LoopState,
}

impl CheckedRecordQueries {
    pub(super) fn bounds(&self) -> &str {
        &self.bounds
    }

    pub(super) fn state(&self) -> &str {
        &self.state
    }

    pub(super) fn dispatch(&self) -> &str {
        &self.dispatch
    }

    pub(super) fn loop_subject(
        &self,
        body: &ScalarBody,
        prefix: &CheckedPrefix,
    ) -> Result<&LoopState> {
        if prefix.query_hash != self.prefix_query
            || body.body_hash().map_err(validation)? != self.body_hash
            || project_loop_state(body).map_err(validation)? != self.structure
        {
            return Err(validation(
                "ordinary loop state has different checked evidence inputs",
            ));
        }
        Ok(&self.structure)
    }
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

    let mut wrong_array = ordinary.clone();
    let first = prefix.record - 7;
    let S::Let {
        initializer: E::ArrayLiteral { elements, .. },
        ..
    } = &mut wrong_array.statements[first + 1]
    else {
        unreachable!("exact mutable-flag array");
    };
    elements[255] = E::Bool { value: true };
    assert!(project_loop_state(&wrong_array).is_err());

    let mut wrong_step = ordinary.clone();
    let S::While { body: records, .. } = &mut wrong_step.statements[prefix.record] else {
        unreachable!("exact record loop");
    };
    let S::Assign {
        value: E::CheckedArithmetic { right, .. },
        ..
    } = records.last_mut().unwrap()
    else {
        unreachable!("exact record continuing update");
    };
    let E::Integer { value, .. } = right.as_mut() else {
        unreachable!("literal unit update");
    };
    *value = "2".into();
    assert!(project_loop_state(&wrong_step).is_err());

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
        || paths.structure.clearing_write != clearing.path
        || paths.structure.record_write != format!("{record_write}/place")
        || state["paths"]["outer_increment"] != paths.structure.record.step
        || state["paths"]["initialization"].get(0) != Some(&json!(paths.structure.arrays[0].declaration))
        || state["paths"]["initialization"].get(1) != Some(&json!(paths.structure.arrays[1].declaration))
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
    let opened = loop_open::check(ordinary, prefix.max_count).map_err(validation)?;
    if opened.body_hash != body_hash
        || format!("{}/place", opened.record_write) != paths.structure.record_write
        || opened.outer_increment != paths.structure.record.step
    {
        return Err(validation("ordinary loop-open successor differs from checked state paths"));
    }
    check_loop_open_controls(ordinary, &opened)?;
    let opening_query = hash(&(
        "llmlang-ordinary-validator-loop-open-transition/v1",
        native::LINUX_X86_64,
        &prefix.query_hash,
        &state_query,
        &opened,
    ))?;
    println!("Exact ordinary validator loop-open transition {opening_query}");
    let branch = branch_open::check(ordinary, prefix.max_count).map_err(validation)?;
    if branch.body_hash != body_hash
        || format!("{}/place", branch.record_write) != paths.structure.record_write
        || branch.outer_increment != paths.structure.record.step
    {
        return Err(validation("ordinary branch-open successor differs from checked state paths"));
    }
    check_branch_open_controls(ordinary, &branch)?;
    let branch_query = hash(&(
        "llmlang-ordinary-validator-branch-open-transition/v1",
        native::LINUX_X86_64,
        &prefix.query_hash,
        &state_query,
        &branch,
    ))?;
    println!("Exact ordinary validator branch-open transition {branch_query}");
    let dispatch = check_dispatch_controls(original, ordinary, &state_query)?;
    Ok(CheckedRecordQueries {
        bounds: query,
        state: state_query,
        dispatch,
        body_hash,
        prefix_query: prefix.query_hash.clone(),
        structure: paths.structure,
    })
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

fn check_loop_open_controls(body: &ScalarBody, checked: &loop_open::CheckedLoopOpen) -> Result<()> {
    use crate::scalar_source::canonical_ast_tests::run;
    use std::collections::BTreeMap;

    let wire = json!({"body": body});
    let arm = &checked.arm;
    let (source, suffix) = opening_statements(
        &wire, &arm.path, &checked.closing_memo, &checked.record_write, &checked.outer_increment,
    )?;
    for (index, target, count, selected, loops, unary, end, accepted) in [
        (0, 3, 4, false, true, true, 0, true),
        (252, 255, 256, false, true, true, 0, true),
        (0, 2, 4, false, true, true, 0, false),
        (0, 4, 4, false, true, true, 0, false),
        (0, 3, 4, true, true, true, 0, false),
        (0, 3, 4, false, false, true, 0, false),
        (0, 3, 4, false, true, false, 0, false),
        (0, 3, 4, false, true, true, 3, false),
    ] {
        let before = BTreeMap::from([
            (arm.opcode, json!(b'w')),
            (arm.selected, json!(selected)),
            (arm.loops, json!(loops)),
            (arm.unary, json!(unary)),
            (arm.index, json!(index)),
            (arm.target, json!(target)),
            (arm.count, json!(count)),
            (arm.start, json!(0)),
            (arm.end, json!(end)),
            (arm.closer, json!(0)),
            (arm.saw_exit, json!(true)),
            (arm.chosen, json!(17)),
        ]);
        let mut expected = before.clone();
        if accepted {
            expected.extend([
                (arm.start, json!(index + 1)),
                (arm.end, json!(target)),
                (arm.closer, json!(b'e')),
                (arm.saw_exit, json!(false)),
                (arm.chosen, json!(0)),
                (arm.selected, json!(true)),
            ]);
        }
        let (result, observed) = run(std::slice::from_ref(&source), before.clone());
        assert!(result.is_none());
        assert_eq!(observed, expected);
        if accepted {
            let mut cells = vec![json!(b'i'); 256];
            let mut start = before;
            start.insert(arm.kinds, json!(cells));
            let mutable = json!((0..256).map(|id| id % 2 == 0).collect::<Vec<_>>());
            start.insert(arm.mutable, mutable.clone());
            let (result, observed) = run(&suffix, start);
            assert!(result.is_none());
            assert_eq!(observed[&arm.index], json!(index + 1));
            assert_eq!(observed[&arm.start], json!(index + 1));
            assert_eq!(observed[&arm.end], json!(target));
            assert_eq!(observed[&arm.closer], json!(b'e'));
            assert_eq!(observed[&arm.saw_exit], json!(false));
            cells[index as usize] = json!(0);
            assert_eq!(observed[&arm.kinds], json!(cells));
            assert_eq!(observed[&arm.mutable], mutable);
        }
    }
    assert!(loop_open::check(body, 257).is_err());
    let mut changed = wire;
    *changed.pointer_mut(&format!("{}/then_branch/3/value", arm.path))
        .ok_or_else(|| validation("missing loop-open mutation site"))? =
        json!({"kind": "bool", "value": true});
    let changed: ScalarBody = serde_json::from_value(changed["body"].take())?;
    assert!(loop_open::check(&changed, checked.count_max).is_err());
    Ok(())
}


fn opening_statements(
    wire: &serde_json::Value,
    path: &str,
    closing_memo: &str,
    record_write: &str,
    outer_increment: &str,
) -> Result<(S, [S; 6])> {
    let statement = |path: &str| -> Result<S> {
        let node = wire.pointer(path).ok_or_else(|| validation("missing loop-open statement"))?;
        Ok(serde_json::from_value(node.clone())?)
    };
    let source = statement(path)?;
    let (record, store) = record_write.rsplit_once('/')
        .ok_or_else(|| validation("missing loop-open store position"))?;
    let store = store.parse::<usize>().map_err(validation)?;
    let closing = store.checked_sub(2)
        .ok_or_else(|| validation("missing closing steps before loop-open store"))?;
    let suffix = [
        statement(closing_memo)?,
        source.clone(),
        statement(&format!("{record}/{closing}"))?,
        statement(&format!("{record}/{}", closing + 1))?,
        statement(record_write)?,
        statement(outer_increment)?,
    ];
    Ok((source, suffix))
}

fn check_branch_open_controls(body: &ScalarBody, checked: &branch_open::CheckedBranchOpen) -> Result<()> {
    use crate::scalar_source::canonical_ast_tests::run;
    use std::collections::BTreeMap;

    let wire = json!({"body": body});
    let arm = &checked.arm;
    let (source, suffix) = opening_statements(
        &wire, &arm.path, &checked.closing_memo, &checked.record_write, &checked.outer_increment,
    )?;
    for (index, target, count, selected, guards, left, trailing, end, saw_exit, accepted) in [
        (1, 3, 4, false, true, b'b', true, 0, false, true),
        (253, 255, 256, false, true, b'b', true, 0, true, true),
        (1, 2, 4, false, true, b'b', true, 0, false, false),
        (1, 4, 4, false, true, b'b', true, 0, false, false),
        (1, 3, 4, true, true, b'b', true, 0, true, false),
        (1, 3, 4, false, false, b'b', true, 0, true, false),
        (1, 3, 4, false, true, b'i', true, 0, true, false),
        (1, 3, 4, false, true, b'b', false, 0, false, false),
        (1, 3, 4, false, true, b'b', true, 3, true, false),
    ] {
        let before = BTreeMap::from([
            (arm.opcode, json!(b'b')),
            (arm.selected, json!(selected)),
            (arm.guards, json!(guards)),
            (arm.left_kind, json!(left)),
            (arm.trailing, json!(trailing)),
            (arm.index, json!(index)),
            (arm.target, json!(target)),
            (arm.count, json!(count)),
            (arm.start, json!(0)),
            (arm.end, json!(end)),
            (arm.closer, json!(0)),
            (arm.saw_exit, json!(saw_exit)),
            (arm.chosen, json!(17)),
        ]);
        let mut expected = before.clone();
        if accepted {
            expected.extend([
                (arm.start, json!(index + 1)),
                (arm.end, json!(target)),
                (arm.closer, json!(b'r')),
                (arm.chosen, json!(0)),
                (arm.selected, json!(true)),
            ]);
        }
        let (result, observed) = run(std::slice::from_ref(&source), before.clone());
        assert!(result.is_none());
        assert_eq!(observed, expected);
        if accepted {
            let mut cells = vec![json!(b'i'); 256];
            cells[0] = json!(b'b');
            let mut start = before;
            start.insert(arm.kinds, json!(cells));
            let mutable = json!((0..256).map(|id| id % 2 == 0).collect::<Vec<_>>());
            start.insert(arm.mutable, mutable.clone());
            let (result, observed) = run(&suffix, start);
            assert!(result.is_none());
            assert_eq!(observed[&arm.index], json!(index + 1));
            assert_eq!(observed[&arm.start], json!(index + 1));
            assert_eq!(observed[&arm.end], json!(target));
            assert_eq!(observed[&arm.closer], json!(b'r'));
            assert_eq!(observed[&arm.saw_exit], json!(saw_exit));
            cells[index as usize] = json!(0);
            assert_eq!(observed[&arm.kinds], json!(cells));
            assert_eq!(observed[&arm.mutable], mutable);
        }
    }
    assert!(branch_open::check(body, 257).is_err());
    let mut changed = wire;
    *changed.pointer_mut(&format!("{}/then_branch/2/value", arm.path))
        .ok_or_else(|| validation("missing branch-open closer write"))? =
        json!({"kind": "integer", "ty": "u8", "value": "101"});
    let changed: ScalarBody = serde_json::from_value(changed["body"].take())?;
    assert!(branch_open::check(&changed, checked.count_max).is_err());
    Ok(())
}
