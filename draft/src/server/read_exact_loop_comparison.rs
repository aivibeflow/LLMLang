//! Conditional Linux read_exact comparison with the archived loop and exact active reader.

#[path = "read_exact_named_replay.rs"]
mod named_replay;
#[path = "read_exact_loop_native.rs"]
mod native_comparison;
#[path = "read_exact_loop_obligations.rs"]
mod obligation_comparison;
#[path = "read_exact_return_layout.rs"]
mod return_layout;
#[path = "read_exact_staged_plan.rs"]
mod staged_plan;
#[path = "read_exact_prefix_partition.rs"]
mod prefix_partition;
#[path = "read_exact_provider.rs"]
mod provider;
#[path = "numeric_provider_examples.rs"]
mod numeric_provider_examples;

use crate::{
    hash, native, native_record, publication, read_prefix, syscall_contracts::ByteCountResult,
    validation, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        file_read_exact,
        file_transfer::{FileTransfer, Mode},
        DirectCall, PackageCall,
    },
    named_function_text::NamedFunctionText,
    structure::MemberType,
    FunctionSignature,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    ops::Range,
    path::{Path, PathBuf},
};

const STDLIB: &str = "104fa5d0986ab2da68c9ef3747967657ce9662ca593c9658447d935b7e377551";
const READ: &str = "90fe191633b62f2cb8405586009c94d3ed6c22ecb44b9bbe6058d0651bccdd2e";
const READ_INTERFACE: &str = "6b0c837ec4153365f82379cde86c322649c3dfe09f0961c212a25e64cdace5c8";
const READ_SIGNATURE: &str = "eec74cdfed96840264c98700426a5ec5862d09074308f59e438b5c76abd0ac7d";
const PREFIX: &str = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";
const OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
const IO_ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const FILE: &str = "123cf93420a8b078daad5c5c1ef8ee9e8b12ccc231260263a8dc777552d70909";
const TRANSFER_ERROR: &str = "352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd";
const ARCHIVE: &str = "f6b04326d0dd27a4d97620f5e6db2e840b4063a1eea3e97f685f10afb3a10496";
const ARCHIVE_READ: &str = "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc";
const ARCHIVE_FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const ARCHIVE_ERROR: &str = "8d4877a2a761915f823c768bbc0aec04b211a6fb56f1257baec5ca1f6b39eb8f";

fn import_receipt(server: &mut Server, directory: &Path, receipt: &Value) -> Result<()> {
    if receipt["schema"] != "llmlang-linux-io-regeneration/v2"
        || receipt["target"] != json!({"arch": "x86_64", "os": "linux"})
        || receipt["publications"]["stdlib"]["version_hash"] != STDLIB
        || receipt["publications"]["stdlib"]["exports"]["stdlib.io.read"]
            != native::source_symbol(READ).to_string()
    {
        return Err(validation("changed read_exact Linux I/O receipt"));
    }
    for name in ["builtin", "syscalls", "stdlib"] {
        let row = &receipt["publications"][name];
        let path = directory.join("packages").join(name);
        let files = row["archive_files"]
            .as_object()
            .ok_or_else(|| validation("missing Linux I/O archive inventory"))?;
        // The retained File authoring archive stores its verification history in
        // a separate receipt section, outside the reproducible publication bytes.
        let history = receipt["archive_authoring_history"]["file"][name]
            .as_object()
            .ok_or_else(|| validation("missing Linux I/O authoring history"))?;
        if history.len() != 2
            || !["verification_runs.dump", "verification_runs.index.pb"]
                .iter()
                .all(|file| history.contains_key(*file) && !files.contains_key(*file))
        {
            return Err(validation("changed Linux I/O authoring history inventory"));
        }
        let mut observed_files = 0;
        for entry in std::fs::read_dir(&path)? {
            let entry = entry?;
            let file = entry.file_name();
            let name = file
                .to_str()
                .ok_or_else(|| validation("non-UTF-8 archive filename"))?;
            let expected = files
                .get(name)
                .or_else(|| history.get(name))
                .and_then(Value::as_str)
                .ok_or_else(|| validation("unexpected Linux I/O archive file"))?;
            if !entry.file_type()?.is_file()
                || format!("{:x}", Sha256::digest(std::fs::read(entry.path())?)) != expected
            {
                return Err(validation(
                    "Linux I/O archive bytes differ from their receipt",
                ));
            }
            observed_files += 1;
        }
        if observed_files != files.len() + history.len() {
            return Err(validation("missing Linux I/O archive file"));
        }
        let expected = Server::load_snapshot(&path)?.0.publication_inputs()?;
        if expected["version_hash"] != row["version_hash"] || expected["imports"] != row["imports"]
        {
            return Err(validation(
                "Linux I/O archive version or import pins differ from their receipt",
            ));
        }
        let imported = server.call("import_package", json!({"path": path}))?;
        if imported["version_hash"] != expected["version_hash"]
            || imported["imports"] != expected["imports"]
        {
            return Err(validation(
                "cold Linux I/O import changed the selected package inputs",
            ));
        }
    }
    Ok(())
}

