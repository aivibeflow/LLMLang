//! Replay the closed File.seek returning-path model against typed and assembled code.
//!
//! The model trusts the checked source correspondence, Rust borrow and integer semantics,
//! and the selected getter and wrapper. The conditional kernel premise is carried through
//! separately. This checker does not certify Rust compilation, kernel execution, or termination.

use super::{
    check_item, file_seek_active, hash, validation, ErrnoArm, File, NativeFileSeek, Result,
};
use quote::ToTokens;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const DOMAIN: &str = "llmlang-file-seek-return-model/v1";

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct WordRegion {
    first: i64,
    last: i64,
    outcome: WordOutcome,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum WordOutcome {
    IoError { variant: String, arm: Option<usize> },
    U64Identity,
}

/// Produce a disjoint partition of raw return words, with original arm indices.
fn signed_partition(arms: &[ErrnoArm], otherwise: &str) -> Result<Vec<WordRegion>> {
    let mut points = BTreeMap::new();
    for (arm_index, arm) in arms.iter().enumerate() {
        if arm.values.is_empty() || arm.variant.is_empty() {
            return Err(validation("empty File seek signed arm"));
        }
        for &word in &arm.values {
            if word >= 0 || points.insert(word, (arm_index, &arm.variant)).is_some() {
                return Err(validation("File seek signed tests overlap or cross zero"));
            }
        }
    }
    if otherwise.is_empty() {
        return Err(validation("missing File seek signed fallback"));
    }

    let fallback = WordOutcome::IoError {
        variant: otherwise.into(),
        arm: None,
    };
    let mut first = i64::MIN;
    let mut regions = Vec::new();
    for (word, (arm, variant)) in points {
        if first < word {
            regions.push(WordRegion {
                first,
                last: word - 1,
                outcome: fallback.clone(),
            });
        }
        regions.push(WordRegion {
            first: word,
            last: word,
            outcome: WordOutcome::IoError {
                variant: variant.clone(),
                arm: Some(arm),
            },
        });
        first = word + 1;
    }
    if first < 0 {
        regions.push(WordRegion {
            first,
            last: -1,
            outcome: fallback,
        });
    }
    regions.push(WordRegion {
        first: 0,
        last: i64::MAX,
        outcome: WordOutcome::U64Identity,
    });
    check_coverage(&regions)?;
    Ok(regions)
}

/// Check coverage in a wider type so the successor of the upper endpoint is representable.
fn check_coverage(regions: &[WordRegion]) -> Result<()> {
    let mut next = i128::from(i64::MIN);
    for region in regions {
        let valid_outcome = match &region.outcome {
            WordOutcome::IoError { arm, .. } => {
                region.last < 0 && (arm.is_none() || region.first == region.last)
            }
            WordOutcome::U64Identity => region.first == 0 && region.last == i64::MAX,
        };
        if i128::from(region.first) != next || region.first > region.last || !valid_outcome {
            return Err(validation("invalid File seek signed partition"));
        }
        next = i128::from(region.last) + 1;
    }
    if next != i128::from(i64::MAX) + 1 {
        return Err(validation("incomplete File seek signed partition"));
    }
    Ok(())
}

/// Check exact predecessor identities and carry only the reviewed kernel effect forward.
fn check_selected(plan: &NativeFileSeek) -> Result<()> {
    plan.candidate.validate().map_err(validation)?;
    let operation = file_seek_active::FileSeek::from_body(&plan.candidate.canonical_body)
        .map_err(validation)?;
    let evidence = &plan.evidence;
    let mut predecessor = evidence.clone();
    let digest = predecessor
        .as_object_mut()
        .and_then(|object| object.remove("query_hash"))
        .ok_or_else(|| validation("missing native File seek predecessor query"))?;
    if operation != plan.operation
        || (plan.candidate.arch.as_str(), plan.candidate.os.as_str()) != ("x86_64", "linux")
        || plan.layout.declaration_hash() != operation.record_impl_hash
        || evidence["status"] != "CHECKED_NATIVE_CALLER_COMPARISON"
        || evidence["caller_impl_hash"] != plan.candidate.impl_hash
        || evidence["caller_body_hash"] != plan.candidate.body_hash
        || evidence["function_signature_hash"] != plan.candidate.function_signature_hash
        || evidence["record_impl_hash"] != operation.record_impl_hash
        || evidence["layout_hash"] != plan.layout.layout_hash()
        || evidence["cleanup_implementation"] != plan.cleanup
        || evidence["selected_cleanup"]["impl_hash"] != plan.cleanup
        || evidence["selected_cleanup"]["layout_hash"] != plan.layout.layout_hash()
        || evidence["selected_cleanup"]["type_hash"]
            != plan.layout.type_hash().map_err(validation)?
        || evidence["selected_cleanup"]["target_abi_profile"]
            != serde_json::to_value(plan.layout.target_abi_profile())?
        || evidence["lseek"] != serde_json::to_value(&plan.call)?
        || evidence["primitive"] != serde_json::to_value(&plan.primitive)?
        || evidence["caller_rust"] != plan.item.to_token_stream().to_string()
        || digest != hash(&("llmlang-typed-file-seek-native-comparison/v1", &predecessor))?
    {
        return Err(validation(
            "File seek predecessor differs from the selected caller or owner",
        ));
    }
    check_item(&plan.candidate, &operation, &plan.call, &plan.item)?;

    let packet = &crate::syscall_contracts::archive()?.packets.lseek;
    let premise = &evidence["provider_premise"];
    let conditional = &premise["conditional_seek"];
    let rule_key = packet["candidate_catalog"]["contract_rules"]
        .as_object()
        .and_then(|rules| {
            let mut values = rules.values();
            let rule = values.next()?;
            values.next().is_none().then_some(rule)
        })
        .ok_or_else(|| validation("missing exact File seek kernel rule"))?;
    let boundary = &rule_key["predicate"]["syscall_boundary"];
    let rule = &conditional["rule"];
    let obligation = &evidence["primitive_obligation"];
    let Some((wrapper, reviewed, previous)) =
        crate::syscall_contracts::reviewed_subject(&plan.wrapper, &plan.primitive, obligation)?
    else {
        return Err(validation("File seek requires the exact named primitive and obligation"));
    };
    let primitive_review = reviewed.binding.as_ref().expect("checked reviewed edge");
    let Some(binding) = &plan.call.binding else {
        return Err(validation("missing selected lseek binding"));
    };
    let Some(primitive) = &plan.primitive.binding else {
        return Err(validation("missing selected lseek primitive binding"));
    };
    let mut predecessor = premise.clone();
    let digest = predecessor
        .as_object_mut()
        .and_then(|object| object.remove("query_hash"))
        .ok_or_else(|| validation("missing lseek premise query"))?;
    if premise["status"] != "CONDITIONAL"
        || premise["catalog_digest"] != packet["candidate_catalog"]["digest"]
        || wrapper.impl_hash != packet["wrapper"]["ordinary"]["impl_hash"]
        || premise["ordinary_implementation_hash"] != plan.wrapper.impl_hash
        || premise["ordinary_implementation_hash"] != plan.call.callee_impl_hash
        || premise["reviewed_implementation_hash"] != packet["wrapper"]["comparison"]["impl_hash"]
        || premise["primitive_obligation_hash"] != obligation["obligation_hash"]
        || premise["verification_context_hash"] != obligation["verification_context_hash"]
        || previous != packet["wrapper"]["ordinary"]["primitive_obligation"]
        || conditional["historical_rule_hash"] != packet["historical"]["rule"]["ruleHash"]
        || conditional["assumptions"] != boundary["assumptions"]
        || *rule != boundary["entry"]
        || rule["number"] != 8
        || rule["effects"] != json!(["change_file_offset"])
        || rule["outcome"]["min_success"] != i64::MIN
        || rule["outcome"]["max_success"] != i64::MAX
        || binding.interface.name != operation.lseek.qualified_interface
        || binding.interface.interface_hash != operation.lseek.required_interface_hash
        || binding.interface.required_contract_hash != operation.lseek.required_contract_hash
        || plan.call.required_contract_hash != operation.lseek.required_contract_hash
        || serde_json::to_value(&primitive_review.interface)? != packet[crate::receipt_fields::PRIMITIVE]["binding"]
        || primitive_review.provider_inputs_hash.as_deref()
            != packet[crate::receipt_fields::PRIMITIVE]["provider_inputs_hash"].as_str()
        || reviewed.callee_impl_hash != packet[crate::receipt_fields::PRIMITIVE]["impl_hash"]
        || digest
            != hash(&(
                "llmlang-ordinary-lseek-correspondence/v1",
                &predecessor,
                &plan.primitive,
            ))?
    {
        return Err(validation(
            "File seek differs from its reviewed Linux lseek premise",
        ));
    }
    for binding in [binding, primitive] {
        if (binding.target_arch.as_str(), binding.target_os.as_str()) != ("x86_64", "linux")
            || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != ("x86_64", "linux")
        {
            return Err(validation("File seek selected a different native target"));
        }
    }
    Ok(())
}

/// Derive a proof record from the checked selections and exact assembled caller.
pub(super) fn prove(plan: &NativeFileSeek, assembled: &File) -> Result<Value> {
    check_selected(plan)?;
    let assembled_evidence = plan.check_assembled(assembled)?;
    let assembled_hash = hash(&(
        "llmlang-file-seek-assembled-rust/v1",
        assembled.to_token_stream().to_string(),
    ))?;
    let typed = &plan.candidate.canonical_body["body"];
    let arms = serde_json::from_value::<Vec<ErrnoArm>>(typed["errno"].clone())?;
    let fallback = typed["otherwise"]
        .as_str()
        .ok_or_else(|| validation("missing typed File seek fallback"))?;
    let regions = signed_partition(&arms, fallback)?;

    // The closed branches passed both typed decoding and independent emitted-item checking.
    // Partition Start at the exact guard. Each of the three call paths preserves the offset value.
    let max_start = i64::MAX as u64;
    let mut proof = json!({
        "schema": DOMAIN,
        "status": "CHECKED_CONDITIONAL_RETURN_MODEL",
        "target": "linux-x86_64",
        "caller_query_hash": plan.evidence["query_hash"],
        "assembled_query_hash": assembled_evidence["query_hash"],
        "assembled_rust_hash": assembled_hash,
        "caller_body_hash": plan.candidate.body_hash,
        "record_impl_hash": plan.layout.declaration_hash(),
        "layout_hash": plan.layout.layout_hash(),
        "selected_cleanup": plan.evidence["selected_cleanup"],
        "provider": plan.call,
        "primitive": plan.primitive,
        "primitive_obligation_hash": plan.evidence["primitive_obligation"]["obligation_hash"],
        "kernel_premise": plan.evidence["provider_premise"],
        "paths": [
            {"from": "Start", "input_type": "U64", "first": 0, "last": max_start,
             "offset": "same_value_as_I64", "origin_word": 0, "descriptor_reads": 1, "calls": 1},
            {"from": "Start", "input_type": "U64", "first": max_start + 1, "last": u64::MAX,
             "outcome": {"outer_ok": {"io_error": "InvalidInput"}}, "descriptor_reads": 0, "calls": 0},
            {"from": "Current", "input_type": "I64", "first": i64::MIN, "last": i64::MAX,
             "offset": "signed_identity", "origin_word": 1, "descriptor_reads": 1, "calls": 1},
            {"from": "End", "input_type": "I64", "first": i64::MIN, "last": i64::MAX,
             "offset": "signed_identity", "origin_word": 2, "descriptor_reads": 1, "calls": 1}
        ],
        "descriptor_frame": {
            "field": plan.operation.descriptor_field,
            "native_operand": "I32 low 32 bits as U32",
            "receiver": "exclusive_borrow",
            "local_field_writes": 0,
            "local_ownership_transfers": 0,
            "local_cleanup_calls": 0,
            "alias_effect": "conditional_change_to_shared_open_file_description"
        },
        "checked_error_path": {
            "channel": "outer_checked_error",
            "outcome": "same_error",
            "condition": "if_selected_call_returns_an_outer_error",
            "selected_wrapper_returning_primitive": "always_outer_ok"
        },
        "outer_ok_signed_word_regions": regions,
        "trusted_correspondence": ["closed typed decoder", "exact emitted Rust item and getter",
            "Rust returning-path borrow and integer semantics", "exact lseek wrapper and selected primitive"],
        "scope": "returning_paths_of_the_closed_caller",
    });
    proof["query_hash"] = json!(hash(&(DOMAIN, &proof))?);
    Ok(proof)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seek_word_regions_include_endpoints_and_preserve_arm_index() -> Result<()> {
        let arms = vec![
            ErrnoArm {
                values: vec![-22, -75],
                variant: "InvalidInput".into(),
            },
            ErrnoArm {
                values: vec![i64::MIN, -1],
                variant: "OtherExplicit".into(),
            },
        ];
        let regions = signed_partition(&arms, "Other")?;
        for (word, variant, arm) in [
            (i64::MIN, "OtherExplicit", Some(1)),
            (i64::MIN + 1, "Other", None),
            (-75, "InvalidInput", Some(0)),
            (-22, "InvalidInput", Some(0)),
            (-1, "OtherExplicit", Some(1)),
        ] {
            let region = regions
                .iter()
                .find(|r| r.first <= word && word <= r.last)
                .ok_or_else(|| validation("missing signed test word"))?;
            assert_eq!(
                region.outcome,
                WordOutcome::IoError {
                    variant: variant.into(),
                    arm
                }
            );
        }
        assert_eq!(
            regions.last(),
            Some(&WordRegion {
                first: 0,
                last: i64::MAX,
                outcome: WordOutcome::U64Identity,
            })
        );

        let mut missing = regions.clone();
        missing.remove(1);
        assert!(check_coverage(&missing).is_err());
        let mut overlaps = regions.clone();
        overlaps[1].first = i64::MIN;
        assert!(check_coverage(&overlaps).is_err());

        for wrong_points in [vec![0], vec![-22], vec![]] {
            let mut invalid = arms.clone();
            invalid.push(ErrnoArm {
                values: wrong_points,
                variant: "Unexpected".into(),
            });
            assert!(signed_partition(&invalid, "Other").is_err());
        }
        Ok(())
    }
}
