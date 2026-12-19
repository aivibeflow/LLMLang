//! Conditional call evidence for the privately emitted owned Linux File close.

use super::{checked_release, AcquisitionOutcome, AdmittedAcquisition, Checker, Error};
use crate::{
    changes, hash, native,
    obligations::{self, ResolvedCall},
    syscall_contracts, validation, Result,
};
use llmlang_spg::{
    canonical_ast::{file_release::FileRelease, PackageCall},
    semantic_identity::SemanticFunction,
    structure_layout::ExactLayout,
    Manifest,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, File, ItemFn};

/// Exact source-independent inputs from cold File cleanup and provider replay.
pub(crate) struct Evidence<'a> {
    pub manifest: &'a Manifest,
    pub file: &'a File,
    pub layout: &'a ExactLayout,
    pub selection: &'a Value,
    pub cleanup: &'a str,
    pub cleanup_body: &'a FileRelease,
    pub resolved_close: &'a ResolvedCall,
    pub resolved_raw: &'a ResolvedCall,
    pub provider: &'a Value,
    pub replayed: &'a Value,
    pub publication_inputs: &'a Value,
}

impl Evidence<'_> {
    /// Bind the separately checked owned caller and its affine exits to its own call obligation.
    pub(crate) fn check(&self, candidate: &SemanticFunction, item: &ItemFn) -> Result<Value> {
        candidate.validate().map_err(validation)?;
        let named = candidate
            .named_text
            .as_ref()
            .and_then(|text| text.scalar_signature.as_deref())
            .ok_or_else(|| validation("owned File close requires named source and signature"))?;
        llmlang_spg::resolve_function_signature(
            self.manifest,
            &candidate.function_signature_hash,
            named,
        )
        .map_err(validation)?;
        let node = &candidate.canonical_body["body"];
        let reference: PackageCall = serde_json::from_value(node["close"]["reference"].clone())?;
        let record = self.layout.declaration_hash();
        let type_hash = self.layout.type_hash().map_err(validation)?;
        if (candidate.arch.as_str(), candidate.os.as_str()) != native::LINUX_X86_64
            || node["kind"] != "file_close"
            || node["receiver"]["record_impl_hash"] != record
            || self.selection["impl_hash"] != self.cleanup
            || self.selection["type_hash"] != type_hash
            || self.selection["layout_hash"] != self.layout.layout_hash()
            || self.cleanup_body.record_impl_hash != record
            || node["field"] != self.cleanup_body.field
            || reference != self.cleanup_body.close
        {
            return Err(validation(
                "owned close requires the selected File and its exact close interface",
            ));
        }
        let close = self.resolved_close;
        let raw = self.resolved_raw;
        let binding = close
            .binding
            .as_ref()
            .ok_or_else(|| validation("missing owned File close binding"))?;
        let version = pin(&self.publication_inputs["version_hash"])?;
        let inputs =
            obligations::dependent_provider_inputs(version, &self.publication_inputs["imports"])?;
        let prior = &self.provider;
        let reviewed = &prior["provider_evidence"];
        let effect = &reviewed["correspondence"]["conditional_descriptor"];
        let empty = changes::contract_identity(
            self.manifest,
            "function",
            &Value::Null,
            std::iter::empty(),
        )?;
        if candidate.provided_contract_hash != empty
            || close.required_contract_hash != empty
            || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
            || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
            || binding.interface.name != reference.qualified_interface
            || binding.interface.interface_hash != reference.required_interface_hash
            || binding.interface.required_contract_hash != reference.required_contract_hash
            || close.required_contract_hash != reference.required_contract_hash
            || binding.interface.version_hash != version
            || binding.provider_inputs_hash.as_deref() != Some(inputs.as_str())
            || prior["status"] != "CONDITIONAL"
            || prior["caller_impl_hash"] != self.cleanup
            || prior["call_compatibility"]["status"] != "CHECKED_CONDITIONAL"
            || prior["release"] != serde_json::to_value(close)?
            || prior["primitive_call"] != serde_json::to_value(raw)?
            || reviewed != self.replayed
            || reviewed["status"] != "CONDITIONAL"
            || reviewed["implementation_hash"] != close.callee_impl_hash
            || effect["primitive_implementation_hash"] != raw.callee_impl_hash
            || !syscall_contracts::is_recorded_close_effect(effect)?
        {
            return Err(validation(
                "owned close requires the exact rule-free and conditionally reviewed close closure",
            ));
        }

        checked_release::check_native(self.file, self.cleanup, self.cleanup_body, close)?;
        let raw_return = checked_release::check_native_close(
            self.file,
            &close.callee_impl_hash,
            &raw.callee_impl_hash,
        )?;
        if prior["checked_close_return"]["body_check_hash"] != raw_return {
            return Err(validation(
                "owned close provider differs from its verified Rust return",
            ));
        }
        let emitted = check_item(node, &close.callee_impl_hash, item)?;
        let (obligation_hash, row) = obligations::compatibility_row(
            self.manifest,
            &candidate.impl_hash,
            &candidate.provided_contract_hash,
            &empty,
            close,
        )?;
        let primitive = reviewed["primitive_contract_hash"]
            .as_str()
            .and_then(|value| value.strip_prefix("sha256:"))
            .ok_or_else(|| validation("missing reviewed raw close contract digest"))?;
        llmlang_spg::check_hash(primitive).map_err(validation)?;
        let query = json!({
            "target": native::LINUX_X86_64, "obligation": row,
            "body_hash": candidate.body_hash, "function_signature_hash": candidate.function_signature_hash,
            "file": {"record": record, "type": type_hash, "layout": self.layout.layout_hash()},
            "close": close, "raw": raw, "close_inputs": self.publication_inputs,
            "close_query": pin(&reviewed["query_hash"])?,
            "close_catalog": pin(&reviewed["correspondence"]["catalog_digest"])?,
            "primitive_contract": reviewed["primitive_contract_hash"],
            "cleanup_query": pin(&prior["query_hash"])?,
            "cleanup_rust_query": pin(&prior["rust_comparison"]["query_hash"])?,
            "close_rust_return_check": raw_return,
            "caller_rust_hash": hash(&("llmlang-owned-close-rust/v1", &emitted))?,
            "paths": returning_paths()?,
            "trusted_operations": ["Rust owned move and Drop", "exclusive borrow", "core::mem::replace", "I32 to U32 conversion"],
        });
        Ok(json!({
            "status": "CHECKED_CONDITIONAL", "method": "owned_close_case_split",
            "row": row, "obligation_hash": obligation_hash, "query": query,
            "query_hash": hash(&("llmlang-owned-close-compatibility/v1", &query))?,
        }))
    }
}

