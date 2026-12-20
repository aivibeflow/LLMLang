//! Scoped ownership comparison for the archived `run_frame` File lifetimes.
//!
//! The closed source matcher supplies the control-flow and lexical sink
//! premise. The affine checker accounts for File owners and their call loans.
//! Release events are attempts under a consuming cleanup premise. This model
//! neither selects that cleanup nor establishes success, returning progress,
//! panic/cancellation behavior or admission of the full launcher.

use super::{AcquisitionOutcome, AdmittedAcquisition, Checker};
use crate::{hash, validation, Result};
use llmlang_spg::{
    canonical_ast::{bootstrap_run_frame, DirectCall},
    semantic_identity::body_hash,
    structure::ReceiverMode,
};
use serde::Serialize;
use serde_json::{json, Value};

const ARCHIVED_FRAME: &str = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45";
const KIND: &str = "LinuxFileDescriptor";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Stream {
    Input,
    Output,
}

impl Stream {
    fn owner(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Output => "stdout",
        }
    }

    fn loan(self) -> &'static str {
        match self {
            Self::Input => "read_receiver",
            Self::Output => "write_receiver",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Read {
    Interrupted,
    Progress,
    Full,
    Error,
    Eof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Write {
    Success,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Exit {
    StdinFailure,
    ReadFull,
    ReadError,
    PairedHeaderRefusal,
    PairedWindowRefusal,
    PairedTagRefusal,
    PairedHelperRefusal,
    PairedCallerRefusal,
    PairedEmptyModule,
    PairedEmptyCaller,
    SingleValidatorRefusal,
    EmptyOutput,
    StdoutFailure,
    WriteSuccess,
    WriteError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "event", content = "value", rename_all = "snake_case")]
enum Step {
    Acquired(Stream),
    AcquisitionFailed(Stream),
    BeginLoan(Stream),
    Read(Read),
    Write(Write),
    EndLoan(Stream),
    ReleaseAttempt(Stream),
}

fn read(result: Read) -> [Step; 3] {
    [
        Step::BeginLoan(Stream::Input),
        Step::Read(result),
        Step::EndLoan(Stream::Input),
    ]
}

/// Build one trace from the matched source partition, including optional loop continuations.
fn trace(exit: Exit, continued: &[Read]) -> Result<Vec<Step>> {
    use Exit::*;
    use Step::*;
    use Stream::{Input, Output};
    if exit == StdinFailure {
        if !continued.is_empty() {
            return Err(validation(
                "failed stdin acquisition cannot reach the read loop",
            ));
        }
        return Ok(vec![AcquisitionFailed(Input)]);
    }
    let mut steps = vec![Acquired(Input)];
    for result in continued {
        if !matches!(result, self::Read::Interrupted | self::Read::Progress) {
            return Err(validation(
                "terminal read outcome cannot continue the frame loop",
            ));
        }
        steps.extend(read(*result));
    }
    let last = match exit {
        ReadFull => self::Read::Full,
        ReadError => self::Read::Error,
        _ => self::Read::Eof,
    };
    steps.extend(read(last));
    match exit {
        StdoutFailure => steps.push(AcquisitionFailed(Output)),
        WriteSuccess | WriteError => steps.extend([
            Acquired(Output),
            BeginLoan(Output),
            Write(if exit == WriteSuccess {
                self::Write::Success
            } else {
                self::Write::Error
            }),
            EndLoan(Output),
            ReleaseAttempt(Output),
        ]),
        _ => {}
    }
    steps.push(ReleaseAttempt(Input));
    Ok(steps)
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Observed {
    acquired: Vec<Stream>,
    failed: Vec<Stream>,
    reads: Vec<Read>,
    writes: Vec<Write>,
    release_attempts: Vec<Stream>,
}

/// Replay use/loan/consumption separately. Reverse order is a rule for the
/// modeled initialized lexical sinks and says nothing about kernel close success.
fn replay(steps: &[Step]) -> Result<Observed> {
    let model_error = || validation("invalid frame ownership trace");
    let affine_error = |error| validation(format!("frame ownership trace: {error:?}"));
    let mut checker = Checker::default();
    checker.enter_scope();
    let mut sinks = Vec::new();
    let mut loan = None;
    let mut out = Observed {
        acquired: Vec::new(),
        failed: Vec::new(),
        reads: Vec::new(),
        writes: Vec::new(),
        release_attempts: Vec::new(),
    };
    for step in steps {
        if !out.release_attempts.is_empty() && !matches!(step, Step::ReleaseAttempt(_)) {
            return Err(model_error());
        }
        match *step {
            Step::Acquired(stream) | Step::AcquisitionFailed(stream) => {
                let expected = match stream {
                    Stream::Input => out.acquired.is_empty() && out.failed.is_empty(),
                    Stream::Output => {
                        out.acquired == [Stream::Input]
                            && out.failed.is_empty()
                            && out.reads.last() == Some(&Read::Eof)
                    }
                };
                if loan.is_some() || !expected {
                    return Err(model_error());
                }
                let outcome = if matches!(step, Step::Acquired(_)) {
                    out.acquired.push(stream);
                    sinks.push(stream);
                    AcquisitionOutcome::Acquired(stream.owner())
                } else {
                    out.failed.push(stream);
                    AcquisitionOutcome::Empty
                };
                checker
                    .acquire(&AdmittedAcquisition { kind: KIND }, outcome)
                    .map_err(affine_error)?;
            }
            Step::BeginLoan(stream) => {
                if loan.is_some()
                    || match stream {
                        Stream::Input => out.reads.last().is_some_and(|last| {
                            !matches!(last, Read::Interrupted | Read::Progress)
                        }),
                        Stream::Output => !out.writes.is_empty(),
                    }
                {
                    return Err(model_error());
                }
                checker.enter_scope();
                checker
                    .borrow(stream.owner(), stream.loan(), ReceiverMode::Exclusive)
                    .map_err(affine_error)?;
                loan = Some((stream, false));
            }
            Step::Read(_) | Step::Write(_) => {
                let stream = match *step {
                    Step::Read(result) => {
                        out.reads.push(result);
                        Stream::Input
                    }
                    Step::Write(result) => {
                        out.writes.push(result);
                        Stream::Output
                    }
                    _ => unreachable!(),
                };
                if loan != Some((stream, false))
                    || checker.use_binding(stream.loan()).map_err(affine_error)?
                        != checker.owner(stream.owner()).map_err(affine_error)?.1
                {
                    return Err(model_error());
                }
                loan = Some((stream, true));
            }
            Step::EndLoan(stream) => {
                if loan != Some((stream, true)) {
                    return Err(model_error());
                }
                checker.exit_scope().map_err(affine_error)?;
                loan = None;
            }
            Step::ReleaseAttempt(stream) => {
                if !matches!(out.reads.last(), Some(Read::Full | Read::Error | Read::Eof))
                    || (out.acquired.contains(&Stream::Output) && out.writes.len() != 1)
                {
                    return Err(model_error());
                }
                if sinks.last() != Some(&stream) {
                    return Err(validation(
                        "frame cleanup must consume the last initialized lexical owner",
                    ));
                }
                checker
                    .consume(stream.owner(), KIND)
                    .map_err(affine_error)?;
                sinks.pop();
                out.release_attempts.push(stream);
            }
        }
    }
    if loan.is_some() {
        return Err(validation("frame exits with an outstanding call loan"));
    }
    checker.exit_scope().map_err(affine_error)?;
    Ok(out)
}

/// Check that either loop continuation restores the same File owner and no call loan.
fn loop_continuations() -> Result<()> {
    let err = |error| validation(format!("frame loop ownership: {error:?}"));
    let mut entry = Checker::default();
    entry.enter_scope();
    let input = Stream::Input;
    entry
        .acquire(
            &AdmittedAcquisition { kind: KIND },
            AcquisitionOutcome::Acquired(input.owner()),
        )
        .map_err(err)?;
    let original = entry.use_binding(input.owner()).map_err(err)?;
    let joined = entry
        .join([Read::Progress, Read::Interrupted], |checker, _| {
            checker.enter_scope();
            checker.borrow(input.owner(), input.loan(), ReceiverMode::Exclusive)?;
            assert_eq!(checker.use_binding(input.loan())?, original);
            checker.exit_scope()?;
            assert_eq!(checker.use_binding(input.owner())?, original);
            Ok(())
        })
        .map_err(err)?
        .ok_or_else(|| validation("frame loop has no modeled continuation"))?;
    assert_eq!(joined.use_binding(input.owner()).map_err(err)?, original);
    assert!(joined.loans(original).next().is_none());
    Ok(())
}

/// Bind branch accounting to the exact archived source and stored call closure.
fn check(source: &str, calls: &[DirectCall]) -> Result<Value> {
    let matched = bootstrap_run_frame::project(source, calls).map_err(validation)?;
    loop_continuations()?;
    use Exit::*;
    use Stream::{Input, Output};
    // The oracle lists terminal status and attempted releases independently
    // from step construction. Dispatch arms share the same input File sink.
    let input = &[Input][..];
    let both = &[Output, Input][..];
    let cases = [
        (StdinFailure, 2, &[][..]),
        (ReadFull, 1, input),
        (ReadError, 2, input),
        (PairedHeaderRefusal, 1, input),
        (PairedWindowRefusal, 1, input),
        (PairedTagRefusal, 1, input),
        (PairedHelperRefusal, 1, input),
        (PairedCallerRefusal, 1, input),
        (PairedEmptyModule, 1, input),
        (PairedEmptyCaller, 1, input),
        (SingleValidatorRefusal, 1, input),
        (EmptyOutput, 1, input),
        (StdoutFailure, 2, input),
        (WriteSuccess, 0, both),
        (WriteError, 2, both),
    ];
    assert_eq!(
        matched["body"]["receive"]["acquire"]["error"]["return"],
        cases[0].1
    );
    assert_eq!(matched["body"]["receive"]["full"]["return"], cases[1].1);
    assert_eq!(
        matched["body"]["receive"]["otherwise"]["return"],
        cases[2].1
    );
    assert_eq!(
        matched["body"]["dispatch"]["paired"]["reject"]["return"],
        cases[3].1
    );
    assert_eq!(
        matched["body"]["dispatch"]["single"]["reject"]["return"],
        cases[10].1
    );
    assert_eq!(
        matched["body"]["send"]["reject_empty"]["return"],
        cases[11].1
    );
    assert_eq!(
        matched["body"]["send"]["acquire"]["error"]["return"],
        cases[12].1
    );
    assert_eq!(matched["body"]["send"]["write"]["ok"], cases[13].1);
    assert_eq!(matched["body"]["send"]["write"]["error"], cases[14].1);

    let mut paths = Vec::new();
    for (exit, status, releases) in cases {
        let steps = trace(exit, &[])?;
        let observed = replay(&steps)?;
        assert_eq!(observed.release_attempts, releases);
        let last_read = match exit {
            StdinFailure => None,
            ReadFull => Some(Read::Full),
            ReadError => Some(Read::Error),
            _ => Some(Read::Eof),
        };
        assert_eq!(observed.reads, last_read.into_iter().collect::<Vec<_>>());
        let writes = match exit {
            WriteSuccess => &[Write::Success][..],
            WriteError => &[Write::Error][..],
            _ => &[][..],
        };
        assert_eq!(observed.writes, writes);
        let failures = match exit {
            StdinFailure => &[Input][..],
            StdoutFailure => &[Output][..],
            _ => &[][..],
        };
        assert_eq!(observed.failed, failures);
        if exit != StdinFailure {
            let retry = [Read::Interrupted, Read::Progress];
            let retried = replay(&trace(exit, &retry)?)?;
            assert_eq!(retried.reads.get(..2), Some(retry.as_slice()));
            assert_eq!(retried.reads[2..], observed.reads);
            assert_eq!(retried.release_attempts, releases);
            assert_eq!(retried.writes, writes);
        }
        paths.push(
            json!({"terminal": exit, "status": status, "steps": steps, "observed": observed}),
        );
    }
    let mut query = json!({
        "status": "ARCHIVED_CONDITIONAL_MODEL",
        "source_hash": hash(&source)?,
        "archived_implementation": ARCHIVED_FRAME,
        "comparison_body_hash": body_hash(&matched).map_err(validation)?,
        "archived_file": matched["body"]["file"]["struct_impl_hash"],
        "archived_calls": calls,
        "target": crate::native::LINUX_X86_64,
        "premises": {
            "source_shape": "closed archived receive, dispatch and send recognizer",
            "acquisition": "on success each selected stream supplies one fresh owned File",
            "call_loans": "returning read and write calls end their exclusive File receiver loans before branching",
            "lexical_sinks": "the complete ordinary-return File sinks are initialized input then initialized output",
            "selected_cleanup": "each lexical sink consumes its owner and makes one attempt using the same exact admitted File cleanup",
            "selected_active_providers": "unbound",
            "termination": "unproved",
        },
        "read_continuations_preserve_input": [Read::Interrupted, Read::Progress],
        "paths": paths,
    });
    query["query_hash"] = json!(hash(&("llmlang-archived-frame-ownership/v1", &query))?);
    Ok(query)
}

#[test]
fn archived_frame_io_ownership_is_conditional_on_lexical_sinks() -> Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bootstrap_rust_compiller");
    let archive = llmlang_spg::load(
        &root,
        llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
        Default::default(),
    )
    .map_err(validation)?;
    let row = &archive.tables["functions"][ARCHIVED_FRAME];
    assert_eq!(
        llmlang_spg::target_scope(row).map_err(validation)?,
        crate::native::LINUX_X86_64
    );
    assert_eq!(
        llmlang_spg::function_signature_text(
            &archive.function_signature(row).map_err(validation)?.typed
        )
        .map_err(validation)?,
        "() -> U8"
    );
    let source = row["canonical_body"].as_str().unwrap();
    let mut calls: Vec<_> = archive.tables["verification_obligations"]
        .values()
        .filter(|row| {
            row["kind"] == "call_compatibility" && row["caller_impl_hash"] == ARCHIVED_FRAME
        })
        .map(|row| DirectCall {
            impl_hash: row["callee_impl_hash"].as_str().unwrap().into(),
            required_contract_hash: row["caller_required_contract_hash"]
                .as_str()
                .unwrap()
                .into(),
        })
        .collect();
    calls.sort_by(|a, b| a.impl_hash.cmp(&b.impl_hash));
    let report = check(source, &calls)?;
    assert_eq!(report["paths"].as_array().unwrap().len(), 15);
    for (needle, change) in [
        ("& mut input", "& input"),
        ("return 2", "return 1"),
        ("& mut stdout", "& mut input"),
        ("Ok (()) => 0", "Ok (()) => 2"),
    ] {
        let changed = source.replacen(needle, change, 1);
        assert_ne!(changed, source, "missing source control {needle}");
        assert!(check(&changed, &calls).is_err());
    }
    let mut stale = calls.clone();
    stale.swap(0, 1);
    assert!(check(source, &stale).is_err());

    let baseline = trace(Exit::WriteSuccess, &[])?;
    assert!(replay(&baseline).is_ok());
    let release = baseline.len() - 2;
    let mut missing = baseline.clone();
    missing.remove(release);
    assert!(replay(&missing).is_err());
    let mut missing_last = baseline.clone();
    missing_last.pop();
    assert!(replay(&missing_last).is_err());
    let mut duplicate = baseline.clone();
    duplicate.insert(release, Step::ReleaseAttempt(Stream::Output));
    assert!(replay(&duplicate).is_err());
    let mut swapped = baseline.clone();
    swapped.swap(release, release + 1);
    assert!(replay(&swapped).is_err());
    let mut no_write = baseline.clone();
    no_write.drain(release - 3..release);
    assert!(replay(&no_write).is_err());
    let mut loan = baseline;
    loan.remove(release - 1);
    assert!(replay(&loan).is_err());
    assert!(replay(&trace(Exit::ReadFull, &[])?[..3]).is_err());
    println!(
        "Archived run_frame conditional ownership query {}",
        report["query_hash"]
    );
    Ok(())
}
