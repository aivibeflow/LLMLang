//! Ownership replay for terminal paths supplied by a checked acquisition body.

use super::{AcquisitionOutcome, AdmittedAcquisition, Checker, Disposition, Error};
use crate::{
    hash, native_record, native_resource::{self, direct_reference, owner_uses, Operation}, validation,
    Package,
};
use llmlang_spg::{canonical_ast::PackageCall, structure::ReceiverMode, CImportEffect};
use serde_json::{json, Value};
use syn::{Expr, Pat, Stmt};

#[derive(Clone, Copy)]
pub(crate) enum AcquisitionAction {
    Acquire,
    Loan(ReceiverMode),
    EndLoan,
    ImplicitCleanup,
    Transfer,
}

/// Source-specific admission determines reachability and supplies all exits.
/// The empty trace means the call failed before it acquired any resource.
pub(crate) fn check_acquisition_exits(
    record: &str,
    paths: &[&[AcquisitionAction]],
) -> crate::Result<()> {
    let state = Checker::for_record(record)?;
    let mut joined = state.join(paths.iter().copied(), |arm, path| replay(arm, path).map(drop))
        .map_err(rejected)?.ok_or_else(|| validation("missing acquisition exits"))?;
    joined.exit_scope().map_err(rejected)
}

fn rejected(error: Error) -> crate::ServerError {
    validation(format!("invalid resource acquisition exit: {error:?}"))
}

/// Replay a potential exit without granting an implicit cleanup. A rejected
/// inspection must still own precisely the acquisition that needs a disposer.
fn pending_exit(record: &str, path: &[AcquisitionAction]) -> crate::Result<Value> {
    let mut state = Checker::for_record(record)?;
    let trace = replay(&mut state, path).map_err(rejected)?;
    let action = match state.exit_scope() {
        Ok(()) if !trace.acquired => "no_owner",
        Ok(()) if trace.returned => "transfer",
        Err(Error::OutstandingOwners(ids)) if ids.len() == 1
            && state.use_binding("owner").is_ok_and(|id| ids.contains(&id)) => "requires_cleanup",
        _ => return Err(validation("unaccounted acquisition exit")),
    };
    Ok(json!({"inspections": trace.loans, "action": action}))
}

fn constructor<'a>(expr: &'a Expr, name: &str) -> Option<&'a Expr> {
    let Expr::Call(call) = expr else { return None };
    let Expr::Path(path) = &*call.func else { return None };
    (path.qself.is_none() && path.path.is_ident(name) && call.args.len() == 1).then(|| &call.args[0])
}

fn returns_error(expr: &Expr) -> bool {
    matches!(expr, Expr::Return(exit)
        if exit.expr.as_deref().is_some_and(|value| constructor(value, "Err").is_some()))
}

fn binding(expr: &Expr, name: &syn::Ident) -> bool {
    matches!(expr, Expr::Path(path) if path.qself.is_none() && path.path.is_ident(name))
}

