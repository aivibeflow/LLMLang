//! Archive-only Linux pathname C veneers and their temporary-file differential.

use super::{
    emitted, native, native_errno_store, require_item, validation, Archived, File, ItemFn,
    OperationKind, Provider, Result, Type, Value, RAW,
};
pub(super) use llmlang_spg::canonical_ast::libc_descriptor_archive::pathname::Operation;
use llmlang_spg::canonical_ast::libc_descriptor_archive::pathname::{
    OPENAT, OPENAT_SIGNATURE, OPENAT_SYSCALL, TRUNCATE, TRUNCATE_SIGNATURE, TRUNCATE_SYSCALL,
};
use quote::{format_ident, quote, ToTokens};
use syn::parse_quote;

pub(super) const ARCHIVES: [Archived; 2] = [
    Archived {
        name: "libc.openat",
        operation: "openat",
        implementation: OPENAT,
        signature: OPENAT_SIGNATURE,
        syscall: OPENAT_SYSCALL,
        number: 257,
        symbol: "llmlang_c_openat",
        operation_kind: OperationKind::Pathname(Operation::OpenAt),
        c_prototype: "int llmlang_c_openat(int dirfd, const char * path, int flags, mode_t mode);",
    },
    Archived {
        name: "libc.truncate",
        operation: "truncate",
        implementation: TRUNCATE,
        signature: TRUNCATE_SIGNATURE,
        syscall: TRUNCATE_SYSCALL,
        number: 76,
        symbol: "llmlang_c_truncate",
        operation_kind: OperationKind::Pathname(Operation::Truncate),
        c_prototype: "int llmlang_c_truncate(const char * path, off_t length);",
    },
];

pub(super) fn source_controls(operation: Operation) -> &'static [(&'static str, &'static str)] {
    match operation {
        Operation::OpenAt => &[
            ("dirfd, path", "dirfd as U32, path"),
            ("path as CConstPtr<U8>", "path as CConstPtr<I8>"),
            ("mode as U16", "mode as U32"),
            ("-1i32", "0i32"),
        ],
        Operation::Truncate => &[
            ("path as CConstPtr<U8>", "path as CConstPtr<I8>"),
            ("CConstPtr<U8>, length", "CConstPtr<U8>, 0i64"),
            ("-1i32", "0i32"),
        ],
    }
}

/// Check the C adapter and complete native callee chain without interpreting a pathname locally.
pub(super) fn historical(
    file: &File,
    archive: &Archived,
    operation: Operation,
    index: usize,
    providers: &[Provider; 2],
) -> Result<Value> {
    let raw = native::source_symbol(RAW);
    let symbol = native::source_symbol(archive.implementation);
    let syscall = format_ident!("llmlang_syscall_{}__{}", archive.operation, archive.syscall);
    let store = native_errno_store(file, archive)?;
    let (parameters, types, args, success): (_, Vec<Type>, _, _) = match operation {
        Operation::OpenAt => (
            quote!(dirfd: I32, path: *const u8, flags: I32, mode: u32),
            vec![
                parse_quote!(I32),
                parse_quote!(*const u8),
                parse_quote!(I32),
                parse_quote!(u32),
            ],
            quote!(
                (dirfd) as usize,
                (path as *const u8) as usize,
                (flags) as usize,
                (mode as u16) as usize
            ),
            quote!(raw as i32),
        ),
        Operation::Truncate => (
            quote!(path: *const u8, length: i64),
            vec![parse_quote!(*const u8), parse_quote!(i64)],
            quote!((path as *const u8) as usize, (length) as usize),
            quote!(0i32),
        ),
    };
    let words: Vec<_> = (0..types.len())
        .map(|index| format_ident!("word_{index}"))
        .collect();
    let padding = (types.len()..6).map(|_| quote!(0));
    let number = archive.number;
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
    let arguments: Vec<_> = (0..types.len())
        .map(|index| format_ident!("arg_{index}"))
        .collect();
    require_item(
        &file.items,
        quote! {
            #[export_name = #c_symbol]
            pub unsafe extern "C" fn #wrapper(#(#arguments: #types),*) -> I32 {
                unsafe { #symbol(#(#arguments),*) }
            }
        },
    )?;

    let expected: ItemFn = parse_quote! {
        #[deny(unsafe_op_in_unsafe_fn)]
        pub unsafe fn #symbol(#parameters) -> I32 {
            unsafe {
                let raw = unsafe { #syscall(#args) } as i64;
                if raw < 0i64 {
                    #store;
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
            "changed emitted archived libc pathname veneer: {}",
            actual.to_token_stream()
        )));
    }
    operation.comparison_body(providers).map_err(validation)
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_libc_c_pathname_veneers_preserve_lookup_and_signed_length() -> Result<()> {
    use super::{lower, native_projection, run_c_fixtures, Server, OWNER, SCALAR_DESCRIPTORS};
    use llmlang_spg::semantic_identity::body_hash;
    use std::path::Path;

    // Include the already checked descriptor-relative resize for the existing C
    // differential's comparison between a replaced pathname and a live descriptor.
    let archives = [SCALAR_DESCRIPTORS[2], ARCHIVES[0], ARCHIVES[1]];
    let package = Server::load_snapshot(&Path::new(native_projection::PACKAGES).join(OWNER))?
        .0
        .package();
    let (output, providers) = lower(&package, &archives)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    for (index, archive) in archives.iter().enumerate() {
        let pins = &providers[archive.implementation];
        let mut body = super::historical(&file, archive, index, pins)?;
        if !matches!(archive.operation_kind, OperationKind::Pathname(_)) {
            continue;
        }
        body["body"]["path"]["parameter"] = serde_json::json!(9);
        assert!(body_hash(&body).is_err());

        let mut changed = file.clone();
        let name = native::source_symbol(archive.implementation);
        let item = changed
            .items
            .iter_mut()
            .find_map(|node| match node {
                syn::Item::Fn(item) if item.sig.ident == name => Some(item),
                _ => None,
            })
            .ok_or_else(|| validation("missing checked archived libc pathname item"))?;
        let original = item.block.to_token_stream().to_string();
        let pointer = quote!((path as *const u8) as usize).to_string();
        let mutation = original.replace(&pointer, "0usize");
        assert_ne!(original, mutation);
        item.block = Box::new(syn::parse_str(&mutation).map_err(validation)?);
        assert!(super::historical(&changed, archive, index, pins).is_err());
    }

    let truncate = format!(
        "{}\n{}",
        archives[0].c_prototype,
        include_str!("../../../build/server/tests/fixtures/libc_truncate.c")
    );
    run_c_fixtures(
        output,
        &[
            (
                &archives[1],
                include_str!("../../../build/server/tests/fixtures/libc_openat.c"),
            ),
            (&archives[2], &truncate),
        ],
    )
}
