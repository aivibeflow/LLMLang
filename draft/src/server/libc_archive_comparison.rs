//! Exact archive-only comparison of selected Linux libc C veneers.

use super::{
    c_abi, changes,
    framing_projection::emitted,
    native, native_projection, obligations,
    stdio_entry_projection::{load_dependencies, SYSCALLS},
    stdlib_projection::require_item,
    validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_stdio::Provider,
        errno_access_archive::{LIBC_SNAPSHOT, LOCATION, TASK, THREAD},
        libc_descriptor_archive::{
            Operation, CLOSE, CLOSE_SYSCALL, DUP, DUP3, DUP3_SIGNATURE, DUP3_SYSCALL, DUP_SYSCALL,
            SINGLE_SIGNATURE,
        },
        libc_io_archive::{
            Direction, READ, READ_SIGNATURE, READ_SYSCALL, WRITE, WRITE_SIGNATURE, WRITE_SYSCALL,
        },
    },
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use syn::{parse_quote, File, ItemFn, Type};

const OWNER: &str = "libc";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const RAW: &str = "19658493cb4c10f2de01323bd32426b74f36e3e869b080e9de3f50b26b3fded7";
const TARGET: native::Target<'_> = native::LINUX_X86_64;

struct Archived {
    name: &'static str,
    operation: &'static str,
    implementation: &'static str,
    signature: &'static str,
    syscall: &'static str,
    number: u16,
    symbol: &'static str,
    operation_kind: OperationKind,
    c_prototype: &'static str,
}

#[derive(Clone, Copy)]
enum OperationKind {
    Transfer(Direction),
    Descriptor(Operation),
}

const BYTE_TRANSFERS: [Archived; 2] = [
    Archived {
        name: "libc.read",
        operation: "read",
        implementation: READ,
        signature: READ_SIGNATURE,
        syscall: READ_SYSCALL,
        number: 0,
        symbol: "llmlang_c_read",
        operation_kind: OperationKind::Transfer(Direction::Read),
        c_prototype: "ssize_t llmlang_c_read(int fd, void * buf, size_t count);",
    },
    Archived {
        name: "libc.write",
        operation: "write",
        implementation: WRITE,
        signature: WRITE_SIGNATURE,
        syscall: WRITE_SYSCALL,
        number: 1,
        symbol: "llmlang_c_write",
        operation_kind: OperationKind::Transfer(Direction::Write),
        c_prototype: "ssize_t llmlang_c_write(int fd, const void * buf, size_t count);",
    },
];

const DESCRIPTORS: [Archived; 3] = [
    Archived {
        name: "libc.close",
        operation: "close",
        implementation: CLOSE,
        signature: SINGLE_SIGNATURE,
        syscall: CLOSE_SYSCALL,
        number: 3,
        symbol: "llmlang_c_close",
        operation_kind: OperationKind::Descriptor(Operation::Close),
        c_prototype: "int llmlang_c_close(int fd);",
    },
    Archived {
        name: "libc.dup",
        operation: "dup",
        implementation: DUP,
        signature: SINGLE_SIGNATURE,
        syscall: DUP_SYSCALL,
        number: 32,
        symbol: "llmlang_c_dup",
        operation_kind: OperationKind::Descriptor(Operation::Dup),
        c_prototype: "int llmlang_c_dup(int oldfd);",
    },
    Archived {
        name: "libc.dup3",
        operation: "dup3",
        implementation: DUP3,
        signature: DUP3_SIGNATURE,
        syscall: DUP3_SYSCALL,
        number: 292,
        symbol: "llmlang_c_dup3",
        operation_kind: OperationKind::Descriptor(Operation::Dup3),
        c_prototype: "int llmlang_c_dup3(int oldfd, int newfd, int flags);",
    },
];

type Providers = BTreeMap<&'static str, [Provider; 2]>;

