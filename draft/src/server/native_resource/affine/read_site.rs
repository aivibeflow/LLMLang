//! Conditional composition of a successful selected Linux open with the
//! typed File read candidate. No capability can escape this comparison.
mod storage;
use super::{
    owned_close, AcquisitionOutcome, AdmittedAcquisition, Binding, Checker, Error, Resource,
};
use crate::{
    file_open_native, hash, native, read_exact_return_layout, read_prefix::NativeFileTransfer,
    validation, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{file_buffer, file_open_active as open},
    structure::ReceiverMode,
};
use serde_json::{json, Value};

const FD: AdmittedAcquisition = AdmittedAcquisition {
    kind: "LinuxFileDescriptor",
};
type State = Checker<'static>;
type Checked<T> = std::result::Result<T, Error>;

// The receiver is an exclusive loan, never a second acquisition. Suspend
// it while the child is live. The underlying owner remains inaccessible.
fn reborrow(state: &mut State, token: Resource) -> Checked<()> {
    let (index, parent) = state.resolve("receiver")?;
    if parent != Binding::Loan(token, ReceiverMode::Exclusive)
        || state.loans(token).collect::<Vec<_>>() != [ReceiverMode::Exclusive]
    {
        return Err(Error::ConflictingLoan);
    }
    state.enter_scope();
    state.scopes[index].set("receiver", Binding::Moved);
    state.bind("read", parent);
    if state.use_binding("read")? != token
        || state.use_binding("receiver") != Err(Error::Unavailable)
        || state.use_binding("file") != Err(Error::ConflictingLoan)
        || state.move_out("file") != Err(Error::ConflictingLoan)
        || state.consume("file", FD.kind) != Err(Error::ConflictingLoan)
        || state.borrow("file", "alias", ReceiverMode::Shared) != Err(Error::ConflictingLoan)
        || state.move_out("read") != Err(Error::LoanIsNotOwner)
    {
        return Err(Error::ConflictingLoan);
    }
    // Only the normal-return edge of the admitted synchronous read.
    state.exit_scope()?;
    state.scopes[index].set("receiver", parent);
    if state.use_binding("read") != Err(Error::UnknownBinding)
        || state.use_binding("receiver")? != token
    {
        return Err(Error::Unavailable);
    }
    Ok(())
}

fn release(state: &mut State, token: Resource) -> Checked<()> {
    if state.use_binding("file")? != token {
        return Err(Error::Unavailable);
    }
    state.consume("file", FD.kind)?;
    if state.use_binding("file") != Err(Error::Unavailable)
        || state.consume("file", FD.kind) != Err(Error::Unavailable)
    {
        return Err(Error::Unavailable);
    }
    state.exit_scope()
}

fn paths() -> Checked<Value> {
    let mut entry = State::default();
    entry.enter_scope();
    let mut failed = entry.clone();
    failed.acquire(&FD, AcquisitionOutcome::Empty)?;
    failed.exit_scope()?;
    entry.acquire(&FD, AcquisitionOutcome::Acquired("opened"))?;
    let token = entry.use_binding("opened")?;
    entry.move_to("opened", "file")?;
    if entry.use_binding("opened") != Err(Error::Unavailable) {
        return Err(Error::Unavailable);
    }
    // An acquired handle rejected by the metadata check is disposed too.
    release(&mut entry.clone(), token)?;
    entry.enter_scope();
    entry.borrow("file", "receiver", ReceiverMode::Exclusive)?;
    // Both backedges must restore the loop head. No finite unwinding.
    let mut back = entry
        .join(["bytes", "interrupted"], |state, _| reborrow(state, token))?
        .ok_or(Error::Unavailable)?;
    if back.use_binding("receiver")? != token {
        return Err(Error::Unavailable);
    }
    reborrow(&mut back, token)?;
    // The guard can be false at entry or after progress. Returning a
    // TransferError never moves the File or carries a loan.
    for calls in [false, true] {
        let mut exit = entry.clone();
        if calls {
            reborrow(&mut exit, token)?;
        }
        exit.exit_scope()?;
        if exit.use_binding("file")? != token {
            return Err(Error::Unavailable);
        }
        // Caller may either drop or consume. Both close outcomes consume.
        release(&mut exit, token)?;
    }
    Ok(json!({"open_error":"no owner","metadata_failure":"dispose",
        "backedges":["bytes","interrupted"],"child":"exclusive reborrow, parent suspended",
        "return_owner":["empty","complete","eof","invalid_access","other_error"],
        "scope_exit":"dispose or consume once, including close error"}))
}

