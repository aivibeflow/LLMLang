//! The bounded owner-slot transition of the shared descriptor helper.

use super::{AcquisitionOutcome, AdmittedAcquisition, Checker, Disposition, Error};
use crate::{hash, native_resource::{direct_reference, owner_uses, Operation}, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::PackageCall, structure::{receiver_type, ReceiverMode, ResourceProfile},
    CImportEffect,
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{Expr, Ident, ImplItemFn, Pat, Stmt};

/// Recover the direct callback in a closed source projection. The release
/// must precede every exit. A moved receiver cannot be touched again.
fn direct_callback(source: &str, parameter: &str, mode: ReceiverMode) -> Result<String> {
    let invalid = || validation("expected one direct release on the exact descriptor receiver");
    let mut body: syn::Block = syn::parse_str(source).map_err(validation)?;
    let binding = |expr: &Expr, name: &str| {
        matches!(expr, Expr::Path(path) if path.qself.is_none() && path.path.is_ident(name))
    };
    let (owner, statement) = match (mode, body.stmts.as_mut_slice()) {
        (ReceiverMode::Exclusive, [statement]) => (parameter.to_owned(), statement),
        (ReceiverMode::Owned, [Stmt::Local(moved), statement, rest @ ..]) => {
            let Pat::Ident(local) = &moved.pat else { return Err(invalid()) };
            if local.by_ref.is_some() || local.mutability.is_none() || local.subpat.is_some()
                || moved.init.as_ref().is_none_or(|init| {
                    init.diverge.is_some() || !binding(&init.expr, parameter)
                })
            {
                return Err(invalid());
            }
            let owner = local.ident.to_string();
            for next in rest {
                if owner_uses(next, &[&owner, parameter])? != 0 {
                    return Err(invalid());
                }
            }
            (owner, statement)
        }
        _ => return Err(invalid()),
    };
    let Stmt::Local(result) = statement else { return Err(invalid()) };
    let init = result.init.as_ref().filter(|init| init.diverge.is_none()).ok_or_else(invalid)?;
    let Expr::Call(call) = init.expr.as_ref() else { return Err(invalid()) };
    Operation::Release.validate_direct(call)?;
    let place = match (&call.args[0], mode) {
        (Expr::Reference(borrow), ReceiverMode::Owned) if borrow.mutability.is_some() => &*borrow.expr,
        (place, ReceiverMode::Exclusive) => place,
        _ => return Err(invalid()),
    };
    if !binding(place, &owner) {
        return Err(invalid());
    }
    Operation::release_source(&call.args[1]).ok_or_else(invalid)
}

/// For an occupied slot, determine which possible returning dispositions
/// discharge this acquisition. No outcome is attributed to the provider.
fn required_disposition(record: &str) -> Result<Vec<&'static str>> {
    let rejected = |error| validation(format!("descriptor release disposition: {error:?}"));
    let mut entry = Checker::for_record(record)?;
    entry.acquire(&AdmittedAcquisition { kind: "FileDescriptor" }, AcquisitionOutcome::Acquired("slot"))
        .map_err(rejected)?;
    let resource = entry.use_binding("slot").map_err(rejected)?;
    entry.move_to("slot", "callback").map_err(rejected)?;
    let mut allowed = Vec::new();
    for (name, disposition) in [
        ("consumed", Disposition::Consumed),
        ("retained", Disposition::Retained("callback")),
        ("unknown", Disposition::Unknown),
    ] {
        let mut returned = entry.clone();
        returned.finish("callback", resource, disposition).map_err(rejected)?;
        match returned.exit_scope() {
            Ok(()) => allowed.push(name),
            Err(Error::OutstandingOwners(ids)) if ids.len() == 1 && ids.contains(&resource) => {}
            Err(error) => return Err(rejected(error)),
        }
    }
    if allowed != ["consumed"] {
        return Err(validation("the release cannot discharge its exact descriptor obligation"));
    }
    Ok(allowed)
}

/// Bind a typed, closed receiver projection to the actual emitted helper
/// and retained callback. The source digest includes the selected provider,
/// contract and ABI. Neither this check nor the helper proves a native effect.
pub(crate) fn check_direct(
    package: &Package, signature: &Value, source: &str, profile: ResourceProfile,
    calls: &[PackageCall], source_digest: &str,
) -> Result<(Value, Value)> {
    let invalid = || validation("expected a direct release with one exact descriptor callback");
    let Some([receiver]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return Err(invalid());
    };
    let (record, mode) = receiver_type(&receiver["type"]).ok_or_else(invalid)?;
    let callback = direct_callback(source, receiver["name"].as_str().ok_or_else(invalid)?, mode)?;
    let call = direct_reference(package, calls, &callback, Some(CImportEffect::CloseDescriptor))?;
    let helper = super::super::stdio_shape::check_descriptor_helper(package, record, profile)?;
    let mut dispatch = json!({
        "status": "CHECKED_LOCAL_RELEASE",
        "source_digest": source_digest, "helper_query_hash": helper["query_hash"],
        "receiver": mode, "callback_interface_hash": call.required_interface_hash,
        "required_return_dispositions": required_disposition(record)?,
    });
    dispatch["query_hash"] = json!(hash(&("llmlang-descriptor-release-dispatch/v1", &dispatch))?);
    Ok((helper, dispatch))
}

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

    /// Exercise the receiver and argument checks independently of the source projection.
    #[test]
    fn binds_the_taken_descriptor_to_one_direct_callback() {
        let source = "{ let mut owned = input; let code = resource::release(&mut owned, \
                      |number| unsafe { port::finish(number) }); Ok(code) }";
        let check = |text: &str| direct_callback(text, "input", ReceiverMode::Owned);
        assert_eq!(check(source).unwrap(), "port::finish");
        assert!(direct_callback(source, "input", ReceiverMode::Exclusive).is_err());
        for (before, after) in [
            ("= input", "= other"), ("&mut owned", "&owned"), ("&mut owned", "&mut input"),
            ("finish(number)", "finish(0)"), ("Ok(code)", "Ok(owned)"),
        ] {
            assert!(check(&source.replace(before, after)).is_err());
        }
    }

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