fn lower(package: &Package, archives: &[Archived]) -> Result<(native::Output, Providers)> {
    let program = native_projection::shipped(OWNER, package)?;
    if super::snapshot_id(&program)? != LIBC_SNAPSHOT {
        return Err(validation("changed archived libc snapshot"));
    }
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    load_dependencies(&mut server)?;
    let linked = server.validate(&program)?;
    let catalog = Server::native_catalog(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let roots = archives
        .iter()
        .map(|entry| (entry.name.into(), entry.implementation.into()))
        .collect();
    let mut output = native::lower(
        OWNER,
        &linked,
        &roots,
        &bindings,
        &server.native_owners(&program, &linked)?,
        TARGET,
        None,
        None,
        None,
    )?;
    let libc_calls = &package.tables["verification_obligations"];
    let kernel_calls = &server.state.snapshots[SYSCALLS].tables["verification_obligations"];
    let mut closure: Vec<(&str, Vec<&str>, &llmlang_spg::Rows)> = vec![
        (LOCATION, vec![TASK, THREAD], libc_calls),
        (RAW, vec![], libc_calls),
    ];
    for archive in archives {
        closure.extend([
            (
                archive.implementation,
                vec![archive.syscall, LOCATION],
                libc_calls,
            ),
            (archive.syscall, vec![RAW], kernel_calls),
        ]);
    }
    if output.executable || !output.imports.is_empty() || output.calls.len() != closure.len() {
        return Err(validation(format!(
            "changed archived libc veneer closure: {:?}",
            output.calls.keys()
        )));
    }
    for (caller, expected, archive) in closure {
        let edges = output
            .calls
            .get(caller)
            .ok_or_else(|| validation("missing archived libc veneer closure row"))?;
        let actual = edges
            .iter()
            .map(|edge| edge.callee_impl_hash.as_str())
            .collect::<BTreeSet<_>>();
        let stored = archive
            .iter()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller
            })
            .map(|(id, row)| (id.clone(), row.clone()))
            .collect();
        if actual != expected.iter().copied().collect()
            || edges.len() != expected.len()
            || obligations::rows(&linked, &BTreeMap::from([(caller.into(), edges.clone())]))?
                != stored
        {
            return Err(validation(format!("changed archived libc veneer edges for {caller}: expected {expected:?}, found {actual:?}")));
        }
    }

    let mut providers = BTreeMap::new();
    let mut declarations = BTreeMap::new();
    for archive in archives {
        let row = &package.tables["functions"][archive.implementation];
        let selected = &catalog[archive.name];
        let signature = package.function_signature(row).map_err(validation)?.typed;
        if selected.select(TARGET, &package.tables["functions"])?
            != (TARGET, archive.implementation)
            || row["provided_contract_hash"] != CONTRACT
            || row["function_signature_hash"] != archive.signature
            || changes::function_identity(&signature, &row["canonical_body"], CONTRACT, TARGET)?
                != archive.implementation
        {
            return Err(validation("changed archived libc veneer binding"));
        }
        let raw = program
            .native_export(&selected.pin.interface_hash)
            .ok_or_else(|| validation("missing archived libc C declaration"))?;
        let declaration =
            llmlang_spg::CExport::from_value(&package.manifest, raw).map_err(validation)?;
        if declaration.symbol != archive.symbol {
            return Err(validation("changed archived libc C export symbol"));
        }
        declarations.insert(archive.name.into(), declaration);
        let kernel = format!("syscalls.{}", archive.operation);
        let references = [
            (&kernel[..], archive.syscall, SYSCALLS),
            ("libc.errno_location", LOCATION, LIBC_SNAPSHOT),
        ]
        .map(|(qualified, pin, snapshot)| -> Result<Provider> {
            let binding = &bindings.interfaces[archive.implementation][qualified];
            let edge = output.calls[archive.implementation]
                .iter()
                .find(|edge| edge.callee_impl_hash == pin)
                .ok_or_else(|| validation("missing archived libc veneer edge"))?;
            let selected = edge
                .binding
                .as_ref()
                .ok_or_else(|| validation("missing archived libc provider binding"))?;
            let provider = &linked.tables["functions"][pin];
            if binding.select(TARGET, &linked.tables["functions"])? != (TARGET, pin)
                || selected.interface != binding.pin
                || (selected.target_arch.as_str(), selected.target_os.as_str()) != TARGET
                || (selected.binding_arch.as_str(), selected.binding_os.as_str()) != TARGET
                || provider["provided_contract_hash"] != edge.required_contract_hash
            {
                return Err(validation("changed archived libc veneer provider scope"));
            }
            Ok(Provider {
                version_hash: binding.pin.version_hash.clone(),
                snapshot_id: snapshot.into(),
                qualified_interface: qualified.into(),
                interface_hash: binding.pin.interface_hash.clone(),
                required_contract_hash: edge.required_contract_hash.clone(),
                function_signature_hash: provider["function_signature_hash"]
                    .as_str()
                    .ok_or_else(|| validation("missing archived libc provider prototype"))?
                    .into(),
                implementation_hash: pin.into(),
            })
        });
        let [syscall, errno] = references;
        providers.insert(archive.implementation, [syscall?, errno?]);
    }
    let header = c_abi::wrap(&linked, &roots, &declarations, &mut output)?;
    for archive in archives {
        if !header.lines().any(|line| line == archive.c_prototype) {
            return Err(validation(format!(
                "missing archived libc prototype {}",
                archive.c_prototype
            )));
        }
    }
    Ok((output, providers))
}

