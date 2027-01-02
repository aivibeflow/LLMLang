//! Darwin source for opening a file.

use quote::{format_ident, quote};
use syn::{parse_quote, Block};

pub(super) fn source_block(
    provider: &syn::Path,
    record: &str,
    access: &str,
    creation: &str,
    error: &str,
    size: &syn::Ident,
) -> Block {
    let file = format_ident!("Record_{record}");
    let access = format_ident!("Constant_{access}");
    let creation = format_ident!("Constant_{creation}");
    let error = format_ident!("Constant_{error}");
    let common_errno = quote! {
        1i64 | 13i64 | 30i64 => #error::PermissionDenied,
        4i64 => #error::Interrupted,
        28i64 | 69i64 => #error::StorageFull,
        45i64 | 78i64 | 102i64 => #error::Unsupported,
        _ => #error::Other,
    };
    let expected: Block = parse_quote!({
        if options.access == #access::ReadOnly
            && (options.creation != #creation::OpenExisting || options.truncate || options.append)
        {
            return Err(#error::InvalidInput);
        }
        let length = slice::len(path);
        if length == 0 { return Err(#error::NotFound); }
        if length >= 1024 { return Err(#error::InvalidInput); }
        let mut native_path = [0u8; 1024];
        let mut index: #size = 0;
        while index < length {
            let byte = path[index];
            if byte == 0 { return Err(#error::InvalidInput); }
            native_path[index] = byte;
            index = index + 1;
        }
        let access = match options.access {
            #access::ReadOnly => 0i32,
            #access::WriteOnly => 1i32,
            #access::ReadWrite => 2i32,
        };
        let creation = match options.creation {
            #creation::OpenExisting => 0i32,
            #creation::OpenOrCreate => 0x0200i32,
            #creation::CreateNew => 0x0a00i32,
        };
        let truncate = if options.truncate { 0x0400i32 } else { 0i32 };
        let append = if options.append { 0x0008i32 } else { 0i32 };
        let flags = 0x01020004i32 | access | creation | truncate | append;
        let file = match resource::acquire(
            #file { access: options.access },
            unsafe { #provider::open(&native_path, flags, 0o666i32) },
        ) {
            Ok(file) => file,
            Err(_) => return Err(match unsafe { *#provider::errno_location() } as I64 {
                2i64 => #error::NotFound,
                17i64 if options.creation == #creation::CreateNew => #error::AlreadyExists,
                21i64 => #error::NotRegularFile,
                63i64 | 92i64 => #error::InvalidInput,
                error @ (6i64 | 19i64 | 102i64) => {
                    let mut metadata = [0u64; 18];
                    let status = unsafe { #provider::stat(&native_path, metadata) };
                    if status == 0 && ((metadata[0] >> 32) & 0o170000u64) != 0o100000u64 {
                        #error::NotRegularFile
                    } else if error == 102i64 {
                        #error::Unsupported
                    } else {
                        #error::Other
                    }
                },
                #common_errno
            }),
        };
        let mut metadata = [0u64; 18];
        let status = unsafe { #provider::fstat(resource::get(&file), metadata) };
        if status < 0i32 {
            return Err(match unsafe { *#provider::errno_location() } as I64 { #common_errno });
        }
        if ((metadata[0] >> 32) & 0o170000u64) != 0o100000u64 {
            return Err(#error::NotRegularFile);
        }
        Ok(file)
    });
    expected
}
