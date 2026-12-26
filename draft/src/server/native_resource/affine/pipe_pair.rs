//! Conditional 0006 caller check. The two abstract inputs model a proposed
//! success postcondition, never a conversion from numeric descriptor words.
//! There is no production acquisition operation in this module.
use super::{AcquisitionOutcome, AdmittedAcquisition, Checker, Error, Resource};
use llmlang_spg::structure::ReceiverMode;
use serde_json::{json, Value};

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

const ENDS: [&str; 2] = ["reader", "writer"];
const HYPOTHETICAL: AdmittedAcquisition = AdmittedAcquisition {
    kind: "conditional-pipe-end",
};

fn settle(state: &mut Checker<'static>, name: &str, token: Resource) -> Result<(), Error> {
    if state.use_binding(name)? != token {
        return Err(Error::Unavailable);
    }
    // Linux consumes on either ordinary close result. No retry on EINTR.
    state.consume(name, HYPOTHETICAL.kind)
}

fn pair() -> Result<(Checker<'static>, [Resource; 2]), Error> {
    let mut state = Checker::default();
    state.enter_scope();
    for name in ENDS {
        state.acquire(&HYPOTHETICAL, AcquisitionOutcome::Acquired(name))?;
    }
    let tokens = [state.use_binding(ENDS[0])?, state.use_binding(ENDS[1])?];
    assert_ne!(tokens[0], tokens[1]);
    Ok((state, tokens))
}

// Called only after whole-entry and exact provider comparison. The storage
// frame comes from that entry. Pinned calls do not prove foreign release.
pub(crate) fn check(body: &Value) {
    use std::mem::{align_of, offset_of, size_of};
    let acquisition = &body["acquisition"];
    assert_eq!(
        acquisition["storage"],
        json!({"element":"i32","initial":[-1,-1]})
    );
    assert_eq!(
        acquisition["address"],
        json!({"exclusive_element":0,"writable_elements":2})
    );
    assert_eq!((size_of::<[i32; 2]>(), align_of::<[i32; 2]>()), (8, 4));
    assert_eq!(acquisition["negative_returns"], 1);
    assert_eq!(acquisition["flags"], 524288);
    assert_eq!(
        body["poll_descriptor"],
        json!({
            "layout":"c","size":size_of::<PollFd>(), "alignment":align_of::<PollFd>(),
            "fields":[["fd","i32",offset_of!(PollFd,fd)],["events","i16",offset_of!(PollFd,events)],
                      ["revents","i16",offset_of!(PollFd,revents)]],
            "initial":{"fd":"pipe[0]","events":1,"revents":0}
        })
    );
    assert_eq!(offset_of!(PollFd, revents) + size_of::<i16>(), 8);
    assert_eq!(body["read_byte"], json!({"element":"u8","initial":[0]}));
    let gates = body["short_circuit_all"].as_array().unwrap();
    assert_eq!(gates.len(), 6);
    for (index, timeout, result) in [(0, 10, 0), (2, 1000, 1)] {
        assert_eq!(gates[index]["exclusive_pollfd"], true);
        assert_eq!(gates[index]["count"], 1);
        assert_eq!(gates[index]["timeout_ms"], timeout);
        assert_eq!(gates[index]["equals"], result);
    }
    assert_eq!(gates[1]["shared_bytes"], json!([120]));
    assert_eq!(gates[4]["exclusive_read_byte"], true);
    for i in [1, 4] {
        assert_eq!(gates[i]["count"], 1);
        assert_eq!(gates[i]["equals"], 1);
    }
    let cleanup = &body["cleanup"];
    assert_eq!(
        cleanup["after_acquisition_regardless_of_short_circuit"],
        true
    );
    assert_eq!(cleanup["ordered_descriptor_indices"], json!([1, 0]));

    let mut failed = Checker::default();
    failed.enter_scope();
    failed
        .acquire(&HYPOTHETICAL, AcquisitionOutcome::Empty)
        .unwrap();
    for name in ENDS {
        assert_eq!(failed.use_binding(name), Err(Error::UnknownBinding));
    }
    failed.exit_scope().unwrap();

    let (state, tokens) = pair().unwrap();
    // All six first-false positions and the all-true path. Borrow only
    // for the actual call prefix and rejoin before unconditional cleanup.
    let mut joined = state
        .join(1..=gates.len() + 1, |s, end| {
            for gate in gates.iter().take(end) {
                if gate.get("call").is_none() {
                    continue;
                }
                let index = if gate["exclusive_pollfd"] == true {
                    0
                } else {
                    gate["descriptor_index"].as_u64().unwrap() as usize
                };
                let name = ENDS[index];
                s.enter_scope();
                s.borrow(name, "arg", ReceiverMode::Shared)?;
                assert_eq!(s.use_binding("arg")?, tokens[index]);
                assert_eq!(settle(s, name, tokens[index]), Err(Error::ConflictingLoan));
                s.exit_scope()?;
            }
            Ok(())
        })
        .unwrap()
        .unwrap();
    for i in cleanup["ordered_descriptor_indices"].as_array().unwrap() {
        let index = i.as_u64().unwrap() as usize;
        settle(&mut joined, ENDS[index], tokens[index]).unwrap();
        assert_eq!(
            settle(&mut joined, ENDS[index], tokens[index]),
            Err(Error::Unavailable)
        );
    }
    joined.exit_scope().unwrap();
}

#[test]
fn no_swapped_identity_reuse_or_missing_cleanup() {
    let (mut state, [reader, writer]) = pair().unwrap();
    assert_eq!(
        settle(&mut state, "writer", reader),
        Err(Error::Unavailable)
    );
    settle(&mut state, "writer", writer).unwrap();
    assert!(matches!(
        state.exit_scope(),
        Err(Error::OutstandingOwners(_))
    ));
    state
        .acquire(&HYPOTHETICAL, AcquisitionOutcome::Acquired("replacement"))
        .unwrap();
    assert_eq!(
        settle(&mut state, "replacement", writer),
        Err(Error::Unavailable)
    );
    let fresh = state.use_binding("replacement").unwrap();
    settle(&mut state, "replacement", fresh).unwrap();
    settle(&mut state, "reader", reader).unwrap();
    state.exit_scope().unwrap();
}