fn historical(
    file: &File,
    archive: &Archived,
    index: usize,
    providers: &[Provider; 2],
) -> Result<Value> {
    match archive.operation_kind {
        OperationKind::Transfer(direction) => {
            historical_transfer(file, archive, direction, index, providers)
        }
        OperationKind::Descriptor(operation) => {
            historical_descriptor(file, archive, operation, index, providers)
        }
    }
}

fn historical_transfer(
    file: &File,
    archive: &Archived,
    direction: Direction,
    index: usize,
    providers: &[Provider; 2],
) -> Result<Value> {
    let symbol = native::source_symbol(archive.implementation);
    let raw = native::source_symbol(RAW);
    let errno = native::source_symbol(LOCATION);
    let syscall = format_ident!("llmlang_syscall_{}__{}", archive.operation, archive.syscall);
    let (pointer, operand): (Type, syn::Expr) = match direction {
        Direction::Read => (
            parse_quote!(*mut u8),
            parse_quote!((buffer) as *mut _ as *mut u8 as usize),
        ),
        Direction::Write => (
            parse_quote!(*const u8),
            parse_quote!((buffer) as *const _ as *const u8 as usize),
        ),
    };
    let number = archive.number;
    require_item(
        &file.items,
        quote! {
            pub unsafe fn #syscall(word_0: usize, word_1: usize, word_2: usize) -> isize {
                unsafe { #raw(#number as usize, word_0, word_1, word_2, 0, 0, 0) }
            }
        },
    )?;
    let c_symbol = archive.symbol;
    let wrapper = format_ident!("llmlang_c_adapter_{index}");
    require_item(
        &file.items,
        quote! {
            #[export_name = #c_symbol]
            pub unsafe extern "C" fn #wrapper(arg_0: I32, arg_1: #pointer, arg_2: u64) -> i64 {
                unsafe { #symbol(arg_0, arg_1, arg_2) }
            }
        },
    )?;
    let expected: ItemFn = parse_quote! {
        #[deny(unsafe_op_in_unsafe_fn)]
        pub unsafe fn #symbol(fd: I32, buffer: #pointer, count: u64) -> i64 {
            unsafe {
                let raw = unsafe { #syscall((fd as u32) as usize, #operand, (count as Usize) as usize) } as i64;
                if raw < 0i64 {
                    *#errno() = (-raw) as i32;
                    -1i64
                } else {
                    raw
                }
            }
        }
    };
    let actual = emitted(file, symbol)?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted archived libc veneer: {}",
            actual.to_token_stream()
        )));
    }
    direction.comparison_body(providers).map_err(validation)
}

