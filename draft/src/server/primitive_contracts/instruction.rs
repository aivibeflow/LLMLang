//! Pending C1-C7 records are a separate namespace. A proposal never enters
//! the proof model map. Only the toolchain can supply a reviewed receipt.
use super::*;
use crate::validation;
use sha2::{Digest, Sha256};

fn registry() -> Result<&'static Value> {
    static MODELS: OnceLock<std::result::Result<Value, String>> = OnceLock::new();
    MODELS
        .get_or_init(|| {
            serde_json::from_str(include_str!("instruction_proposals.json"))
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(validation)
}

pub(crate) fn require_binding(id: &str, interface: &str) -> Result<()> {
    if registry()?["providers"][id]["interface_hash"] != interface {
        return Err(validation("unregistered builtin instruction binding"));
    }
    Ok(())
}

// No author-supplied path, environment flag or package metadata is authority.
// The digest covers the exact C1-C7 evidence and executable, not just a model.
const LINKED_RECORDS: &[LinkedReceipt<'static>] = &[];
const REVIEWED_RECEIPTS: &[&str] = &[];

#[derive(Serialize)]
struct LinkedReceipt<'a> {
    model: &'a str,
    executable: &'a str,
    build_inputs: &'a str,
    decoder: &'a str,
    compiler_transitions: &'a str,
    feature_dominance: &'a str,
    isa_review: &'a str,
}

fn select<'a>(
    proposal: &'a Value,
    linked: Option<(&LinkedReceipt<'_>, &[u8], &str)>,
) -> Result<Option<&'a Value>> {
    let Some((receipt, image, build)) = linked else {
        return Ok(None);
    };
    if !image.starts_with(b"\x7fELF\x02\x01")
        || image.get(18..20) != Some(&[62, 0])
        || receipt.executable != format!("{:x}", Sha256::digest(image))
        || receipt.model != hash(proposal)?
        || receipt.build_inputs != build
        || [
            build,
            receipt.decoder,
            receipt.compiler_transitions,
            receipt.feature_dominance,
            receipt.isa_review,
        ]
        .iter()
        .any(|pin| llmlang_spg::check_hash(pin).is_err())
    {
        return Err(validation("stale or incomplete instruction receipt"));
    }
    let digest = hash(&("llmlang-reviewed-linked-instruction/v1", receipt))?;
    Ok(REVIEWED_RECEIPTS
        .contains(&digest.as_str())
        .then_some(&proposal["entry"]))
}

pub(super) fn pending(
    package: &Package,
    row: &Value,
    target: &Value,
    runtime: &str,
    primitives: &BTreeSet<String>,
    edges: &BTreeMap<&str, Vec<&str>>,
) -> Result<Option<Value>> {
    let db = registry()?;
    let id = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing instruction pin"))?;
    let Some(entry) = db["providers"].get(id) else {
        return Ok(None);
    };
    let callees = edges
        .get(id)
        .into_iter()
        .flatten()
        .copied()
        .collect::<BTreeSet<_>>();
    let body = &row["canonical_body"]["body"];
    if db["schema"] != "llmlang-pending-instruction-models/v1"
        || db["target"] != *target
        || db["runtime"] != runtime
        || db["language"] != package.manifest.language_version
        || db["component_registry"] != package.manifest.language_component_registry_digest
        || entry["body"] != row["body_hash"]
        || entry["signature"] != row["function_signature_hash"]
        || entry["contract"] != row["provided_contract_hash"]
        || entry["boundaries"] != json!(primitives)
        || entry["callees"] != json!(callees)
        || entry["operands"] != body["parameters"]
        || entry["result_type"] != body["result"]
        || row["arch"] != target["arch"]
        || row["os"] != target["os"]
    {
        return Err(validation(
            "instruction proposal does not match selected context",
        ));
    }
    let proposal = json!({"schema":db["schema"],"target":target,"implementation":id,
        "language":db["language"],"component_registry":db["component_registry"],"runtime":runtime,
        "model_sha256":db["model_sha256"],"frame":db["frame"],"entry":entry});
    // Source verification precedes linking. It cannot establish C6/C7.
    if select(&proposal, None)?.is_some() {
        return Err(validation("unexpected source-only instruction authority"));
    }
    Ok(Some(
        json!({"proposal":proposal,"proposal_sha256":hash(&proposal)?,
        "approval":"PENDING","linked_receipt":null,"outcome_selected":false}),
    ))
}

