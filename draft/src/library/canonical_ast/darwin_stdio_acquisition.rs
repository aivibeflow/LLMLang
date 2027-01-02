//! Darwin source for acquiring standard streams.

use quote::{format_ident, quote};
use syn::{parse_quote, Block};

#[derive(Clone, Copy)]
pub enum Stream {
    Stdin,
    Stdout,
    Stderr,
}

impl Stream {
    fn settings(self) -> (i32, &'static str, i32) {
        match self {
            Self::Stdin => (0, "ReadOnly", 0),
            Self::Stdout => (1, "WriteOnly", 1),
            Self::Stderr => (2, "WriteOnly", 1),
        }
    }

    pub(super) fn source_block(
        self,
        provider: &syn::Path,
        record: &str,
        access_type: &str,
        error: &str,
    ) -> Block {
        let (descriptor, access, mode) = self.settings();
        let access_variant = format_ident!("{access}");
        let owner = format_ident!("Record_{record}");
        let access = format_ident!("Constant_{access_type}");
        let error = format_ident!("Constant_{error}");
        let arms = quote! {
            9i64 => #error::InvalidAccess,
            1i64 | 13i64 | 30i64 => #error::PermissionDenied,
            4i64 => #error::Interrupted,
            28i64 | 69i64 => #error::StorageFull,
            45i64 | 78i64 | 102i64 => #error::Unsupported,
            _ => #error::Other,
        };
        let expected: Block = parse_quote! {
            {
                let stream = match resource::acquire(
                    #owner { access: #access::#access_variant },
                    unsafe { #provider::duplicate(#descriptor, 67i32, 3i32) },
                ) {
                    Ok(stream) => stream,
                    Err(_) => return Err(match unsafe { *#provider::errno_location() } as I64 { #arms }),
                };
                let flags = unsafe { #provider::get_flags(resource::get(&stream), 3i32) };
                if flags < 0i32 {
                    return Err(match unsafe { *#provider::errno_location() } as I64 { #arms });
                }
                let mode = flags & 3i32;
                if mode != #mode && mode != 2i32 { return Err(#error::InvalidAccess); }
                Ok(stream)
            }
        };
        expected
    }
}
