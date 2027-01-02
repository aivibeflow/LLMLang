//! Conditional ADR-052 frame checks. No conversion of a raw word to an
//! acquisition. Geometry and unique live locals come from the exact block.
use crate::{hash, validation, Result};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

fn candidate() -> Block {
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
    candidate
}

pub(super) fn matches(body: &Block) -> bool {
    super::exact(body, candidate(), "whole pipe and poll frame").is_ok()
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

// Resolve the actual places at the exclusive loan sites. The closed
// control-flow check still establishes initialization, ordering and uses.
fn loan_places(source: &str) -> Result<[String; 2]> {
    use syn::visit_mut::{self, VisitMut};
    use crate::changes::application_abi::{comparison_operation, WholeUse};
    struct Loans {
        operation: &'static str,
        places: Vec<String>,
    }
    impl VisitMut for Loans {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if matches!(&*call.func, syn::Expr::Path(p) if p.path.is_ident(self.operation)) {
                if let Some(syn::Expr::Reference(loan)) = call.args.first() {
                    if let syn::Expr::Path(place) = &*loan.expr {
                        if let (Some(_), Some(name)) = (&loan.mutability, place.path.get_ident()) {
                            self.places.push(name.to_string());
                        }
                    }
                }
            }
            visit_mut::visit_expr_call_mut(self, call);
        }
    }
    let mut body = syn::parse_str::<Block>(source).map_err(validation)?;
    if !matches(&body) {
        return Err(validation("changed whole-loan source"));
    }
    let mut place = |role| -> Result<String> {
        let operation = comparison_operation(role)?.name;
        let mut loans = Loans { operation, places: Vec::new() };
        loans.visit_block_mut(&mut body);
        let mut places = loans.places.into_iter();
        let first = places.next().ok_or_else(|| validation("missing whole-loan place"))?;
        if places.any(|other| other != first) {
            return Err(validation("inconsistent whole-loan places"));
        }
        Ok(first)
    };
    Ok([place(WholeUse::AcquireBlockingPair)?, place(WholeUse::WaitForReader)?])
}

pub(super) fn review(frame: &Value, body: &str) -> Result<Value> {
    let storage = super::PipeStorage::checked()?;
    let source = super::source_hash(body)?;
    let [pair, poll] = loan_places(body)?;
    let mut expected = storage.evidence(true);
    expected["source_hash"] = json!(source);
    expected["application_admitted"] = json!(false);
    if frame != &expected {
        return Err(validation("incomplete pipe or poll loan"));
    }
    let (outputs, pair_mask) = storage.pair.writable(0..storage.pair.fields.len())?;
    let (returned, event_mask) = storage.poll.writable(2..3)?;
    let query = json!({"source_hash":frame["source_hash"],"target":["x86_64","linux"],
        "kernel_premises":"ASSUMED","scope":"ADR-052/pipe2-poll",
        "pipe2":{"local":pair,"align":storage.pair.layout.align(),"write":outputs,"ordered_on_success":["reader","writer"],
            "errno_write_subsets":check(pair_mask)?},
        "poll":{"local":poll,"align":storage.poll.layout.align(),"read":[0,storage.poll.layout.size()],"write":returned,"reader_slot":0,
            "timeouts_ms":frame["timeouts"],"errno_write_subsets_per_call":check(event_mask)?},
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

#[test]
fn field_loans_exclude_padding_and_refuse_unrepresentable_ranges() -> Result<()> {
    use super::ScalarFrame;
    let padded = ScalarFrame::derive(["U8", "U16", "I32"])?;
    assert_eq!(padded.writable(1..3)?, ([2, 8], 0xfc));
    assert_eq!(padded.writable(0..1)?, ([0, 1], 1));
    assert!(padded.writable(0..2).is_err());
    assert!(padded.writable(2..2).is_err());
    assert!(padded.writable(0..4).is_err());
    assert!(ScalarFrame::derive(["U64", "U8"])?.writable(1..2).is_err());
    assert!(ScalarFrame::derive(["unknown"]).is_err());
    Ok(())
}

#[test]
fn conditional_loan_replay_checks_the_complete_typed_frame() -> Result<()> {
    let mut frame = super::PipeStorage::checked()?.evidence(true);
    frame["application_admitted"] = json!(false);
    use quote::ToTokens;
    let original = candidate().into_token_stream().to_string();
    let source = original.replace("fds", "channels").replace("entry", "watch");
    frame["source_hash"] = json!(super::source_hash(&source)?);
    assert!(review(&frame, &original).is_err());
    let query = &review(&frame, &source)?["query"];
    assert_eq!(query["pipe2"]["local"], "channels");
    assert_eq!(query["poll"]["local"], "watch");
    let partial = source.replace("& mut channels", "& mut channels [0]");
    assert_ne!(partial, source);
    let mut bad = frame.clone();
    bad["source_hash"] = json!(super::source_hash(&partial)?);
    assert!(review(&bad, &partial).is_err());
    assert_eq!(query["pipe2"]["write"], json!([0, 8]));
    assert_eq!(query["pipe2"]["errno_write_subsets"], 256);
    assert_eq!(query["poll"]["read"], json!([0, 8]));
    assert_eq!(query["poll"]["write"], json!([6, 8]));
    assert_eq!(query["poll"]["errno_write_subsets_per_call"], 4);
    assert_eq!(query["application_admitted"], false);
    for (path, replacement) in [
        ("/required_pollfd/fields/1", json!("U16")),
        ("/required_pollfd/offsets/2", json!(5)),
        ("/required_pollfd/align", json!(1)),
        ("/slot_offsets/1", json!(0)),
        ("/pair_bytes", json!(4)),
        ("/exclusive_pair_loan", json!(false)),
        ("/timeouts/0", json!(0)),
        ("/close_slots/0", json!(0)),
        ("/poll_count", json!(2)),
        ("/application_admitted", json!(true)),
        ("/source_hash", Value::Null),
    ] {
        let mut changed = frame.clone();
        *changed.pointer_mut(path).unwrap() = replacement;
        assert!(review(&changed, &source).is_err(), "{path}");
    }
    Ok(())
}