fn selected_reader<'a>(
    owner: &'a Program,
    reader: &DirectCall,
) -> Result<(FileTransfer, &'a Value)> {
    if reader.impl_hash != READ || reader.required_contract_hash != PREFIX {
        return Err(validation(
            "read_exact must select the current local reader",
        ));
    }
    let requirement = PackageCall {
        package_slot: "stdlib".into(),
        qualified_interface: "stdlib.io.read".into(),
        required_interface_hash: READ_INTERFACE.into(),
        required_contract_hash: reader.required_contract_hash.clone(),
        function_signature_hash: READ_SIGNATURE.into(),
    };
    let selected = publication::select_package_binding(
        owner,
        &requirement,
        "stdlib.io.read",
        native::LINUX_X86_64,
    )?;
    let row = &owner.tables["functions"][selected.implementation_hash];
    if selected.implementation_hash != reader.impl_hash
        || selected.interface_hash != READ_INTERFACE
        || row["provided_contract_hash"] != PREFIX
        || row["function_signature_hash"] != READ_SIGNATURE
        || row["arch"] != "x86_64"
        || row["os"] != "linux"
    {
        return Err(validation(
            "read_exact selected different reader identity or scope",
        ));
    }
    let operation = FileTransfer::from_body(&row["canonical_body"]).map_err(validation)?;
    if operation.mode() != Mode::Read
        || operation.record_impl_hash != FILE
        || operation.outcome_constant_hash.as_deref() != Some(OUTCOME)
        || operation.error_constant_hash != IO_ERROR
        || !operation
            .errno
            .iter()
            .any(|arm| arm.variant == "Interrupted" && arm.values == [-4])
    {
        return Err(validation(
            "read_exact selected different nominal types or interruption mapping",
        ));
    }
    let package = owner.package();
    let error = native_record::declaration(&package, TRANSFER_ERROR)?;
    let [cause, transferred] = error.fields.as_slice() else {
        return Err(validation("changed TransferError fields"));
    };
    if error.name != "stdlib.TransferError"
        || cause.name != "cause"
        || transferred.name != "transferred"
        || !matches!(&cause.kind, MemberType::Constant { constant_hash } if constant_hash == IO_ERROR)
        || !matches!(&transferred.kind, MemberType::Scalar(scalar) if scalar == "U64")
    {
        return Err(validation("read_exact selected a different TransferError"));
    }
    Ok((operation, row))
}

