//! Rebind candidate evidence across named staging and actual native assembly.
//! Checked comparison evidence does not fulfill the production proof gate.

use super::{
    ordinary_control_coverage::CheckedControl,
    ordinary_named_record::CheckedRecord,
    ordinary_named_replay::resolve,
    ordinary_native_assembly::CheckedAssembly,
};
use crate::{
    frame_validator::{self, ordinary_call_inventory::reopened_calls, ordinary_vir_preflight},
    hash, native, unified_source, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::frame_validator::ORDINARY_BODY_HASH,
    named_function_text::ordinary_validator::{decode_candidate, CandidateScope, OWNER},
    FunctionSignature,
};
use serde_json::{json, Value};

const DOMAIN: &str = "llmlang-ordinary-validator-blocked-verification-receipt/v12";

pub(super) struct CheckedStage(Value);

pub(super) fn check_staged(
    staged: &CheckedRecord,
    signature: &FunctionSignature,
    package: &Package,
    providers: &[crate::obligations::ResolvedCall; 4],
) -> Result<CheckedStage> {
    let target = native::LINUX_X86_64;
    let scope = CandidateScope {
        owner: OWNER,
        manifest: &package.manifest,
        target,
    };
    let function = decode_candidate(scope, staged.bytes(), |reference| {
        resolve(package, providers, reference)
    })
    .map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    let text = &function
        .named_text
        .as_ref()
        .ok_or_else(|| validation("staged validator lacks exact named text"))?
        .text;

    let mut fixture = package.clone();
    let staged_signature = fixture
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    if staged_signature != function.function_signature_hash {
        return Err(validation(
            "staged validator signature does not match the proof subject",
        ));
    }

    // Replay source verification and bind its result to the named record.
    // Native correspondence and production admission remain separate checks.
    let projection = match unified_source::reference_ir(&fixture, &row) {
        Ok(_) => {
            return Err(validation(
                "ordinary validator proof projection changed and requires fresh policy review",
            ))
        }
        Err(error) => error,
    };
    if projection.code != "ValidationFailed" || projection.message != frame_validator::ordinary_vir::PROOF_GAP {
        return Err(validation(format!(
            "unexpected ordinary validator proof projection outcome: {}",
            projection.message
        )));
    }
    let vir = &projection.verification.as_deref()
        .ok_or_else(|| validation("ordinary validator proof refusal lacks its whole-body VIR"))?
        ["projection"];
    if vir["status"] != "PROJECTED" || vir["obligation_sites"]["provider_conformance_and_return"] != 5
        || vir["obligation_sites"]["loop_decrease"] != 2 || vir["obligation_sites"]["boolean_outcome"] != 14
        || vir["entry"]["value"]["loan"]["shared_argument"] != 0
    {
        return Err(validation("ordinary validator whole-body VIR lost its entry, calls, loops or returns"));
    }
    llmlang_spg::check_hash(vir["digest"].as_str().unwrap_or_default()).map_err(validation)?;
    let correspondence = &vir["correspondence"];
    if correspondence["status"] != "CHECKED_ORDERED_CORRESPONDENCE"
        || correspondence["entry_and_record_geometry"] != "CHECKED"
    {
        return Err(validation("ordinary validator lost ordered source correspondence"));
    }
    llmlang_spg::check_hash(correspondence["digest"].as_str().unwrap_or_default()).map_err(validation)?;
    let transitions = &vir["dispatch_transition"];
    if transitions["status"] != "CHECKED_CONDITIONAL_TRANSITIONS"
        || transitions["checked"]["checked_ordered_arms"] != 25
    {
        return Err(validation("ordinary validator lost checked dispatch transitions"));
    }
    llmlang_spg::check_hash(transitions["digest"].as_str().unwrap_or_default()).map_err(validation)?;
    let entry = &vir["entry_composition"];
    if entry["status"] != "CHECKED_ENTRY_COMPOSITION"
        || entry["checked"]["visible_values_at_entry"] != 0
    {
        return Err(validation("ordinary validator lost its base case and record composition"));
    }
    llmlang_spg::check_hash(entry["digest"].as_str().unwrap_or_default()).map_err(validation)?;
    let rust = &vir["rust_emission"];
    if rust["status"] != "CHECKED_CANDIDATE_ITEM"
        || rust["checked"]["provider_calls"] != 5
        || rust["checked"]["stores"] != 3
        || rust["checked"]["loops"] != 2
        || rust["checked"]["returns"] != 14
    {
        return Err(validation("ordinary validator lost its checked Rust candidate"));
    }
    for field in ["digest", "item_digest"] {
        llmlang_spg::check_hash(rust[field].as_str().unwrap_or_default()).map_err(validation)?;
    }
    let source = &vir["source_verification"];
    if source["status"] != "CHECKED_SOURCE"
        || source["deductions"]["record_entries"] != 32_896
        || source["deductions"]["layout_continuations"] != 256
    {
        return Err(validation("ordinary validator lost its checked source deductions"));
    }
    llmlang_spg::check_hash(source["digest"].as_str().unwrap_or_default()).map_err(validation)?;
    let authoring = frame_validator::require_source_verification(
        OWNER,
        package,
        signature,
        text,
        &function.provided_contract_hash,
        target,
    )
    .expect_err("scoped ordinary validator staging remains outside the production authoring gate");
    let diagnostic = authoring.verification.as_deref().ok_or_else(|| {
        validation("ordinary validator authoring refusal lacks its typed prefix diagnostic")
    })?;
    let authoring_subject = &diagnostic["frame_validator"];
    let diagnostic_record = ordinary_vir_preflight::record_digest(staged.bytes())?;
    let sites = reopened_calls(&function.canonical_body)?;
    if &frame_validator::resolve_providers(package, &function.provided_contract_hash, &sites)?
        != providers
    {
        return Err(validation(
            "ordinary validator call inventory disagrees with its selected providers",
        ));
    }
    let extent = &authoring_subject["vir_prefix"]["extent_obligation"];
    let extent_query = extent["query_digest"]
        .as_str()
        .ok_or_else(|| validation("missing ordinary validator extent obligation identity"))?;
    llmlang_spg::check_hash(extent_query).map_err(validation)?;
    if extent["status"] != "CHECKED_CONDITIONAL"
        || extent["check_rule"] != llmlang_spg::canonical_ast::frame_validator::vir_prefix::extent::RULE
        || authoring.code != "InvalidArguments"
        || authoring_subject["status"] != "REQUIRES_WHOLE_BODY_VERIFICATION"
        || authoring_subject["owner"] != OWNER
        || authoring_subject["target"] != json!({"arch": target.0, "os": target.1})
        || authoring_subject["language_version"] != package.manifest.language_version
        || authoring_subject["language_component_registry_digest"]
            != package.manifest.language_component_registry_digest
        || authoring_subject["implementation_hash"] != function.impl_hash
        || authoring_subject["body_hash"] != function.body_hash
        || authoring_subject["function_signature_hash"] != function.function_signature_hash
        || authoring_subject["provided_contract_hash"] != function.provided_contract_hash
        || authoring_subject["canonical_record_digest"] != diagnostic_record
        || authoring_subject["call_sites"]
            != json!(ordinary_vir_preflight::call_site_diagnostics(&sites))
        || authoring_subject["providers"]
            != json!(ordinary_vir_preflight::provider_diagnostics(
                package, providers
            ))
        || &authoring_subject["whole_body_boundary"]["projection"] != vir
        || authoring_subject["whole_body_boundary"]["proof"] != json!({
            "status": "REFUSED",
            "code": projection.code,
            "message": projection.message,
        })
        || authoring_subject["whole_body_boundary"]["storage"]["status"] != "REFUSED"
        || authoring_subject["vir_prefix"]["status"] != "STRUCTURAL_PROJECTION"
        || authoring_subject["vir_prefix"]["schema_version"] != 5
    {
        return Err(validation(
            "ordinary validator authoring gate changed and requires fresh policy review",
        ));
    }

    Ok(CheckedStage(json!({
        "owner": OWNER,
        "target": target,
        "language_version": package.manifest.language_version,
        "registry": package.manifest.language_component_registry_digest,
        "implementation": function.impl_hash,
        "signature": function.function_signature_hash,
        "body": function.body_hash,
        "provided_contract": function.provided_contract_hash,
        "named_source": hash(text)?,
        "canonical_record": hash(&staged.bytes())?,
        "diagnostic_record": diagnostic_record,
        "checked_extent_obligation": extent_query,
        "production_policy": {
            "authoring": authoring.message,
            "proof_status": "MISSING_ORDINARY_LINKAGE_AND_PUBLICATION_EVIDENCE",
            "verification_ir": vir["digest"],
            "ordered_correspondence": correspondence["digest"],
            "dispatch_transition": transitions["digest"],
            "entry_composition": entry["digest"],
            "source_vcs": source["digest"],
            "rust_candidate_correspondence": rust["digest"],
            "rust_item": rust["item_digest"],
            "diagnostic_first_unprojected_path":
                authoring_subject["vir_prefix"]["first_unprojected_statement"],
            "proof_gap": projection.message,
        },
    })))
}

