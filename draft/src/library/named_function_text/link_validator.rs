//! Name-preserving reconstruction of the validator source renderer.
use super::source_rewrite::{bytes, table};
use crate::{canonical_ast::link_validator::LinkValidator, invalid, Result};
use std::collections::BTreeMap;

pub(super) const SOURCE: &str = r#"{
    if slice::len(__links) != 512 {
        return stdlib::to_vec(b"");
    }
    for &__byte in __links {
        match __byte {
            b'0'..=b'9' | b'a'..=b'f' => (),
            _ => return stdlib::to_vec(b""),
        }
    }
    let mut __output = stdlib::to_vec(b"mod slice { pub fn len(input: &[u8]) -> usize { input.len() } }\n");
    let __heads = [__validator_heads];
    let __tails = [__validator_tails];
    let mut __slot: USize = 0;
    while __slot < 4 {
        let __start = __slot * 128;
        stdlib::extend_from_slice(__output, __heads[__slot]);
        stdlib::extend_from_slice(__output, b"pinned_");
        stdlib::extend_from_slice(__output, &__links[__start..__start + 64]);
        stdlib::extend_from_slice(__output, b"_");
        stdlib::extend_from_slice(__output, &__links[__start + 64..__start + 128]);
        stdlib::extend_from_slice(__output, __tails[__slot]);
        __slot += 1;
    }
    stdlib::extend_from_slice(__output, b"pub fn validate(input: &[u8], callee_arity: u8) -> bool ");
    let __shape = b"__validator_shape";
    let __length = slice::len(__input);
    let mut __source: USize = 0;
    let mut __at: USize = 0;
    while __at < slice::len(__shape) {
        let __start = __at;
        while __at < slice::len(__shape) && __shape[__at] != b' ' {
            __at += 1;
        }
        let __token = &__shape[__start..__at];
        __at += 1;
        let __slot: USize = match __token {
            b"@capacity" => 0,
            b"@span" => 1,
            b"@offset" => 2,
            b"@read" => 3,
            _ => 4,
        };
        if __slot < 4 {
            let __pin = __slot * 128;
            __source = call("__scanner", "__scan_contract", __input, __source, b"call");
            __source = call("__scanner", "__scan_contract", __input, __source, b"(");
            __source = call("__quoted", "__scan_contract", __input, __source, &__links[__pin..__pin + 64]);
            __source = call("__scanner", "__scan_contract", __input, __source, b",");
            __source = call("__quoted", "__scan_contract", __input, __source, &__links[__pin + 64..__pin + 128]);
            __source = call("__scanner", "__scan_contract", __input, __source, b",");
            stdlib::extend_from_slice(__output, &__token[1..]);
            stdlib::extend_from_slice(__output, b"(");
        } else {
            __source = call("__scanner", "__scan_contract", __input, __source, __token);
            let __lowered = match __token {
                b"USize" => &b"usize"[..],
                b"U8" => &b"u8"[..],
                b"I32" => &b"i32"[..],
                _ => __token,
            };
            stdlib::extend_from_slice(__output, __lowered);
        }
        if __source > __length {
            return stdlib::to_vec(b"");
        }
        let __spacing = if __token == b";" || __token == b"{" || __token == b"}" || __token == b"," { &b"\n"[..] } else { &b" "[..] };
        stdlib::extend_from_slice(__output, __spacing);
    }
    if call("__scanner", "__scan_contract", __input, __source, b"") != __length {
        return stdlib::to_vec(b"");
    }
    __output
}"#;

pub(super) fn data(fields: &BTreeMap<String, String>) -> Result<LinkValidator> {
    let table_at = |name| {
        table(
            fields[name]
                .parse()
                .map_err(|_| invalid("invalid validator source table"))?,
        )
    };
    Ok(LinkValidator {
        heads: table_at("__validator_heads")?,
        tails: table_at("__validator_tails")?,
        shape: bytes(&fields["__validator_shape"])?,
    })
}
