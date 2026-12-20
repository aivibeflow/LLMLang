//! Conditional local successor of the ordinary validator's branch opener.

use super::{checked_ordinary, loop_open::check_open_targets, ScalarBody};
use crate::{canonical_ast::frame_validator::state::checked_ordinary_state, invalid, Result};
use serde::Serialize;

/// Source bindings for the b guard and its ordered state updates.
#[derive(Debug, Serialize)]
pub struct BranchOpen {
    pub path: String,
    pub opcode: u32,
    pub selected: u32,
    pub guards: u32,
    pub left_kind: u32,
    pub trailing: u32,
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
pub struct CheckedBranchOpen {
    pub body_hash: &'static str,
    pub arm: BranchOpen,
    pub closing_memo: String,
    pub record_write: String,
    pub outer_increment: String,
    pub count_max: u64,
    pub postcondition: &'static str,
}

/// Check the continuing successor under the exact b guard and count premise.
pub fn check(body: &ScalarBody, count_max: u64) -> Result<CheckedBranchOpen> {
    let (dispatch, _, arm) = checked_ordinary(body)?;
    let state = checked_ordinary_state(body)?;
    if state.body_hash != dispatch.body_hash || arm.path != state.paths.branch_open {
        return Err(invalid("ordinary branch-open transition has different state paths"));
    }
    // The b lower target is strict i+1, rather than the strict i+2 of w.
    // Its guard establishes end=0, so the pre-dispatch closing memo is false.
    check_open_targets(count_max, 1)?;
    Ok(CheckedBranchOpen {
        body_hash: dispatch.body_hash,
        arm,
        closing_memo: state.paths.closing_memo,
        record_write: state.paths.record_write,
        outer_increment: state.paths.outer_increment,
        count_max,
        postcondition: "index'=start'=index+1; end'=target; closer'=r; saw_exit unchanged; kinds'[index]=0; other kinds and mutable cells unchanged",
    })
}