fn attach(stage: &Value, control: &CheckedControl, native: &CheckedAssembly) -> Result<Value> {
    if stage["implementation"] != native.implementation
        || stage["signature"] != native.signature
        || stage["body"] != ORDINARY_BODY_HASH
        || stage["body"] != control.body
        || stage["body"] != native.body
        || stage["named_source"] != native.named_source
        || stage["production_policy"]["rust_item"] != native.rust_item
    {
        return Err(validation(
            "ordinary validator staging, control and native subjects differ",
        ));
    }
    Ok(json!({
        "stage": stage,
        "conditional_source": {
            "control_query": control.query,
            "layout_normal_return_query": control.layout_source_totality,
        },
        "native_assembly": {
            "assembly_query": native.query,
            "provider_rust_query": native.provider_rust,
            "rust_input": native.rust_input,
            "checked_rust_item": native.rust_item,
        },
        "status": "BLOCKED",
    }))
}

fn seal(subject: Value) -> Result<Value> {
    Ok(json!({
        "subject_digest": hash(&(DOMAIN, &subject))?,
        "subject": subject,
    }))
}

fn replay(raw: &[u8], live_subject: &Value) -> Result<()> {
    let claimed = llmlang_spg::decode_object(raw).map_err(validation)?;
    if claimed != seal(live_subject.clone())?
        || llmlang_spg::encode_object(&claimed).map_err(validation)? != raw
    {
        return Err(validation(
            "ordinary validator evidence receipt is stale or changed",
        ));
    }
    Ok(())
}

