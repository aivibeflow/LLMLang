//! Conditional source check for a pinned Linux File write loop.

use super::{
    hash, native, native_record, read_prefix, syscall_contracts::ByteCountResult, validation,
    Package, Program, Result, Server, ServerError,
};
use llmlang_spg::{
    canonical_ast::{
        file_transfer::{FileTransfer, Mode},
        file_write_all::FileWriteAll,
        DirectCall,
    },
    semantic_identity::SemanticFunction,
    structure::MemberType,
};
use serde_json::{json, Value};

pub(crate) mod native_loop;

/// Select only the exact same-package write binding from the pending or restored stdlib.
pub(super) fn writer(package: &Package) -> Result<DirectCall> {
    let mut bindings = package.tables["bindings"].values().filter(|row| {
        row["arch"] == "x86_64"
            && row["os"] == "linux"
            && row["interface_hash"]
                .as_str()
                .and_then(|pin| package.tables["interfaces"].get(pin))
                .is_some_and(|interface| interface["name"] == "stdlib.io.write")
    });
    let binding = bindings.next().ok_or_else(|| {
        super::invalid("File write_all requires the exact local Linux stdlib.io.write binding")
    })?;
    if bindings.next().is_some() {
        return Err(validation("ambiguous File write_all writer"));
    }
    let implementation = binding["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing File write implementation pin"))?;
    let row = package.tables["functions"]
        .get(implementation)
        .ok_or_else(|| validation("missing File write definition"))?;
    let reference = FileTransfer::from_body(&row["canonical_body"]).map_err(validation)?;
    let interface = &package.tables["interfaces"][binding["interface_hash"]
        .as_str()
        .expect("checked interface pin")];
    let contract = interface["public_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing File write contract pin"))?;
    if reference.mode() != Mode::Write
        || row["provided_contract_hash"] != contract
        || row["function_signature_hash"] != interface["function_signature_hash"]
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
    {
        return Err(validation(
            "File write_all requires the exact ordinary writer and contract",
        ));
    }
    Ok(DirectCall {
        impl_hash: implementation.into(),
        required_contract_hash: contract.into(),
    })
}

/// Report the source result on the authoring refusal, leaving executable admission gated.
pub(super) fn with_selection(
    server: &Server,
    owner: &Program,
    mut error: ServerError,
) -> ServerError {
    let Some(report) = error
        .verification
        .as_deref_mut()
        .and_then(|value| value.get_mut("file_write_all"))
    else {
        return error;
    };
    match serde_json::from_value(report["candidate"].clone())
        .map_err(ServerError::from)
        .and_then(|candidate| check(server, owner, &candidate))
        .and_then(|(operation, evidence)| {
            let native = native_loop::comparison(&operation, &evidence)?;
            Ok((evidence, native))
        }) {
        Ok((evidence, native)) => {
            if let Some(fields) = report.as_object_mut() {
                fields.remove("failure");
            }
            report["status"] = json!("REQUIRES_EXECUTABLE_ADMISSION");
            report["evidence"] = evidence;
            report["native"] = native;
        }
        Err(reason) => {
            if let Some(fields) = report.as_object_mut() {
                fields.remove("evidence");
                fields.remove("native");
            }
            report["status"] = json!("UNRESOLVED");
            report["failure"] = json!({"code": reason.code, "message": reason.message});
        }
    }
    error
}

/// Replay source, nominal ownership and the exact writer's conditional result before checking progress.
fn check(
    server: &Server,
    owner: &Program,
    candidate: &SemanticFunction,
) -> Result<(FileWriteAll, Value)> {
    candidate.validate().map_err(validation)?;
    let operation = FileWriteAll::from_body(&candidate.canonical_body).map_err(validation)?;
    let package = owner.package();
    if owner.name != "stdlib"
        || (candidate.arch.as_str(), candidate.os.as_str()) != native::LINUX_X86_64
        || operation.writer != writer(&package)?
        || !native::slice_len_is_intrinsic(
            &owner.manifest.language_version,
            &Server::native_catalog(owner)?,
        )
    {
        return Err(validation(
            "File write_all requires its exact owner, writer and slice length intrinsic",
        ));
    }
    let provided = &candidate.provided_contract_hash;
    super::changes::check_exact_function_contract(&package, provided)?;
    if package.tables["contract_rules"]
        .values()
        .any(|row| row["contract_hash"] == *provided)
    {
        return Err(validation(
            "File write_all requires its rule-free function contract",
        ));
    }
    let signature = candidate
        .named_text
        .as_ref()
        .and_then(|named| named.scalar_signature.as_deref())
        .ok_or_else(|| validation("missing File write_all prototype"))?;
    llmlang_spg::resolve_function_signature(
        &package.manifest,
        &candidate.function_signature_hash,
        signature,
    )
    .map_err(validation)?;
    let writer_row = &owner.tables["functions"][&operation.writer.impl_hash];
    let write = FileTransfer::from_body(&writer_row["canonical_body"]).map_err(validation)?;
    if (
        write.record_impl_hash.as_str(),
        write.error_constant_hash.as_str(),
    ) != (operation.file.as_str(), operation.cause.as_str())
    {
        return Err(validation(
            "File write_all receiver or error enum differs from its writer",
        ));
    }
    check_error(&package, &operation)?;
    let writer =
        read_prefix::replay_staged(server, owner, &operation.writer.impl_hash, writer_row)?;
    let outcome = &writer.evidence["outcomes"];
    let transfer = &writer.evidence["provider_correspondence"]["conditional_transfer"];
    let domain: ByteCountResult = serde_json::from_value(transfer["result"].clone())?;
    let [errno, single_byte] = domain.ranges(Some(1));
    if outcome["zero_nonempty"] != "write_zero"
        || outcome["positive_count"] != "within_source_length"
        || transfer["requires_writable_buffer"] != false
        || errno.1 >= 0
        || single_byte != (0, 1)
    {
        return Err(validation(
            "File write_all requires the checked nonempty writer result",
        ));
    }
    let induction = check_induction()?;
    let mut evidence = json!({"status": "CHECKED_CONDITIONAL", "scope": native::LINUX_X86_64,
        "writer": operation.writer, "writer_query_hash": writer.evidence["query_hash"],
        "writer_native_hash": writer.native["query_hash"], "writer_premise": writer.evidence["provider_correspondence"],
        "caller_impl_hash": candidate.impl_hash,
        "invariant": "transferred <= length", "entry": "transferred = 0", "iteration": induction,
        "interrupted": "retain_transferred", "error": "return_cause_and_transferred", "normal_exit": "transferred = length",
        "termination": "unproved"});
    evidence["query_hash"] = json!(hash(&(
        "llmlang-file-write-all-induction/v1",
        &owner.manifest.language_version,
        &owner.manifest.language_component_registry_digest,
        candidate,
        &evidence
    ))?);
    Ok((operation, evidence))
}

