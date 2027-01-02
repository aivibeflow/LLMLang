//! Darwin source for closing an owned file.

use quote::format_ident;
use syn::{parse_quote, Block};

pub(super) fn source_block(provider: &syn::Path, error: &str) -> Block {
    let error = format_ident!("Constant_{error}");
    let expected: Block = parse_quote!({
        let mut file = file;
        let status = resource::release(&mut file, |fd| unsafe { #provider::close(fd) });
        if status < 0i64 {
            return Err(match unsafe { *#provider::errno_location() } as I64 {
                1i64 | 13i64 | 30i64 => #error::PermissionDenied,
                4i64 => #error::Interrupted,
                28i64 | 69i64 => #error::StorageFull,
                45i64 | 78i64 | 102i64 => #error::Unsupported,
                _ => #error::Other,
            });
        }
        Ok(())
    });
    expected
}
