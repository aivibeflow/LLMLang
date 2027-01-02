//! Named, typed source shapes for the guarded mode-3 compiler projector.

use super::source_rewrite::{bytes, table};
use crate::canonical_ast::guard_projector::GuardRewrite;
use crate::{invalid, Result};
use std::collections::BTreeMap;

pub(super) fn rewrite(names: &BTreeMap<String, String>) -> Result<GuardRewrite> {
    let get = |name| bytes(&names[name]);
    let get_table = |name| {
        table(
            names[name]
                .parse()
                .map_err(|_| invalid("invalid guard token table"))?,
        )
    };
    Ok(GuardRewrite {
        links: get("__guard_links")?,
        implementation: get("__guard_implementation")?,
        signature: get("__guard_signature")?,
        source_signature: get("__guard_source_signature")?,
        input: get("__rewrite_input")?,
        header: get("__rewrite_prefix")?,
        prologue: get("__guard_prologue")?,
        epilogue: get("__guard_epilogue")?,
        operands: get_table("__rewrite_operands")?,
        replacements: get_table("__rewrite_lowered")?,
    })
}

pub(super) const REWRITE: &str = r#"{
    if __links != b"__guard_links" {
        return __vector_clone_path(b"");
    }
    let (__header, __is_guard) = match __implementation {

        b"__guard_implementation" => {
            if __signature != b"__guard_signature"
                || __source_signature != b"__guard_source_signature"
                || __input != b"__rewrite_input" {
                return __vector_clone_path(b"");
            }
            (&b"__rewrite_prefix"[..], true)
        }

        _ => return __vector_clone_path(b""),
    };
    let mut __output = __vector_clone_path(__header);
    let __input_len = slice::len(__input);
    let mut __first: USize = 0;
    let mut __second: USize = 0;
    let mut __last = __input_len;
    if __is_guard {
        __first = 1634;
        __second = 2188;
        __last = 2979;
        __vector_extend_path(__output, b"__guard_prologue");
    }
    let __operands = [__rewrite_operands];
    let __lowered = [__rewrite_lowered];
    let mut __cursor: USize = 0;


    if __is_guard {
        __cursor = 2;
    }
    let mut __unchanged = __cursor;
    while __cursor < __last {
        if __is_guard && __cursor == __first {
            __vector_extend_path(__output, &__input[__unchanged..__cursor]);
            __cursor = __second;
            __unchanged = __cursor;
        }
        let __limit = if __is_guard && __cursor < __first { __first } else { __last };
        let __byte = __input[__cursor];
        if __byte == b'"' || __byte == 39 {
            __cursor += 1;
            while __cursor < __limit && __input[__cursor] != __byte {
                if __input[__cursor] == b'\\' {
                    __cursor += 1;
                    if __cursor == __limit {
                        return __vector_clone_path(b"");
                    }
                }
                __cursor += 1;
            }
            if __cursor == __limit {
                return __vector_clone_path(b"");
            }
            __cursor += 1;
            continue;
        }
        let mut __slot: USize = 0;
        while __slot < 6 {
            let __prefix = __operands[__slot];
            let __width = slice::len(__prefix);
            if __width <= __limit - __cursor && &__input[__cursor..__cursor + __width] == __prefix {
                __vector_extend_path(__output, &__input[__unchanged..__cursor]);
                __vector_extend_path(__output, __lowered[__slot]);
                __cursor += __width;
                __unchanged = __cursor;
                break;
            }
            __slot += 1;
        }
        if __slot == 6 {
            __cursor += 1;
        }
    }
    __vector_extend_path(__output, &__input[__unchanged..__last]);
    if __is_guard {
        __vector_extend_path(__output, b"__guard_epilogue");
    }
    __output
}"#;

pub(super) const DISPATCH: &str = r#"{
    let __source_mode = 3_u8;
    let __length = slice::len(__input);
    let mut __starts = [0 as USize; 8];
    let mut __ends = [0 as USize; 8];
    let mut __offset: USize = 0;
    let mut __field: USize = 0;
    while __field < 8 {
        let __end = call("__root_field_reader", "__scan_contract", __input, __offset);
        if __end > __length {
            return __vector_clone_path(b"");
        }
        __offset += 4;
        if __field == 0 || __field == 2 || __field == 3 || __field == 6 {
            if __end - __offset != 64 {
                return __vector_clone_path(b"");
            }
            let mut __byte = __offset;
            while __byte < __end {
                match __input[__byte] {
                    b'0'..=b'9' | b'a'..=b'f' => (),
                    _ => return __vector_clone_path(b""),
                }
                __byte += 1;
            }
        }
        __starts[__field] = __offset;
        __ends[__field] = __end;
        __offset = __end;
        __field += 1;
    }

    let __platform_ok = if __source_mode == 4 {
        &__input[__starts[4]..__ends[4]] == b"x86_64" && &__input[__starts[5]..__ends[5]] == b"linux"
    } else {
        __starts[4] == __ends[4] && __starts[5] == __ends[5]
    };
    if __offset != __length || !__platform_ok

        || &__input[__starts[0]..__ends[0]] != __implementation
        || &__input[__starts[2]..__ends[2]] != __contract
        || &__input[__starts[3]..__ends[3]] != __signature
        || &__input[__starts[6]..__ends[6]] != __signature {
        return __vector_clone_path(b"");
    }
    let __source_signature = &__input[__starts[7]..__ends[7]];
    let __body = &__input[__starts[1]..__ends[1]];



    call("__guard_rewrite_provider", "__scan_contract", __body, __source_signature, __implementation, __signature, __links)
}"#;