/// Follow direct acquisition, nonescaping local inspections, conditional
/// error exits and a final transfer in the closed, typed source projection.
/// Foreign freshness, inspection behavior and cleanup remain obligations.
pub(crate) fn check_direct_acquisition(
    package: &Package, record: &str, source: &str, calls: &[PackageCall], source_digest: &str,
) -> crate::Result<Value> {
    use AcquisitionAction::*;
    let invalid = || validation("expected direct acquisition and inspection of one exact owner");
    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let mut statements = block.stmts.iter_mut();
    let (owner, matched, acquire) = statements.find_map(|stmt| {
        let Stmt::Local(local) = stmt else { return None };
        let Pat::Ident(owner) = &local.pat else { return None };
        let Expr::Match(matched) = &mut *local.init.as_mut()?.expr else { return None };
        let Expr::Call(acquire) = &mut *matched.expr else { return None };
        Some((&owner.ident, &matched.arms, acquire))
    }).ok_or_else(invalid)?;
    acquire_boundary(package, record, acquire)?;
    let issuer = Operation::acquisition_source(&acquire.args[1]).ok_or_else(invalid)?;
    let issuer = direct_reference(package, calls, &issuer, Some(CImportEffect::AcquireDescriptor))?;
    // The System descriptor-input form issues a fresh descriptor only
    // under the admitted duplication command on a standard stream.
    let prototype = package.function_signature(&json!({
        "function_signature_hash": issuer.function_signature_hash,
    })).map_err(validation)?;
    if prototype.typed["parameters"][0]["type"] == "I32" && prototype.typed["result"] == "I32"
        && !Operation::darwin_stdio_duplicate(&acquire.args[1])
    {
        return Err(validation("descriptor acquisition requires standard-stream duplication operands"));
    }
    let [success, failure] = matched.as_slice() else { return Err(invalid()) };
    let Some(Pat::Ident(value)) = native_resource::result_arm(success, "Ok") else {
        return Err(invalid());
    };
    if value.by_ref.is_some() || value.subpat.is_some() || !binding(&success.body, &value.ident)
        || !matches!(native_resource::result_arm(failure, "Err"), Some(Pat::Wild(_)))
        || !returns_error(&failure.body)
    {
        return Err(invalid());
    }
    let mut exits = vec![pending_exit(record, &[])?];
    let mut inspections = Vec::new();
    let mut path = vec![Acquire];
    let Some((last, checks)) = statements.into_slice().split_last_mut() else { return Err(invalid()) };
    let name = owner.to_string();
    for check in checks {
        let mentions = owner_uses(check, &[&name])?;
        match check {
            Stmt::Local(_) if mentions == 0 => {}
            Stmt::Local(local) if mentions == 1 => {
                let init = local.init.as_ref().ok_or_else(invalid)?;
                let (call, operation) = Operation::unsafe_call(&init.expr).ok_or_else(invalid)?;
                let operand = call.args.iter().position(|argument| {
                    let Expr::Call(get) = argument else { return false };
                    Operation::Get.validate_direct(get).is_ok()
                        && matches!(&get.args[0], Expr::Reference(borrow)
                            if borrow.mutability.is_none() && binding(&borrow.expr, owner))
                }).ok_or_else(invalid)?;
                let selected = direct_reference(package, calls, &operation, None)?;
                let signature = package.function_signature(&json!({
                    "function_signature_hash": selected.function_signature_hash,
                })).map_err(validation)?;
                if signature.typed["parameters"][operand]["type"] != "I32" {
                    return Err(invalid());
                }
                inspections.push(&selected.required_interface_hash);
                path.extend([Loan(ReceiverMode::Shared), EndLoan]);
            }
            Stmt::Expr(Expr::If(branch), _) if mentions == 0 && branch.else_branch.is_none()
                && matches!(branch.then_branch.stmts.as_slice(),
                    [Stmt::Expr(exit, _)] if returns_error(exit)) => {
                exits.push(pending_exit(record, &path)?);
            }
            _ => return Err(invalid()),
        }
    }
    if !matches!(last, Stmt::Expr(result, None)
        if constructor(result, "Ok").is_some_and(|value| binding(value, owner)))
    {
        return Err(invalid());
    }
    path.push(Transfer);
    exits.push(pending_exit(record, &path)?);
    let mut evidence = json!({
        "status": "CHECKED_LOCAL_EXITS", "source_digest": source_digest,
        "record_impl_hash": record, "acquisition_interface_hash": issuer.required_interface_hash,
        "inspection_interface_hashes": inspections, "exits": exits,
        "required_cleanup": native_resource::cleanup_name(package, record)?,
    });
    evidence["query_hash"] = json!(hash(&("llmlang-descriptor-acquisition-exits/v1", &evidence))?);
    Ok(evidence)
}

/// Only the acquisition can initialize the protected slot.
fn acquire_boundary(package: &Package, record: &str, acquire: &mut syn::ExprCall) -> crate::Result<()> {
    Operation::Acquire.validate_direct(acquire)?;
    if native_record::exact_record_literal(&acquire.args[0]).as_deref() != Some(record) {
        return Err(validation("acquisition differs from the returned descriptor type"));
    }
    let Expr::Struct(literal) = &mut acquire.args[0] else {
        return Err(validation("expected the acquired resource literal"));
    };
    native_resource::acquire_record(package, literal)
}

