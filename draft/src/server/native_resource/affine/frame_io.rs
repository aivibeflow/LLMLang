//! Conditional ownership checks for the closed `run_frame` File lifetimes.
//!
//! The closed source matcher supplies the control-flow and lexical sink
//! premise. The affine checker accounts for File owners and their call loans.
//! Release events are attempts under a consuming cleanup premise. This model
//! neither selects that cleanup nor establishes success, returning progress,
//! panic/cancellation behavior or admission of the full launcher.

use super::{AcquisitionOutcome, AdmittedAcquisition, Checker};
use crate::{
    hash,
    native::LINUX_X86_64,
    native_resource::stdio_shape::NativeAcquisition,
    obligations::{dependent_provider_inputs, ResolvedCall},
    validation, Result,
};
use llmlang_spg::{canonical_ast::PackageCall, structure::ReceiverMode};
#[cfg(test)]
use llmlang_spg::{
    canonical_ast::{bootstrap_run_frame, DirectCall},
    semantic_identity::body_hash,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

mod reserved;

#[cfg(test)]
const ARCHIVED_FRAME: &str = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45";
const KIND: &str = "LinuxFileDescriptor";

/// Internal witness created only after matching all three closed source regions.
#[derive(Deserialize, Serialize)]
pub(crate) struct ActiveSource {
    pub source_hash: String,
    pub provided_contract: String,
    pub input_owner: String,
    pub output_owner: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reserved: bool,
}

pub(crate) struct ActiveSelection<'a> {
    pub file: &'a str,
    pub requirements: &'a [PackageCall; 4],
    pub calls: &'a [ResolvedCall],
    pub acquisitions: [&'a NativeAcquisition; 2],
    pub providers: &'a Value,
    pub dispatch: &'a Value,
}

/// Link the ordinary File ownership comparison to the freshly replayed providers.
pub(crate) fn check_active(source: &ActiveSource, selection: ActiveSelection<'_>) -> Result<Value> {
    let ActiveSelection {
        file,
        requirements,
        calls,
        acquisitions: [stdin, stdout],
        providers,
        dispatch,
    } = selection;
    let bad = || {
        validation(
            "frame ownership requires its exact source, I/O selection and common File cleanup",
        )
    };
    if source.input_owner.is_empty()
        || source.output_owner.is_empty()
        || source.input_owner.trim_start_matches("r#")
            == source.output_owner.trim_start_matches("r#")
        || providers["status"] != "CHECKED_CONDITIONAL"
        || providers["file"] != file
        || providers["cleanup"] != stdin.cleanup
        || stdin.cleanup != stdout.cleanup
        || stdin.cleanup_evidence != stdout.cleanup_evidence
        || stdin.cleanup_evidence["selection"]["impl_hash"] != stdin.cleanup
        || providers["target"] != json!(LINUX_X86_64)
        || providers["calls"] != serde_json::to_value(calls)?
        || calls.len() != 4
    {
        return Err(bad());
    }
    let digest = |value: &Value| -> Result<()> {
        llmlang_spg::check_hash(value.as_str().ok_or_else(bad)?).map_err(validation)
    };
    for pin in [
        source.source_hash.as_str(),
        source.provided_contract.as_str(),
        file,
        stdin.cleanup.as_str(),
    ] {
        llmlang_spg::check_hash(pin).map_err(validation)?;
    }
    for field in [
        "query_hash",
        "read_query_hash",
        "read_native_query_hash",
        "write_all_query_hash",
        "write_all_native_query_hash",
    ] {
        digest(&providers[field])?;
    }
    for field in ["obligation_hash", "query_hash"] {
        digest(&stdin.cleanup_evidence[field])?;
    }
    let stdlib = &providers["stdlib"];
    let provider_inputs = dependent_provider_inputs(
        stdlib["version_hash"].as_str().ok_or_else(bad)?,
        &stdlib["imports"],
    )?;
    for ((requirement, edge), name) in requirements.iter().zip(calls).zip([
        "stdlib.io.stdin",
        "stdlib.io.read",
        "stdlib.io.stdout",
        "stdlib.io.write_all",
    ]) {
        let binding = edge.binding.as_ref().ok_or_else(bad)?;
        if requirement.package_slot != "stdlib"
            || requirement.qualified_interface != name
            || binding.interface.name != name
            || binding.interface.interface_hash != requirement.required_interface_hash
            || binding.interface.required_contract_hash != requirement.required_contract_hash
            || edge.required_contract_hash != requirement.required_contract_hash
            || stdlib["version_hash"] != binding.interface.version_hash
            || binding.provider_inputs_hash.as_deref() != Some(provider_inputs.as_str())
            || (binding.target_arch.as_str(), binding.target_os.as_str()) != LINUX_X86_64
        {
            return Err(bad());
        }
    }
    let acquisition = |plan: &NativeAcquisition, descriptor: u32, key: &str| -> Result<Value> {
        if plan.source["record_impl_hash"] != file
            || plan.source["duplicate_operands"] != json!([descriptor, 1030, 3])
            || plan.source["requested_access"] != descriptor
            || providers[key] != plan.ownership_query_hash
        {
            return Err(bad());
        }
        digest(&plan.source["source_hash"])?;
        for pin in [
            &plan.ownership_query_hash,
            &plan.checked_return_hash,
            &plan.descriptor_catalog,
        ] {
            llmlang_spg::check_hash(pin).map_err(validation)?;
        }
        Ok(json!({
            "source": plan.source, "fcntl": plan.call, "primitive": plan.raw,
            "ownership_query_hash": plan.ownership_query_hash,
            "fcntl_return_hash": plan.checked_return_hash, "descriptor_catalog": plan.descriptor_catalog,
        }))
    };
    let mut query = json!({
        "status": "CHECKED_CONDITIONAL",
        "source": source,
        "target": LINUX_X86_64,
        "signature": "() -> U8",
        "file": file,
        "requirements": requirements,
        "calls": calls,
        "provider_query_hash": providers["query_hash"],
        "stdin": acquisition(stdin, 0, "stdin_ownership_query_hash")?,
        "stdout": acquisition(stdout, 1, "stdout_ownership_query_hash")?,
        "cleanup": stdin.cleanup_evidence,
        "premises": {
            "lexical_sinks": "initialized input then initialized output at normal return",
            "call_loans": "synchronous inner outcomes end each exclusive File receiver loan before branching",
            "release": "one consuming cleanup attempt for each caller-owned File at its lexical sink",
            "acquisition_failures": "internal acquisition cleanup is retained only in its acquisition receipt",
            "outer_error_unwind_termination": "unproved",
        },
        "paths": checked_paths(None, source.reserved)?,
    });
    if source.reserved {
        query["reserved_dispatch"] = reserved::check(source, dispatch, calls, &query["paths"])?;
        query["premises"]["read_loop"] = json!({
            "progress": "end the exclusive receiver loan before updating the cursor",
            "full": "successful progress reaches the buffer limit and exits before another loan",
            "interruption": "end the receiver loan and retry without advancing the cursor",
            "eof": "end the receiver loan and proceed to dispatch",
        });
    }
    query["query_hash"] = json!(hash(&("llmlang-active-frame-ownership/v1", &query))?);
    Ok(query)
}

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
    SingleReservationDenial,
    PairedReservationDenial,
    SingleRendererFailure,
    PairedHelperRendererFailure,
    PairedCallerRendererFailure,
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
    CursorFull,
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
fn trace(exit: Exit, continued: &[Read], reserved: bool) -> Result<Vec<Step>> {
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
        ReadFull if reserved => self::Read::Progress,
        ReadFull => self::Read::Full,
        ReadError => self::Read::Error,
        _ => self::Read::Eof,
    };
    steps.extend(read(last));
    if exit == ReadFull && reserved {
        steps.push(CursorFull);
    }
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
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    cursor_full: bool,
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
        cursor_full: false,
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
                    || out.cursor_full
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
            Step::CursorFull => {
                if loan.is_some() || out.cursor_full || out.reads.last() != Some(&Read::Progress) {
                    return Err(model_error());
                }
                out.cursor_full = true;
            }
            Step::ReleaseAttempt(stream) => {
                if (!out.cursor_full
                    && !matches!(out.reads.last(), Some(Read::Full | Read::Error | Read::Eof)))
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

/// Check ownership on the terminal partition of the already matched frame body.
fn checked_paths(archive: Option<&Value>, reserved: bool) -> Result<Vec<Value>> {
    loop_continuations()?;
    use Exit::*;
    use Stream::{Input, Output};
    // The oracle lists terminal status and attempted releases independently
    // from step construction. Dispatch arms share the same input File sink.
    let input = &[Input][..];
    let both = &[Output, Input][..];
    let mut cases = vec![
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
    if reserved {
        cases.retain(|(exit, _, _)| !matches!(exit, PairedEmptyModule | PairedEmptyCaller));
        cases.extend([
            (SingleReservationDenial, 2, input),
            (PairedReservationDenial, 2, input),
        ]);
        for exit in [SingleRendererFailure, PairedHelperRendererFailure, PairedCallerRendererFailure] {
            cases.extend([
                (exit, llmlang_spg::canonical_ast::byte_renderer_source::reserved::INVALID_FRAME, input),
                (exit, llmlang_spg::canonical_ast::byte_renderer_source::reserved::INSUFFICIENT_CAPACITY, input),
            ]);
        }
    }
    if let Some(matched) = archive {
        let source_status = [
            ("/body/receive/acquire/error/return", 0),
            ("/body/receive/full/return", 1),
            ("/body/receive/otherwise/return", 2),
            ("/body/dispatch/paired/reject/return", 3),
            ("/body/dispatch/single/reject/return", 10),
            ("/body/send/reject_empty/return", 11),
            ("/body/send/acquire/error/return", 12),
            ("/body/send/write/ok", 13),
            ("/body/send/write/error", 14),
        ];
        for (path, case) in source_status {
            if matched.pointer(path) != Some(&json!(cases[case].1)) {
                return Err(validation(
                    "archive frame status differs from the ownership model",
                ));
            }
        }
    }

    let mut paths = Vec::new();
    for (exit, status, releases) in cases {
        let steps = trace(exit, &[], reserved)?;
        let observed = replay(&steps)?;
        assert_eq!(observed.release_attempts, releases);
        let last_read = match exit {
            StdinFailure => None,
            ReadFull if reserved => Some(Read::Progress),
            ReadFull => Some(Read::Full),
            ReadError => Some(Read::Error),
            _ => Some(Read::Eof),
        };
        assert_eq!(observed.reads, last_read.into_iter().collect::<Vec<_>>());
        assert_eq!(observed.cursor_full, exit == ReadFull && reserved);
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
            let retried = replay(&trace(exit, &retry, reserved)?)?;
            assert_eq!(retried.reads.get(..2), Some(retry.as_slice()));
            assert_eq!(retried.reads[2..], observed.reads);
            assert_eq!(retried.release_attempts, releases);
            assert_eq!(retried.writes, writes);
        }
        paths.push(
            json!({"terminal": exit, "status": status, "steps": steps, "observed": observed}),
        );
    }
    Ok(paths)
}

/// Bind branch accounting to the exact archived source and stored call closure.
#[cfg(test)]
fn check(source: &str, calls: &[DirectCall]) -> Result<Value> {
    let matched = bootstrap_run_frame::project(source, calls).map_err(validation)?;
    let paths = checked_paths(Some(&matched), false)?;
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
        .join("../../build/server/tests/fixtures/bootstrap_rust_compiller");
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

    let baseline = trace(Exit::WriteSuccess, &[], false)?;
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
    assert!(replay(&trace(Exit::ReadFull, &[], false)?[..3]).is_err());
    println!(
        "Archived run_frame conditional ownership query {}",
        report["query_hash"]
    );
    Ok(())
}

#[test]
fn reserved_read_full_exits_after_returning_the_receiver() -> Result<()> {
    let steps = trace(Exit::ReadFull, &[Read::Interrupted], true)?;
    assert_eq!(replay(&steps)?.reads, [Read::Interrupted, Read::Progress]);
    let full = steps.iter().position(|step| matches!(step, Step::CursorFull)).unwrap();
    let mut before_loan_ends = steps.clone();
    before_loan_ends.swap(full - 1, full);
    assert!(replay(&before_loan_ends).is_err());
    let mut retry_after_full = steps;
    retry_after_full.splice(full + 1..full + 1, read(Read::Eof));
    assert!(replay(&retry_after_full).is_err());
    Ok(())
}