fn selected_domain(evidence: &Value, domain: ByteCountResult) -> Result<ByteCountResult> {
    let outcomes = &evidence["outcomes"];
    let transfer = &evidence["provider_correspondence"]["conditional_transfer"];
    if evidence["status"] != "CHECKED_CONDITIONAL"
        || evidence["caller_impl_hash"] != READ
        || outcomes
            != &json!({"empty_request": "unchanged", "invalid_access": "unchanged",
            "errno": "no_success_frame", "eof": "unchanged", "positive_count": "preserve_suffix_from_returned_count"})
        || transfer["requires_writable_buffer"] != true
        || transfer["successful_read_frame"]
            != json!({
                "kind": "preserve_read_suffix", "buffer_parameter": 1, "count_parameter": 2
            })
        || transfer["result"] != serde_json::to_value(domain)?
    {
        return Err(validation(
            "read_exact reader lacks its exact positive count and successful frame",
        ));
    }
    Ok(domain)
}

struct AuthoredSource {
    archive_body_hash: String,
    text: String,
    signature: FunctionSignature,
}

/// Authenticate all archived branches before restamping current types and pointer-width spelling.
fn checked_authored_source(owner: &Program) -> Result<AuthoredSource> {
    let rows: Vec<Value> =
        serde_json::from_str(include_str!("../../packages/stdlib/functions.json"))?;
    let row = rows
        .iter()
        .find(|row| row["implHash"] == ARCHIVE)
        .ok_or_else(|| validation("missing archived Linux read_exact row"))?;
    let source = row["canonicalBody"]
        .as_str()
        .ok_or_else(|| validation("missing archived read_exact source"))?;
    let archive_reader = DirectCall {
        impl_hash: ARCHIVE_READ.into(),
        required_contract_hash: PREFIX.into(),
    };
    let old = file_read_exact::project(source, &archive_reader).map_err(validation)?;
    let old_hash = llmlang_spg::semantic_identity::body_hash(&old).map_err(validation)?;
    let restamp = |value: &str| {
        value
            .replace(ARCHIVE_FILE, FILE)
            .replace(ARCHIVE_ERROR, TRANSFER_ERROR)
            .replace("Usize", "USize")
    };
    let signatures: Vec<Value> = serde_json::from_str(include_str!(
        "../../packages/stdlib/function_signatures.json"
    ))?;
    let signature = signatures
        .iter()
        .find(|signature| signature["functionSignatureHash"] == row["functionSignatureHash"])
        .and_then(|signature| signature["functionSignatureContent"].as_str())
        .ok_or_else(|| validation("missing archived read_exact prototype"))?;
    let signature = llmlang_spg::parse_function_signature(&owner.manifest, &restamp(signature))
        .map_err(validation)?;
    Ok(AuthoredSource {
        archive_body_hash: old_hash,
        text: restamp(source),
        signature,
    })
}

fn checked_source(owner: &Program, reader: &DirectCall) -> Result<(String, String, Value)> {
    let authored = checked_authored_source(owner)?;
    let named = NamedFunctionText::project_file_read_exact_candidate(
        &owner.manifest,
        &authored.text,
        &authored.signature,
        reader.clone(),
    )
    .map_err(validation)?;
    Ok((
        authored.archive_body_hash,
        named.text,
        authored.signature.typed,
    ))
}

#[derive(Clone, Copy, Debug)]
enum Read {
    Bytes(u64),
    Eof,
    EmptyRequest,
    Error(Cause),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    Interrupted,
    InvalidAccess,
    PermissionDenied,
    StorageFull,
    Unsupported,
    Other,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Complete,
    Advance(u64),
    Retry(u64),
    UnexpectedEof(u64),
    ReturnCause { cause: Cause, transferred: u64 },
}

/// Model the ordered source outcomes after the caller has checked the reader domain.
fn source_outcome(progress: u64, outcome: Read) -> Result<Step> {
    Ok(match outcome {
        Read::Bytes(count) => Step::Advance(
            progress
                .checked_add(count)
                .ok_or_else(|| validation("read_exact successful count overflow"))?,
        ),
        Read::Eof | Read::EmptyRequest => Step::UnexpectedEof(progress),
        Read::Error(Cause::Interrupted) => Step::Retry(progress),
        Read::Error(cause) => Step::ReturnCause {
            cause,
            transferred: progress,
        },
    })
}