impl Checker<'_> {
    pub(super) fn for_record(record: &str) -> crate::Result<Self> {
        llmlang_spg::check_hash(record).map_err(validation)?;
        let record = record
            .as_bytes()
            .try_into()
            .map_err(|_| validation("invalid resource pin"))?;
        let mut state = Self {
            record: Some(record),
            ..Self::default()
        };
        state.enter_scope();
        Ok(state)
    }
}

#[derive(Default)]
pub(super) struct Trace {
    pub acquired: bool,
    pub loans: usize,
    pub cleanup_attempts: usize,
    pub returned: bool,
}

pub(super) fn trace(record: &str, path: &[AcquisitionAction]) -> crate::Result<Trace> {
    let mut state = Checker::for_record(record)?;
    let result = replay(&mut state, path).map_err(rejected)?;
    state.exit_scope().map_err(rejected)?;
    Ok(result)
}

fn replay(state: &mut Checker<'_>, path: &[AcquisitionAction]) -> Result<Trace, Error> {
    use AcquisitionAction::*;
    let boundary = AdmittedAcquisition {
        kind: "declared resource",
    };
    let mut trace = Trace::default();
    let mut acquired = None;
    let mut loan_open = false;
    if path.is_empty() {
        state.acquire(&boundary, AcquisitionOutcome::Empty)?;
    }
    for action in path {
        match *action {
            Acquire => {
                state.acquire(&boundary, AcquisitionOutcome::Acquired("owner"))?;
                acquired = Some(state.use_binding("owner")?);
                trace.acquired = true;
            }
            Loan(mode) => {
                if loan_open {
                    return Err(Error::ConflictingLoan);
                }
                state.enter_scope();
                state.borrow("owner", "inspection", mode)?;
                if Some(state.use_binding("inspection")?) != acquired {
                    return Err(Error::Unavailable);
                }
                loan_open = true;
                trace.loans += 1;
            }
            EndLoan => {
                if !loan_open {
                    return Err(Error::ConflictingLoan);
                }
                state.exit_scope()?;
                loan_open = false;
            }
            ImplicitCleanup => {
                let id = acquired.ok_or(Error::Unavailable)?;
                state.finish("owner", id, Disposition::Consumed)?;
                trace.cleanup_attempts += 1;
            }
            Transfer => {
                if Some(state.move_out("owner")?) != acquired {
                    return Err(Error::Unavailable);
                }
                trace.returned = true;
            }
        }
    }
    if loan_open {
        return Err(Error::ConflictingLoan);
    }
    Ok(trace)
}

#[test]
fn acquisition_exits_reject_incomplete_or_conflicting_paths() {
    use AcquisitionAction::*;
    use ReceiverMode::*;
    let record = "ab".repeat(32);
    let success = &[Acquire, Loan(Shared), EndLoan, Transfer];
    // A pending caller can require cleanup but cannot claim it happened.
    assert_eq!(pending_exit(&record, &success[..3]).unwrap()["action"], "requires_cleanup");
    assert!(pending_exit(&record, &[Acquire, ImplicitCleanup]).is_err());
    assert!(pending_exit(&record, &[Acquire, Loan(Shared)]).is_err());
    check_acquisition_exits(
        &record,
        &[
            &[],
            &[Acquire, Loan(Exclusive), EndLoan, ImplicitCleanup],
            success,
        ],
    )
    .unwrap();
    assert!(check_acquisition_exits(&record, &[]).is_err());
    assert!(check_acquisition_exits("invalid", &[success]).is_err());
    for malformed in [
        &[Transfer][..],
        &[ImplicitCleanup],
        &[Acquire],
        &[Acquire, Acquire, Transfer],
        &[Acquire, Loan(Owned), EndLoan, Transfer],
        &[Acquire, Loan(Shared), ImplicitCleanup, EndLoan],
        &[Acquire, Loan(Exclusive), Transfer, EndLoan],
        &[Acquire, EndLoan, Transfer],
        &[Acquire, Loan(Shared)],
        &[Acquire, Transfer, ImplicitCleanup],
        &[Acquire, ImplicitCleanup, Transfer],
        &[Acquire, ImplicitCleanup, ImplicitCleanup],
    ] {
        assert!(check_acquisition_exits(&record, &[success, malformed]).is_err());
    }
}