fn historical_descriptor(
    file: &File,
    archive: &Archived,
    operation: Operation,
    index: usize,
    providers: &[Provider; 2],
) -> Result<Value> {
    let symbol = native::source_symbol(archive.implementation);
    let raw = native::source_symbol(RAW);
    let errno = native::source_symbol(LOCATION);
    let syscall = format_ident!("llmlang_syscall_{}__{}", archive.operation, archive.syscall);
    let number = archive.number;
    let count = if matches!(operation, Operation::Dup3) {
        3
    } else {
        1
    };
    let words: Vec<_> = (0..count)
        .map(|index| format_ident!("word_{index}"))
        .collect();
    let padding = (count..6).map(|_| quote!(0));
    require_item(
        &file.items,
        quote! {
            pub unsafe fn #syscall(#(#words: usize),*) -> isize {
                unsafe { #raw(#number as usize, #(#words,)* #(#padding),*) }
            }
        },
    )?;
    let c_symbol = archive.symbol;
    let wrapper = format_ident!("llmlang_c_adapter_{index}");
    let c_arguments: Vec<_> = (0..count)
        .map(|index| format_ident!("arg_{index}"))
        .collect();
    require_item(
        &file.items,
        quote! {
            #[export_name = #c_symbol]
            pub unsafe extern "C" fn #wrapper(#(#c_arguments: I32),*) -> I32 {
                unsafe { #symbol(#(#c_arguments),*) }
            }
        },
    )?;
    let (params, args) = if count == 3 {
        (
            quote!(oldfd: I32, newfd: I32, flags: I32),
            quote!(
                (oldfd as u32) as usize,
                (newfd as u32) as usize,
                (flags) as usize
            ),
        )
    } else {
        (quote!(fd: I32), quote!((fd as u32) as usize))
    };
    let success = if matches!(operation, Operation::Close) {
        quote!(0i32)
    } else {
        quote!(raw as i32)
    };
    let expected: ItemFn = parse_quote! {
        #[deny(unsafe_op_in_unsafe_fn)]
        pub unsafe fn #symbol(#params) -> I32 {
            unsafe {
                let raw = unsafe { #syscall(#args) } as i64;
                if raw < 0i64 {
                    *#errno() = (-raw) as i32;
                    -1i32
                } else {
                    #success
                }
            }
        }
    };
    let actual = emitted(file, symbol)?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted archived libc veneer: {}",
            actual.to_token_stream()
        )));
    }
    operation.comparison_body(providers).map_err(validation)
}

fn comparison_only(signature: &str, body: &Value, refusal: &str) -> Result<()> {
    let mut bad = body.clone();
    bad["body"]["on_negative"]["result"] = json!(0);
    if body_hash(&bad).is_ok() {
        return Err(validation("archived libc veneer accepted a changed return"));
    }
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .map_err(validation)?;
    let function = SemanticFunction::new(signature, body.clone(), CONTRACT, TARGET.0, TARGET.1)
        .map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    let storage = llmlang_spg::unified_record_proto_json(
        &package.manifest,
        "functions",
        &function.impl_hash,
        &row,
    );
    package
        .tables
        .get_mut("functions")
        .expect("unified function table")
        .insert(function.impl_hash, row);
    for result in [
        storage.map(|_| ()),
        llmlang_spg::Graph::from_named_package(&package, Some(OWNER)).map(|_| ()),
        llmlang_spg::Graph::from_linked_package(&package, Some(OWNER)).map(|_| ()),
    ] {
        if !result.is_err_and(|error| error.to_string().contains(refusal)) {
            return Err(validation(
                "archived libc byte transfer reached storage or graph admission",
            ));
        }
    }
    Ok(())
}

