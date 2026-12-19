//! Exercise the named owned close through the ordinary emitted File helper and exact close wrapper.

use crate::{
    native::{self, LINUX_X86_64},
    native_resource::affine::owned_close::{assemble, emit, with_selection, Evidence},
    obligations::ResolvedCall,
    validation, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{file_release::FileRelease, PackageCall},
    named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction,
    structure_layout::ExactLayout,
    FunctionSignature, Manifest, Package,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, visit_mut::VisitMut, File, Ident, Item, ItemFn};

/// Inputs already verified during cold replay of the selected File cleanup.
pub(super) struct Inputs<'a> {
    pub reference: PackageCall,
    pub selected: &'a ResolvedCall,
    pub raw: &'a ResolvedCall,
    pub provider: &'a Value,
    pub replayed: &'a Value,
    pub publication_inputs: &'a Value,
    pub layout: &'a ExactLayout,
    pub selection: &'a Value,
    pub cleanup: &'a str,
    pub cleanup_body: &'a FileRelease,
}

const ARCHIVED_CLOSE: &str = "8508c0c6631f9b02a4a33a85454599b44b3a0a0ba69659b1b937af95b7609dc8";
const OLD_FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const OLD_ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";

struct ArchivedClose {
    manifest: Manifest,
    signature: FunctionSignature,
    source: String,
    contract: String,
}

/// Read the shipped explicit close and substitute only the selected nominal type identities.
fn archived_close(record: &str, error: &str) -> Result<ArchivedClose> {
    let historical = llmlang_spg::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib"),
        crate::VERSIONS,
        llmlang_spg::LoadOptions::default(),
    )
    .map_err(validation)?;
    let row = &historical.tables["functions"][ARCHIVED_CLOSE];
    let signature = historical.function_signature(row).map_err(validation)?;
    let signature = llmlang_spg::function_signature_text(&signature.typed)
        .map_err(validation)?
        .replace(OLD_FILE, record)
        .replace(OLD_ERROR, error);
    let signature = llmlang_spg::parse_function_signature(&historical.manifest, &signature)
        .map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived explicit close source"))?
        .replace(OLD_FILE, record)
        .replace(
            &format!("Constant_{OLD_ERROR}"),
            &format!("Constant_{error}"),
        );
    let contract = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing archived explicit close contract"))?
        .to_owned();
    Ok(ArchivedClose {
        manifest: historical.manifest,
        signature,
        source,
        contract,
    })
}

/// Exercise the ordinary authoring diagnostic with the cold published File and syscall providers.
pub(super) fn check_mcp(server: &mut Server, record: &str, error: &str) -> Result<()> {
    let archived = archived_close(record, error)?;
    let signature =
        llmlang_spg::function_signature_text(&archived.signature.typed).map_err(validation)?;
    let opened = server.call("open_workspace", json!({"package_name": "stdlib"}))?;
    let workspace = opened["workspace_id"]
        .as_str()
        .expect("close preview workspace");
    let revision = opened["revision"].as_u64().expect("close preview revision");
    let functions = server.workspace(workspace)?.program.tables["functions"].clone();
    let request = |key: &str, source: &str| {
        json!({
            "workspace_id": workspace, "expected_revision": revision, "idempotency_key": key,
            "operations": [{"op": "put_function", "id": "explicit_close", "signature": signature,
                "canonical_body": source, "provided_contract": archived.contract, "arch": "x86_64", "os": "linux"}],
        })
    };
    let mut previous = None;
    for key in ["owned-close-preview", "owned-close-preview-repeat"] {
        let refused = server
            .call("apply_change_set", request(key, &archived.source))
            .expect_err("owned close preview must not stage executable code");
        assert_eq!(
            refused.message, "explicit File close requires executable admission",
            "{refused:?}"
        );
        let report = &refused
            .verification
            .expect("conditional owned close preview")["file_close"];
        assert_eq!(report["status"], "REQUIRES_EXECUTABLE_ADMISSION");
        let evidence = &report["evidence"];
        assert_eq!(evidence["status"], "CHECKED_CONDITIONAL");
        assert_eq!(
            evidence["row"]["caller_impl_hash"],
            report["candidate"]["impl_hash"]
        );
        assert_eq!(evidence["query"]["file"]["record"], record);
        assert_eq!(
            evidence["query"]["close"]["binding"]["interface"]["name"],
            "syscalls.close"
        );
        assert_eq!(
            evidence["query"]["paths"]
                .as_array()
                .expect("ownership paths")
                .len(),
            7
        );
        if let Some(prior) = &previous {
            assert_eq!(evidence, prior);
        } else {
            let candidate: SemanticFunction = serde_json::from_value(report["candidate"].clone())?;
            let mut reference: PackageCall = serde_json::from_value(
                candidate.canonical_body["body"]["close"]["reference"].clone(),
            )?;
            reference.required_contract_hash = "ab".repeat(32);
            reference.required_interface_hash = llmlang_spg::semantic_identity::interface_hash(
                &reference.qualified_interface,
                &reference.required_contract_hash,
                &reference.function_signature_hash,
            )
            .map_err(validation)?;
            let (named, body) = NamedFunctionText::from_file_close(
                &archived.source,
                &archived.signature,
                reference,
            )
            .map_err(validation)?;
            let mut rebound = SemanticFunction::new(
                &candidate.function_signature_hash,
                body,
                &candidate.provided_contract_hash,
                LINUX_X86_64.0,
                LINUX_X86_64.1,
            )
            .map_err(validation)?;
            rebound.named_text = Some(named);
            let proposal =
                crate::invalid("owned close comparison").with_verification(json!({"file_close": {
                    "candidate": rebound, "retained_import": report["retained_import"],
                }}));
            let owner = &server.workspace(workspace)?.program;
            let refused = with_selection(server, owner, proposal)
                .verification
                .expect("rejected close preview");
            let report = &refused["file_close"];
            assert_eq!(report["status"], "REJECTED");
            assert_eq!(
                report["reason"]["message"],
                "owned close and File cleanup select different close bindings"
            );
            assert!(report.get("evidence").is_none());
        }
        previous = Some(evidence.clone());
    }
    let altered = archived.source.replace("close (fd)", "close (0u32)");
    assert_ne!(altered, archived.source);
    let refused = server
        .call(
            "apply_change_set",
            request("owned-close-bad-operand", &altered),
        )
        .expect_err("changed close operand must fail before evidence is issued");
    assert!(refused.message.contains("changed the release"), "{refused}");
    assert!(refused.verification.is_none());
    let current = server.workspace(workspace)?;
    assert_eq!(current.revision, revision);
    assert_eq!(current.program.tables["functions"], functions);
    Ok(())
}

