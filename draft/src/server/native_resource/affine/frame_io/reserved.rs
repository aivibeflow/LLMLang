//! Account for ownership across the reserved renderer continuation.

use super::{AcquisitionOutcome, ActiveSource, AdmittedAcquisition, Checker};
use crate::{hash, native::LINUX_X86_64, obligations::ResolvedCall, validation, Result};
use llmlang_spg::canonical_ast::byte_renderer_source::reserved::{
    INSUFFICIENT_CAPACITY, INVALID_FRAME, MAX_ADDITIONAL,
};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Site {
    Single,
    Helper,
    Caller,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
enum Action {
    Reserve { bytes: u64, granted: bool },
    Render { site: Site, error: Option<u8> },
    Convert,
}

const SINGLE: &[Site] = &[Site::Single];
const PAIRED: &[Site] = &[Site::Helper, Site::Caller];
const KIND: &str = "Allocation<U8>";
const ERRORS: [u8; 2] = [INVALID_FRAME, INSUFFICIENT_CAPACITY];

/// Check that a reservation is used only by its selected renderer sites, in
/// order, and that neither reservation nor render failure exposes any bytes.
fn replay(sites: &[Site], bytes: u64, actions: &[Action]) -> Result<Option<u8>> {
    let invalid = || validation("invalid reserved frame ownership continuation");
    let affine = |error| validation(format!("reserved frame allocation ownership: {error:?}"));
    let [Action::Reserve {
        bytes: actual,
        granted,
    }, tail @ ..] = actions
    else {
        return Err(invalid());
    };
    if *actual != bytes || !matches!(sites, SINGLE | PAIRED) {
        return Err(invalid());
    }
    if !granted {
        return tail.is_empty().then_some(Some(2)).ok_or_else(invalid);
    }

    let mut checker = Checker::default();
    checker.enter_scope();
    checker
        .acquire(
            &AdmittedAcquisition { kind: KIND },
            AcquisitionOutcome::Acquired("reserved"),
        )
        .map_err(affine)?;
    let original = checker.use_binding("reserved").map_err(affine)?;
    let mut owner = "reserved";
    let mut remaining = tail;
    for (site, returned) in sites.iter().zip(["after_first", "after_second"]) {
        let [Action::Render {
            site: actual,
            error,
        }, tail @ ..] = remaining
        else {
            return Err(invalid());
        };
        if site != actual {
            return Err(invalid());
        }
        if let Some(error) = error {
            if !ERRORS.contains(error) || !tail.is_empty() {
                return Err(invalid());
            }
            checker.consume(owner, KIND).map_err(affine)?;
            checker.exit_scope().map_err(affine)?;
            return Ok(Some(*error));
        }
        checker.move_to(owner, returned).map_err(affine)?;
        if checker.use_binding(returned).map_err(affine)? != original {
            return Err(invalid());
        }
        owner = returned;
        remaining = tail;
    }
    if remaining != [Action::Convert] {
        return Err(invalid());
    }
    checker.consume(owner, KIND).map_err(affine)?;
    checker.exit_scope().map_err(affine)?;
    Ok(None)
}

fn paths(sites: &[Site], bytes: u64, file_paths: &Value) -> Result<Vec<Value>> {
    let render = |site, error| Action::Render { site, error };
    let mut successful = vec![Action::Reserve {
        bytes,
        granted: true,
    }];
    let mut exits = vec![(
        vec![Action::Reserve {
            bytes,
            granted: false,
        }],
        Some(2),
    )];
    for &site in sites {
        for error in ERRORS {
            let mut failed = successful.clone();
            failed.push(render(site, Some(error)));
            exits.push((failed, Some(error)));
        }
        successful.push(render(site, None));
    }
    successful.push(Action::Convert);
    exits.push((successful, None));
    exits
        .into_iter()
        .map(|(actions, status)| {
            if replay(sites, bytes, &actions)? != status {
                return Err(validation("reserved frame forwarded a different outcome"));
            }
            let file_exit = match actions.last() {
                Some(Action::Reserve { granted: false, .. }) if sites == SINGLE => {
                    Some("single_reservation_denial")
                }
                Some(Action::Reserve { granted: false, .. }) => Some("paired_reservation_denial"),
                Some(Action::Render {
                    site: Site::Single, ..
                }) => Some("single_renderer_failure"),
                Some(Action::Render {
                    site: Site::Helper, ..
                }) => Some("paired_helper_renderer_failure"),
                Some(Action::Render {
                    site: Site::Caller, ..
                }) => Some("paired_caller_renderer_failure"),
                Some(Action::Convert) => None,
                _ => return Err(validation("missing reserved frame terminal outcome")),
            };
            if let Some(exit) = file_exit {
                let expected = file_paths
                    .as_array()
                    .and_then(|paths| {
                        paths.iter().find(|path| {
                            path["terminal"] == exit && path["status"] == json!(status)
                        })
                    })
                    .ok_or_else(|| {
                        validation("reserved dispatch exit has no matching File cleanup path")
                    })?;
                if expected["observed"]["acquired"] != json!(["input"])
                    || expected["observed"]["release_attempts"] != json!(["input"])
                    || expected["observed"]["failed"] != json!([])
                    || expected["observed"]["writes"] != json!([])
                    || expected["observed"]["reads"] != json!(["eof"])
                {
                    return Err(validation(
                        "reserved dispatch failure must release input before stdout acquisition",
                    ));
                }
            }
            Ok(json!({
                "actions": actions,
                "frame_error": status,
                "file_exit": file_exit,
                "may_reach_stdout_after_nonempty_check": status.is_none(),
            }))
        })
        .collect()
}

pub(super) fn check(
    source: &ActiveSource,
    dispatch: &Value,
    slot: &str,
    io: &[ResolvedCall],
    file_paths: &Value,
) -> Result<Value> {
    let invalid = || {
        validation(
            "reserved frame requires both linked dispatch providers in the same Linux publication",
        )
    };
    let storage = &dispatch["reserved_storage"];
    let renderer = &storage["renderer_publication"];
    let validator = &dispatch["validator_publication"];
    let renderer_name = storage["renderer"].as_str().ok_or_else(invalid)?;
    let validator_name = validator["binding"]["name"].as_str().ok_or_else(invalid)?;
    let (namespace, _) = renderer_name.rsplit_once('.').ok_or_else(invalid)?;
    let contract = dispatch["validator"]["reference"]["required_contract_hash"].as_str().ok_or_else(invalid)?;
    let signature = dispatch["validator"]["function_signature_hash"].as_str().ok_or_else(invalid)?;
    let key = llmlang_spg::semantic_identity::interface_hash(validator_name, contract, signature)
        .map_err(validation)?;
    let rendering = &renderer["output"]["subject"];
    let validating = &validator["output"]["subject"];
    let owner = &validator["publication_inputs"]["version_hash"];
    let target = json!({"arch": LINUX_X86_64.0, "os": LINUX_X86_64.1});
    let paired = MAX_ADDITIONAL.checked_mul(2).ok_or_else(invalid)?;
    if storage["status"] != "CHECKED_CALLER_SOURCE"
        || renderer["status"] != "CHECKED_LINKED_RUST"
        || validator["status"] != "CHECKED_LINKED_RUST"
        || renderer["binding"]["name"] != renderer_name
        || validator_name == renderer_name
        || validator_name.rsplit_once('.').map(|(owner, _)| owner) != Some(namespace)
        || validator["binding"]["required_contract_hash"] != contract
        || validator["binding"]["interface_hash"] != key
        || validator["binding"]["interface_hash"] != dispatch["validator"]["interface_hash"]
        || validating["implementation_hash"] != dispatch["validator"]["reference"]["impl_hash"]
        || renderer["binding"]["version_hash"] != *owner
        || validator["binding"]["version_hash"] != *owner
        || rendering["target"] != target
        || validating["target"] != target
        || rendering["rust_sha256"] != validating["rust_sha256"]
        || storage["single_reservation_bytes"] != MAX_ADDITIONAL
        || storage["paired_reservation_bytes"] != paired
        || storage["reservation_failure_status"] != 2
        || rendering["source_capacity"]["required_spare_bytes"] != MAX_ADDITIONAL
        || rendering["source_capacity"]["paired_reservation_bytes_from_empty"] != paired
        || rendering["source_capacity"]["errors"]
            != json!({
                "invalid_frame": INVALID_FRAME, "insufficient_capacity": INSUFFICIENT_CAPACITY,
            })
        || renderer["output"]["digest"]
            != hash(&("llmlang-reserved-renderer-linked-rust/v1", rendering))?
        || validator["output"]["digest"]
            != hash(&("llmlang-ordinary-validator-linked-output/v1", validating))?
    {
        return Err(invalid());
    }
    let version = &validator["publication_inputs"]["imports"][format!("{slot}:native_package")];
    let append = &rendering["source_capacity"]["append"]["binding"];
    let provider_inputs = append["provider_inputs_hash"]
        .as_str()
        .ok_or_else(invalid)?;
    if version.as_str().is_none()
        || append["interface"]["version_hash"] != *version
        || io.iter().any(|call| {
            call.binding.as_ref().is_none_or(|binding| {
                *version != binding.interface.version_hash
                    || binding.provider_inputs_hash.as_deref() != Some(provider_inputs)
            })
        })
    {
        return Err(invalid());
    }
    let mut receipt = json!({
        "status": "CHECKED_CONDITIONAL",
        "source_hash": source.source_hash,
        "compiler_version_hash": owner,
        "stdlib_provider_inputs_hash": provider_inputs,
        "rust_sha256": validating["rust_sha256"],
        "validator_receipt": validator["output"]["digest"],
        "renderer_receipt": renderer["output"]["digest"],
        "single": paths(SINGLE, MAX_ADDITIONAL, file_paths)?,
        "paired": paths(PAIRED, paired, file_paths)?,
    });
    receipt["query_hash"] = json!(hash(&(
        "llmlang-reserved-frame-dispatch-ownership/v1",
        &receipt
    ))?);
    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_dispatch_refuses_reordered_or_extra_owner_uses() {
        let bytes = MAX_ADDITIONAL * 2;
        let granted = Action::Reserve {
            bytes,
            granted: true,
        };
        let denied = Action::Reserve {
            bytes,
            granted: false,
        };
        let helper = Action::Render {
            site: Site::Helper,
            error: None,
        };
        let caller = Action::Render {
            site: Site::Caller,
            error: None,
        };
        let failed = Action::Render {
            site: Site::Helper,
            error: Some(INVALID_FRAME),
        };
        let convert = Action::Convert;
        assert_eq!(
            replay(PAIRED, bytes, &[granted, helper, caller, convert]).unwrap(),
            None
        );
        assert_eq!(replay(PAIRED, bytes, &[denied]).unwrap(), Some(2));
        assert_eq!(
            replay(PAIRED, bytes, &[granted, failed]).unwrap(),
            Some(INVALID_FRAME)
        );
        for mutant in [
            &[denied, helper][..],
            &[granted, caller, helper, convert],
            &[granted, helper, convert],
            &[granted, helper, caller, convert, convert],
            &[granted, failed, caller],
            &[granted, failed, convert],
        ] {
            assert!(replay(PAIRED, bytes, mutant).is_err());
        }
    }

    #[test]
    fn reserved_dispatch_requires_matching_file_exit() -> Result<()> {
        let mut file_paths = json!(super::super::checked_paths()?);
        let bytes = MAX_ADDITIONAL * 2;
        assert_eq!(paths(PAIRED, bytes, &file_paths)?.len(), 6);
        let denial = file_paths
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|path| path["terminal"] == "paired_reservation_denial")
            .unwrap();
        denial["observed"]["release_attempts"] = json!(["output", "input"]);
        assert!(paths(PAIRED, bytes, &file_paths).is_err());
        Ok(())
    }
}