pub(crate) fn compare(
    server: &Server,
    owner: &Program,
    site: &Value,
    read: &NativeFileTransfer,
    frame: &Value,
) -> Result<Value> {
    let fail = || validation("File caller requires one selected open/read/release chain");
    let package = owner.package();
    let catalog = Server::native_catalog(owner)?;
    let select = |name: &str| -> Result<String> {
        let (_, id) = catalog
            .get(name)
            .ok_or_else(fail)?
            .select(native::LINUX_X86_64, &package.tables["functions"])?;
        Ok(id.to_owned())
    };
    let reader = select("stdlib.io.read")?;
    let acquire = select("stdlib.io.open")?;
    let close = select("stdlib.io.close")?;
    if acquire != file_buffer::OPEN_PIN
        || site["reader"]["impl_hash"] != reader
        || frame["kernel"]["provider_query"] != read.evidence["query_hash"]
    {
        return Err(fail());
    }
    let functions = &package.tables["functions"];
    let opened = file_open_native::derive(server, owner, &acquire, &functions[&acquire], true)?;
    let closed = owned_close::replay_staged(server, owner, &close, &functions[&close])?;
    if opened.raw != read.primitive
        || closed.release.raw != read.primitive
        || opened.cleanup != closed.cleanup
        || closed.release.layout.declaration_hash() != open::FILE
        || closed.call != closed.release.close
        || opened.cleanup != select("stdlib.File.dispose")?
    {
        return Err(fail());
    }
    let layout =
        read_exact_return_layout::check(&package, &site["signature"], &functions[&reader])?;
    let buffer = storage::check(server, site, read, &functions[&reader])?;
    let mut evidence = json!({
        "buffer":buffer,
        "status":"CONDITIONAL_COMPOSITION","admitted":false,"frame_query":frame["query_hash"],
        "scope":"successful selected open with ReadOnly/OpenExisting, no append or truncate",
        "provider_inputs":owner.publication_inputs()?,
        "open":acquire,"open_query":opened.evidence["query_hash"],"providers":opened.providers,
        "options_layout":opened.options.layout_hash(),"file_layout":closed.release.layout.layout_hash(),
        "reader":reader,"result_layout":layout,"close":close,"cleanup":opened.cleanup,
        "close_edge":closed.call,"close_body":closed.release.close_return_hash,
        "close_obligation":closed.obligation()?.0,"descriptor_catalog":closed.assumption()?,
        "ownership":paths().map_err(|e|validation(format!("invalid File receiver path: {e:?}")))?,
        "unattached":["actual successful acquisition with these options","stable applicable descriptor through each read",
            "live isolated initialized storage through observation"]
    });
    evidence["query_hash"] = json!(hash(&("adr060/file-caller/v1", &evidence))?);
    Ok(evidence)
}

#[test]
fn file_caller_conflicts_and_uncertain_disposition() {
    paths().unwrap();
    let mut state = State::default();
    state.enter_scope();
    state
        .acquire(&FD, AcquisitionOutcome::Acquired("file"))
        .unwrap();
    let token = state.use_binding("file").unwrap();
    assert!(matches!(
        state.clone().exit_scope(),
        Err(Error::OutstandingOwners(_))
    ));
    let mut uncertain = state
        .join([true, false], |s, close| {
            if close {
                s.consume("file", FD.kind)
            } else {
                Ok(())
            }
        })
        .unwrap()
        .unwrap();
    assert_eq!(
        uncertain.borrow("file", "receiver", ReceiverMode::Exclusive),
        Err(Error::DivergentBinding)
    );
    state.enter_scope();
    state
        .borrow("file", "receiver", ReceiverMode::Shared)
        .unwrap();
    assert_eq!(reborrow(&mut state, token), Err(Error::ConflictingLoan));
    assert_eq!(state.consume("file", FD.kind), Err(Error::ConflictingLoan));
    state.exit_scope().unwrap();
    state.consume("file", FD.kind).unwrap();
    assert_eq!(
        state.borrow("file", "receiver", ReceiverMode::Exclusive),
        Err(Error::Unavailable)
    );
}
