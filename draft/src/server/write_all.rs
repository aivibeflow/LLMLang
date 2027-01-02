//! Conditional source check for a pinned Linux File write loop.

use super::{
    hash,
    linear_certificate::{implies, Inequality},
    native, native_record,
    obligations::{self, ResolvedCall},
    read_prefix,
    validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        file_transfer::{FileTransfer, Mode, TransferFields},
        file_write_all::FileWriteAll,
        DirectCall, LocalCallTarget,
    },
    semantic_identity::SemanticFunction,
    structure_layout::{unit_enum_geometry, ExactLayout, TargetAbiProfile},
};
use serde_json::{json, Value};

pub(crate) mod native_loop;

#[cfg(test)]
#[path = "read_exact_loop_comparison.rs"]
mod read_exact_loop_comparison;

/// Select the exact same-package writer for this receiver in the pending or restored graph.
pub(super) fn writer(
    package: &Package, owner: &str, receiver: &str, target: &LocalCallTarget,
) -> Result<(String, DirectCall)> {
    crate::native_resource::linux_descriptor(package, receiver, owner)?;
    let missing = || super::invalid("File write_all requires a local Linux writer binding");
    let selected = match target {
        LocalCallTarget::Interface(name) => {
            let imports = llmlang_spg::unified_imports::from_rows(&package.tables["imports"], false)
                .map_err(validation)?;
            if llmlang_spg::unified_imports::retained_qualified_candidates(
                &imports, &package.tables["interfaces"], name,
            ).map_err(validation)?.is_some() {
                return Err(validation("File write_all writer path overlaps an import"));
            }
            Some(super::changes::local_interface(package, name)?.ok_or_else(missing)?.0)
        }
        LocalCallTarget::Pinned(_) => None,
    };
    // Resolve identity before checking the selected body's semantics. Other
    // functions with the same receiver and signature are not candidates.
    let mut bindings = package.tables["bindings"].values().filter_map(|row| {
        if (row["arch"].as_str()?, row["os"].as_str()?) != native::LINUX_X86_64 {
            return None;
        }
        let key = row["interface_hash"].as_str()?;
        let interface = package.tables["interfaces"].get(key)?;
        let name = interface["name"].as_str()?;
        if !llmlang_spg::unified_imports::slot_prefixes_interface(owner, name).ok()? {
            return None;
        }
        let matches = match target {
            LocalCallTarget::Interface(_) => selected.is_some_and(|pin| pin == key),
            LocalCallTarget::Pinned(call) => row["impl_hash"] == call.impl_hash
                && interface["public_contract_hash"] == call.required_contract_hash,
        };
        matches.then_some((row, interface, name))
    });
    let (binding, interface, name) = bindings.next().ok_or_else(missing)?;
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
    let contract = interface["public_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing File write contract pin"))?;
    llmlang_spg::signature_bindings::check_binding(
        package,
        interface,
        row,
        binding["version_hash"].as_str(),
        native::LINUX_X86_64,
    )
    .map_err(validation)?;
    if reference.mode() != Mode::Write
        || reference.record_impl_hash != receiver
        || Mode::from_signature(&package.function_signature(row).map_err(validation)?.typed)
            != Some(Mode::Write)
        || row["provided_contract_hash"] != contract
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
    {
        return Err(validation(
            "File write_all requires the exact ordinary writer and contract",
        ));
    }
    Ok((name.into(), DirectCall {
        impl_hash: implementation.into(),
        required_contract_hash: contract.into(),
    }))
}

/// Checked local call, source evidence and Rust item for an exact Linux write loop.
pub(super) struct Plan {
    pub operation: FileWriteAll,
    pub call: ResolvedCall,
    pub evidence: Value,
    pub native: Value,
    pub item: syn::ItemFn,
    pub error_layout: ExactLayout,
}

impl Plan {
    /// Bind the replayed local edge to the stored caller and callee contracts.
    pub(super) fn obligation(
        &self,
        package: &Package,
        implementation: &str,
        contract: &str,
    ) -> Result<(String, Value)> {
        let (_, mut row) = obligations::compatibility_row(
            &package.manifest,
            implementation,
            contract,
            &self.call.required_contract_hash,
            &self.call,
        )?;
        row["verification_context_hash"] = json!(hash(&(
            "llmlang-file-write-all-call-context/v1",
            &row["verification_context_hash"],
            &self.evidence["query_hash"],
            &self.native["query_hash"],
        ))?);
        row.as_object_mut()
            .expect("call obligation object")
            .remove("obligation_hash");
        let identity = hash(&("llmlang-verification-obligation/v1", &row))?;
        row["obligation_hash"] = json!(identity);
        Ok((identity, row))
    }
}

/// Derive the exact local call and Rust item from the checked source and writer.
pub(super) fn derive(
    server: &Server,
    owner: &Program,
    implementation: &str,
    row: &Value,
) -> Result<Plan> {
    let candidate = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let (operation, evidence, error_layout) = check(server, owner, &candidate)?;
    let (native, item) = native_loop::comparison(&operation, &evidence)?;
    let call = ResolvedCall {
        callee_impl_hash: operation.writer.impl_hash.clone(),
        required_contract_hash: operation.writer.required_contract_hash.clone(),
        binding: None,
    };
    Ok(Plan {
        operation,
        call,
        evidence,
        native,
        item,
        error_layout,
    })
}

