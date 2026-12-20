//! Archived Linux scalar-stdio forwarding correspondence.

use super::{
    framing_projection::emitted,
    native,
    native_projection::PACKAGES,
    obligations,
    stdio_entry_projection::{load_dependencies, STDLIB},
    validation, Package, Result, Server,
};
use llmlang_spg::{canonical_ast::AST_ENCODING_VERSION, semantic_identity::body_hash};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};
use syn::{parse_quote, File, ItemFn};

const OWNER: &str = "bootstrap_scalar_stdio";
const SNAPSHOT: &str = "4bb4ea4bf40bf4c40eb763576ec8e90e993d0405efbacfa629ccf3242f9b1306";
const VERSION: &str = "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1";
const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const FILE_TYPE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const IO_ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const READ_OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
const TRANSFER_ERROR: &str = "8d4877a2a761915f823c768bbc0aec04b211a6fb56f1257baec5ca1f6b39eb8f";
const ACQUIRE_SIGNATURE: &str = "44b786f36d8032fd152ca9bb85da8620c77b0d5653af0e6c9bb2765708b8d9d0";

#[derive(Clone, Copy)]
enum Forward {
    Stdin,
    Stdout,
    Read,
    WriteAll,
}

#[derive(Clone, Copy)]
struct Wrapper {
    forward: Forward,
    name: &'static str,
    implementation: &'static str,
    qualified_interface: &'static str,
    interface_hash: &'static str,
    provider_implementation: &'static str,
    required_contract: &'static str,
    signature: &'static str,
}

const WRAPPERS: [Wrapper; 4] = [
    Wrapper {
        forward: Forward::Stdin,
        name: "bootstrap_scalar_stdio.stdin",
        implementation: "952aa0e3e7cd2d164265604fbc3c0bc423139a6b6c58670ab02021cd186dc6d4",
        qualified_interface: "stdlib.io.stdin",
        interface_hash: "556416676efdfe3e5e51ec4f77908ca344b6551582e700f001c7fca309a71060",
        provider_implementation: "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1",
        required_contract: EMPTY,
        signature: ACQUIRE_SIGNATURE,
    },
    Wrapper {
        forward: Forward::Stdout,
        name: "bootstrap_scalar_stdio.stdout",
        implementation: "dcb2aba0c52cf2cd4fae0f83e1f056e20952d0ea26afa2ed25508897cff58ccb",
        qualified_interface: "stdlib.io.stdout",
        interface_hash: "dfe2932b86bc1bb8def8ab67c371bbc0543e87ac3f3d04070d024ec6b89e88aa",
        provider_implementation: "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb",
        required_contract: EMPTY,
        signature: ACQUIRE_SIGNATURE,
    },
    Wrapper {
        forward: Forward::Read,
        name: "bootstrap_scalar_stdio.read",
        implementation: "9f93e948a0a9092f4da954014ba1f279ad62f75cd3d7986e62d44a347b1a4781",
        qualified_interface: "stdlib.io.read",
        interface_hash: "b7086ac3119dc35bc68058bb320cb9d9039d49b3079e874286fc287b1e3bf6d2",
        provider_implementation: "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc",
        required_contract: "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907",
        signature: "9e9610983589e01ffab5f14095d7a77cfc12f8c5f4c6f55c6069898ecf0d13d6",
    },
    Wrapper {
        forward: Forward::WriteAll,
        name: "bootstrap_scalar_stdio.write_all",
        implementation: "b0f456692d30a2ed462096d23ec9088581f13741e661eb65270bc12e2dda3a5f",
        qualified_interface: "stdlib.io.write_all",
        interface_hash: "22cd7dfd4d2ce3007711aa83f67f71b9dd2f3b9d9764a1042fd3e23af05c9079",
        provider_implementation: "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504",
        required_contract: EMPTY,
        signature: "e0d017fe3c3759e78280b0c2dbcd34ccbc4b73ff8072975527d17da9325e1ef4",
    },
];

