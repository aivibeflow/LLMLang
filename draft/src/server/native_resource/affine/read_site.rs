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
use llmlang_spg::structure::ReceiverMode;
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
    state.finish("file", token, super::Disposition::Consumed)?;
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

/// A standalone loop pins the reader but has no caller edge naming its
/// constructor or consuming close. Require one target-selected pair for
/// the reader's nominal receiver. The native plans are replayed separately.
fn selected_chain(
    package: &crate::Package,
    catalog: &native::Catalog,
    reader: &str,
) -> Result<(String, String)> {
    use llmlang_spg::canonical_ast::{
        file_open_active as open,
        file_transfer::{FileTransfer, Mode},
        owned_file_close_requirement,
    };
    let fail = || validation("File caller requires one selected open/read/release chain");
    let functions = &package.tables["functions"];
    let transfer =
        FileTransfer::from_body(&functions.get(reader).ok_or_else(fail)?["canonical_body"])
            .map_err(validation)?;
    if transfer.mode() != Mode::Read {
        return Err(fail());
    }
    let record = transfer.record_impl_hash;
    let mut acquisition = None;
    let mut selected_reader = None;
    let mut release = None;
    for binding in catalog.values() {
        let (_, id) = match binding.select(native::LINUX_X86_64, functions) {
            Ok(selection) => selection,
            Err(error) if error.code == "MissingImplementation" => continue,
            Err(error) => return Err(error),
        };
        let row = &functions[id];
        let ast = &row["canonical_body"];
        let slot = if id == reader {
            &mut selected_reader
        } else if ast["body"]["kind"] == open::KIND
            && open::record(ast).map_err(validation)? == record
        {
            &mut acquisition
        } else if ast["body"]["receiver"]["record_impl_hash"] == record
            && owned_file_close_requirement(ast)
                .map_err(validation)?
                .is_some()
        {
            &mut release
        } else {
            continue;
        };
        let pin = &binding.pin;
        let api = package.tables["interfaces"]
            .get(&pin.interface_hash)
            .ok_or_else(fail)?;
        if slot.replace(id).is_some()
            || row["provided_contract_hash"] != pin.required_contract_hash
            || api["public_contract_hash"] != pin.required_contract_hash
            || api["name"] != pin.name
        {
            return Err(fail());
        }
        llmlang_spg::signature_bindings::check_binding(
            package,
            api,
            row,
            Some(&pin.version_hash),
            native::LINUX_X86_64,
        )
        .map_err(validation)?;
    }
    selected_reader.ok_or_else(fail)?;
    Ok((
        acquisition.ok_or_else(fail)?.to_owned(),
        release.ok_or_else(fail)?.to_owned(),
    ))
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
    let reader = site["reader"]["impl_hash"].as_str().ok_or_else(fail)?;
    let (acquire, close) = selected_chain(&package, &catalog, reader)?;
    if frame["kernel"]["provider_query"] != read.evidence["query_hash"]
        || read.native["caller_impl_hash"] != reader
    {
        return Err(fail());
    }
    let functions = &package.tables["functions"];
    let opened = file_open_native::derive(server, owner, &acquire, &functions[&acquire], true)?;
    let closed = owned_close::replay_staged(server, owner, &close, &functions[&close])?;
    if opened.raw != read.primitive
        || closed.release.raw != read.primitive
        || opened.cleanup != closed.cleanup
        || closed.release.layout.declaration_hash() != opened.record
        || closed.call != closed.release.close
        || opened.cleanup
            != select(&crate::native_resource::cleanup_name(
                &package,
                &opened.record,
            )?)?
    {
        return Err(fail());
    }
    let layout = read_exact_return_layout::check(&package, &site["signature"], &functions[reader])?;
    let buffer = storage::check(server, site, read, &functions[reader], &opened.record)?;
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
fn file_caller_selects_renamed_edges_and_rejects_ambiguity() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib");
    let mut package = llmlang_spg::load(
        &root,
        llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
        Default::default(),
    )
    .unwrap();
    let mut catalog = native::Catalog::new();
    let mut add = |old: &str, name: &str| {
        let (pin, api) = package.tables["interfaces"]
            .iter()
            .find(|(_, api)| api["name"] == old)
            .unwrap();
        let binding = package.tables["bindings"]
            .values()
            .find(|b| b["interface_hash"] == *pin && b["arch"] == "x86_64" && b["os"] == "linux")
            .unwrap();
        let implementation = binding["impl_hash"].as_str().unwrap().to_owned();
        let version = binding["version_hash"].as_str().unwrap().to_owned();
        let mut api = api.clone();
        let contract = api["public_contract_hash"].as_str().unwrap().to_owned();
        let hash = llmlang_spg::semantic_identity::interface_hash(
            name,
            &contract,
            api["function_signature_hash"].as_str().unwrap(),
        )
        .unwrap();
        api["name"] = json!(name);
        api["interface_hash"] = json!(hash);
        package
            .tables
            .get_mut("interfaces")
            .unwrap()
            .insert(hash.clone(), api);
        catalog.insert(
            name.to_owned(),
            native::InterfaceBinding {
                associated: false,
                pin: native::InterfacePin {
                    name: name.to_owned(),
                    version_hash: version.clone(),
                    interface_hash: hash,
                    required_contract_hash: contract,
                },
                version,
                implementations: [(
                    "x86_64".to_owned(),
                    [("linux".to_owned(), implementation.clone())].into(),
                )]
                .into(),
            },
        );
        implementation
    };
    let open = add("stdlib.io.open", "stdlib.devices.start");
    let read = add("stdlib.io.read", "stdlib.fetch");
    let close = add("stdlib.io.close", "stdlib.devices.end");
    let write = add("stdlib.io.write", "stdlib.send");
    assert_eq!(
        selected_chain(&package, &catalog, &read).unwrap(),
        (open, close)
    );
    assert!(selected_chain(&package, &catalog, &write).is_err());
    assert!(selected_chain(&package, &catalog, &"00".repeat(32)).is_err());
    let mut duplicate = catalog.clone();
    duplicate.insert("other".into(), catalog["stdlib.devices.start"].clone());
    assert!(selected_chain(&package, &duplicate, &read).is_err());
    catalog
        .get_mut("stdlib.devices.end")
        .unwrap()
        .implementations
        .clear();
    assert!(selected_chain(&package, &catalog, &read).is_err());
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