/// Match the error record and ensure the retry pattern is a unit variant of the same cause.
fn check_error(package: &Package, operation: &FileWriteAll) -> Result<()> {
    let record = native_record::declaration(package, &operation.error)?;
    let [cause, transferred] = record.fields.as_slice() else {
        return Err(validation("wrong TransferError members"));
    };
    if record.name != "stdlib.TransferError"
        || !record.parents.is_empty()
        || record.resource.is_some()
        || record.cleanup.is_some()
        || cause.name != "cause"
        || transferred.name != "transferred"
        || !matches!(&cause.kind, MemberType::Constant { constant_hash } if constant_hash == &operation.cause)
        || !matches!(&transferred.kind, MemberType::Scalar(scalar) if scalar == "U64")
    {
        return Err(validation(
            "File write_all requires the exact TransferError cause and U64 count",
        ));
    }
    let llmlang_spg::constant::Declaration::Enum { variants, .. } =
        super::native_constant::declaration(package, &operation.cause)?
    else {
        return Err(validation("File write_all cause must be an enum"));
    };
    if !variants
        .iter()
        .any(|variant| variant.name == "Interrupted" && variant.payload.is_empty())
    {
        return Err(validation(
            "File write_all requires its exact unit Interrupted variant",
        ));
    }
    Ok(())
}

/// An integer inequality in the ordered variables length, transferred and count.
#[derive(Clone, Copy, serde::Serialize)]
struct Inequality {
    coefficients: [i8; 3],
    upper: i128,
}

/// Recheck a nonnegative sum certificate for an integer inequality.
fn implies(premises: &[Inequality], terms: &[usize], goal: Inequality) -> bool {
    let mut coefficients = [0_i128; 3];
    let mut upper = 0_i128;
    for index in terms {
        let Some(term) = premises.get(*index) else {
            return false;
        };
        for (sum, coefficient) in coefficients.iter_mut().zip(term.coefficients) {
            *sum += i128::from(coefficient);
        }
        upper += term.upper;
    }
    coefficients == goal.coefficients.map(i128::from) && upper <= goal.upper
}

/// Check the suffix bounds and advancement for an arbitrary U64 loop iteration.
fn check_induction() -> Result<Value> {
    let max = i128::from(u64::MAX);
    let inequality = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    let premises = [
        inequality([1, 0, 0], max),
        inequality([0, -1, 0], 0),
        inequality([-1, 1, 0], -1),
        inequality([0, 0, -1], -1),
        inequality([-1, 1, 1], 0),
    ];
    let cases = [
        (
            "suffix_start_nonnegative",
            vec![1],
            inequality([0, -1, 0], 0),
        ),
        ("suffix_nonempty", vec![2], inequality([-1, 1, 0], -1)),
        ("progress", vec![3], inequality([0, 0, -1], -1)),
        (
            "new_count_nonnegative",
            vec![1, 3],
            inequality([0, -1, -1], 0),
        ),
        (
            "new_count_at_most_length",
            vec![4],
            inequality([-1, 1, 1], 0),
        ),
        ("new_count_fits_u64", vec![0, 4], inequality([0, 1, 1], max)),
    ];
    if !cases
        .iter()
        .all(|(_, terms, goal)| implies(&premises, terms, *goal))
    {
        return Err(validation(
            "invalid File write_all linear induction certificate",
        ));
    }
    Ok(
        json!({"variables": ["length", "transferred", "count"], "premises": premises, "certificates": cases}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_wide_arithmetic_checks_the_suffix_update() {
        assert!(check_induction().is_ok());
        let samples = [0, 1, 2, 7, u64::MAX - 1, u64::MAX];
        for length in samples {
            for transferred in samples.into_iter().filter(|position| *position < length) {
                let remaining = length - transferred;
                for count in samples.into_iter().chain([remaining]) {
                    let total = u128::from(transferred) + u128::from(count);
                    assert_eq!(
                        (1..=remaining).contains(&count),
                        total > u128::from(transferred) && total <= u128::from(length)
                    );
                    if (1..=remaining).contains(&count) {
                        assert_eq!(transferred.checked_add(count).map(u128::from), Some(total));
                    }
                }
            }
        }
        let weak = [Inequality {
            coefficients: [0, 0, -1],
            upper: 0,
        }];
        let progress = Inequality {
            coefficients: [0, 0, -1],
            upper: -1,
        };
        assert!(!implies(&weak, &[0], progress));
        assert!(!implies(&weak, &[1], progress));
    }
}
