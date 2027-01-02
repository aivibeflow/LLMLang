//! Darwin source for reading and writing files.

use quote::format_ident;
use syn::{parse_quote, Block, Expr};

#[derive(Clone, Copy)]
pub enum Mode<'a> {
    Read(&'a str),
    Write,
}

impl Mode<'_> {
    pub(super) fn source_block(self, provider: &syn::Path, access: &str, error: &str) -> Block {
        let access = format_ident!("Constant_{access}");
        let error = format_ident!("Constant_{error}");
        let cap: Expr = parse_quote!(if count > 2147483647 {
            2147483647
        } else {
            count
        });
        let (buffer, empty, forbidden, call, zero, positive): (_, Expr, _, Expr, Expr, Expr) =
            match self {
                Self::Read(pin) => {
                    let outcome = format_ident!("Constant_{pin}");
                    (
                        format_ident!("dst"),
                        parse_quote!(Ok(#outcome::EmptyRequest)),
                        format_ident!("WriteOnly"),
                        parse_quote!(#provider::read(resource::get(file), &mut dst[..#cap])),
                        parse_quote!(Ok(#outcome::Eof)),
                        parse_quote!(Ok(#outcome::Bytes(result as U64))),
                    )
                }
                Self::Write => (
                    format_ident!("src"),
                    parse_quote!(Ok(0u64)),
                    format_ident!("ReadOnly"),
                    parse_quote!(#provider::write(resource::get(file), &src[..#cap])),
                    parse_quote!(Err(#error::WriteZero)),
                    parse_quote!(Ok(result as U64)),
                ),
            };
        let expected: Block = parse_quote! {
            {
                let count = slice::len(#buffer);
                if count == 0 { return #empty; }
                if file.access == #access::#forbidden { return Err(#error::InvalidAccess); }
                let result = unsafe { #call } as I64;
                if result < 0i64 {
                    return Err(match unsafe { *#provider::errno_location() } as I64 {
                        1i64 | 13i64 | 30i64 => #error::PermissionDenied,
                        4i64 => #error::Interrupted,
                        28i64 | 69i64 => #error::StorageFull,
                        45i64 | 78i64 | 102i64 => #error::Unsupported,
                        _ => #error::Other,
                    });
                }
                if result == 0i64 { return #zero; }
                #positive
            }
        };
        expected
    }
}
