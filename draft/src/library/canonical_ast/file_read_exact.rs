//! Source block for the named File read_exact loop.

use quote::format_ident;
use syn::{parse_quote, Block};

pub(super) fn source_block(
    reader: &syn::Path,
    record: &str,
    outcome: &str,
    error: &str,
    size: &syn::Ident,
) -> Block {
    let transfer = format_ident!("Record_{record}");
    let error = format_ident!("Constant_{error}");
    let outcome = format_ident!("Constant_{outcome}");
    let expected: Block = parse_quote! {
        {
            let mut transferred = 0u64;
            let length = slice::len(dst) as U64;
            while transferred < length {
                match #reader(file, &mut dst[transferred as #size..]) {
                    Ok(#outcome::Bytes(count)) => transferred += count,
                    Ok(#outcome::Eof | #outcome::EmptyRequest) =>
                        return Err(#transfer { cause: #error::UnexpectedEof, transferred, }),
                    Err(#error::Interrupted) => continue,
                    Err(cause) => return Err(#transfer { cause, transferred }),
                }
            }
            Ok(())
        }
    };
    expected
}
