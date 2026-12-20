//! Compare native code emitted from the typed validator with the archived source.
use super::{canonical, validator_native_comparison::emit_validator, Result};
use std::{fmt::Write, process::Command};

/// Compare both results and ordered provider observations under the same fixture semantics.
pub(super) fn check_native_validator(
    body: &canonical::ScalarBody,
    source: &str,
    cases: &[(Vec<u8>, u8, bool)],
) -> Result<()> {
    use canonical::{
        ACTIVE_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_FRAME_LAYOUT, ACTIVE_BOOTSTRAP_SIGNED_READ,
        ACTIVE_BOOTSTRAP_STRIDE, BOOTSTRAP_LENGTH_CONTRACT,
    };
    let mut reference = source.to_owned();
    for (pin, function, occurrences) in [
        (ACTIVE_BOOTSTRAP_CAPACITY, "capacity", 2),
        (ACTIVE_BOOTSTRAP_FRAME_LAYOUT, "layout_value", 1),
        (ACTIVE_BOOTSTRAP_STRIDE, "stride", 1),
        (ACTIVE_BOOTSTRAP_SIGNED_READ, "signed_read_value", 1),
    ] {
        let prefix = format!(r#"call("{pin}", "{BOOTSTRAP_LENGTH_CONTRACT}","#);
        assert_eq!(reference.matches(&prefix).count(), occurrences);
        reference = reference.replace(&prefix, &format!("{function}("));
    }
    assert!(!reference.contains("call("));

    let mut program = HARNESS.to_owned();
    program.push_str(&emit_validator(body)?);
    writeln!(program, "fn validate_reference(input: &[u8], callee_arity: u8) -> bool {reference}").unwrap();
    program.push_str("\nfn main() {\n");
    for (bytes, arity, expected) in cases {
        writeln!(program, "    compare(&{bytes:?}, {arity}, Fault::None, {expected});").unwrap();
    }
    program.push_str(SCRIPTED_CASES);

    let directory = tempfile::tempdir()?;
    let input = directory.path().join("validator.rs");
    let output = directory.path().join("validator");
    std::fs::write(&input, program)?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let build = Command::new(&rustc).args(["--edition=2021", "-C", optimization])
            .arg(&input).arg("-o").arg(&output).output()?;
        assert!(build.status.success(), "{optimization}: {}", String::from_utf8_lossy(&build.stderr));
        let run = Command::new(&output).output()?;
        assert!(run.status.success(), "{optimization}: {}", String::from_utf8_lossy(&run.stderr));
    }
    Ok(())
}

const HARNESS: &str = r#"
#![allow(unused_mut, unused_variables, unused_parens, unused_assignments)]
use std::cell::{Cell, RefCell};
type I32 = i32;
type U8 = u8;
type USize = usize;
mod slice { pub fn len(input: &[u8]) -> usize { input.len() } }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fault { None, CapacityError, CapacityZero, StrideError, NegativeStride, NegativeByte }
#[derive(Debug, PartialEq, Eq)]
enum Event { Capacity(i32, i32), Layout(i32), Stride(i32), Read(i32) }
thread_local! {
    static TRACE: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static FAULT: Cell<Fault> = const { Cell::new(Fault::None) };
}
fn capacity(minimum: i32, maximum: i32) -> Result<i32, ()> {
    TRACE.with_borrow_mut(|trace| trace.push(Event::Capacity(minimum, maximum)));
    match (minimum, maximum, FAULT.get()) {
        (9, 19, Fault::CapacityError) => Err(()),
        (9, 19, Fault::CapacityZero) => Ok(0),
        _ => Ok(i32::from(minimum <= maximum)),
    }
}
fn layout(input: &[u8], count: i32) -> Result<i32, ()> {
    TRACE.with_borrow_mut(|trace| trace.push(Event::Layout(count)));
    Ok(i32::from((1..=256).contains(&count) && input.len() == 4 + 5 * count as usize))
}
fn stride(index: i32) -> Result<i32, ()> {
    TRACE.with_borrow_mut(|trace| trace.push(Event::Stride(index)));
    match (index, FAULT.get()) {
        (1, Fault::StrideError) => Err(()),
        (1, Fault::NegativeStride) => Ok(-1),
        (0..=255, _) => Ok(4 + 5 * index),
        _ => Ok(-1),
    }
}
fn signed_read(input: &[u8], offset: i32) -> Result<i32, ()> {
    TRACE.with_borrow_mut(|trace| trace.push(Event::Read(offset)));
    if offset == 9 && FAULT.get() == Fault::NegativeByte { return Ok(-1); }
    Ok(usize::try_from(offset).ok().and_then(|index| input.get(index)).copied().map_or(-1, i32::from))
}
fn layout_value(input: &[u8], count: i32) -> i32 { layout(input, count).unwrap() }
fn signed_read_value(input: &[u8], offset: i32) -> i32 { signed_read(input, offset).unwrap() }

fn compare(input: &[u8], arity: u8, fault: Fault, expected: bool) -> Vec<Event> {
    FAULT.set(fault);
    let actual = validate_candidate(input, arity);
    let candidate_trace = TRACE.replace(Vec::new());
    let reference = validate_reference(input, arity);
    let reference_trace = TRACE.replace(Vec::new());
    assert_eq!(reference, expected, "reference: input length {}, arity {arity}, {fault:?}", input.len());
    assert_eq!(actual, Ok(expected), "candidate: input length {}, arity {arity}, {fault:?}", input.len());
    assert_eq!(candidate_trace, reference_trace, "input length {}, arity {arity}, {fault:?}", input.len());
    candidate_trace
}
"#;

const SCRIPTED_CASES: &str = r#"
    let frame = b"LS1\0c\0\0\0\0c\0\0\0\0c\0\0\0\0";
    let normal = [Event::Capacity(9, 19), Event::Capacity(19, 1284), Event::Layout(3),
        Event::Stride(0), Event::Read(4), Event::Stride(1), Event::Read(9), Event::Stride(2), Event::Read(14)];
    for (fault, accepted, trace_length) in [
        (Fault::None, true, 9),
        (Fault::CapacityError, false, 2),
        (Fault::CapacityZero, false, 2),
        (Fault::StrideError, false, 6),
        (Fault::NegativeStride, false, 6),
        (Fault::NegativeByte, false, 7),
    ] {
        assert_eq!(compare(frame, 0, fault, accepted), normal[..trace_length]);
    }
}
"#;