/// Replay both local and syscall obligations before admitting an executable loop.
pub(super) fn replay(
    server: &Server,
    owner: &Program,
    implementation: &str,
    row: &Value,
) -> Result<Plan> {
    let plan = derive(server, owner, implementation, row)?;
    let package = owner.package();
    let contract = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing File write_all contract"))?;
    let (_, expected) = plan.obligation(&package, implementation, contract)?;
    let mut stored = package.tables["verification_obligations"]
        .values()
        .filter(|edge| {
            edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == implementation
        });
    if stored.next() != Some(&expected) || stored.next().is_some() {
        return Err(validation(
            "File write_all differs from its exact stored obligation",
        ));
    }
    let writer = &plan.call.callee_impl_hash;
    read_prefix::replay_staged(server, owner, writer, &owner.tables["functions"][writer])?;
    Ok(plan)
}

/// Replay source, nominal ownership and the exact writer's conditional result before checking progress.
fn check(
    server: &Server,
    owner: &Program,
    candidate: &SemanticFunction,
) -> Result<(FileWriteAll, Value, ExactLayout)> {
    candidate.validate().map_err(validation)?;
    let operation = FileWriteAll::from_body(&candidate.canonical_body).map_err(validation)?;
    let package = owner.package();
    if (candidate.arch.as_str(), candidate.os.as_str()) != native::LINUX_X86_64
        || operation.writer != writer(
            &package, &owner.name, &operation.file, &LocalCallTarget::Pinned(operation.writer.clone()),
        )?.1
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
    let error_layout = transfer_layout(&package, &operation.error, &operation.cause)?;
    let writer = read_prefix::derive(server, owner, &operation.writer.impl_hash, writer_row)?;
    let outcome = &writer.evidence["outcomes"];
    let transfer = &writer.evidence["provider_correspondence"]["conditional_transfer"];
    if outcome["zero_nonempty"] != "write_zero"
        || outcome["positive_count"] != "within_source_length"
        || transfer["requires_writable_buffer"] != false
        || transfer["successful_read_frame"] != Value::Null
        || transfer["result"] != serde_json::to_value(writer.result_domain)?
    {
        return Err(validation(
            "File write_all requires the checked nonempty writer result",
        ));
    }
    let induction = check_induction()?;
    let mut evidence = json!({"status": "CHECKED_CONDITIONAL", "scope": native::LINUX_X86_64,
        "writer": operation.writer, "writer_query_hash": writer.evidence["query_hash"],
        "writer_native_hash": writer.native["query_hash"], "writer_premise": writer.evidence["provider_correspondence"],
        "caller_impl_hash": candidate.impl_hash, "error_layout_hash": error_layout.layout_hash(),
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
    Ok((operation, evidence, error_layout))
}

/// Match the error record and ensure the retry pattern is a unit variant of the same cause.
pub(super) fn transfer_layout(package: &Package, error: &str, io_error: &str) -> Result<ExactLayout> {
    transfer_layout_for(package, error, io_error, &TransferFields::published())
}

pub(super) fn transfer_layout_for(
    package: &Package, error: &str, io_error: &str, fields: &TransferFields,
) -> Result<ExactLayout> {
    let record = native_record::declaration(package, error)?;
    let namespace = package.tables["constants"]
        .get(io_error)
        .and_then(|row| row["name"].as_str())
        .and_then(|name| name.rsplit_once('.'))
        .map(|(owner, _)| owner)
        .ok_or_else(|| validation("missing qualified transfer cause"))?;
    if !llmlang_spg::unified_imports::slot_prefixes_interface(namespace, &record.name).map_err(validation)?
        || !record.parents.is_empty()
        || record.resource.is_some()
        || record.cleanup.is_some()
        || record.contract_hash.is_some()
        || !fields.matches(&record, io_error)
    {
        return Err(validation(
            "transfer loop requires the exact TransferError cause and U64 count",
        ));
    }
    let llmlang_spg::constant::Declaration::Enum { variants, .. } =
        super::native_constant::declaration(package, io_error)?
    else {
        return Err(validation("transfer loop cause must be an enum"));
    };
    if !variants
        .iter()
        .any(|variant| variant.name == "Interrupted" && variant.payload.is_empty())
    {
        return Err(validation(
            "transfer loop requires its exact unit Interrupted variant",
        ));
    }
    let abi = TargetAbiProfile {
        abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
        version: 1,
    };
    let expected = ExactLayout::derive_record_with_enums(
        error,
        &record,
        abi,
        Default::default(),
        |_| None,
        |pin| {
            package.tables["constants"]
                .get(pin)
                .map(|row| unit_enum_geometry(pin, row))
                .transpose()
        },
    )
    .map_err(validation)?;
    let type_hash = expected.type_hash().map_err(validation)?;
    let selected = package.tables["structure_types"]
        .get(&type_hash)
        .and_then(|row| row["layout_hash"].as_str())
        .ok_or_else(|| validation("transfer loop requires its exact TransferError type"))?;
    if super::changes::exact_layouts(package, &[])?.get(selected) != Some(&expected) {
        return Err(validation(
            "transfer loop requires the host-order TransferError layout",
        ));
    }
    Ok(expected)
}

/// Check the suffix bounds and advancement for an arbitrary U64 loop iteration.
pub(super) fn check_induction() -> Result<Value> {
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