/// Read a checked evidence identity before including it in the owned query.
fn pin(value: &Value) -> Result<&str> {
    let pin = value
        .as_str()
        .ok_or_else(|| validation("missing exact owned close evidence identity"))?;
    llmlang_spg::check_hash(pin).map_err(validation)?;
    Ok(pin)
}

/// Match the full emitted caller, including its result channels and exact resolved provider.
fn check_item(node: &Value, provider: &str, item: &ItemFn) -> Result<String> {
    let provider = native::source_symbol(provider);
    let record = format_ident!("Record_{}", pin(&node["receiver"]["record_impl_hash"])?);
    let error = format_ident!("Constant_{}", pin(&node["error"]["constant_hash"])?);
    let expected: ItemFn = parse_quote! {
        fn checked_owned_close(mut file: #record) -> Result<Result<(), #error>, LlmlangError> {
            let mut status = 0i64;
            file.__llmlang_resource_release_checked(|fd| {
                status = #provider(fd as u32)?;
                Ok(status)
            })?;
            if status < 0i64 {
                return Ok(Err(match status {
                    -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                    -4i64 => #error::Interrupted,
                    -28i64 | -122i64 => #error::StorageFull,
                    -38i64 | -95i64 => #error::Unsupported,
                    _ => #error::Other,
                }));
            }
            Ok(Ok(()))
        }
    };
    let emitted = item.to_token_stream().to_string();
    if emitted != expected.to_token_stream().to_string() {
        return Err(validation(
            "emitted owned close differs from the checked ownership and statuses",
        ));
    }
    Ok(emitted)
}

/// Check the moved owner and the consumed slot on each returning status class.
fn returning_paths() -> Result<Vec<Value>> {
    let descriptor = AdmittedAcquisition {
        kind: "LinuxFileDescriptor",
    };
    let rejected = |error| validation(format!("owned File close transition: {error:?}"));
    let range = [0, i32::MAX].map(u32::try_from);
    let [Ok(min), Ok(max)] = range else {
        return Err(validation(
            "owned File descriptor range cannot be passed to close",
        ));
    };
    let mut paths = vec![json!({
        "entry": "vacant", "exit": "vacant", "close_attempts": 0, "drop_close_attempts": 0,
        "descriptor_argument": null, "status": null, "result": {"ok": "Unit"},
    })];
    for (statuses, verdict) in [
        (json!({"min": 0, "max": i64::MAX}), json!({"ok": "Unit"})),
        (json!([-1, -13, -30]), json!({"error": "PermissionDenied"})),
        (json!([-4]), json!({"error": "Interrupted"})),
        (json!([-28, -122]), json!({"error": "StorageFull"})),
        (json!([-38, -95]), json!({"error": "Unsupported"})),
        (
            json!({"negative_except": [-1, -4, -13, -28, -30, -38, -95, -122]}),
            json!({"error": "Other"}),
        ),
    ] {
        let mut checker = Checker::default();
        checker.enter_scope();
        checker
            .acquire(&descriptor, AcquisitionOutcome::Acquired("argument"))
            .map_err(rejected)?;
        let resource = checker.use_binding("argument").map_err(rejected)?;
        checker.enter_scope();
        checker.move_to("argument", "file").map_err(rejected)?;
        if checker.use_binding("argument") != Err(Error::Unavailable)
            || checker.use_binding("file").map_err(rejected)? != resource
        {
            return Err(validation(
                "owned File close did not move its exact argument",
            ));
        }
        checker.consume("file", descriptor.kind).map_err(rejected)?;
        if checker.use_binding("file") != Err(Error::Unavailable)
            || checker.consume("file", descriptor.kind) != Err(Error::Unavailable)
        {
            return Err(validation(
                "owned File close left a usable or retryable owner",
            ));
        }
        checker.exit_scope().map_err(rejected)?;
        checker.exit_scope().map_err(rejected)?;
        paths.push(json!({
            "entry": "owned", "exit": "vacant", "close_attempts": 1, "drop_close_attempts": 0,
            "descriptor_argument": [min, max], "status": statuses, "result": verdict,
        }));
    }
    Ok(paths)
}