/// Build the private candidate and its runtime controls in the restored File's own module.
pub(super) fn items(
    file: &mut File,
    record_pin: &str,
    error: &Ident,
    fcntl: &Ident,
    inputs: Inputs<'_>,
) -> Result<Vec<Item>> {
    let error_symbol = error.to_string();
    let error_pin = error_symbol
        .strip_prefix("Constant_")
        .ok_or_else(|| validation("missing owned close error pin"))?;
    let archived = archived_close(record_pin, error_pin)?;
    let (named, body) =
        NamedFunctionText::from_file_close(&archived.source, &archived.signature, inputs.reference)
            .map_err(validation)?;
    let signature = Package::empty(archived.manifest.clone())
        .stage_function_signature(&archived.signature.typed)
        .map_err(validation)?;
    let mut candidate = SemanticFunction::new(
        &signature,
        body,
        &archived.contract,
        LINUX_X86_64.0,
        LINUX_X86_64.1,
    )
    .map_err(validation)?;
    candidate.named_text = Some(named);
    candidate.validate().map_err(validation)?;

    let provider = native::source_symbol(&inputs.selected.callee_impl_hash);
    let item = emit(&candidate, &inputs.selected.callee_impl_hash)?;
    let unassembled = file.clone();
    let mut misplaced = unassembled.clone();
    misplaced.items.push(Item::Fn(item.clone()));
    assemble(file, record_pin, item.clone())?;
    let evidence = Evidence {
        manifest: &archived.manifest,
        file,
        layout: inputs.layout,
        selection: inputs.selection,
        cleanup: inputs.cleanup,
        cleanup_body: inputs.cleanup_body,
        resolved_close: inputs.selected,
        resolved_raw: inputs.raw,
        provider: inputs.provider,
        replayed: inputs.replayed,
        publication_inputs: inputs.publication_inputs,
    };
    let checked = evidence.check_assembled(&candidate)?;
    assert_eq!(checked["status"], "CHECKED_CONDITIONAL");
    assert_eq!(checked["row"]["caller_impl_hash"], candidate.impl_hash);
    assert_ne!(
        checked["row"]["obligation_hash"],
        inputs.provider["call_compatibility"]["obligation_hash"]
    );
    assert_eq!(checked, evidence.check_assembled(&candidate)?);
    assert_eq!(
        Evidence {
            file: &misplaced,
            ..evidence
        }
        .check_assembled(&candidate)
        .unwrap_err()
        .message,
        "owned close has no unique assembled File owner"
    );
    let mut duplicate = file.clone();
    assemble(&mut duplicate, record_pin, item.clone())?;
    assert_eq!(
        Evidence {
            file: &duplicate,
            ..evidence
        }
        .check_assembled(&candidate)
        .unwrap_err()
        .message,
        "owned close has no unique assembled File owner"
    );
    let mut stale = inputs.publication_inputs.clone();
    stale["version_hash"] = serde_json::json!("ff".repeat(32));
    assert!(Evidence {
        publication_inputs: &stale,
        ..evidence
    }
    .check_assembled(&candidate)
    .is_err());
    let mut stale_layout = inputs.selection.clone();
    stale_layout["type_hash"] = serde_json::json!("ff".repeat(32));
    assert!(Evidence {
        selection: &stale_layout,
        ..evidence
    }
    .check_assembled(&candidate)
    .is_err());
    let mut stale_provider = inputs.provider.clone();
    stale_provider["provider_evidence"]["query_hash"] = serde_json::json!("ff".repeat(32));
    assert!(Evidence {
        provider: &stale_provider,
        ..evidence
    }
    .check_assembled(&candidate)
    .is_err());
    let source = item.to_token_stream().to_string();
    for (before, after) in [
        ("fd as u32", "0u32"),
        ("status < 0i64", "status <= 0i64"),
        ("PermissionDenied", "Interrupted"),
    ] {
        let changed = source.replace(before, after);
        assert_ne!(
            changed, source,
            "missing owned close mutation subject {before}"
        );
        let mut mutated = unassembled.clone();
        assemble(
            &mut mutated,
            record_pin,
            syn::parse_str(&changed).map_err(validation)?,
        )?;
        assert!(
            Evidence {
                file: &mutated,
                ..evidence
            }
            .check_assembled(&candidate)
            .is_err(),
            "{before}"
        );
    }
    let mut scripted = item.clone();
    let name = &item.sig.ident;
    scripted.sig.ident = parse_quote!(scripted_owned_close);
    scripted
        .sig
        .inputs
        .push(parse_quote!(scripted_close: impl FnOnce(u32) -> Result<i64, LlmlangError>));
    SubstituteClose(&provider).visit_block_mut(&mut scripted.block);
    Ok(vec![
        Item::Fn(scripted),
        runtime_probe(name, &provider, fcntl, error),
    ])
}

