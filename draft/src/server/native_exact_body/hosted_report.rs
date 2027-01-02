//! A pure, bounded report formatter for the private balance-transfer fixture.

use crate::{validation, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, ItemFn, Type};

pub(in crate) fn lower(signature: &Value, source: &str) -> Result<ItemFn> {
    let expected = json!({
        "parameters": [
            {"name": "status", "type": "I32"},
            {"name": "source", "type": "U64"},
            {"name": "destination", "type": "U64"},
            {"name": "entries", "type": "I64"},
            {"name": "output", "type": {"borrow": "exclusive", "type": {"slice": "U8"}}},
        ],
        "result": {"option": "U64"},
    });
    if *signature != expected {
        return Err(validation("private report formatter requires the exact scalar inputs and exclusive byte buffer"));
    }
    let found: Block = syn::parse_str(source).map_err(validation)?;
    let expected = body(&parse_quote!(U64), &parse_quote!(U8), &parse_quote!(slice::len(output)));
    if found.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("private report formatter requires the bounded decimal loop and a capacity check before output"));
    }
    let body = body(&parse_quote!(u64), &parse_quote!(u8), &parse_quote!(<[_]>::len(output)));
    Ok(parse_quote! {
        fn llmlang_format_transfer_report(
            status: i32, source: u64, destination: u64, entries: i64, output: &mut [u8],
        ) -> Option<u64> #body
    })
}

fn body(unsigned: &Type, byte: &Type, capacity: &Expr) -> Block {
    // Longest label (18), two U64s (40), a one-digit journal count (1),
    // three spaces and a newline (4). Each number uses at most 20 digits.
    parse_quote!({
        let label = match (status, entries) {
            (0i32, 1i64) => &b"committed"[..],
            (1i32, 0i64) => &b"insufficient funds"[..],
            (3i32, 0i64) => &b"balance overflow"[..],
            _ => return None,
        };
        let mut report = [0u8; 63];
        let mut end = 0usize;
        for &character in label {
            report[end] = character;
            end += 1usize;
        }
        for mut value in [source, destination, entries as #unsigned] {
            let mut digits = [0u8; 20];
            let mut start = 20usize;
            loop {
                start -= 1usize;
                digits[start] = b'0' + (value % 10u64) as #byte;
                value /= 10u64;
                if value == 0u64 { break; }
            }
            report[end] = b' ';
            end += 1usize;
            while start < 20usize {
                report[end] = digits[start];
                start += 1usize;
                end += 1usize;
            }
        }
        report[end] = b'\n';
        end += 1usize;
        if #capacity < end { return None; }
        let mut index = 0usize;
        while index < end {
            output[index] = report[index];
            index += 1usize;
        }
        Some(end as #unsigned)
    })
}
