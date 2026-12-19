//! Preserve the historical Linux File-open contract at the migration boundary.

use super::{
    framing_projection::emitted,
    native, obligations,
    stdio_entry_projection::{load_dependencies, STDLIB, SYSCALLS},
    validation, Result, Server,
};
use quote::{format_ident, quote, ToTokens};
use std::{collections::BTreeMap, fs, os::unix::net::UnixListener, process::Command};
use syn::{parse_quote, File, ItemFn};

const OPEN: &str = "3ee9d60d9bc755e416bb90c2cb7aa370f359e599c55cef3a140342782e929449";
const OPTIONS: &str = "febd06e3ed1a6f90e91dd2c36e5cb035894a6dcd87f4d1c3e514c607379267d1";
const ACCESS: &str = "04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b";
const CREATION: &str = "62b29fe74322e8e1c75efe95e0a318ce30f47e23fdf1b5c3fd91433506903f5b";
const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const RAW: &str = "19658493cb4c10f2de01323bd32426b74f36e3e869b080e9de3f50b26b3fded7";

const C_STRING: &str = "b4199476d83affc7e4b6f99a177496bdb6113947095c888f1331a40bfc42bcba";
const SYSCALL_EDGES: [(&str, &str, u16, usize); 3] = [
    (
        "openat",
        "e72cff0645c9ff149adeb33ddc72038e3613632c52596644c76bbfc0096f4d41",
        257,
        4,
    ),
    (
        "stat",
        "69fbc5a1878bb32d9bd16aab579c45d7c5df6ab95a84b9100ac3cdc43f2d912e",
        4,
        2,
    ),
    (
        "fstat",
        "507db3c4e002153baf031401628a6fa66a0e0d43c55492db6bdc7b15111ba93f",
        5,
        2,
    ),
];

/// Match the archived wrapper's raw number, complete ABI words and signed return channel.
fn check_wrapper(
    file: &File,
    operation: &str,
    implementation: &str,
    number: u16,
    arity: usize,
) -> Result<()> {
    let raw = native::source_symbol(RAW);
    let wrapper = format_ident!("llmlang_syscall_{operation}__{implementation}");
    let parameters: Vec<_> = (0..arity)
        .map(|index| format_ident!("word_{index}"))
        .collect();
    let padding = vec![quote!(0); 6 - arity];
    let expected: ItemFn = parse_quote! {
        pub unsafe fn #wrapper(#(#parameters: usize),*) -> isize {
            unsafe { #raw(#number as usize, #(#parameters,)* #(#padding),*) }
        }
    };
    let actual = emitted(file, wrapper)?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed archived {operation} ABI wrapper"
        )));
    }
    Ok(())
}