struct SubstituteClose<'a>(&'a Ident);
impl VisitMut for SubstituteClose<'_> {
    /// Change just the provider callee in the private fault-injected copy.
    fn visit_expr_path_mut(&mut self, node: &mut syn::ExprPath) {
        if node.path.is_ident(self.0) {
            node.path = parse_quote!(scripted_close);
        }
        syn::visit_mut::visit_expr_path_mut(self, node);
    }
}

/// Exercise the real provider and count release attempts with independent scripted outcomes.
fn runtime_probe(owned_close: &Ident, provider: &Ident, fcntl: &Ident, error: &Ident) -> Item {
    parse_quote! {
        pub(crate) fn check_owned_close() {
            use std::io::Read;
            use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd};
            use std::os::unix::net::UnixStream;
            extern "C" { fn dup2(oldfd: i32, newfd: i32) -> i32; }

            let (socket, mut peer) = UnixStream::pair().unwrap();
            peer.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
            let fd = socket.into_raw_fd();
            assert_eq!(#owned_close(acquire(fd).unwrap()).unwrap(), Ok(()));
            assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
            assert_eq!(#fcntl(fd as u32, 3, 0).unwrap(), -9);
            assert_eq!(#owned_close(acquire(fd).unwrap()).unwrap(), Err(#error::Other));

            let (reserve, _peer) = UnixStream::pair().unwrap();
            for (injected, expected) in [
                (Ok(0), Ok(Ok(()))),
                (Ok(1), Ok(Ok(()))),
                (Ok(-13), Ok(Err(#error::PermissionDenied))),
                (Ok(-4), Ok(Err(#error::Interrupted))),
                (Ok(-122), Ok(Err(#error::StorageFull))),
                (Ok(-95), Ok(Err(#error::Unsupported))),
                (Ok(i64::MIN), Ok(Err(#error::Other))),
                (Err(LlmlangError::InvalidInput), Err(LlmlangError::InvalidInput)),
            ] {
                let (socket, mut peer) = UnixStream::pair().unwrap();
                peer.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
                let fd = socket.into_raw_fd();
                let mut attempts = 0;
                let mut replacement = None;
                let actual = scripted_owned_close(acquire(fd).unwrap(), |received| {
                    attempts += 1;
                    assert_eq!(received, fd as u32);
                    assert_eq!(#provider(received).unwrap(), 0);
                    assert_eq!(unsafe { dup2(reserve.as_raw_fd(), fd) }, fd);
                    replacement = Some(unsafe { OwnedFd::from_raw_fd(fd) });
                    injected
                });
                assert_eq!(actual, expected);
                assert_eq!(attempts, 1);
                assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
                // If Drop replayed close after consumption, this replacement would be closed.
                assert!(#fcntl(replacement.as_ref().unwrap().as_raw_fd() as u32, 3, 0).unwrap() >= 0);
            }

            let (socket, _peer) = UnixStream::pair().unwrap();
            let mut vacant = acquire(socket.into_raw_fd()).unwrap();
            vacant.__llmlang_resource_release_checked(|fd| #provider(fd as u32)).unwrap();
            assert_eq!(scripted_owned_close(vacant, |_| panic!("vacant slot was closed")), Ok(Ok(())));
        }
    }
}
