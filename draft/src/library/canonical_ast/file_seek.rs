//! Complete source forms for the two File seek backends.
use super::lexical;
use crate::{invalid, Result};
use quote::format_ident;
use serde_json::Value;
use syn::{parse_quote, Block};

/// Compare Linux locals and parameters by binding, preserving the author's spelling.
pub(super) fn linux_text(source: &str, signature: &Value, call: &super::PackageCall) -> Result<String> {
    let seek_path: syn::Path = syn::parse_str(&call.qualified_interface.replace('.', "::"))
        .map_err(|_| invalid("invalid resolved seek interface"))?;
    let actual: Block = syn::parse_str(source).map_err(|_| invalid("invalid File seek source"))?;
    let (origin, cause) = super::file_seek_active::nominal_types(signature)?;
    let from = format_ident!("Constant_{origin}");
    let error = format_ident!("Constant_{cause}");
    let expected: Block = parse_quote! {
        {
            let (offset, origin) = match from {
                #from::Start(offset) => {
                    if offset > 9223372036854775807u64 {
                        return Err(#error::InvalidInput);
                    }
                    (offset as I64, 0u32)
                },
                #from::Current(offset) => (offset, 1u32),
                #from::End(offset) => (offset, 2u32),
            };
            let position = unsafe { #seek_path(resource::get(file) as U32, offset, origin) } as I64;
            if position < 0i64 {
                return Err(match position {
                    -22i64 | -75i64 => #error::InvalidInput,
                    -29i64 => #error::Unsupported,
                    -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                    -4i64 => #error::Interrupted,
                    -28i64 | -122i64 => #error::StorageFull,
                    -38i64 | -95i64 => #error::Unsupported,
                    _ => #error::Other,
                });
            }
            Ok(position as U64)
        }
    };
    lexical::matched_parameters(&actual, expected, signature, &["file", "from"])
        .ok_or_else(|| invalid("named File seek body differs"))
}

pub(super) fn darwin_block(provider: &syn::Path, origin: &str, error: &str) -> Block {
    let from = format_ident!("Constant_{origin}");
    let error = format_ident!("Constant_{error}");
    let expected: Block = parse_quote! {
        {
            let (offset, origin) = match from {
                #from::Start(offset) => {
                    if offset > 9223372036854775807u64 {
                        return Err(#error::InvalidInput);
                    }
                    (offset as I64, 0i32)
                },
                #from::Current(offset) => (offset, 1i32),
                #from::End(offset) => (offset, 2i32),
            };
            let position = unsafe { #provider::lseek(resource::get(file), offset, origin) } as I64;
            if position < 0i64 {
                return Err(match unsafe { *#provider::errno_location() } as I64 {
                    22i64 | 84i64 => #error::InvalidInput,
                    29i64 => #error::Unsupported,
                    1i64 | 13i64 | 30i64 => #error::PermissionDenied,
                    4i64 => #error::Interrupted,
                    28i64 | 69i64 => #error::StorageFull,
                    45i64 | 78i64 | 102i64 => #error::Unsupported,
                    _ => #error::Other,
                });
            }
            Ok(position as U64)
        }
    };
    expected
}
