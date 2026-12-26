//! Composition of already checked F_DUPFD_CLOEXEC, seek and consuming close.
//! No integer result can enter the affine tracker through this module.
use super::{AcquisitionOutcome, AdmittedAcquisition, Checker, Error, Resource};
use crate::{hash, native_resource::stdio_shape::NativeAcquisition, validation, Result};
use llmlang_spg::structure::ReceiverMode;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const FD: AdmittedAcquisition = AdmittedAcquisition {
    kind: "LinuxFileDescriptor",
};

/// Replay the success of one admitted invocation up to its flag query.
/// The fresh symbol denotes an acquisition even if a closed number is reused.
fn acquire(
    state: &mut Checker<'static>,
    name: &'static str,
) -> std::result::Result<Resource, Error> {
    state.acquire(&FD, AcquisitionOutcome::Acquired(name))?;
    let token = state.use_binding(name)?;
    state.enter_scope();
    state.borrow(name, "flags", ReceiverMode::Shared)?;
    if state.use_binding("flags")? != token
        || state.consume(name, FD.kind) != Err(Error::ConflictingLoan)
        || state.move_out(name) != Err(Error::ConflictingLoan)
    {
        return Err(Error::ConflictingLoan);
    }
    state.exit_scope()?;
    Ok(token)
}