/// Compare the exact installed archive source, Linux native body and selected C ABI.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let mut comparisons = compare_group(package, &BYTE_TRANSFERS)?;
    for (implementation, hashes) in compare_group(package, &DESCRIPTORS)? {
        if comparisons.insert(implementation, hashes).is_some() {
            return Err(validation("duplicate archived libc veneer"));
        }
    }
    Ok(comparisons)
}

fn compare_group(
    package: &Package,
    archives: &[Archived],
) -> Result<BTreeMap<String, (String, String)>> {
    let (output, providers) = lower(package, archives)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    require_item(
        &file.items,
        quote!(
            type I32 = i32;
        ),
    )?;
    if archives
        .iter()
        .any(|archive| matches!(archive.operation_kind, OperationKind::Transfer(_)))
    {
        require_item(
            &file.items,
            quote!(
                type Usize = usize;
            ),
        )?;
    }
    archives
        .iter()
        .enumerate()
        .map(|(index, archive)| {
            let pins = &providers[archive.implementation];
            let native = historical(&file, archive, index, pins)?;
            let source = package.tables["functions"][archive.implementation]["canonical_body"]
                .as_str()
                .expect("archived libc byte transfer source");
            let (extra_controls, refusal): (&[(&str, &str)], _) = match archive.operation_kind {
                OperationKind::Transfer(_) => (
                    &[("fd as U32", "0u32"), ("-1i64", "0i64")],
                    "archived libc byte transfer is available only for comparison",
                ),
                OperationKind::Descriptor(Operation::Dup3) => (
                    &[
                        ("oldfd as U32", "newfd as U32"),
                        ("newfd as U32", "0u32"),
                        ("-1i32", "0i32"),
                    ],
                    "archived libc descriptor operation is available only for comparison",
                ),
                OperationKind::Descriptor(_) => (
                    &[("fd as U32", "0u32"), ("-1i32", "0i32")],
                    "archived libc descriptor operation is available only for comparison",
                ),
            };
            let project = |source: &str| match archive.operation_kind {
                OperationKind::Transfer(direction) => direction.project(source, pins),
                OperationKind::Descriptor(operation) => operation.project(source, pins),
            };
            let common_controls = [
                ("raw < 0i64", "raw <= 0i64"),
                ("(-raw) as I32", "raw as I32"),
            ];
            for &(original, replacement) in common_controls.iter().chain(extra_controls) {
                let mutated = source.replace(original, replacement);
                if mutated == source || project(&mutated).is_ok() {
                    return Err(validation(
                        "archived libc veneer accepted changed named behavior",
                    ));
                }
            }
            let named = project(source).map_err(validation)?;
            comparison_only(archive.signature, &named, refusal)?;
            if named != native {
                return Err(validation("changed archived libc veneer identity"));
            }
            Ok((
                archive.implementation.into(),
                (
                    body_hash(&native).map_err(validation)?,
                    body_hash(&named).map_err(validation)?,
                ),
            ))
        })
        .collect()
}

