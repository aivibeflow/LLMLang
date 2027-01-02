//! Conditional local successor of the exact validator's loop-open dispatch arm.

use super::{checked_ordinary, ScalarBody};
use crate::{canonical_ast::frame_validator::state::checked_ordinary_state, invalid, Result};
use serde::Serialize;

/// Binding identities used by the loop-open guard and its exact ordered writes.
#[derive(Debug, Serialize)]
pub struct LoopOpen {
    pub path: String,
    pub opcode: u32,
    pub selected: u32,
    pub loops: u32,
    pub unary: u32,
    pub target: u32,
    pub index: u32,
    pub count: u32,
    pub start: u32,
    pub end: u32,
    pub closer: u32,
    pub saw_exit: u32,
    pub chosen: u32,
    pub kinds: u32,
    pub mutable: u32,
}

#[derive(Debug, Serialize)]
pub struct CheckedLoopOpen {
    pub body_hash: &'static str,
    pub arm: LoopOpen,
    pub closing_memo: String,
    pub record_write: String,
    pub outer_increment: String,
    pub count_max: u64,
    pub postcondition: &'static str,
}

/// Replay the exact typed arm, closing decision and outer step. The result
/// applies when the arm is entered with opcode 'w', the checked pre-state,
/// the selected count bound, and a true dispatch guard.
pub fn check(body: &ScalarBody, count_max: u64) -> Result<CheckedLoopOpen> {
    let reject = || invalid("ordinary loop-open transition has different premises");
    let (dispatch, arm, _) = checked_ordinary(body)?;
    let state = checked_ordinary_state(body)?;
    if state.body_hash != dispatch.body_hash || arm.path != state.paths.loop_open {
        return Err(reject());
    }

    check_open_targets(count_max, 2)?;
    // The memo was computed before dispatch using end=0 and i+1>0,
    // so the closing branch is skipped on this continuing edge.
    Ok(CheckedLoopOpen {
        body_hash: dispatch.body_hash,
        arm,
        closing_memo: state.paths.closing_memo,
        record_write: state.paths.record_write,
        outer_increment: state.paths.outer_increment,
        count_max,
        postcondition: "index'=start'=index+1; end'=target; closer'=e; saw_exit'=false; kinds'[index]=0; other kinds and mutable cells unchanged",
    })
}

/// Check both extrema of every feasible target interval after a strict opener guard.
pub(super) fn check_open_targets(count_max: u64, minimum_after_next: u64) -> Result<()> {
    let reject = || invalid("ordinary opener has a different count premise or target bound");
    if count_max != 256 {
        return Err(reject());
    }
    // Check the endpoints when the arm guard allows a target below count.
    // of every resulting nonempty target interval. The postcondition
    // is monotone in target and the checked increment is at most 256.
    for count in 1..=count_max {
        for index in 0..count {
            let next = index.checked_add(1).ok_or_else(reject)?;
            let target_min = next.checked_add(minimum_after_next).ok_or_else(reject)?;
            let target_max = count - 1;
            if target_min <= target_max
                && [target_min, target_max].into_iter().any(|target| {
                    !(index < next && next < target && target < count && index < count_max)
                })
            {
                return Err(reject());
            }
        }
    }
    Ok(())
}
