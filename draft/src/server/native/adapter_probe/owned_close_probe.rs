//! Exercise the named owned close through the ordinary emitted File helper and exact close wrapper.

use crate::{
    native::{self, LINUX_X86_64},
    native_resource::affine::owned_close::Evidence,
    obligations::ResolvedCall,
    validation, Result,
};
use llmlang_spg::{
    canonical_ast::{file_release::FileRelease, PackageCall},
    named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction,
    structure_layout::ExactLayout,
    Package,
};
use quote::{format_ident, ToTokens};
use serde_json::Value;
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

/// Build the private candidate and its runtime controls in the restored File's own module.
pub(super) fn items(
    file: &File,
    record_pin: &str,
    error: &Ident,
    fcntl: &Ident,
    inputs: Inputs<'_>,
) -> Result<Vec<Item>> {
    let historical = llmlang_spg::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib"),
        crate::VERSIONS,
        llmlang_spg::LoadOptions::default(),
    )
    .map_err(validation)?;
    let row = &historical.tables["functions"][ARCHIVED_CLOSE];
    let repin = |text: &str| {
        text.replace(OLD_FILE, record_pin)
            .replace(&format!("Constant_{OLD_ERROR}"), &error.to_string())
    };
    let old_signature = historical.function_signature(row).map_err(validation)?;
    let error_symbol = error.to_string();
    let error_pin = error_symbol
        .strip_prefix("Constant_")
        .ok_or_else(|| validation("missing owned close error pin"))?;
    let signature = llmlang_spg::function_signature_text(&old_signature.typed)
        .map_err(validation)?
        .replace(OLD_FILE, record_pin)
        .replace(OLD_ERROR, error_pin);
    let signature = llmlang_spg::parse_function_signature(&historical.manifest, &signature)
        .map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing historical owned close source"))?;
    let (named, body) =
        NamedFunctionText::from_file_close(&repin(source), &signature, inputs.reference)
            .map_err(validation)?;
    let signature = Package::empty(historical.manifest.clone())
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    let contract = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing historical owned close contract"))?;
    let mut candidate =
        SemanticFunction::new(&signature, body, contract, LINUX_X86_64.0, LINUX_X86_64.1)
            .map_err(validation)?;
    candidate.named_text = Some(named);
    candidate.validate().map_err(validation)?;

    let provider = native::source_symbol(&inputs.selected.callee_impl_hash);
    let record = format_ident!("Record_{record_pin}");
    let item = emit(&candidate, &provider, &record, error)?;
    let evidence = Evidence {
        manifest: &historical.manifest,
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
    let checked = evidence.check(&candidate, &item)?;
    assert_eq!(checked["status"], "CHECKED_CONDITIONAL");
    assert_eq!(checked["row"]["caller_impl_hash"], candidate.impl_hash);
    assert_ne!(
        checked["row"]["obligation_hash"],
        inputs.provider["call_compatibility"]["obligation_hash"]
    );
    assert_eq!(checked, evidence.check(&candidate, &item)?);
    let mut stale = inputs.publication_inputs.clone();
    stale["version_hash"] = serde_json::json!("ff".repeat(32));
    assert!(Evidence {
        publication_inputs: &stale,
        ..evidence
    }
    .check(&candidate, &item)
    .is_err());
    let mut stale_layout = inputs.selection.clone();
    stale_layout["type_hash"] = serde_json::json!("ff".repeat(32));
    assert!(Evidence {
        selection: &stale_layout,
        ..evidence
    }
    .check(&candidate, &item)
    .is_err());
    let mut stale_provider = inputs.provider.clone();
    stale_provider["provider_evidence"]["query_hash"] = serde_json::json!("ff".repeat(32));
    assert!(Evidence {
        provider: &stale_provider,
        ..evidence
    }
    .check(&candidate, &item)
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
        let mutated = syn::parse_str(&changed).map_err(validation)?;
        assert!(evidence.check(&candidate, &mutated).is_err(), "{before}");
    }
    let mut scripted = item.clone();
    scripted.sig.ident = parse_quote!(scripted_owned_close);
    scripted
        .sig
        .inputs
        .push(parse_quote!(scripted_close: impl FnOnce(u32) -> Result<i64, LlmlangError>));
    SubstituteClose(&provider).visit_block_mut(&mut scripted.block);
    Ok(vec![
        Item::Fn(item),
        Item::Fn(scripted),
        runtime_probe(&provider, fcntl, error),
    ])
}

/// Generate private Rust from the checked semantic body using the live File release helper.
fn emit(
    candidate: &SemanticFunction,
    provider: &Ident,
    record: &Ident,
    error: &Ident,
) -> Result<ItemFn> {
    let body = &candidate.canonical_body["body"];
    let arms: Vec<llmlang_spg::canonical_ast::file_transfer::ErrnoArm> =
        serde_json::from_value(body["errno"].clone())?;
    let arms = arms.iter().map(|arm| {
        let codes = arm.values.iter().map(|value| {
            syn::LitInt::new(
                &format!("{}i64", value.unsigned_abs()),
                proc_macro2::Span::call_site(),
            )
        });
        let variant = format_ident!("{}", arm.variant);
        quote::quote!(#(-#codes)|* => #error::#variant,)
    });
    Ok(parse_quote! {
        fn checked_owned_close(mut file: #record) -> Result<Result<(), #error>, LlmlangError> {
            let mut status = 0i64;
            file.__llmlang_resource_release_checked(|fd| {
                status = #provider(fd as u32)?;
                Ok(status)
            })?;
            if status < 0i64 {
                return Ok(Err(match status { #(#arms)* _ => #error::Other, }));
            }
            Ok(Ok(()))
        }
    })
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
fn runtime_probe(provider: &Ident, fcntl: &Ident, error: &Ident) -> Item {
    parse_quote! {
        pub(crate) fn check_owned_close() {
            use std::io::Read;
            use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd};
            use std::os::unix::net::UnixStream;
            extern "C" { fn dup2(oldfd: i32, newfd: i32) -> i32; }

            let (socket, mut peer) = UnixStream::pair().unwrap();
            peer.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
            let fd = socket.into_raw_fd();
            assert_eq!(checked_owned_close(acquire(fd).unwrap()).unwrap(), Ok(()));
            assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
            assert_eq!(#fcntl(fd as u32, 3, 0).unwrap(), -9);
            assert_eq!(checked_owned_close(acquire(fd).unwrap()).unwrap(), Err(#error::Other));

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