/// Restrict the checked source outcomes to the selected returning Linux provider.
fn step(
    domain: ByteCountResult,
    length: u64,
    progress: u64,
    outcome: Option<Read>,
) -> Result<(Step, Option<Range<u64>>)> {
    let fail = || validation("impossible read_exact selected count, request or outcome");
    let request = length.checked_sub(progress).ok_or_else(fail)?;
    let loan = progress..length;
    match (request, outcome) {
        (0, None) => Ok((Step::Complete, None)),
        (0, Some(_)) | (_, None | Some(Read::EmptyRequest)) => Err(fail()),
        (_, Some(outcome)) => {
            let raw_success = match outcome {
                Read::Bytes(count) if count > 0 => Some(i64::try_from(count).map_err(validation)?),
                Read::Bytes(_) => return Err(fail()),
                Read::Eof => Some(0),
                Read::EmptyRequest | Read::Error(_) => None,
            };
            let affected = raw_success
                .map(|result| {
                    let prefix = domain.read_prefix(request, result).ok_or_else(fail)?;
                    let end = loan.start.checked_add(prefix.end).ok_or_else(fail)?;
                    if prefix.start != 0 || end > loan.end {
                        return Err(fail());
                    }
                    Ok(loan.start..end)
                })
                .transpose()?;
            Ok((source_outcome(progress, outcome)?, affected))
        }
    }
}

fn allowed_delta(before: &[u8], after: &[u8], affected: &Range<u64>) -> bool {
    before.len() == after.len()
        && before
            .iter()
            .zip(after)
            .enumerate()
            .all(|(position, (old, new))| old == new || affected.contains(&(position as u64)))
}

fn check_controls(domain: ByteCountResult) -> Result<Value> {
    let mut successful_cases = 0;
    let mut byte_cases = 0;
    for length in 0..=12 {
        assert_eq!(step(domain, length, length, None)?, (Step::Complete, None));
        for progress in 0..length {
            let remaining = length - progress;
            for count in 1..=remaining {
                let expected_end = u128::from(progress) + u128::from(count);
                assert!(expected_end <= u128::from(length));
                let expected_end = u64::try_from(expected_end).map_err(validation)?;
                let (returned, affected) =
                    step(domain, length, progress, Some(Read::Bytes(count)))?;
                assert_eq!(returned, Step::Advance(expected_end));
                let affected = affected.expect("successful frame");
                let before = vec![0u8; length as usize + 2];
                for position in 0..before.len() {
                    let mut changed = before.clone();
                    changed[position] = 1;
                    let position = position as u64;
                    assert_eq!(
                        allowed_delta(&before, &changed, &affected),
                        position >= progress && position < expected_end
                    );
                    byte_cases += 1;
                }
                successful_cases += 1;
            }
            assert_eq!(
                step(domain, length, progress, Some(Read::Eof))?,
                (Step::UnexpectedEof(progress), Some(progress..progress))
            );
            assert_eq!(
                step(
                    domain,
                    length,
                    progress,
                    Some(Read::Error(Cause::Interrupted))
                )?,
                (Step::Retry(progress), None)
            );
            for cause in [
                Cause::InvalidAccess,
                Cause::PermissionDenied,
                Cause::StorageFull,
                Cause::Unsupported,
                Cause::Other,
            ] {
                assert_eq!(
                    step(domain, length, progress, Some(Read::Error(cause)))?,
                    (
                        Step::ReturnCause {
                            cause,
                            transferred: progress
                        },
                        None
                    )
                );
            }
            assert_eq!(
                source_outcome(progress, Read::EmptyRequest)?,
                Step::UnexpectedEof(progress)
            );
            for impossible in [
                Read::EmptyRequest,
                Read::Bytes(0),
                Read::Bytes(remaining + 1),
            ] {
                assert!(step(domain, length, progress, Some(impossible)).is_err());
            }
        }
    }
    assert_eq!(successful_cases, 364);
    assert_eq!(byte_cases, 4095);
    let cap = 0x7fff_f000;
    assert_eq!(
        step(domain, u64::MAX, u64::MAX - 1, Some(Read::Bytes(1)))?,
        (Step::Advance(u64::MAX), Some(u64::MAX - 1..u64::MAX))
    );
    assert_eq!(
        step(domain, u64::MAX, 0, Some(Read::Bytes(cap)))?,
        (Step::Advance(cap), Some(0..cap))
    );
    assert!(step(domain, u64::MAX, 0, Some(Read::Bytes(cap + 1))).is_err());
    assert!(step(domain, 0, 1, Some(Read::Eof)).is_err());
    assert!(step(domain, 0, 0, Some(Read::Eof)).is_err());
    Ok(
        json!({"positive_cases": successful_cases, "single_byte_changes": byte_cases,
        "exhaustive_allocations": "0..=12", "checked_byte_count_cap": cap,
        "maximum_cursor": u64::MAX}),
    )
}