/// Observe the emitted C ABI entry points, transfer canaries and exact errno update.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_libc_c_byte_transfers_preserve_bytes_and_errno() -> Result<()> {
    use std::{fs, process::Command};

    let package = Server::load_snapshot(&Path::new(native_projection::PACKAGES).join(OWNER))?
        .0
        .package();
    let (output, providers) = lower(&package, &BYTE_TRANSFERS)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    for (index, archive) in BYTE_TRANSFERS.iter().enumerate() {
        historical(&file, archive, index, &providers[archive.implementation])?;
        let mut changed = file.clone();
        let symbol = native::source_symbol(archive.implementation);
        let item = changed
            .items
            .iter_mut()
            .find_map(|item| match item {
                syn::Item::Fn(item) if item.sig.ident == symbol => Some(item),
                _ => None,
            })
            .expect("checked emitted veneer");
        let original = item.block.to_token_stream().to_string();
        let altered = original.replace(
            &quote!(raw < 0i64).to_string(),
            &quote!(raw <= 0i64).to_string(),
        );
        assert_ne!(original, altered);
        item.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
        assert!(historical(&changed, archive, index, &providers[archive.implementation]).is_err());
    }

    let errno = native::source_symbol(LOCATION);
    let driver = quote! {
        use std::io::{Seek, SeekFrom};
        use std::os::fd::AsRawFd;

        fn main() {
            let path = std::env::args_os().nth(1).unwrap();
            let mut regular = std::fs::OpenOptions::new().create_new(true).read(true).write(true).open(&path).unwrap();
            let fd = regular.as_raw_fd();
            let errno = unsafe { #errno() };
            let source = [0xa1u8, b'a', 0, 0xff, 0xa2];
            let mut target = [0xeeu8; 8];
            unsafe {
                errno.write(71);
                assert_eq!(llmlang_c_adapter_1(fd, source.as_ptr().add(1), 3), 3);
                assert_eq!(errno.read(), 71);
                assert_eq!(llmlang_c_adapter_1(fd, source.as_ptr().add(1), 0), 0);
                assert_eq!(errno.read(), 71);
            }
            regular.seek(SeekFrom::Start(0)).unwrap();
            unsafe {
                assert_eq!(llmlang_c_adapter_0(fd, target.as_mut_ptr().add(1), 6), 3);
                assert_eq!(target, [0xee, b'a', 0, 0xff, 0xee, 0xee, 0xee, 0xee]);
                assert_eq!(errno.read(), 71);
                let before = target;
                assert_eq!(llmlang_c_adapter_0(fd, target.as_mut_ptr().add(1), 6), 0);
                assert_eq!(target, before);
                assert_eq!(errno.read(), 71);
                assert_eq!(llmlang_c_adapter_0(-1, target.as_mut_ptr().add(1), 6), -1);
                assert_eq!(target, before);
                assert_eq!(errno.read(), 9);
                errno.write(72);
                assert_eq!(llmlang_c_adapter_1(-1, source.as_ptr().add(1), 3), -1);
                assert_eq!(errno.read(), 9);
            }
            assert_eq!(source, [0xa1, b'a', 0, 0xff, 0xa2]);
            assert_eq!(std::fs::read(path).unwrap(), b"a\0\xff");
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("libc_io_archive.rs");
    let binary = directory.path().join("libc_io_archive");
    fs::write(&source, format!("{}\n{driver}", output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for level in [0, 3] {
        let built = Command::new(&rustc)
            .args(["--edition=2021", "-C", &format!("opt-level={level}")])
            .arg(&source)
            .arg("-o")
            .arg(&binary)
            .output()?;
        assert!(
            built.status.success(),
            "O{level}: {}",
            String::from_utf8_lossy(&built.stderr)
        );
        let observed = Command::new(&binary)
            .arg(directory.path().join(format!("file-{level}")))
            .output()?;
        assert!(
            observed.status.success(),
            "O{level}: {}",
            String::from_utf8_lossy(&observed.stderr)
        );
    }
    Ok(())
}

/// Observe open-file descriptions, close-on-exec, targeted close and errno in the archived C entries.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_libc_c_descriptors_preserve_identity_offsets_and_errno() -> Result<()> {
    use std::{fs, process::Command};

    let package = Server::load_snapshot(&Path::new(native_projection::PACKAGES).join(OWNER))?
        .0
        .package();
    let (output, providers) = lower(&package, &DESCRIPTORS)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    for (index, archive) in DESCRIPTORS.iter().enumerate() {
        historical(&file, archive, index, &providers[archive.implementation])?;
        let mut changed = file.clone();
        let symbol = native::source_symbol(archive.implementation);
        let item = changed
            .items
            .iter_mut()
            .find_map(|item| match item {
                syn::Item::Fn(item) if item.sig.ident == symbol => Some(item),
                _ => None,
            })
            .expect("checked emitted descriptor veneer");
        let original = item.block.to_token_stream().to_string();
        let altered = original.replace(
            &quote!(raw < 0i64).to_string(),
            &quote!(raw <= 0i64).to_string(),
        );
        assert_ne!(original, altered);
        item.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
        assert!(historical(&changed, archive, index, &providers[archive.implementation]).is_err());
    }

    let errno = native::source_symbol(LOCATION);
    let driver = quote! {
        use std::io::{Seek, SeekFrom, Write};
        use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd};
        use std::os::unix::fs::MetadataExt;

        extern "C" { fn fcntl(fd: i32, request: i32, ...) -> i32; }

        fn main() {
            let base = std::path::PathBuf::from(std::env::args_os().nth(1).unwrap());
            let mut file = std::fs::OpenOptions::new().create_new(true).read(true).write(true)
                .open(base.join("source")).unwrap();
            file.write_all(b"data").unwrap();
            file.seek(SeekFrom::Start(1)).unwrap();
            let fd = file.as_raw_fd();
            let errno = unsafe { #errno() };
            unsafe { errno.write(71) };
            let duplicate = unsafe { llmlang_c_adapter_1(fd) };
            assert!(duplicate >= 0 && duplicate != fd);
            assert_eq!(unsafe { fcntl(duplicate, 1) }, 0);
            let mut alias = unsafe { std::fs::File::from_raw_fd(duplicate) };
            assert_eq!(alias.stream_position().unwrap(), 1);
            alias.seek(SeekFrom::Start(2)).unwrap();
            assert_eq!(file.stream_position().unwrap(), 2);
            let duplicate = alias.into_raw_fd();

            let destination = std::fs::File::create(base.join("destination")).unwrap().into_raw_fd();
            assert_eq!(unsafe { llmlang_c_adapter_2(fd, destination, 0x80000) }, destination);
            assert_eq!(unsafe { fcntl(destination, 1) }, 1);
            let mut alias = unsafe { std::fs::File::from_raw_fd(destination) };
            let identity = |metadata: std::fs::Metadata| (metadata.dev(), metadata.ino());
            assert_eq!(identity(alias.metadata().unwrap()), identity(file.metadata().unwrap()));
            assert_eq!(alias.stream_position().unwrap(), 2);
            alias.seek(SeekFrom::Start(3)).unwrap();
            assert_eq!(file.stream_position().unwrap(), 3);
            let destination = alias.into_raw_fd();

            assert_eq!(unsafe { llmlang_c_adapter_0(duplicate) }, 0);
            assert_eq!(unsafe { llmlang_c_adapter_0(destination) }, 0);
            assert_eq!(unsafe { errno.read() }, 71);
            assert_eq!(unsafe { llmlang_c_adapter_0(duplicate) }, -1);
            assert_eq!(unsafe { errno.read() }, 9);
            assert_eq!(unsafe { llmlang_c_adapter_1(-1) }, -1);
            assert_eq!(unsafe { errno.read() }, 9);
            assert_eq!(unsafe { llmlang_c_adapter_2(fd, fd, 0) }, -1);
            assert_eq!(unsafe { errno.read() }, 22);
            assert_eq!(file.stream_position().unwrap(), 3);
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("libc_descriptor_archive.rs");
    let binary = directory.path().join("libc_descriptor_archive");
    fs::write(&source, format!("{}\n{driver}", output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for level in [0, 3] {
        let built = Command::new(&rustc)
            .args(["--edition=2021", "-C", &format!("opt-level={level}")])
            .arg(&source)
            .arg("-o")
            .arg(&binary)
            .output()?;
        assert!(
            built.status.success(),
            "O{level}: {}",
            String::from_utf8_lossy(&built.stderr)
        );
        let sandbox = directory.path().join(format!("test-{level}"));
        fs::create_dir(&sandbox)?;
        let observed = Command::new(&binary).arg(&sandbox).output()?;
        assert!(
            observed.status.success(),
            "O{level}: {}",
            String::from_utf8_lossy(&observed.stderr)
        );
    }
    Ok(())
}
