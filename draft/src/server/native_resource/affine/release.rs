//! The bounded owner-slot transition of the shared descriptor helper.

use super::{AcquisitionOutcome, AdmittedAcquisition, Checker};
use crate::{hash, validation, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{Ident, ImplItemFn};

/// Match the emitter's complete helper and check both affine entry states.
/// The model relies on exclusive access and core::mem::replace semantics.
pub(crate) fn check_emitted(record: &str, field: &Ident, helper: &ImplItemFn) -> Result<Value> {
    let emitted = helper.to_token_stream().to_string();
    let expected: ImplItemFn = syn::parse_quote! {
        pub(super) fn __llmlang_resource_release(&mut self, release: impl FnOnce(i32) -> isize,) -> i64 {
            let acquired = core::mem::replace(&mut self.#field, -1);
            if acquired == -1 { return 0; }
            release(acquired) as i64
        }
    };
    if emitted != expected.into_token_stream().to_string() {
        return Err(validation("emitted File release differs from the checked ownership transition"));
    }

    // The record pin fixes the resource profile. This local transition
    // checks the slot before dispatch, independently of the provider.
    let acquisition = AdmittedAcquisition { kind: "FileDescriptor" };
    let rejected = |error| validation(format!("descriptor release transition: {error:?}"));
    let mut transitions = Vec::new();
    for (entry, acquisition_outcome) in [
        ("vacant", AcquisitionOutcome::Empty),
        ("owned", AcquisitionOutcome::Acquired("descriptor")),
    ] {
        let mut checker = Checker::default();
        checker.enter_scope();
        checker.acquire(&acquisition, acquisition_outcome).map_err(rejected)?;
        let (attempts, result) = if entry == "owned" {
            checker.consume("descriptor", acquisition.kind).map_err(rejected)?;
            (1, "callback_result")
        } else {
            (0, "zero")
        };
        checker.exit_scope().map_err(rejected)?;
        transitions.push(json!({
            "entry": entry, "exit": "vacant", "close_attempts": attempts, "result": result,
        }));
    }
    let mut evidence = json!({
        "status": "CHECKED_HELPER",
        "record_impl_hash": record,
        "field": field.to_string(),
        "receiver": "exclusive",
        "vacant_value": -1,
        "consumes_before_callback": true,
        "transitions": transitions,
        "trusted_operation": "core::mem::replace",
        "emitted_helper_hash": hash(&("llmlang-file-release-helper/v1", &emitted))?,
    });
    evidence["query_hash"] = json!(hash(&("llmlang-file-release-ownership/v1", &evidence))?);
    Ok(evidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Refuse reordered consumption, the wrong field, and a wrong vacant branch.
    #[test]
    fn rejects_helper_mutations() {
        let field = syn::parse_quote!(fd);
        let emitted = crate::native_record::resource_release_method(&field);
        check_emitted("record", &field, &emitted).unwrap();
        assert!(check_emitted("record", &syn::parse_quote!(other), &emitted).is_err());
        let late_take = syn::parse_quote! {
            pub(super) fn __llmlang_resource_release(&mut self, release: impl FnOnce(i32) -> isize) -> i64 {
                let acquired = self.fd;
                if acquired == -1 { return 0; }
                let result = release(acquired) as i64;
                self.fd = -1;
                result
            }
        };
        assert!(check_emitted("record", &field, &late_take).is_err());
        let vacant_call = syn::parse_quote! {
            pub(super) fn __llmlang_resource_release(&mut self, release: impl FnOnce(i32) -> isize) -> i64 {
                let acquired = core::mem::replace(&mut self.fd, -1);
                if acquired == -1 { return release(acquired) as i64; }
                release(acquired) as i64
            }
        };
        assert!(check_emitted("record", &field, &vacant_call).is_err());
    }
}
