//! Conditional ADR-052 frame checks. No conversion of a raw word to an
//! acquisition. Geometry and unique live locals come from the exact block.
use crate::{hash, validation, Result};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(super) fn matches(body: &Block) -> bool {
    let candidate: Block = parse_quote!({
        let mut fds = [-1_i32; 2];
        if unsafe { pipe2(&mut fds, 524288) } != 0 {
            return 1;
        }
        let mut entry = pollfd {
            fd: fds[0],
            events: 1,
            revents: 0,
        };
        let mut byte = [0_u8; 1];
        let passed = unsafe { poll(&mut entry, 1, 10) } == 0
            && unsafe { write(fds[1] as U32, b"x", 1) } == 1
            && {
                entry.revents = 0;
                unsafe { poll(&mut entry, 1, 1000) }
            } == 1
            && entry.revents & 1 != 0
            && unsafe { read(fds[0] as U32, &mut byte, 1) } == 1
            && byte[0] == b'x';
        let output_closed = unsafe { close(fds[1] as U32) };
        let input_closed = unsafe { close(fds[0] as U32) };
        if passed && output_closed == 0 && input_closed == 0 {
            return 0;
        }
        return 1;
    });
    super::exact(body, candidate, "whole pipe and poll frame").is_ok()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Caller,
    Kernel,
    Discarded,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Lend,
    InternalRestart,
    Success,
    Errno,
    Inspect,
    ExplicitRestart,
}
fn transition(state: Phase, event: Step) -> Option<Phase> {
    use Phase::*;
    use Step::*;
    match (state, event) {
        (Caller, Lend) | (Kernel, InternalRestart) => Some(Kernel),
        (Kernel, Success) | (Caller, Inspect) => Some(Caller),
        (Kernel, Errno) => Some(Discarded),
        _ => None,
    }
}

// The mask describes changes to initialized bytes, not proof of
// initialization. Returned output authority depends on the disposition,
// never on observing a plausible prefix in the buffer.
fn finish(live: Phase, result: Step, writable: u8, changed: u8) -> Option<(Phase, u8)> {
    if live != Phase::Kernel || changed & !writable != 0 {
        return None;
    }
    let readable = match result {
        Step::Success => writable,
        Step::Errno => 0,
        _ => return None,
    };
    Some((transition(live, result)?, readable))
}

// For each call all eight bytes are initialized and valid for the entire
// synchronous loan. Enumerate every possible subset of modified bytes on
// error (a superset of prefixes). No output validity can survive this arm.
fn check(write_mask: u8) -> Result<usize> {
    use Phase::*;
    use Step::*;
    let bad = || validation("invalid synchronous Linux frame transition");
    let live = transition(Caller, Lend).ok_or_else(bad)?;
    if transition(live, InternalRestart) != Some(live)
        || [Inspect, Lend, ExplicitRestart]
            .iter()
            .any(|event| transition(live, *event).is_some())
    {
        return Err(bad());
    }
    let (success, outputs) = finish(live, Success, write_mask, write_mask).ok_or_else(bad)?;
    if outputs != write_mask {
        return Err(bad());
    }
    if transition(success, Inspect) != Some(Caller)
        || transition(success, ExplicitRestart).is_some()
    {
        return Err(bad());
    }
    let mut count = 0;
    for changed in 0..=u8::MAX {
        if changed & !write_mask != 0 {
            continue;
        }
        // Even unchanged bytes confer no output rights on failure.
        let (failed, outputs) = finish(live, Errno, write_mask, changed).ok_or_else(bad)?;
        if outputs != 0 {
            return Err(bad());
        }
        if [Inspect, Lend, InternalRestart, ExplicitRestart]
            .iter()
            .any(|event| transition(failed, *event).is_some())
        {
            return Err(bad());
        }
        count += 1;
    }
    Ok(count)
}

pub(super) fn review(frame: &Value) -> Result<Value> {
    let pair = &frame["pair_bytes"];
    let poll = &frame["required_pollfd"];
    if *pair != 8
        || frame["slot_offsets"] != json!([0, 4])
        || frame["exclusive_pair_loan"] != true
        || poll["offsets"] != json!([0, 4, 6])
        || poll["size"] != 8
        || poll["align"] != 4
    {
        return Err(validation("incomplete pipe or poll loan"));
    }
    let query = json!({"source_hash":frame["source_hash"],"target":["x86_64","linux"],
        "kernel_premises":"ASSUMED","scope":"ADR-052/pipe2-poll",
        "pipe2":{"local":"fds","align":4,"write":[0,8],"ordered_on_success":["reader","writer"],
            "errno_write_subsets":check(0xff)?},
        "poll":{"local":"entry","align":4,"read":[0,8],"write":[6,8],"reader_slot":0,
            "timeouts_ms":[10,1000],"errno_write_subsets_per_call":check(0xc0)?},
        "internal_restart":"retain_exclusive_loan","release":"final_return_only",
        "error_output":"discard","explicit_restart_in_body":false,
        "whole_process_restart_exclusion_checked":false,"raw_correspondence_checked":false,
        "protected_storage_checked":false,"native_checked":false,"application_admitted":false});
    Ok(json!({"query_hash":hash(&("llmlang-conditional-pipe-memory/v1",&query))?,"query":query}))
}

#[test]
fn only_final_return_ends_a_loan() {
    use Phase::*;
    use Step::*;
    assert_eq!(finish(Kernel, Errno, 0xff, 0xf), Some((Discarded, 0)));
    assert_eq!(finish(Kernel, Success, 0xc0, 0x20), None);
    assert_eq!(finish(Kernel, Errno, 0xc0, 0x01), None);
    assert_eq!(finish(Kernel, InternalRestart, 0xff, 0), None);
    assert_eq!(check(0xff).unwrap(), 256);
    assert_eq!(check(0xc0).unwrap(), 4);
    for state in [Kernel, Discarded, Caller] {
        assert_eq!(transition(state, ExplicitRestart), None);
    }
    assert_eq!(transition(Caller, InternalRestart), None);
    assert_eq!(transition(Discarded, Inspect), None);
    assert_eq!(transition(Kernel, Lend), None);
}