/// Resolve all bound wrappers and compare their emitted edge set with the archived obligations.
fn lower(package: &Package) -> Result<native::Output> {
    let (program, snapshot) = Server::load_snapshot(&Path::new(PACKAGES).join(OWNER))?;
    if snapshot != SNAPSHOT
        || program.unified
        || program.manifest != package.manifest
        || program.tables != package.tables
    {
        return Err(validation("expected the shipped scalar stdio snapshot"));
    }
    let storage = super::tests::private_state_directory();
    let mut server = Server::open(storage.path())?;
    load_dependencies(&mut server)?;
    let stdlib = &server.state.snapshots[STDLIB];
    let linked = server.validate(&program)?;
    let root_catalog = Server::native_catalog(&program)?;
    let provider_catalog = Server::native_catalog(stdlib)?;
    let target = native::LINUX_X86_64;
    let mut roots = BTreeMap::new();
    for wrapper in WRAPPERS {
        let root = &root_catalog[wrapper.name];
        let provider = &provider_catalog[wrapper.qualified_interface];
        let entry = &package.tables["functions"][wrapper.implementation];
        let provider_entry = &stdlib.tables["functions"][wrapper.provider_implementation];
        if root.select(target, &package.tables["functions"])? != (target, wrapper.implementation)
            || provider.select(target, &stdlib.tables["functions"])?
                != (target, wrapper.provider_implementation)
            || entry["function_signature_hash"] != wrapper.signature
            || entry["provided_contract_hash"] != EMPTY
            || root.pin.required_contract_hash != EMPTY
            || provider_entry["function_signature_hash"] != wrapper.signature
            || provider_entry["provided_contract_hash"] != wrapper.required_contract
            || provider.pin.required_contract_hash != wrapper.required_contract
            || provider.pin.interface_hash != wrapper.interface_hash
            || provider.pin.version_hash != VERSION
        {
            return Err(validation(format!(
                "changed archived forwarding selection for {}",
                wrapper.name
            )));
        }
        roots.insert(wrapper.name.into(), wrapper.implementation.into());
    }
    let output = native::lower(
        OWNER,
        &linked,
        &roots,
        &server.native_catalogs(&program)?,
        &server.native_owners(&program, &linked)?,
        target,
        None,
        None,
        None,
    )?;
    if output.executable || !output.imports.is_empty() {
        return Err(validation(
            "unexpected archived scalar stdio emission scope",
        ));
    }
    let mut root_calls = BTreeMap::new();
    for wrapper in WRAPPERS {
        let edges = &output.calls[wrapper.implementation];
        let provider = &provider_catalog[wrapper.qualified_interface];
        if edges.len() != 1
            || !edges.iter().any(|edge| {
                edge.callee_impl_hash == wrapper.provider_implementation
                    && edge.required_contract_hash == wrapper.required_contract
                    && edge.binding.as_ref().is_some_and(|binding| {
                        binding.interface == provider.pin
                            && (binding.target_arch.as_str(), binding.target_os.as_str()) == target
                            && (binding.binding_arch.as_str(), binding.binding_os.as_str())
                                == target
                    })
            })
            || output.exports[wrapper.name]
                != native::source_symbol(wrapper.implementation).to_string()
        {
            return Err(validation(format!(
                "changed archived forwarding edge for {}",
                wrapper.name
            )));
        }
        root_calls.insert(wrapper.implementation.into(), edges.clone());
    }
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility")
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if obligations::rows(&linked, &root_calls)? != stored {
        return Err(validation("changed archived scalar stdio obligations"));
    }
    Ok(output)
}

/// Compare the complete emitted wrapper and verify its ordered native arguments.
fn check_emission(file: &File, wrapper: Wrapper) -> Result<&ItemFn> {
    let symbol = native::source_symbol(wrapper.implementation);
    let provider = native::source_symbol(wrapper.provider_implementation);
    let file_type = format_ident!("Record_{FILE_TYPE}");
    let io_error = format_ident!("Constant_{IO_ERROR}");
    let outcome = format_ident!("Constant_{READ_OUTCOME}");
    let transfer = format_ident!("Record_{TRANSFER_ERROR}");
    let expected: ItemFn = match wrapper.forward {
        Forward::Stdin | Forward::Stdout => parse_quote! {
            pub fn #symbol() -> core::result::Result<#file_type, #io_error> {
                #provider()
            }
        },
        Forward::Read => parse_quote! {
            pub fn #symbol(file: &mut #file_type, dst: &mut [u8]) -> core::result::Result<#outcome, #io_error> {
                #provider(file, dst)
            }
        },
        Forward::WriteAll => parse_quote! {
            pub fn #symbol(file: &mut #file_type, src: &[u8]) -> core::result::Result<(), #transfer> {
                #provider(file, src)
            }
        },
    };
    let actual = emitted(file, symbol)?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed archived forwarding body for {}: {}",
            wrapper.name,
            actual.to_token_stream()
        )));
    }
    Ok(actual)
}