// Build-time selection consumes the actual emitter closure. Only a final
// executable may use a linked receipt. An rlib can be linked many ways.
pub(crate) fn linked(
    package: &Package,
    output: &native::Output,
    inputs: &Value,
    image_path: &std::path::Path,
) -> Result<Option<Value>> {
    let db = registry()?;
    let mut roots = BTreeSet::new();
    let mut edges = BTreeMap::new();
    for (id, calls) in &output.calls {
        if db["providers"].get(id).is_some() {
            roots.insert(id.as_str());
            edges.insert(
                id.as_str(),
                calls.iter().map(|c| c.callee_impl_hash.as_str()).collect(),
            );
        }
    }
    if roots.is_empty() {
        return Ok(None);
    }
    let boundaries = super::resolve(package, &roots, &edges, native::LINUX_X86_64)?;
    if !boundaries.missing.is_empty() {
        return Err(validation("missing instruction proposal at build"));
    }
    let build = hash(inputs)?;
    let image = if output.executable {
        Some(std::fs::read(image_path)?)
    } else {
        None
    };
    let mut selections = BTreeMap::new();
    for id in roots {
        let record = boundaries
            .rows
            .iter()
            .find(|r| r["implementation_hash"] == id && r["primitive"] == "register_asm")
            .ok_or_else(|| validation("missing selected instruction"))?;
        let review = &record["primitive_contract"]["instruction_review"];
        let proposal = &review["proposal"];
        let model = hash(proposal)?;
        if review["proposal_sha256"] != model || proposal["entry"] != db["providers"][id] {
            return Err(validation("wrong instruction proposal"));
        }
        let mut status = json!({"proposal_sha256":model,"outcome_selected":false,
            "status":if output.executable{"MISSING_LINKED_APPROVAL"}else{"NOT_FINAL_EXECUTABLE"}});
        if let Some(bytes) = image.as_deref() {
            // Multiple final builds can share a wrapper. The toolchain
            // must pin a reviewed receipt for this exact build and image.
            let mut candidates = LINKED_RECORDS
                .iter()
                .filter(|r| r.model == model && r.build_inputs == build);
            if let Some(receipt) = candidates.next() {
                if candidates.next().is_some() {
                    return Err(validation("ambiguous linked instruction receipt"));
                }
                if let Some(entry) = select(proposal, Some((receipt, bytes, &build)))? {
                    status = json!({"proposal_sha256":model,"outcome_selected":true,"status":"ASSUMED",
                        "receipt":receipt,"outcome":entry["outcome"]});
                }
            }
        }
        selections.insert(id, status);
    }
    Ok(Some(
        json!({"build_inputs_sha256":build,"providers":selections}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn instruction_selection_fails_closed() -> Result<()> {
        let db = registry()?;
        let entries = db["providers"].as_object().unwrap();
        assert_eq!(entries.len(), 13);
        assert_eq!(
            entries
                .values()
                .map(|v| v["boundaries"].as_array().unwrap().len())
                .sum::<usize>(),
            21
        );
        let image = b"\x7fELF\x02\x01............\x3e\0";
        let pin = "1".repeat(64);
        for (id, entry) in entries {
            require_binding(id, entry["interface_hash"].as_str().unwrap())?;
            assert!(require_binding(id, &pin).is_err());
            let proposal = json!({"entry":entry,"target":db["target"],"runtime":db["runtime"]});
            let digest = hash(&proposal)?;
            let executable = format!("{:x}", Sha256::digest(image));
            let receipt = LinkedReceipt {
                model: &digest,
                executable: &executable,
                build_inputs: &pin,
                decoder: &pin,
                compiler_transitions: &pin,
                feature_dominance: &pin,
                isa_review: &pin,
            };
            let linked = Some((&receipt, image.as_slice(), pin.as_str()));
            assert!(select(&proposal, None)?.is_none());
            assert!(select(&proposal, linked)?.is_none());
            for field in [
                "forms",
                "feature",
                "capability",
                "operands",
                "contract",
                "callees",
                "outcome",
                "signature",
            ] {
                let mut altered = proposal.clone();
                altered["entry"][field] = Value::Null;
                assert!(select(&altered, linked).is_err());
            }
            for field in ["runtime", "target"] {
                let mut altered = proposal.clone();
                altered[field] = Value::Null;
                assert!(select(&altered, linked).is_err());
            }
            let mut changed = image.to_vec();
            changed.push(0);
            assert!(select(&proposal, Some((&receipt, &changed, &pin))).is_err());
            assert!(select(&proposal, Some((&receipt, image, "other"))).is_err());
            let missing = LinkedReceipt {
                feature_dominance: "",
                ..receipt
            };
            assert!(select(&proposal, Some((&missing, image, &pin))).is_err());
        }
        Ok(())
    }
}