/// Check the exact open dependency closure and observe the archived result and lifetime on Linux.
#[test]
fn archived_linux_open_preserves_path_errors_and_closes_rejected_owners() -> Result<()> {
    let state = super::tests::private_state_directory();
    let mut server = Server::open(state.path())?;
    load_dependencies(&mut server)?;
    let owner = &server.state.snapshots[STDLIB];
    let provider = &server.state.snapshots[SYSCALLS];
    let linked = server.validate(owner)?;
    let stdlib = Server::native_catalog(owner)?;
    let syscalls = Server::native_catalog(provider)?;
    let target = native::LINUX_X86_64;
    let name = "stdlib.io.open";
    assert_eq!(
        stdlib[name].select(target, &linked.tables["functions"])?,
        (target, OPEN)
    );

    let output = native::lower(
        "stdlib",
        &linked,
        &BTreeMap::from([(name.into(), OPEN.into())]),
        &server.native_catalogs(owner)?,
        &server.native_owners(owner, &linked)?,
        target,
        None,
        None,
        None,
    )?;
    let edges = &output.calls[OPEN];
    assert_eq!(edges.len(), 1 + SYSCALL_EDGES.len());
    let stored = owner.tables["verification_obligations"]
        .iter()
        .filter_map(|(id, row)| {
            (row["kind"] == "call_compatibility" && row["caller_impl_hash"] == OPEN)
                .then_some((id.clone(), row.clone()))
        })
        .collect();
    assert_eq!(
        obligations::rows(&linked, &BTreeMap::from([(OPEN.into(), edges.clone())]))?,
        stored
    );
    assert!(edges.iter().any(|edge| {
        edge.callee_impl_hash == C_STRING
            && edge
                .binding
                .as_ref()
                .is_some_and(|binding| binding.interface == stdlib["stdlib.cstring_from_bytes"].pin)
    }));
    let file = syn::parse_file(&output.source).map_err(validation)?;
    for (operation, implementation, number, arity) in SYSCALL_EDGES {
        let name = format!("syscalls.{operation}");
        assert_eq!(
            syscalls[&name].select(target, &linked.tables["functions"])?,
            (target, implementation)
        );
        assert!(
            edges.iter().any(|edge| {
                edge.callee_impl_hash == implementation
                    && edge
                        .binding
                        .as_ref()
                        .is_some_and(|binding| binding.interface == syscalls[&name].pin)
            }),
            "{name}"
        );
        check_wrapper(&file, operation, implementation, number, arity)?;
    }

    let open = native::source_symbol(OPEN);
    let options = format_ident!("Record_{OPTIONS}");
    let access = format_ident!("Constant_{ACCESS}");
    let creation = format_ident!("Constant_{CREATION}");
    let error = format_ident!("Constant_{ERROR}");
    let stat = format_ident!("llmlang_syscall_stat__{}", SYSCALL_EDGES[1].1);
    let fstat = format_ident!("llmlang_syscall_fstat__{}", SYSCALL_EDGES[2].1);
    let driver = quote! {
        use archived::{#open, #options, #access, #creation, #error};
        use std::{fs, os::{fd::AsRawFd, unix::fs::{FileTypeExt, MetadataExt}}};

        extern "C" { fn fcntl(fd: i32, command: i32, ...) -> i32; }

        fn check_metadata_writes() {
            const CANARY: u64 = 0x5b5b5b5b5b5b5b5b;
            let mut by_path = [CANARY; 20];
            let mut by_descriptor = [CANARY; 20];
            let file = fs::File::open("regular").unwrap();
            let expected_mode = file.metadata().unwrap().mode();
            // Supply 18 aligned u64 words with one guard word on each side.
            let path_buffer = by_path[1..19].as_mut_ptr() as usize;
            let descriptor_buffer = by_descriptor[1..19].as_mut_ptr() as usize;
            assert_eq!(unsafe { archived::#stat(c"regular".as_ptr() as usize, path_buffer) }, 0);
            assert_eq!(unsafe { archived::#fstat(file.as_raw_fd() as usize, descriptor_buffer) }, 0);
            for words in [by_path, by_descriptor] {
                assert_eq!((words[0], words[19]), (CANARY, CANARY));
                assert_eq!(words[4] as u32, expected_mode);
            }
            let mut rejected = [CANARY; 20];
            let buffer = rejected[1..19].as_mut_ptr() as usize;
            assert_eq!(unsafe { archived::#stat(c"missing".as_ptr() as usize, buffer) }, -2);
            assert_eq!(rejected, [CANARY; 20]);
            assert_eq!(unsafe { archived::#fstat(usize::MAX, buffer) }, -9);
            assert_eq!(rejected, [CANARY; 20]);
        }

        fn main() {
            let options = |access, creation, truncate, append| #options {
                access, creation, truncate, append,
            };
            let read = options(#access::ReadOnly, #creation::OpenExisting, false, false);
            let exclusive = options(#access::WriteOnly, #creation::CreateNew, false, false);
            let append = options(#access::WriteOnly, #creation::OpenExisting, false, true);
            let truncate = options(#access::WriteOnly, #creation::OpenExisting, true, false);

            assert!(matches!(#open(b"missing", read), Err(#error::NotFound)));
            assert!(matches!(#open(b"regular\0ignored", read), Err(#error::InvalidInput)));
            for invalid in [
                options(#access::ReadOnly, #creation::OpenOrCreate, false, false),
                options(#access::ReadOnly, #creation::OpenExisting, true, false),
                options(#access::ReadOnly, #creation::OpenExisting, false, true),
            ] {
                assert!(matches!(#open(b"missing", invalid), Err(#error::InvalidInput)));
            }
            assert!(!fs::exists("missing").unwrap());
            assert!(matches!(#open(b"regular", exclusive), Err(#error::AlreadyExists)));
            assert_eq!(fs::read("regular").unwrap(), b"retained");
            check_metadata_writes();

            let descriptor_count = || fs::read_dir("/proc/self/fd").unwrap().count();
            let before = descriptor_count();
            for _ in 0..32 {
                // The directory can be opened. Its fstat rejection must drop the acquired File.
                assert!(matches!(#open(b"directory", read), Err(#error::NotRegularFile)));
                // Linux openat rejects a Unix socket. The archived stat fallback classifies it.
                assert!(fs::metadata("listener").unwrap().file_type().is_socket());
                assert!(matches!(#open(b"listener", read), Err(#error::NotRegularFile)));
                assert_eq!(descriptor_count(), before);
            }
            for (path, options) in [(b"regular".as_slice(), append), (b"new".as_slice(), exclusive)] {
                let file = #open(path, options).unwrap();
                let fd = file.__llmlang_resource_get() as i32;
                assert!(fd >= 0);
                assert_eq!(unsafe { fcntl(fd, 1) }, 1);
                drop(file);
                assert_eq!(unsafe { fcntl(fd, 1) }, -1);
                assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(9));
            }
            assert_eq!(fs::read("regular").unwrap(), b"retained");
            assert!(fs::metadata("new").unwrap().is_file());
            drop(#open(b"regular", truncate).unwrap());
            assert_eq!(fs::metadata("regular").unwrap().len(), 0);
            assert_eq!(descriptor_count(), before);
        }
    };
    let source = state.path().join("open.rs");
    fs::write(
        &source,
        format!("mod archived {{\n{}\n}}\n{driver}", output.source),
    )?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let sandbox = tempfile::tempdir_in(state.path())?;
        fs::write(sandbox.path().join("regular"), b"retained")?;
        fs::create_dir(sandbox.path().join("directory"))?;
        let _listener = UnixListener::bind(sandbox.path().join("listener"))?;
        let executable = sandbox.path().join("open");
        let compiled = Command::new(&rustc)
            .args([
                "--edition=2021",
                "--target",
                "x86_64-unknown-linux-gnu",
                "-C",
                optimization,
            ])
            .arg(&source)
            .arg("-o")
            .arg(&executable)
            .output()?;
        assert!(
            compiled.status.success(),
            "{optimization}: {}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let observed = Command::new(&executable)
            .current_dir(sandbox.path())
            .output()?;
        assert!(
            observed.status.success(),
            "{optimization}: {}",
            String::from_utf8_lossy(&observed.stderr)
        );
    }
    Ok(())
}
