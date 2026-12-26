//! Bind package admission to the exact current compiler publication.
//!
//! The admission data contains only paths, lengths and digests. The existing
//! SPG resolver supplies the publication authority. The generated executable
//! checks actual stored bytes and never invokes the seed or native lowerer.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io;
use std::path::Path;

use quote::{quote, ToTokens};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{native, publication_storage, validation, Package, Program, Result, Server};

const INDEX: &str = "stage0-bundle.pb";
const PROFILE: &str = "llmlang.stage0.linux-x86_64.checked-unified.v1";
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
#[path = "bootstrap_callable_abi.rs"]
mod callable_abi;

const ABI_MODULE: &str = include_str!("bootstrap_callable_abi.rs");
const RUNTIME: &str = include_str!("bootstrap_package_runtime.rs");
const MEMBERS: &str = include_str!("bootstrap_package_member.rs");
// The ordinary proof still covers the complete byte sequence it inspected.
// The adapter can be removed only from the exact final compiled input.
pub(super) struct Attachment {
    suffix: String,
    ordinary_main: String,
    package_main: String,
    linked_digest: [u8; 32],
}

impl Attachment {
    pub(super) fn ordinary_input(&self, source: &str) -> Result<String> {
        if <[u8; 32]>::from(Sha256::digest(source.as_bytes())) != self.linked_digest {
            return Err(validation(
                "Rust compiler input changed after bootstrap package adapter admission",
            ));
        }
        let source = source
            .strip_suffix(&self.suffix)
            .ok_or_else(|| validation("missing fixed bootstrap package runtime"))?;
        if source.matches(&self.package_main).count() != 1 {
            return Err(validation("missing fixed bootstrap package wrapper"));
        }
        Ok(source.replacen(&self.package_main, &self.ordinary_main, 1))
    }
}

struct FilePin {
    size: u64,
    digest: [u8; 32],
}

