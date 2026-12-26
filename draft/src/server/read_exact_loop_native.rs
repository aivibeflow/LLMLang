//! Checked native correspondence for the private ordinary read_exact comparison.

use super::{FILE, IO_ERROR, OUTCOME, PREFIX, READ, TRANSFER_ERROR};
use crate::{
    hash, native, native_constant, native_record, read_prefix, validation, Program, Result, Server,
};
use llmlang_spg::canonical_ast::file_transfer::FileTransfer;
use quote::ToTokens;
use serde_json::{json, Value};
use std::process::Command;
use syn::{parse_quote, Block, Expr, File, Ident, Item, ItemFn, ItemMod, LitStr, Stmt};

fn lower(source: &str) -> Result<ItemFn> {
    let fail = || validation("changed read_exact source during private native lowering");
    let mut body: Block = syn::parse_str(source).map_err(validation)?;
    let [_, length, Stmt::Expr(Expr::While(loop_), _), done] = body.stmts.as_mut_slice() else {
        return Err(fail());
    };
    let [Stmt::Expr(Expr::Match(branches), _)] = loop_.body.stmts.as_mut_slice() else {
        return Err(fail());
    };
    let reader = native::source_symbol(READ);
    let implementation = LitStr::new(READ, proc_macro2::Span::call_site());
    let contract = LitStr::new(PREFIX, proc_macro2::Span::call_site());
    let source_call: Expr =
        parse_quote!(call(#implementation, #contract, file, &mut dst[transferred as USize..]));
    if branches.expr.to_token_stream().to_string() != source_call.to_token_stream().to_string() {
        return Err(fail());
    }
    let [bytes, eof, _, error] = branches.arms.as_mut_slice() else {
        return Err(fail());
    };
    let progress = bytes.body.as_ref();
    *bytes.body = parse_quote!({
        if count == 0 || count > length - transferred {
            return Err(LlmlangError::InvalidInput);
        }
        #progress
    });
    for arm in [eof, error] {
        let Expr::Return(exit) = arm.body.as_mut() else {
            return Err(fail());
        };
        let error = exit.expr.as_deref_mut().ok_or_else(fail)?;
        let original = error.clone();
        *error = parse_quote!(Ok(#original));
    }
    *length = parse_quote!(let length = dst.len() as u64;);
    *branches.expr = parse_quote!(#reader(file, &mut dst[transferred as usize..])?);
    *done = Stmt::Expr(parse_quote!(Ok(Ok(()))), None);
    let file = native_record::symbol(FILE);
    let transfer = native_record::symbol(TRANSFER_ERROR);
    Ok(parse_quote!(
        fn checked_read_exact(file: &mut #file, dst: &mut [u8])
            -> core::result::Result<core::result::Result<(), #transfer>, LlmlangError>
        #body
    ))
}

/// Check the entire emitted Rust item against the independent native ABI and outcome shape.
fn check_item(item: &ItemFn) -> Result<()> {
    let expected: ItemFn = syn::parse_str(&format!(
        r#"
        fn checked_read_exact(file: &mut Record_{FILE}, dst: &mut [u8])
            -> core::result::Result<core::result::Result<(), Record_{TRANSFER_ERROR}>, LlmlangError>
        {{
            let mut transferred = 0u64;
            let length = dst.len() as u64;
            while transferred < length {{
                match llmlang_source_{READ}(file, &mut dst[transferred as usize..])? {{
                    Ok(Constant_{OUTCOME}::Bytes(count)) => {{
                        if count == 0 || count > length - transferred {{
                            return Err(LlmlangError::InvalidInput);
                        }}
                        transferred += count
                    }},
                    Ok(Constant_{OUTCOME}::Eof | Constant_{OUTCOME}::EmptyRequest) =>
                        return Ok(Err(Record_{TRANSFER_ERROR} {{
                            cause: Constant_{IO_ERROR}::UnexpectedEof, transferred,
                        }})),
                    Err(Constant_{IO_ERROR}::Interrupted) => continue,
                    Err(cause) => return Ok(Err(Record_{TRANSFER_ERROR} {{ cause, transferred }})),
                }}
            }}
            Ok(Ok(()))
        }}
    "#
    ))
    .map_err(validation)?;
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(
            "emitted read_exact differs from checked Rust suffix, count or outcome",
        ));
    }
    Ok(())
}

fn reader_owner(file: &File) -> Result<usize> {
    let reader = native::source_symbol(READ);
    let matches: Vec<_> = file
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let Item::Mod(module) = item else {
                return None;
            };
            let (_, children) = module.content.as_ref()?;
            children
                .iter()
                .any(|child| matches!(child, Item::Fn(function) if function.sig.ident == reader))
                .then_some(index)
        })
        .collect();
    let [owner] = matches.as_slice() else {
        return Err(validation(
            "read_exact needs its unique native reader owner",
        ));
    };
    Ok(*owner)
}

fn check_assembled(
    file: &File,
    operation: &FileTransfer,
    proof: &read_prefix::NativeFileTransfer,
) -> Result<()> {
    read_prefix::native_transfer::check_assembled(file, READ, operation, proof)?;
    let Item::Mod(module) = &file.items[reader_owner(file)?] else {
        unreachable!()
    };
    let (_, children) = module.content.as_ref().expect("checked reader owner");
    let candidates: Vec<_> = children
        .iter()
        .filter_map(|item| match item {
            Item::Fn(function) if function.sig.ident == "checked_read_exact" => Some(function),
            _ => None,
        })
        .collect();
    let [candidate] = candidates.as_slice() else {
        return Err(validation("missing unique assembled read_exact candidate"));
    };
    check_item(candidate)
}

fn check_mutations(item: &ItemFn) -> Result<()> {
    let source = item.to_token_stream().to_string();
    let old_reader = format!("llmlang_source_{}", super::ARCHIVE_READ);
    let reader = native::source_symbol(READ).to_string();
    for (before, after) in [
        (reader.as_str(), old_reader.as_str()),
        (
            "& mut dst [transferred as usize ..]",
            "& dst [transferred as usize ..]",
        ),
        ("transferred as usize ..", "0usize .."),
        ("count > length - transferred", "count > length"),
        ("transferred += count", "transferred += 1"),
        ("UnexpectedEof", "Other"),
        ("=> continue", "=> return Ok (Ok (()))"),
        ("{ cause , transferred }", "{ cause , transferred : 0 }"),
    ] {
        let changed = source.replacen(before, after, 1);
        assert_ne!(source, changed, "{before}");
        assert!(
            check_item(&syn::parse_str(&changed).map_err(validation)?).is_err(),
            "{before}"
        );
    }
    Ok(())
}

fn kernel_observations(operation: &FileTransfer) -> ItemFn {
    let file = native_record::symbol(FILE);
    let error = native_constant::symbol(IO_ERROR);
    let access = native_constant::symbol(&operation.access_constant_hash);
    let transfer = native_record::symbol(TRANSFER_ERROR);
    parse_quote! {
        pub(crate) fn read_exact_witness() {
            use std::io::Write;
            use std::net::Shutdown;
            use std::os::fd::IntoRawFd;
            use std::os::unix::net::UnixStream;

            assert_eq!(core::mem::size_of::<#transfer>(), 16);
            assert_eq!(core::mem::align_of::<#transfer>(), 8);
            assert_eq!(core::mem::offset_of!(#transfer, cause), 0);
            assert_eq!(core::mem::offset_of!(#transfer, transferred), 8);

            let (stream, mut peer) = UnixStream::pair().unwrap();
            peer.write_all(b"abcde").unwrap();
            peer.shutdown(Shutdown::Write).unwrap();
            let mut file = #file::__llmlang_resource_acquire(#access::ReadOnly, stream.into_raw_fd() as isize).unwrap();
            let mut dst = [0x5a; 7];
            assert!(checked_read_exact(&mut file, &mut dst[1..6]).unwrap().is_ok());
            assert_eq!(&dst, b"ZabcdeZ");
            drop(file);

            let (stream, mut peer) = UnixStream::pair().unwrap();
            peer.write_all(b"ab").unwrap();
            peer.shutdown(Shutdown::Write).unwrap();
            let mut file = #file::__llmlang_resource_acquire(#access::ReadOnly, stream.into_raw_fd() as isize).unwrap();
            let mut dst = [0x5a; 7];
            let result = checked_read_exact(&mut file, &mut dst[1..6]).unwrap();
            let Err(error) = result else { panic!("expected partial EOF"); };
            assert!(matches!(error.cause, #error::UnexpectedEof));
            assert_eq!(error.transferred, 2);
            assert_eq!(&dst, b"ZabZZZZ");
            drop(file);

            let (stream, mut peer) = UnixStream::pair().unwrap();
            stream.set_nonblocking(true).unwrap();
            peer.write_all(b"ab").unwrap();
            let mut file = #file::__llmlang_resource_acquire(#access::ReadOnly, stream.into_raw_fd() as isize).unwrap();
            // A fresh destination makes a lost or repeated prefix observable.
            let mut dst = [0xa5; 7];
            let result = checked_read_exact(&mut file, &mut dst[1..6]).unwrap();
            let Err(error) = result else { panic!("expected nonblocking error"); };
            assert!(matches!(error.cause, #error::Other));
            assert_eq!(error.transferred, 2);
            assert_eq!(&dst[..3], &[0xa5, b'a', b'b']);
            assert_eq!(dst[6], 0xa5);
            // Do not inspect the error suffix. Reuse the same File and loan
            // after EAGAIN, then confirm the owner releases its descriptor.
            peer.write_all(b"cde").unwrap();
            assert!(checked_read_exact(&mut file, &mut dst[3..6]).unwrap().is_ok());
            assert_eq!(&dst, b"\xa5abcde\xa5");
            drop(file);
            peer.set_nonblocking(true).unwrap();
            assert_eq!(std::io::Read::read(&mut peer, &mut [0u8]).unwrap(), 0);
            drop(peer);

            let (stream, _peer) = UnixStream::pair().unwrap();
            let mut file = #file::__llmlang_resource_acquire(#access::WriteOnly, stream.into_raw_fd() as isize).unwrap();
            assert!(checked_read_exact(&mut file, &mut []).unwrap().is_ok());
            let Err(error) = checked_read_exact(&mut file, &mut dst[1..6]).unwrap()
                else { panic!("expected write-only failure"); };
            assert!(matches!(error.cause, #error::InvalidAccess));
            assert_eq!(error.transferred, 0);
        }
    }
}

fn build_witness(
    output: &mut native::Output,
    candidate: ItemFn,
    operation: &FileTransfer,
    proof: &read_prefix::NativeFileTransfer,
) -> Result<Ident> {
    let mut file = syn::parse_file(&output.source).map_err(validation)?;
    let cursor = reader_owner(&file)?;
    let Item::Mod(ItemMod {
        ident,
        content: Some((_, children)),
        ..
    }) = &mut file.items[cursor]
    else {
        return Err(validation("missing read_exact record owner"));
    };
    let owner = ident.clone();
    children.push(Item::Fn(candidate));
    children.push(Item::Fn(kernel_observations(operation)));
    file.items
        .push(parse_quote!(fn main() { #owner::read_exact_witness(); }));
    output.source = file.into_token_stream().to_string();
    let file = syn::parse_file(&output.source).map_err(validation)?;
    check_assembled(&file, operation, proof)?;
    let mut relocated = file;
    let Item::Mod(module) = &mut relocated.items[cursor] else {
        unreachable!()
    };
    let children = &mut module.content.as_mut().expect("checked reader owner").1;
    let placed = children
        .iter()
        .position(
            |item| matches!(item, Item::Fn(function) if function.sig.ident == "checked_read_exact"),
        )
        .expect("checked comparison candidate");
    let moved = children.remove(placed);
    relocated.items.push(moved);
    assert!(check_assembled(&relocated, operation, proof).is_err());
    output.executable = true;
    Ok(owner)
}

/// Exact comparison evidence produced only by the checked private emission.
pub(super) struct CheckedNative(Value);

impl CheckedNative {
    pub(super) fn evidence(&self) -> &Value {
        &self.0
    }
}

/// Check the privately emitted caller against the actual selected Linux reader and raw wrapper.
pub(super) fn check(
    server: &Server,
    owner: &Program,
    source: &Value,
    source_query: &str,
    operation: &FileTransfer,
    proof: &read_prefix::NativeFileTransfer,
) -> Result<CheckedNative> {
    let reader = llmlang_spg::canonical_ast::DirectCall {
        impl_hash: READ.into(),
        required_contract_hash: PREFIX.into(),
    };
    let (archive, checked_source, prototype) = super::checked_source(owner, &reader)?;
    if hash(&("llmlang-read-exact-candidate-loop/v1", source))? != source_query
        || source["archive_body_hash"] != archive
        || source["candidate_source"] != checked_source
        || source["candidate_prototype"] != prototype
        || source["selected_reader_query"] != proof.evidence["query_hash"]
        || source["selected_reader_native_query"] != proof.native["query_hash"]
    {
        return Err(validation(
            "stale read_exact source or selected reader evidence",
        ));
    }
    let candidate = lower(&checked_source)?;
    check_item(&candidate)?;
    check_mutations(&candidate)?;
    let target = native::LINUX_X86_64;
    let mut linked = server.validate(owner)?;
    let mut output = server.native_output(owner, &mut linked, target)?;
    let call_set = |implementation: &str| output.calls.get(implementation);
    if output.executable
        || output.exports["stdlib.io.read"] != native::source_symbol(READ).to_string()
        || !call_set(READ).is_some_and(|calls| calls.len() == 1 && calls.contains(&proof.call))
        || !call_set(&proof.call.callee_impl_hash)
            .is_some_and(|calls| calls.len() == 1 && calls.contains(&proof.primitive))
    {
        return Err(validation(
            "selected native read_exact reader or wrapper changed its call receipt",
        ));
    }
    let provider_source_hash = hash(&("llmlang-read-exact-provider-source/v1", &output.source))?;
    let owner_module = build_witness(&mut output, candidate.clone(), operation, proof)?;
    let assembled_source_hash = hash(&("llmlang-read-exact-native-witness/v1", &output.source))?;
    let mut profiles = Vec::new();
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        let work = tempfile::tempdir()?;
        for (profile, optimize) in [("O0", false), ("O3", true)] {
            let executable = work.path().join(profile);
            native::compile(&output, &executable, target, false, optimize, None)?;
            let observed = Command::new(executable).output()?;
            assert!(
                observed.status.success(),
                "{profile}: {}",
                String::from_utf8_lossy(&observed.stderr)
            );
            assert!(observed.stdout.is_empty() && observed.stderr.is_empty());
            profiles.push(profile);
        }
    }
    let status = if profiles.is_empty() {
        "CHECKED_PRIVATE_SOURCE_COMPARISON"
    } else {
        "CHECKED_PRIVATE_NATIVE_COMPARISON"
    };
    let mut evidence = json!({
        "status": status,
        "target": target,
        "source_query": source_query,
        "selected_reader_query": proof.evidence["query_hash"],
        "selected_reader_native_query": proof.native["query_hash"],
        "selected_reader_call": proof.call,
        "selected_primitive_call": proof.primitive,
        "provider_source_hash": provider_source_hash,
        "assembled_source_hash": assembled_source_hash,
        "rust_item": candidate.to_token_stream().to_string(),
        "owner_module": owner_module.to_string(),
        "observed_kernel_profiles": profiles,
        "errno_frame": "unproved",
        "termination": "unproved",
    });
    evidence["query_hash"] = json!(hash(&(
        "llmlang-read-exact-native-comparison/v1",
        &evidence
    ))?);
    Ok(CheckedNative(evidence))
}