/// Derive the canonical body from the confirmed emitted symbol and borrow types.
fn project_emitted(file: &File, wrapper: Wrapper) -> Result<Value> {
    check_emission(file, wrapper)?;
    let arguments: &[&str] = match wrapper.forward {
        Forward::Stdin | Forward::Stdout => &[],
        Forward::Read => &["exclusive_file", "exclusive_bytes"],
        Forward::WriteAll => &["exclusive_file", "shared_bytes"],
    };
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "bootstrap_stdio_comparison",
            "provider": {
                "version_hash": VERSION,
                "snapshot_id": STDLIB,
                "qualified_interface": wrapper.qualified_interface,
                "interface_hash": wrapper.interface_hash,
                "required_contract_hash": wrapper.required_contract,
                "function_signature_hash": wrapper.signature,
                "implementation_hash": wrapper.provider_implementation,
            },
            "arguments": arguments,
        }
    }))
}

/// Compare each complete archived body against its separately confirmed native forwarding item.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    use llmlang_spg::canonical_ast::bootstrap_stdio::{Operation, Provider};

    let output = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    WRAPPERS
        .into_iter()
        .map(|wrapper| {
            let source = package.tables["functions"][wrapper.implementation]["canonical_body"]
                .as_str()
                .ok_or_else(|| validation("missing archived scalar stdio body"))?;
            let operation = match wrapper.forward {
                Forward::Stdin => Operation::Stdin,
                Forward::Stdout => Operation::Stdout,
                Forward::Read => Operation::Read,
                Forward::WriteAll => Operation::WriteAll,
            };
            let provider = Provider {
                version_hash: VERSION.into(),
                snapshot_id: STDLIB.into(),
                qualified_interface: wrapper.qualified_interface.into(),
                interface_hash: wrapper.interface_hash.into(),
                required_contract_hash: wrapper.required_contract.into(),
                function_signature_hash: wrapper.signature.into(),
                implementation_hash: wrapper.provider_implementation.into(),
            };
            let candidate = operation.project(source, &provider).map_err(validation)?;
            let archived = project_emitted(&file, wrapper)?;
            Ok((
                wrapper.implementation.into(),
                (
                    body_hash(&archived).map_err(validation)?,
                    body_hash(&candidate).map_err(validation)?,
                ),
            ))
        })
        .collect()
}