pub(super) fn attach(
    server: &Server,
    program: &Program,
    output: &mut native::Output,
) -> Result<Option<Value>> {
    let Some(entry) = program.selection.entry_point.as_deref() else {
        return Ok(None);
    };
    if output
        .ordinary_launchers
        .subjects
        .get(entry)
        .and_then(|receipt| {
            receipt["subject"]["bootstrap_source_token_profile"]["version"].as_str()
        })
        != Some(llmlang_spg::canonical_ast::bootstrap_source_tokens::VERSION)
    {
        return Ok(None);
    }

    let imports = server.resolve_unified_dependencies(program)?;
    let mut packages = BTreeMap::new();
    for package in std::iter::once(program).chain(imports.values().copied()) {
        if package.name.is_empty()
            || package.name.len() > 100
            || !package
                .name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            || packages.insert(package.name.as_str(), package).is_some()
        {
            return Err(validation(
                "ambiguous or unsupported bootstrap bundle package name",
            ));
        }
    }
    let inputs = |package: &Program| -> Result<Value> {
        let pins = package.publication_inputs()?;
        Ok(json!({
            "path": package.name, "package_name": package.name,
            "version_hash": pins["version_hash"], "imports": pins["imports"],
        }))
    };
    let root = inputs(program)?;
    let mut pending = BTreeMap::new();
    for (name, package) in packages.iter().filter(|(name, _)| **name != program.name) {
        use llmlang_spg::unified_imports::{from_rows, ImportType};
        let suppliers = from_rows(&package.tables["imports"], true)
            .map_err(validation)?
            .into_iter()
            .filter(|row| row.kind == ImportType::NativePackage)
            .map(|row| row.library)
            .collect::<BTreeSet<_>>();
        pending.insert(*name, (inputs(package)?, suppliers));
    }
    let mut supplied = BTreeSet::new();
    let mut providers = Vec::new();
    while !pending.is_empty() {
        let (&ready, _) = pending
            .iter()
            .find(|(_, (_, suppliers))| {
                suppliers
                    .iter()
                    .all(|name| supplied.contains(name.as_str()))
            })
            .ok_or_else(|| {
                validation("no first unresolved provider in bootstrap bundle closure")
            })?;
        let (input, _) = pending.remove(ready).expect("pending bootstrap provider");
        supplied.insert(ready);
        providers.push(input);
    }
    let index = json!({"profile": PROFILE, "package": root, "dependencies": providers});
    let bytes = publication_storage::encode_object(&index)?;
    let mut files = BTreeMap::from([(
        INDEX.into(),
        FilePin {
            size: bytes.len() as u64,
            digest: Sha256::digest(&bytes).into(),
        },
    )]);
    let temporary = tempfile::tempdir_in(server.root.join("artifacts"))?;
    for (&name, &package) in &packages {
        let directory = temporary.path().join(name);
        llmlang_spg::save(
            &directory,
            &package.package(),
            llmlang_spg::SaveOptions::default(),
        )
        .map_err(validation)?;
        publication_storage::write_package_metadata(&directory, package)?;
        for file in fs::read_dir(&directory)? {
            let file = file?;
            let filename = file.file_name();
            let filename = filename
                .to_str()
                .ok_or_else(|| validation("invalid bootstrap archive file name"))?;
            files.insert(format!("{name}/{filename}"), archive_pin(&file.path())?);
        }
    }
    let version = root["version_hash"]
        .as_str()
        .ok_or_else(|| validation("missing bootstrap root version"))?;
    let paths = files
        .iter()
        .map(|(path, pin)| {
            let size = pin.size;
            let digest = pin.digest;
            quote!(bootstrap_package::FilePin { path: #path, size: #size, digest: [#(#digest),*] })
                .to_string()
        })
        .collect::<Vec<_>>()
        .join(",\n");
    use llmlang_spg::canonical_ast::bootstrap_callable::{FLOW_VERSION, HOSTED_VERSION, OWNER_VERSION, TYPED_VERSION, VECTOR_VERSION, VERSION};
    let callable_version = output.ordinary_launchers.subjects[entry]["subject"]["bootstrap_callable"]["version"].as_str();
    let hosted = callable_version == Some(HOSTED_VERSION);
    let owner = hosted || callable_version == Some(OWNER_VERSION);
    let vector = owner || callable_version == Some(VECTOR_VERSION);
    let combined = owner.then(|| server.combined_package(program)).transpose()?;
    let member_pins = member_pins(program, output, &temporary.path().join(&program.name), &packages, vector, combined.as_ref(), hosted)?;
    let members = member_pins
        .iter()
        .map(|member| member.0.to_string())
        .collect::<Vec<_>>()
        .join(",\n");
    let function_dump = format!("{}/functions.dump", program.name);
    let signature_dump = format!("{}/function_signatures.dump", program.name);
    let callable = matches!(callable_version, Some(VERSION | TYPED_VERSION | FLOW_VERSION | VECTOR_VERSION | OWNER_VERSION | HOSTED_VERSION));
    let flow = matches!(callable_version, Some(FLOW_VERSION | VECTOR_VERSION | OWNER_VERSION | HOSTED_VERSION));
    let old = super::startup_frame::ordinary_launcher::native_main(callable)
        .into_token_stream()
        .to_string();
    let route = if callable {
        let route = syn::LitByteStr::new(
            llmlang_spg::canonical_ast::bootstrap_callable::INTERNAL,
            proc_macro2::Span::call_site(),
        );
        quote!(Some(#route))
    } else {
        quote!(None)
    };
    let stock_arguments = if hosted {
        quote!(match bootstrap_package::stock_arguments(args) {
            Ok(arguments) => llmlang_main(arguments),
            Err(status) => status,
        })
    } else {
        quote!(llmlang_main(args.map(OsStringExt::into_vec).collect()))
    };
    let main = quote! {
        fn main() {
            use std::os::unix::ffi::OsStringExt;
            let mut args = std::env::args_os().skip(1).peekable();
            let outcome = bootstrap_package::check_arguments(&mut args, #version, BOOTSTRAP_ARCHIVE_PINS,
                BOOTSTRAP_MEMBER_PINS, #function_dump, #signature_dump, #route, #flow, #vector, #owner);
            let status = match outcome {
                Some(bootstrap_package::Action::Exit(status)) => status,
                Some(bootstrap_package::Action::Lower(admitted)) => llmlang_main(admitted),
                None => #stock_arguments,
            };
            std::process::exit(status);
        }
    }.to_string();
    let main = format!(
        "{main}\nstatic BOOTSTRAP_ARCHIVE_PINS: &[bootstrap_package::FilePin] = &[\n{paths}\n];\n\
         static BOOTSTRAP_MEMBER_PINS: &[bootstrap_package::MemberPin] = &[\n{members}\n];\n"
    );
    if output.source.matches(&old).count() != 1 {
        return Err(validation(
            "missing exact checked launcher wrapper for bootstrap package entry",
        ));
    }
    let runtime = RUNTIME
        .replace("include!(\"bootstrap_package_member.rs\");", MEMBERS)
        .replace("#[path = \"bootstrap_callable_abi.rs\"] mod callable_abi;",
            &format!("mod callable_abi {{\n{ABI_MODULE}\n\n}}"));
    let suffix = format!("\nmod bootstrap_package {{\n{runtime}\n}}\n");
    let patched = output.source.replacen(&old, &main, 1);
    let linked = format!("{patched}{suffix}");
    let linked_digest = Sha256::digest(linked.as_bytes()).into();
    let adapter = Attachment {
        suffix,
        ordinary_main: old,
        package_main: main,
        linked_digest,
    };
    if adapter.ordinary_input(&linked)? != output.source {
        return Err(validation(
            "bootstrap package wrapper changed the checked launcher source",
        ));
    }
    output.source = linked;
    output.bootstrap_package_entry = Some(adapter);
    Ok(Some(json!({
        "version": "checked-archive-v1", "bundle": index, "callable_emission": callable,
        "files": files.iter().map(|(path, pin)| (path, json!({
            "bytes": pin.size, "sha256": format!("{:x}", sha2::digest::Output::<Sha256>::from(pin.digest)),
        }))).collect::<BTreeMap<_, _>>(),
        "members": member_pins.into_iter().map(|(_, name, item)| (name, item)).collect::<BTreeMap<_, _>>(),
        "rust_sha256": format!("{:x}", Sha256::digest(output.source.as_bytes())),
    })))
}

fn archive_pin(path: &Path) -> Result<FilePin> {
    let mut file = File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return Err(validation(
            "bootstrap archive member exceeds its supported bound",
        ));
    }
    let mut sha = Sha256::new();
    let size = io::copy(&mut file, &mut sha)?;
    if size != meta.len() {
        return Err(validation("bootstrap archive member size changed"));
    }
    Ok(FilePin {
        size,
        digest: sha.finalize().into(),
    })
}

// Save orders each table by its primary key. The executable also checks the
// key(s) decoded from the selected frame, so an offset cannot attest a
// different callable even if the order were changed.
fn record_pins(
    directory: &Path,
    table: &str,
    rows: &llmlang_spg::Rows,
) -> Result<BTreeMap<String, proc_macro2::TokenStream>> {
    let raw = fs::read(directory.join(format!("{table}.dump")))?;
    let magic = b"LLSPG\x0b\r\n";
    if !raw.starts_with(magic) {
        return Err(validation("unexpected bootstrap archive magic"));
    }
    let mut offset = magic.len();
    let mut pins = BTreeMap::new();
    for key in rows.keys() {
        let header = raw
            .get(offset..)
            .and_then(|tail| tail.get(..40))
            .ok_or_else(|| validation("short bootstrap record header"))?;
        let size = 40 + u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
        let frame = raw
            .get(offset..)
            .and_then(|tail| tail.get(..size))
            .ok_or_else(|| validation("short bootstrap record"))?;
        let digest: [u8; 32] = Sha256::digest(frame).into();
        let position = offset as u64;
        pins.insert(
            key.clone(),
            quote!(bootstrap_package::RecordPin {
                offset: #position, size: #size, digest: [#(#digest),*],
            }),
        );
        offset += size;
    }
    if offset != raw.len() {
        return Err(validation(
            "extra bootstrap records after selected primary keys",
        ));
    }
    Ok(pins)
}

fn member_pins(
    program: &Program,
    output: &native::Output,
    directory: &Path,
    packages: &BTreeMap<&str, &Program>,
    vector: bool,
    combined: Option<&Package>,
    hosted: bool,
) -> Result<Vec<(proc_macro2::TokenStream, String, Value)>> {
    use llmlang_spg::semantic_identity::SemanticFunction;

    let functions = &program.tables["functions"];
    let signatures = &program.tables["function_signatures"];
    let function_pins = record_pins(directory, "functions", functions)?;
    let signature_pins = record_pins(directory, "function_signatures", signatures)?;
    let unit = vector.then(|| syn::parse_file(&output.source)).transpose().map_err(validation)?;
    let checked = unit.as_ref().map(checked_native_symbols).unwrap_or_default();
    let mut members = Vec::new();
    for (name, binding) in Server::native_catalog(program)? {
        let (scope, implementation) = binding.select(native::LINUX_X86_64, functions)?;
        let row = SemanticFunction::from_row(implementation, &functions[implementation])
            .map_err(validation)?;
        let named = row
            .named_text
            .ok_or_else(|| validation("package entry requires an exact named callable"))?;
        let signature = &row.function_signature_hash;
        let arch = &row.arch;
        let os = &row.os;
        let body = &row.body_hash;
        let contract = &row.provided_contract_hash;
        let signature_text = signatures[signature]["function_signature_content"]
            .as_str()
            .ok_or_else(|| validation("missing bootstrap callable signature text"))?;
        let calls = output
            .calls
            .get(implementation)
            .ok_or_else(|| validation("missing checked bootstrap callable provider selection"))?;
        let hosted_abi = if hosted {
            checked_hosted_abi(output, implementation, signature_text, calls)?
        } else { None };
        let authority = if let Some(abi) = hosted_abi {
            let mut bytes = vec![abi];
            for call in calls {
                let name = call.binding.as_ref().and_then(|binding| binding.interface.name.rsplit_once('.'))
                    .ok_or_else(|| validation("hosted bootstrap requires a checked qualified provider"))?;
                let mut tags = [0; 18];
                tags[0] = 1;
                bytes.extend(call_ticket(call, tags, Some(name))
                    .ok_or_else(|| validation("hosted bootstrap provider exceeds ticket bounds"))?);
            }
            bytes
        } else if let Some(unit) = &unit {
            let mut bytes = vec![u8::from(checked.contains(&native::source_symbol(implementation).to_string()))];
            for call in calls {
                let Some(ticket) = vector_ticket(packages, &checked, call, combined, unit) else { continue; };
                bytes.extend(ticket);
            }
            bytes
        } else {
            let mut bytes = Vec::new();
            for call in calls.iter().filter(|call| call.binding.is_none()) {
                let Some(text) = callable_signature(program, &call.callee_impl_hash) else { continue; };
                let Some(abi) = callable_abi::flow_abi(text, false, false) else { continue; };
                bytes.extend(call.callee_impl_hash.as_bytes());
                bytes.extend(call.required_contract_hash.as_bytes());
                bytes.extend(abi);
            }
            bytes
        };
        let authority = syn::LitByteStr::new(&authority, proc_macro2::Span::call_site());
        let named_digest: [u8; 32] = Sha256::digest(named.text.as_bytes()).into();
        let function = &function_pins[implementation];
        let signature_record = &signature_pins[signature];
        members.push((quote!(bootstrap_package::MemberPin {
            name: #name, identity: [#implementation, #signature, #body, #contract, #arch, #os],
            named_digest: [#(#named_digest),*], signature_text: #signature_text,
            function: #function, signature: #signature_record, authority: #authority,
        }), name, json!({
            "implementation": implementation, "signature": signature, "body": body, "contract": contract,
            "scope": [arch, os], "binding_scope": scope, "signature_text": signature_text, "calls": calls,
            "named_sha256": format!("{:x}", sha2::digest::Output::<Sha256>::from(named_digest)),
        })));
    }
    Ok(members)
}

// The hosted pass consumes source that already has a full ordinary proof.
// Match the actual Rust unit and every selected edge before issuing an ABI.
fn checked_hosted_abi(
    output: &native::Output,
    implementation: &str,
    signature: &str,
    calls: &BTreeSet<crate::obligations::ResolvedCall>,
) -> Result<Option<u8>> {
    let Some((abi, receipt)) = output.ordinary_launchers.subjects.get(implementation).map(|r| (3, r))
        .or_else(|| output.ordinary_frames.subjects.get(implementation).map(|r| (2, r)))
    else { return Ok(None); };
    let subject = &receipt["subject"];
    let checked_calls = subject["calls"].as_array()
        .ok_or_else(|| validation("missing hosted bootstrap call proof"))?;
    let actual_calls = serde_json::to_value(calls)?;
    let actual_calls = actual_calls.as_array().expect("serialized call set");
    let actual = format!("{:x}", Sha256::digest(output.source.as_bytes()));
    let signature_matches = if abi == 3 {
        signature == llmlang_spg::canonical_ast::ordinary_launcher::SIGNATURE
    } else { signature == llmlang_spg::canonical_ast::ordinary_run_frame::SIGNATURE };
    if receipt["status"] != "CHECKED_LINKED_RUST"
        || subject["implementation_hash"] != implementation
        || subject["rust_sha256"] != actual
        || actual_calls.len() != checked_calls.len()
        || actual_calls.iter().any(|call| !checked_calls.contains(call))
        || !signature_matches
    {
        return Err(validation("hosted bootstrap ABI requires the exact linked ordinary proof"));
    }
    Ok(Some(abi))
}

fn callable_signature<'a>(program: &'a Program, implementation: &str) -> Option<&'a str> {
    let signature = program.tables["functions"].get(implementation)?["function_signature_hash"].as_str()?;
    program.tables["function_signatures"].get(signature)?["function_signature_content"].as_str()
}

// The checked native wrapper output is already independently verified. Read
// only the callable ABI, never a body or a host emitter's translated tokens.
fn checked_native_symbols(file: &syn::File) -> BTreeSet<String> {
    file.items.iter().filter_map(|item| {
        let syn::Item::Fn(function) = item else { return None; };
        let syn::ReturnType::Type(_, ty) = &function.sig.output else { return None; };
        let syn::Type::Path(path) = ty.as_ref() else { return None; };
        let last = path.path.segments.last()?;
        let syn::PathArguments::AngleBracketed(arguments) = &last.arguments else { return None; };
        let syn::GenericArgument::Type(syn::Type::Path(error)) = arguments.args.last()? else { return None; };
        (last.ident == "Result" && error.path.is_ident("LlmlangError")).then(|| function.sig.ident.to_string())
    }).collect()
}

fn vector_ticket(
    packages: &BTreeMap<&str, &Program>,
    checked: &BTreeSet<String>,
    call: &crate::obligations::ResolvedCall,
    combined: Option<&Package>,
    unit: &syn::File,
) -> Option<[u8; 242]> {
    let implementation = &call.callee_impl_hash;
    let mut matches = packages.values().filter(|p| p.tables["functions"].contains_key(implementation));
    let provider = *matches.next()?;
    if matches.next().is_some() { return None; }
    let row = &provider.tables["functions"][implementation];
    let (abi, qualified) = if provider.name == "stdlib" && crate::unified_source::is_vector_clone(row) {
        let mut abi = [0; 18];
        abi[..3].copy_from_slice(&[13, 1, 4]);
        (abi, Some(("stdlib", "to_vec")))
    } else if provider.name == "stdlib" && crate::unified_source::is_vector_extend(row) {
        let mut abi = [0; 18];
        abi[..4].copy_from_slice(&[14, 2, 15, 4]);
        (abi, Some(("stdlib", "extend_from_slice")))
    } else {
        let signature = callable_signature(provider, implementation)?;
        let qualified = call.binding.as_ref().and_then(|binding| binding.interface.name.rsplit_once('.'));
        let abi = if let Some(package) = combined.filter(|_| {
            provider.name == "stdlib" && qualified == Some(("stdlib", "append_bytes"))
        }) {
            // The named provider declares Sequence<U8>. Its ordinary checked
            // ABI reads that sequence through a shared byte slice.
            crate::startup_frame::reserved_output::check_provider(package, unit, call).ok()?;
            callable_abi::flow_abi(&signature.replace("Sequence<U8>", "ByteSlice"), true, true)?
        } else {
            if !checked.contains(&native::source_symbol(implementation).to_string()) { return None; }
            callable_abi::flow_abi(signature, true, combined.is_some())?
        };
        (abi, qualified)
    };
    call_ticket(call, abi, qualified)
}

pub(super) fn call_ticket(
    call: &crate::obligations::ResolvedCall,
    abi: [u8; 18],
    qualified: Option<(&str, &str)>,
) -> Option<[u8; 242]> {
    let mut ticket = [0; 242];
    if let Some((module, name)) = qualified {
        if module.is_empty() || name.is_empty() || module.len() + name.len() > 94 { return None; }
        ticket[146] = module.len() as u8;
        ticket[147] = name.len() as u8;
        ticket[148..148 + module.len()].copy_from_slice(module.as_bytes());
        let offset = 148 + module.len();
        ticket[offset..offset + name.len()].copy_from_slice(name.as_bytes());
    }
    ticket[..64].copy_from_slice(call.callee_impl_hash.as_bytes());
    ticket[64..128].copy_from_slice(call.required_contract_hash.as_bytes());
    ticket[128..146].copy_from_slice(&abi);
    Some(ticket)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_adapter_preserves_only_the_sealed_ordinary_input() {
        let linked = "#![allow(dead_code)] new_main ordinary_functions module";
        let adapter = Attachment {
            suffix: " module".into(),
            ordinary_main: "old_main".into(),
            package_main: "new_main".into(),
            linked_digest: Sha256::digest(linked.as_bytes()).into(),
        };
        assert_eq!(
            adapter.ordinary_input(linked).unwrap(),
            "#![allow(dead_code)] old_main ordinary_functions"
        );
        for changed in [
            "#![allow(dead_code)] altered_main ordinary_functions module",
            "#![allow(dead_code)] new_main altered_functions module",
        ] {
            assert!(adapter.ordinary_input(changed).is_err());
        }
    }
}