/// Recompute the complete conditional receipt from independent cold inputs.
fn checked_loop_evidence(
    owner: &Program,
    receipt_sha256: &str,
    reader: &DirectCall,
    proof: &read_prefix::NativeFileTransfer,
    archive_hash: &str,
    source: &str,
    prototype: &Value,
) -> Result<Value> {
    let domain = selected_domain(&proof.evidence, proof.result_domain)?;
    let controls = check_controls(domain)?;
    Ok(json!({
        "status": "CHECKED_CONDITIONAL",
        "target": native::LINUX_X86_64,
        "owner": owner.publication_inputs()?,
        "receipt_sha256": receipt_sha256,
        "archive_body_hash": archive_hash,
        "candidate_source": source,
        "candidate_prototype": prototype,
        "reader": reader,
        "selected_reader_query": proof.evidence["query_hash"],
        "selected_reader_native_query": proof.native["query_hash"],
        "selected_result_domain": domain,
        "induction": super::check_induction()?,
        "success_frame": "only the translated returned prefix of the exclusive suffix may change",
        "errno_frame": "unproved",
        "termination": "unproved",
        "candidate_native_correspondence": "unproved",
        "bounded_controls": controls,
    }))
}

#[test]
fn modeled_read_exact_controls_cover_bounded_allocations_and_abi_endpoints() -> Result<()> {
    // The cold test below derives the same domain from the imported reader.
    let domain =
        serde_json::from_value(json!({"success_cap": 0x7fff_f000, "errno_range": [-4095, -1]}))?;
    check_controls(domain)?;
    Ok(())
}

#[test]
#[ignore = "requires LLMLANG_LINUX_IO_RECEIPT_DIR containing replay.json and packages from regenerate_linux_io.py"]
fn ordinary_read_exact_loop_replays_cold_selected_linux_reader() -> Result<()> {
    let path = PathBuf::from(
        std::env::var_os("LLMLANG_LINUX_IO_RECEIPT_DIR")
            .expect("set LLMLANG_LINUX_IO_RECEIPT_DIR to the retained Linux I/O receipt directory"),
    );
    let receipt_bytes = std::fs::read(path.join("replay.json"))?;
    let receipt: Value = serde_json::from_slice(&receipt_bytes)?;
    let state = tempfile::tempdir()?;
    let mut server = Server::open(&state.path().join("state"))?;
    import_receipt(&mut server, &path, &receipt)?;
    check_loop(&server, receipt_bytes)
}

