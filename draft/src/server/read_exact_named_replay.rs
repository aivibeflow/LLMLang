//! Versioned replay of the authored read_exact shape and existing conditional evidence.

use super::{return_layout, ARCHIVE_READ, PREFIX, READ_INTERFACE, READ_SIGNATURE};
use crate::{hash, native, read_prefix, validation, Program, Result};
use llmlang_spg::{
    canonical_ast::{file_transfer::FileTransfer, DirectCall},
    named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction,
    FunctionSignature,
};
use serde_json::{json, Value};

const VERSION: u32 = 1;
const DOMAIN: &str = "llmlang-read-exact-named-replay/v1";
const PLAIN: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

struct Replay<'a> {
    owner: &'a Program,
    reader: &'a DirectCall,
    source: &'a Value,
    source_query: &'a str,
    signature: FunctionSignature,
    transfer: FileTransfer,
    context: Value,
}

impl Replay<'_> {
    /// Recover the exact typed body before comparing the evidence identity.
    fn issue(&self, named: &NamedFunctionText) -> Result<Value> {
        let body = named
            .replay_file_read_exact_candidate(
                &self.owner.manifest,
                &self.signature,
                self.reader,
                &self.transfer,
            )
            .map_err(validation)?;
        if named.text != self.source["candidate_source"] {
            return Err(validation(
                "named read_exact differs from its checked source loop",
            ));
        }
        let mut row = self.context.clone();
        row["named"] = serde_json::to_value(named)?;
        row["typed_candidate"] = body;
        row["source_query_hash"] = json!(self.source_query);
        row["query_hash"] = json!(hash(&(DOMAIN, &row))?);
        Ok(row)
    }

    /// Reject stale or altered receipts after independently reconstructing the typed loop.
    fn check(&self, row: &Value) -> Result<()> {
        let named = serde_json::from_value(row["named"].clone())?;
        if self.issue(&named)? != *row {
            return Err(validation(
                "read_exact named replay does not match its exact evidence",
            ));
        }
        Ok(())
    }
}

/// Replay evidence issued only after the exact cold named checks.
pub(super) struct CheckedNamed(Value);

impl CheckedNamed {
    pub(super) fn evidence(&self) -> &Value {
        &self.0
    }
}

/// Author and cold-replay a comparison-only named receipt over the checked current Linux closure.
pub(super) fn check(
    owner: &Program,
    receipt_sha256: &str,
    reader: &DirectCall,
    provider: &read_prefix::NativeFileTransfer,
    source: &Value,
    source_query: &str,
    layout: &Value,
) -> Result<CheckedNamed> {
    let fail =
        || validation("read_exact named replay changed its checked source, reader or layout");
    let authored = super::checked_authored_source(owner)?;
    let named = NamedFunctionText::project_file_read_exact_candidate(
        &owner.manifest,
        &authored.text,
        &authored.signature,
        reader.clone(),
    )
    .map_err(validation)?;
    let (transfer, reader_row) = super::selected_reader(owner, reader)?;
    let mut package = owner.package();
    let inputs = owner.publication_inputs()?;
    if super::checked_loop_evidence(
        owner,
        receipt_sha256,
        reader,
        provider,
        &authored.archive_body_hash,
        &named.text,
        &authored.signature.typed,
    )? != *source
        || hash(&("llmlang-read-exact-candidate-loop/v1", source))? != source_query
        || return_layout::check(&package, &authored.signature.typed, reader_row)? != *layout
    {
        return Err(fail());
    }
    let (edge, expected) = provider.obligation(&package, &reader.impl_hash, PREFIX)?;
    if package.tables["verification_obligations"].get(&edge) != Some(&expected) {
        return Err(fail());
    }
    let signature_hash = package
        .stage_function_signature(&authored.signature.typed)
        .map_err(validation)?;
    let context = json!({
        "version": VERSION,
        "status": "CHECKED_NAMED_COMPARISON",
        "target": native::LINUX_X86_64,
        "owner": inputs,
        "language_version": owner.manifest.language_version,
        "registry": owner.manifest.language_component_registry_digest,
        "candidate_signature_hash": signature_hash,
        "reader": {"local_call": reader, "public_interface": READ_INTERFACE,
            "signature_hash": READ_SIGNATURE, "stored_wrapper_obligation": edge,
            "conditional_query_hash": provider.evidence["query_hash"]},
        "layout_query_hash": layout["query_hash"],
        "production_spg_admission": "pending",
        "errno_frame": "unproved",
        "termination": "unproved",
    });
    let replay = Replay {
        owner,
        reader,
        source,
        source_query,
        signature: authored.signature,
        transfer,
        context,
    };
    let issued = replay.issue(&named)?;
    let persisted: Value = serde_json::from_slice(&serde_json::to_vec(&issued)?)?;
    replay.check(&persisted)?;
    assert!(SemanticFunction::new(
        &signature_hash,
        issued["typed_candidate"].clone(),
        PLAIN,
        "x86_64",
        "linux"
    )
    .is_err());

    // A fresh checksum cannot authorize changed source, pins, conclusions or evidence.
    let reject = |mut forged: Value| -> Result<()> {
        forged
            .as_object_mut()
            .expect("named read_exact query")
            .remove("query_hash");
        forged["query_hash"] = json!(hash(&(DOMAIN, &forged))?);
        assert!(replay.check(&forged).is_err());
        Ok(())
    };
    for (before, after) in [
        (reader.impl_hash.as_str(), ARCHIVE_READ),
        ("transferred as USize ..", "0 as USize .."),
        ("transferred < length", "transferred <= length"),
        ("UnexpectedEof", "WriteZero"),
        ("=> continue", "=> return Ok (())"),
    ] {
        let text = named.text.replacen(before, after, 1);
        assert_ne!(text, named.text, "{before}");
        let mut forged = issued.clone();
        forged["named"]["text"] = json!(text);
        reject(forged)?;
    }
    let mut forged = issued.clone();
    forged["typed_candidate"]["body"]["branches"]
        .as_array_mut()
        .expect("ordered reader branches")
        .swap(0, 1);
    reject(forged)?;
    for (field, value) in [
        ("version", json!(VERSION + 1)),
        ("source_query_hash", json!("0".repeat(64))),
        ("layout_query_hash", json!("0".repeat(64))),
        ("errno_frame", json!("preserved")),
    ] {
        let mut forged = issued.clone();
        forged[field] = value;
        reject(forged)?;
    }
    Ok(CheckedNamed(issued))
}