/// Require identity, not just the resource kind, at every consuming edge.
fn release(
    state: &mut Checker<'static>,
    name: &str,
    expected: Resource,
) -> std::result::Result<(), Error> {
    if state.use_binding(name)? != expected {
        return Err(Error::Unavailable);
    }
    state.consume(name, FD.kind)?;
    if state.consume(name, FD.kind) != Err(Error::Unavailable)
        || state.use_binding(name) != Err(Error::Unavailable)
    {
        return Err(Error::Unavailable);
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Exit {
    DupError,
    FlagsError,
    Incompatible,
    Drop,
    Close,
}

/// Keep one earlier success live as a frame witness throughout a second call.
/// This is a composition rule for the selected providers, not a claim about
/// the control flow of a particular application.
fn path(exit: Exit, seek: bool) -> std::result::Result<Value, Error> {
    let mut state = Checker::default();
    state.enter_scope();
    let peer = acquire(&mut state, "peer")?;
    let mut returned = false;
    let mut second = None;
    let disposition = if matches!(exit, Exit::DupError) {
        state.acquire(&FD, AcquisitionOutcome::Empty)?;
        if state.use_binding("stream") != Err(Error::UnknownBinding) {
            return Err(Error::Unavailable);
        }
        "empty"
    } else {
        let token = acquire(&mut state, "stream")?;
        if token == peer {
            return Err(Error::DuplicateBinding);
        }
        second = Some(token.acquisition);
        if matches!(exit, Exit::FlagsError | Exit::Incompatible) {
            release(&mut state, "stream", token)?;
            "cleanup"
        } else {
            state.move_to("stream", "caller")?;
            if state.use_binding("stream") != Err(Error::Unavailable)
                || state.use_binding("caller")? != token
            {
                return Err(Error::Unavailable);
            }
            returned = true;
            if seek {
                state.enter_scope();
                state.borrow("caller", "seek", ReceiverMode::Exclusive)?;
                if state.use_binding("seek")? != token
                    || state.consume("caller", FD.kind) != Err(Error::ConflictingLoan)
                    || state.borrow("caller", "alias", ReceiverMode::Shared)
                        != Err(Error::ConflictingLoan)
                {
                    return Err(Error::ConflictingLoan);
                }
                state.exit_scope()?;
            }
            if matches!(exit, Exit::Close) {
                state.move_to("caller", "close_argument")?;
                if state.use_binding("caller") != Err(Error::Unavailable) {
                    return Err(Error::Unavailable);
                }
                release(&mut state, "close_argument", token)?;
                "explicit_close"
            } else {
                release(&mut state, "caller", token)?;
                "cleanup"
            }
        }
    };
    // The peer owner survives both failure and consumption of the second.
    if state.use_binding("peer")? != peer {
        return Err(Error::Unavailable);
    }
    release(&mut state, "peer", peer)?;
    state.exit_scope()?;
    Ok(
        json!({"peer_acquisition":peer.acquisition,"second_acquisition":second,
        "transferred":returned,"exclusive_seek":returned&&seek,
        "second_disposition":disposition,"second_close_attempts":usize::from(second.is_some()),
        "peer_owner_preserved_until_cleanup":true}),
    )
}

/// Called only after assembly checks of each provider and its exact call graph.
pub(crate) fn compose(
    id: &str,
    plan: &NativeAcquisition,
    closes: &BTreeMap<String, Value>,
    seeks: &BTreeMap<String, Value>,
) -> Result<Value> {
    let source = &plan.source;
    let record = &source["record_impl_hash"];
    let cleanup = &plan.cleanup_evidence;
    let standard = source["duplicate_operands"][0]
        .as_u64()
        .ok_or_else(|| validation("missing standard descriptor"))?;
    if standard > 2
        || source["duplicate_operands"] != json!([standard, 1030, 3])
        || cleanup["selection"]["impl_hash"] != plan.cleanup
    {
        return Err(validation("wrong descriptor transfer acquisition"));
    }
    let mut consumers = BTreeMap::new();
    let mut borrowers = BTreeMap::new();
    for (caller, proof) in closes {
        let q = &proof["query"];
        if q["file"]["record"] != *record {
            continue;
        }
        if proof["status"] != "CHECKED_CONDITIONAL"
            || q["cleanup_query"] != cleanup["query_hash"]
            || q["close"] != cleanup["close"]
            || q["raw"] != serde_json::to_value(&plan.raw)?
            || q["file"]["layout"] != cleanup["selection"]["layout_hash"]
            || q["close_catalog"] != plan.descriptor_catalog
        {
            return Err(validation(
                "owned close differs from the selected acquisition cleanup",
            ));
        }
        consumers.insert(caller, &proof["query_hash"]);
    }
    for (caller, proof) in seeks {
        let q = &proof["query"];
        if q["file"]["record_impl_hash"] != *record {
            continue;
        }
        if proof["status"] != "CHECKED_CONDITIONAL"
            || q["file"]["cleanup_query_hash"] != cleanup["query_hash"]
            || q["file"]["layout_hash"] != cleanup["selection"]["layout_hash"]
            || q["returning_paths"]["primitive"] != serde_json::to_value(&plan.raw)?
            || q["returning_paths"]["descriptor_frame"]["local_ownership_transfers"] != 0
        {
            return Err(validation(
                "seek differs from the selected descriptor frame",
            ));
        }
        borrowers.insert(caller, &proof["query_hash"]);
    }
    let replay = |exit, seek| {
        path(exit, seek).map_err(|e| validation(format!("descriptor transfer: {e:?}")))
    };
    let mut paths = json!({"duplicate_errno":replay(Exit::DupError,false)?,
        "flags_errno":replay(Exit::FlagsError,false)?,"incompatible_access":replay(Exit::Incompatible,false)?,
        "returned_then_drop":replay(Exit::Drop,false)?});
    if !consumers.is_empty() {
        paths["returned_then_close"] = replay(Exit::Close, false)?;
        if !borrowers.is_empty() {
            paths["seek_then_close"] = replay(Exit::Close, true)?;
        }
    }
    let query = json!({"scope":"two_normal_standard_stream_acquisitions_first_success",
        "caller_premises":["stable_standard_binding","no_interfering_descriptor_operations"],
        "implementation":id,"source":source,"ownership_query":plan.ownership_query_hash,
        "fcntl":plan.call,"primitive":plan.raw,"catalog":plan.descriptor_catalog,
        "cleanup":cleanup,"owned_close_queries":consumers,"seek_queries":borrowers,
        "local_frame":{"standard_slot_consumed":false,"unrelated_owner_writes":0,
            "description":"same_as_standard","position":"shared_if_seekable",
            "close_consumes_on":["success","errno"],"retry":false},"paths":paths});
    Ok(
        json!({"status":"CHECKED_CONDITIONAL","query_hash":hash(&("llmlang-stdio-descriptor-transfer/v1",&query))?,"query":query}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reuse_cannot_revive_a_stale_acquisition_or_discharge_its_successor() {
        let mut state = Checker::default();
        state.enter_scope();
        let old = acquire(&mut state, "first").unwrap();
        release(&mut state, "first", old).unwrap();
        let current = acquire(&mut state, "second").unwrap();
        assert_ne!(old, current);
        assert_eq!(release(&mut state, "second", old), Err(Error::Unavailable));
        assert_eq!(release(&mut state, "first", old), Err(Error::Unavailable));
        assert!(matches!(
            state.exit_scope(),
            Err(Error::OutstandingOwners(_))
        ));
        release(&mut state, "second", current).unwrap();
        state.exit_scope().unwrap();
    }
    #[test]
    fn conflicting_borrow_cannot_move_or_consume_a_peer() {
        let mut state = Checker::default();
        state.enter_scope();
        let token = acquire(&mut state, "owner").unwrap();
        state.enter_scope();
        state.borrow("owner", "read", ReceiverMode::Shared).unwrap();
        assert_eq!(state.move_to("owner", "moved"), Err(Error::ConflictingLoan));
        assert_eq!(
            release(&mut state, "read", token),
            Err(Error::LoanIsNotOwner)
        );
        assert_eq!(
            release(&mut state, "owner", token),
            Err(Error::ConflictingLoan)
        );
        state.exit_scope().unwrap();
        release(&mut state, "owner", token).unwrap();
        state.exit_scope().unwrap();
    }
}