fn check_loop(server: &Server, receipt_bytes: Vec<u8>) -> Result<()> {
    let owner = server
        .active_unified("stdlib")?
        .expect("cold Linux stdlib")
        .1;
    let reader = DirectCall {
        impl_hash: READ.into(),
        required_contract_hash: PREFIX.into(),
    };
    let (operation, row) = selected_reader(owner, &reader)?;
    let proof = read_prefix::replay_staged(server, owner, READ, row)?;
    let domain = selected_domain(&proof.evidence, proof.result_domain)?;
    let mut wrong_errno = proof.evidence.clone();
    wrong_errno["outcomes"]["errno"] = json!("unchanged");
    assert!(selected_domain(&wrong_errno, domain).is_err());
    let (archive_hash, source, prototype) = checked_source(owner, &reader)?;
    let package = owner.package();
    let layout = return_layout::check(&package, &prototype, row)?;
    return_layout::check_controls(&package, &prototype, row, &layout)?;
    println!(
        "Exact ordinary read_exact nominal return layout {}",
        layout["query_hash"]
    );
    let mut stale_reader = reader.clone();
    stale_reader.impl_hash = ARCHIVE_READ.into();
    assert!(selected_reader(owner, &stale_reader).is_err());
    stale_reader = reader.clone();
    stale_reader.required_contract_hash = "0".repeat(64);
    assert!(selected_reader(owner, &stale_reader).is_err());

    let mut stale = owner.clone();
    let (obligation, _) = proof.obligation(&owner.package(), READ, PREFIX)?;
    assert!(stale
        .tables
        .get_mut("verification_obligations")
        .unwrap()
        .remove(&obligation)
        .is_some());
    assert!(
        read_prefix::replay_staged(server, &stale, READ, &stale.tables["functions"][READ])
            .is_err()
    );

    let receipt_sha256 = format!("{:x}", Sha256::digest(receipt_bytes));
    let evidence = checked_loop_evidence(
        owner,
        &receipt_sha256,
        &reader,
        &proof,
        &archive_hash,
        &source,
        &prototype,
    )?;
    let query = hash(&("llmlang-read-exact-candidate-loop/v1", &evidence))?;
    println!("Exact ordinary read_exact conditional loop {query}");
    let named = named_replay::check(
        owner,
        &receipt_sha256,
        &reader,
        &proof,
        &evidence,
        &query,
        &layout,
    )?;
    println!(
        "Exact ordinary read_exact named replay {}",
        named.evidence()["query_hash"]
    );
    let rust = native_comparison::check(server, owner, &evidence, &query, &operation, &proof)?;
    let native_query = rust.evidence()["query_hash"]
        .as_str()
        .expect("native comparison query");
    println!(
        "Exact ordinary read_exact private Rust comparison {native_query} ({}, observed Linux profiles {})",
        rust.evidence()["status"], rust.evidence()["observed_kernel_profiles"]
    );
    let obligations =
        obligation_comparison::check(server, owner, &evidence, &query, &rust, &proof)?;
    let obligation_query = obligations["query_hash"]
        .as_str()
        .expect("candidate obligation query");
    println!("Exact ordinary read_exact candidate obligations {obligation_query}");
    let plan = staged_plan::check(server, owner, &reader, &named, &query, &layout, &rust)?;
    println!(
        "Exact ordinary read_exact staged plan {}",
        plan["query_hash"]
    );
    let partition = prefix_partition::check(&plan, &proof)?;
    assert_eq!(partition["return_paths"].as_array().unwrap().len(), 7);
    assert_eq!(partition["all_return_earlier_prefix_preservation"], "unproved");
    let mut forged = plan.clone();
    forged.as_object_mut().unwrap().remove("query_hash");
    forged["exclusive_loan"]["raw_all_return_footprint"] = json!("verified");
    forged["query_hash"] = json!(hash(&("llmlang-read-exact-staged-plan/v1", &forged))?);
    assert!(prefix_partition::check(&forged, &proof).is_err());
    println!("Exact ordinary read_exact prefix partition {}", partition["query_hash"]);
    let packet = provider::review(&partition, &plan)?;
    println!("Conditional outside-loan review {}", packet["query_hash"]);
    if let Some(path) = std::env::var_os("LLMLANG_READ_EXACT_FRAME_REVIEW") {
        crate::write_atomic(Path::new(&path), &packet)?;
    }
    Ok(())
}