pub(super) fn check(
    stage: &CheckedStage,
    staged: &CheckedRecord,
    signature: &FunctionSignature,
    control: &CheckedControl,
    native: &CheckedAssembly,
    package: &Package,
    providers: &[crate::obligations::ResolvedCall; 4],
) -> Result<()> {
    let receipt = seal(attach(&stage.0, control, native)?)?;
    let raw = llmlang_spg::encode_object(&receipt).map_err(validation)?;

    // Reopen the staged wire and check its actual assembly subject again.
    // An intact cache digest alone cannot authorize a claim.
    let current = check_staged(staged, signature, package, providers)?;
    let current = attach(&current.0, control, native)?;
    replay(&raw, &current)?;
    for (path, replacement) in [
        ("/status", "VERIFIED"),
        ("/stage/owner", "stdlib"),
        ("/stage/canonical_record", "another stored row"),
        ("/stage/diagnostic_record", "another diagnostic wire record"),
        ("/stage/checked_extent_obligation", "another typed extent obligation"),
        ("/stage/production_policy/proof_status", "VERIFIED"),
        ("/stage/production_policy/verification_ir", "stale VIR digest"),
        ("/stage/production_policy/ordered_correspondence", "stale correspondence digest"),
        ("/stage/production_policy/dispatch_transition", "stale dispatch transition digest"),
        ("/stage/production_policy/entry_composition", "stale entry composition digest"),
        ("/stage/production_policy/source_vcs", "stale source verification digest"),
        (
            "/conditional_source/layout_normal_return_query",
            "stale layout proof",
        ),
        ("/stage/production_policy/rust_candidate_correspondence", "stale Rust candidate digest"),
        ("/stage/production_policy/rust_item", "stale checked Rust item"),
        ("/native_assembly/checked_rust_item", "stale linked Rust item"),
        ("/native_assembly/rust_input", "changed Rust output"),
        (
            "/native_assembly/provider_rust_query",
            "stale selected provider facts",
        ),
    ] {
        let mut changed = current.clone();
        *changed
            .pointer_mut(path)
            .expect("exact ordinary receipt control path") = json!(replacement);
        let forged = seal(changed)?;
        let wire = llmlang_spg::encode_object(&forged).map_err(validation)?;
        assert!(replay(&wire, &current).is_err());
    }
    println!(
        "Blocked ordinary validator verification receipt {}",
        receipt["subject_digest"]
    );
    Ok(())
}