/// Exercise the exact emitted forwarding items against independently scripted providers.
#[test]
fn archived_scalar_stdio_forwards_exact_results_loans_and_effects() -> Result<()> {
    use std::{fs, process::Command};

    let program = Server::load_snapshot(&Path::new(PACKAGES).join(OWNER))?.0;
    let package = program.package();
    let output = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let items = WRAPPERS.map(|wrapper| check_emission(&file, wrapper));
    let items = items.into_iter().collect::<Result<Vec<_>>>()?;
    for (wrapper, old, new) in [
        (
            WRAPPERS[0],
            native::source_symbol(WRAPPERS[0].provider_implementation).to_string(),
            native::source_symbol(WRAPPERS[1].provider_implementation).to_string(),
        ),
        (
            WRAPPERS[2],
            quote!(file, dst).to_string(),
            quote!(file, &mut dst[..0]).to_string(),
        ),
    ] {
        let mut changed = file.clone();
        let symbol = native::source_symbol(wrapper.implementation);
        let item = changed
            .items
            .iter_mut()
            .find_map(|item| match item {
                syn::Item::Fn(function) if function.sig.ident == symbol => Some(function),
                _ => None,
            })
            .expect("archived forwarding function");
        let original = item.block.to_token_stream().to_string();
        let replacement = original.replacen(&old, &new, 1);
        assert_ne!(original, replacement);
        item.block = Box::new(syn::parse_str(&replacement).map_err(validation)?);
        assert!(project_emitted(&changed, wrapper).is_err());
    }

    let [stdin, stdout, read, write] =
        WRAPPERS.map(|wrapper| native::source_symbol(wrapper.implementation));
    let [open_in, open_out, read_provider, write_provider] =
        WRAPPERS.map(|wrapper| native::source_symbol(wrapper.provider_implementation));
    let file_type = format_ident!("Record_{FILE_TYPE}");
    let io_error = format_ident!("Constant_{IO_ERROR}");
    let outcome = format_ident!("Constant_{READ_OUTCOME}");
    let transfer = format_ident!("Record_{TRANSFER_ERROR}");
    let driver = quote! {
        use std::cell::{Cell, RefCell};

        #[derive(Debug, PartialEq, Eq)]
        struct #file_type(u32);
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum #io_error { InvalidAccess, Interrupted, StorageFull, Unsupported }
        #[derive(Debug, PartialEq, Eq)]
        enum #outcome { Bytes(u64), Eof, EmptyRequest }
        #[derive(Debug, PartialEq, Eq)]
        struct #transfer { cause: #io_error, transferred: u64 }
        #[derive(Debug, PartialEq, Eq)]
        enum Event {
            Stdin, Stdout, Read(u32, usize, usize), Write(u32, usize, Vec<u8>),
        }
        thread_local! {
            static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
            static SCENARIO: Cell<u8> = const { Cell::new(0) };
        }

        fn #open_in() -> Result<#file_type, #io_error> {
            EVENTS.with_borrow_mut(|events| events.push(Event::Stdin));
            if SCENARIO.get() == 0 { Ok(#file_type(14)) } else { Err(#io_error::InvalidAccess) }
        }

        fn #open_out() -> Result<#file_type, #io_error> {
            EVENTS.with_borrow_mut(|events| events.push(Event::Stdout));
            if SCENARIO.get() == 0 { Ok(#file_type(71)) } else { Err(#io_error::Unsupported) }
        }

        fn #read_provider(file: &mut #file_type, dst: &mut [u8]) -> Result<#outcome, #io_error> {
            EVENTS.with_borrow_mut(|events| events.push(Event::Read(file.0, dst.as_ptr() as usize, dst.len())));
            file.0 += 1;
            match SCENARIO.get() {
                0 => { dst[..2].copy_from_slice(b"ok"); Ok(#outcome::Bytes(2)) }
                1 => Ok(#outcome::Eof),
                2 => Ok(#outcome::EmptyRequest),
                _ => Err(#io_error::Interrupted),
            }
        }

        fn #write_provider(file: &mut #file_type, src: &[u8]) -> Result<(), #transfer> {
            EVENTS.with_borrow_mut(|events| events.push(Event::Write(file.0, src.as_ptr() as usize, src.to_vec())));
            file.0 += 2;
            if SCENARIO.get() == 0 { Ok(()) } else {
                Err(#transfer { cause: #io_error::StorageFull, transferred: 2 })
            }
        }

        fn main() {
            for (scenario, want_in, want_out) in [
                (0, Ok(#file_type(14)), Ok(#file_type(71))),
                (1, Err(#io_error::InvalidAccess), Err(#io_error::Unsupported)),
            ] {
                SCENARIO.set(scenario);
                assert_eq!(#stdin(), want_in);
                assert_eq!(EVENTS.take(), [Event::Stdin]);
                assert_eq!(#stdout(), want_out);
                assert_eq!(EVENTS.take(), [Event::Stdout]);
            }

            let mut owner = #file_type(51);
            for (scenario, expected) in [
                (0, Ok(#outcome::Bytes(2))),
                (1, Ok(#outcome::Eof)),
                (2, Ok(#outcome::EmptyRequest)),
                (3, Err(#io_error::Interrupted)),
            ] {
                SCENARIO.set(scenario);
                let mut dst = [0xa5; 4];
                let length = if scenario == 2 { 0 } else { dst.len() };
                let address = dst.as_ptr() as usize;
                assert_eq!(#read(&mut owner, &mut dst[..length]), expected);
                assert_eq!(owner.0, 52 + u32::from(scenario));
                assert_eq!(EVENTS.take(), [Event::Read(owner.0 - 1, address, length)]);
                assert_eq!(&dst, if scenario == 0 { b"ok\xa5\xa5" } else { b"\xa5\xa5\xa5\xa5" });
            }

            let src = [0xfa, 0x11, 0x78, 0x49];
            for (scenario, expected) in [
                (0, Ok(())),
                (1, Err(#transfer { cause: #io_error::StorageFull, transferred: 2 })),
            ] {
                SCENARIO.set(scenario);
                assert_eq!(#write(&mut owner, &src), expected);
                assert_eq!(owner.0, 57 + 2 * u32::from(scenario));
                assert_eq!(EVENTS.take(), [Event::Write(owner.0 - 2, src.as_ptr() as usize, src.to_vec())]);
                assert_eq!(src, [0xfa, 0x11, 0x78, 0x49]);
            }
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("archived_forwarders.rs");
    let binary = directory.path().join("archived_forwarders");
    fs::write(&source, quote!(#(#items)* #driver).to_string())?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for level in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc)
            .args(["--edition=2021", "-C", level, "-C", "overflow-checks=yes"])
            .arg(&source)
            .arg("-o")
            .arg(&binary)
            .output()?;
        assert!(
            built.status.success(),
            "{level}: {}",
            String::from_utf8_lossy(&built.stderr)
        );
        let run = Command::new(&binary).output()?;
        assert!(
            run.status.success(),
            "{level}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    Ok(())
}
