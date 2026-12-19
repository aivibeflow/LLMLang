//! Name-preserving closed forms for the two stock compiler source rewriters.
use super::source_rewrite::{bytes, table};
use crate::{
    canonical_ast::command_rewrite::{Choice, MatchKey, Rewrite},
    invalid, Result,
};
use std::collections::BTreeMap;

pub(super) const MULTI: &str = r#"{
    if __links != b"__multi_0" {
        return stdlib::to_vec(b"");
    }
    let (__header, __is_main) = match __implementation {

        b"__multi_1" => {
            if false || __signature != b"__multi_2"
                || __source_signature != b"__multi_3"
                || __input != b"__multi_4" {
                return stdlib::to_vec(b"");
            }
            (&b"__multi_5"[..], false)
        }


        b"__multi_6" => {
            if !__full || __signature != b"__multi_7"
                || __source_signature != b"__multi_8"
                || __input != b"__multi_9" {
                return stdlib::to_vec(b"");
            }
            (&b"__multi_10"[..], false)
        }


        b"__multi_11" => {
            if !__full || __signature != b"__multi_12"
                || __source_signature != b"__multi_13"
                || __input != b"__multi_14" {
                return stdlib::to_vec(b"");
            }
            (&b"__multi_15"[..], false)
        }


        b"__multi_16" => {
            if !__full || __signature != b"__multi_17"
                || __source_signature != b"__multi_18"
                || __input != b"__multi_19" {
                return stdlib::to_vec(b"");
            }
            (&b"__multi_20"[..], false)
        }

        _ => return stdlib::to_vec(b""),
    };
    let mut __output = stdlib::to_vec(b"");
    let __is_guard = __implementation == b"__multi_1";
    if __implementation == b"__multi_11" {
        stdlib::extend_from_slice(__output,
            b"fn projector_bytes(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }\n");
    }
    if __is_guard || __implementation == b"__multi_11" {
        stdlib::extend_from_slice(__output,
            b"fn projector_append(out: &mut Vec<u8>, bytes: &[u8]) { out.extend_from_slice(bytes); }\n");
    }
    stdlib::extend_from_slice(__output, __header);
    let __length = slice::len(__input);
    let __operands = [__command_operands];
    let __lowered = [__command_lowered];
    let mut __cursor: USize = 0;
    let __legacy_guard = !__full && __is_guard;
    if __legacy_guard {
        stdlib::extend_from_slice(__output, b"{ if source_mode > 3 { return Vec::new(); }\n");
        __cursor = 2;
    }
    let __first_start: USize = if __is_main { 510 } else if __legacy_guard { 1634 } else { __length };
    let __first_end: USize = if __is_main { 653 } else if __legacy_guard { 2188 } else { __length };
    let __second_start: USize = if __is_main { 2003 } else { __length };
    let __second_end: USize = if __is_main { 2484 } else { __length };
    let mut __unchanged = __cursor;
    while __cursor < __length {
        if __cursor == __first_start {
            stdlib::extend_from_slice(__output, &__input[__unchanged..__cursor]);
            __cursor = __first_end;
            __unchanged = __cursor;
        }
        if __cursor == __second_start {
            stdlib::extend_from_slice(__output, &__input[__unchanged..__cursor]);
            __cursor = __second_end;
            __unchanged = __cursor;
        }
        let __limit = if __cursor < __first_start {
            __first_start
        } else if __cursor < __second_start {
            __second_start
        } else {
            __length
        };
        let __byte = __input[__cursor];
        if __byte == b'"' || __byte == 39 {
            __cursor += 1;
            while __cursor < __limit && __input[__cursor] != __byte {
                if __input[__cursor] == b'\\' {
                    __cursor += 1;
                    if __cursor == __limit {
                        return stdlib::to_vec(b"");
                    }
                }
                __cursor += 1;
            }
            if __cursor == __limit {
                return stdlib::to_vec(b"");
            }
            __cursor += 1;
            continue;
        }
        let mut __slot: USize = 0;
        let __count = slice::len(&__operands[..]);
        while __slot < __count {
            let __prefix = __operands[__slot];
            let __width = slice::len(__prefix);
            if __width <= __limit - __cursor && &__input[__cursor..__cursor + __width] == __prefix {
                stdlib::extend_from_slice(__output, &__input[__unchanged..__cursor]);
                stdlib::extend_from_slice(__output, __lowered[__slot]);
                __cursor += __width;
                __unchanged = __cursor;
                break;
            }
            __slot += 1;
        }
        if __slot == __count {
            __cursor += 1;
        }
    }
    stdlib::extend_from_slice(__output, &__input[__unchanged..__length]);
    __output
}"#;

pub(super) const LEAF: &str = r#"{
    let (__header, __is_main, __is_scanner, __is_projector, __header_kind) =
    if __input == b"__leaf_0" { (&b"__leaf_1"[..], true, false, false, 0_u8) }
    else if __input == b"__leaf_2" { (&b"__leaf_3"[..], false, false, false, 0_u8) }
    else if __input == b"__leaf_4" { (&b"__leaf_5"[..], false, false, false, 0_u8) }
    else if __input == b"__leaf_6" { (&b"__leaf_7"[..], false, true, false, 0_u8) }
    else if __input == b"__leaf_8" { (&b"__leaf_9"[..], false, true, false, 0_u8) }
    else if __input == b"__leaf_10" { (&b"__leaf_11"[..], false, true, false, 0_u8) }
    else if __input == b"__leaf_12" { (&b"__leaf_13"[..], false, true, false, 0_u8) }
    else if __input == b"__leaf_14" { (&b"__leaf_15"[..], false, true, false, 0_u8) }
    else if __input == b"__leaf_16" { (&b"__leaf_17"[..], false, false, true, 0_u8) }
    else if __input == b"__leaf_18" { (&b"__leaf_19"[..], false, false, true, 0_u8) }
    else if __input == b"__leaf_20" { (&b"__leaf_21"[..], false, false, true, 0_u8) }
    else if __input == b"__leaf_22" { (&b"__leaf_23"[..], false, false, true, 0_u8) }
    else if __input == b"__leaf_24" { (&b"__leaf_25"[..], false, false, true, 0_u8) }
    else if __input == b"__leaf_26" { (&b"__leaf_27"[..], false, false, true, 0_u8) }
    else if __input == b"__leaf_28" { (&b"__leaf_29"[..], false, false, true, 0_u8) }
    else if __input == b"__leaf_30" { (&b"__leaf_31"[..], false, false, true, 0_u8) }
    else if __input == b"__leaf_32" { (&b"__leaf_33"[..], false, false, true, 0_u8) }
    else if __input == b"__leaf_34" { (&b"__leaf_35"[..], false, false, true, 0_u8) }
    else if __input == b"__leaf_36" { (&b"__leaf_37"[..], false, false, true, 1_u8) }
    else if __input == b"__leaf_38" { (&b"__leaf_39"[..], false, false, true, 2_u8) }
    else { return stdlib::to_vec(b""); };
    let __is_guard = false;
    let __full = true;
    let mut __output = stdlib::to_vec(b"");
    if __header_kind == 2 {
        stdlib::extend_from_slice(__output,
            b"fn projector_bytes(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }\n");
    }
    if __header_kind != 0 {
        stdlib::extend_from_slice(__output,
            b"fn projector_append(out: &mut Vec<u8>, bytes: &[u8]) { out.extend_from_slice(bytes); }\n");
    }
    stdlib::extend_from_slice(__output, __header);
    let __length = slice::len(__input);


    let __leaf_operands = [__command_leaf_operands];
    let __leaf_lowered = [__command_leaf_lowered];
    let __operands = [__command_operands];
    let __lowered = [__command_lowered];
    let mut __cursor: USize = 0;
    let __legacy_guard = !__full && __is_guard;
    if __legacy_guard {
        stdlib::extend_from_slice(__output, b"{ if source_mode > 3 { return Vec::new(); }\n");
        __cursor = 2;
    }
    let __first_start: USize = if __is_main { 510 } else if __legacy_guard { 1634 } else { __length };
    let __first_end: USize = if __is_main { 653 } else if __legacy_guard { 2188 } else { __length };
    let __second_start: USize = if __is_main { 2003 } else { __length };
    let __second_end: USize = if __is_main { 2484 } else { __length };
    let mut __unchanged = __cursor;
    while __cursor < __length {
        if __cursor == __first_start {
            stdlib::extend_from_slice(__output, &__input[__unchanged..__cursor]);
            __cursor = __first_end;
            __unchanged = __cursor;
        }
        if __cursor == __second_start {
            stdlib::extend_from_slice(__output, &__input[__unchanged..__cursor]);
            __cursor = __second_end;
            __unchanged = __cursor;
        }
        let __limit = if __cursor < __first_start {
            __first_start
        } else if __cursor < __second_start {
            __second_start
        } else {
            __length
        };
        let __byte = __input[__cursor];
        if __byte == b'"' || __byte == 39 {
            __cursor += 1;
            while __cursor < __limit && __input[__cursor] != __byte {
                if __input[__cursor] == b'\\' {
                    __cursor += 1;
                    if __cursor == __limit {
                        return stdlib::to_vec(b"");
                    }
                }
                __cursor += 1;
            }
            if __cursor == __limit {
                return stdlib::to_vec(b"");
            }
            __cursor += 1;
            continue;
        }
        let mut __slot: USize = 0;
        let __count = if __is_main || __is_projector { slice::len(&__operands[..]) } else { slice::len(&__leaf_operands[..]) };
        while __slot < __count {
            let __prefix = if __is_main || __is_projector { __operands[__slot] } else { __leaf_operands[__slot] };
            let __width = slice::len(__prefix);
            if __width <= __limit - __cursor && &__input[__cursor..__cursor + __width] == __prefix {
                stdlib::extend_from_slice(__output, &__input[__unchanged..__cursor]);
                let __replacement = if __is_main || __is_projector { __lowered[__slot] } else if __is_scanner && __prefix == b"slice::len(" { &b"<[_]>::len("[..] } else { __leaf_lowered[__slot] };
                stdlib::extend_from_slice(__output, __replacement);
                __cursor += __width;
                __unchanged = __cursor;
                break;
            }
            __slot += 1;
        }
        if __slot == __count {
            __cursor += 1;
        }
    }
    stdlib::extend_from_slice(__output, &__input[__unchanged..__length]);
    __output
}"#;

pub(super) const BYTE_MARKERS: &[&str] = &[
    "__leaf_0",
    "__leaf_1",
    "__leaf_10",
    "__leaf_11",
    "__leaf_12",
    "__leaf_13",
    "__leaf_14",
    "__leaf_15",
    "__leaf_16",
    "__leaf_17",
    "__leaf_18",
    "__leaf_19",
    "__leaf_2",
    "__leaf_20",
    "__leaf_21",
    "__leaf_22",
    "__leaf_23",
    "__leaf_24",
    "__leaf_25",
    "__leaf_26",
    "__leaf_27",
    "__leaf_28",
    "__leaf_29",
    "__leaf_3",
    "__leaf_30",
    "__leaf_31",
    "__leaf_32",
    "__leaf_33",
    "__leaf_34",
    "__leaf_35",
    "__leaf_36",
    "__leaf_37",
    "__leaf_38",
    "__leaf_39",
    "__leaf_4",
    "__leaf_5",
    "__leaf_6",
    "__leaf_7",
    "__leaf_8",
    "__leaf_9",
    "__multi_0",
    "__multi_1",
    "__multi_10",
    "__multi_11",
    "__multi_12",
    "__multi_13",
    "__multi_14",
    "__multi_15",
    "__multi_16",
    "__multi_17",
    "__multi_18",
    "__multi_19",
    "__multi_2",
    "__multi_20",
    "__multi_3",
    "__multi_4",
    "__multi_5",
    "__multi_6",
    "__multi_7",
    "__multi_8",
    "__multi_9",
];
pub(super) const TABLE_MARKERS: &[&str] = &[
    "__command_operands",
    "__command_lowered",
    "__command_leaf_operands",
    "__command_leaf_lowered",
];

pub(super) fn read(names: &BTreeMap<String, String>, multi: bool) -> Result<Rewrite> {
    let literal = |name: &str| bytes(&names[name]);
    let read_table = |name: &str| {
        table(
            names[name]
                .parse()
                .map_err(|_| invalid("invalid command rewrite table"))?,
        )
    };
    let (choices, metadata) = if multi {
        let data = [
            "__multi_0",
            "__multi_1",
            "__multi_2",
            "__multi_3",
            "__multi_4",
            "__multi_5",
            "__multi_6",
            "__multi_7",
            "__multi_8",
            "__multi_9",
            "__multi_10",
            "__multi_11",
            "__multi_12",
            "__multi_13",
            "__multi_14",
            "__multi_15",
            "__multi_16",
            "__multi_17",
            "__multi_18",
            "__multi_19",
            "__multi_20",
        ]
        .map(literal)
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
        let [links, arms @ ..] = data.as_slice() else {
            return Err(invalid("missing command rewrite links"));
        };
        let mut choices = Vec::new();
        let mut keys = Vec::new();
        for arm in arms.chunks_exact(5) {
            let [implementation, signature, source_signature, input, header] = arm else {
                unreachable!()
            };
            keys.push(MatchKey {
                implementation: implementation.clone(),
                signature: signature.clone(),
                source_signature: source_signature.clone(),
            });
            choices.push(Choice {
                input: input.clone(),
                header: header.clone(),
                main: false,
                scanner: false,
                projector: false,
                header_kind: 0,
            });
        }
        (choices, Some((links.clone(), keys)))
    } else {
        let data = [
            "__leaf_0",
            "__leaf_1",
            "__leaf_2",
            "__leaf_3",
            "__leaf_4",
            "__leaf_5",
            "__leaf_6",
            "__leaf_7",
            "__leaf_8",
            "__leaf_9",
            "__leaf_10",
            "__leaf_11",
            "__leaf_12",
            "__leaf_13",
            "__leaf_14",
            "__leaf_15",
            "__leaf_16",
            "__leaf_17",
            "__leaf_18",
            "__leaf_19",
            "__leaf_20",
            "__leaf_21",
            "__leaf_22",
            "__leaf_23",
            "__leaf_24",
            "__leaf_25",
            "__leaf_26",
            "__leaf_27",
            "__leaf_28",
            "__leaf_29",
            "__leaf_30",
            "__leaf_31",
            "__leaf_32",
            "__leaf_33",
            "__leaf_34",
            "__leaf_35",
            "__leaf_36",
            "__leaf_37",
            "__leaf_38",
            "__leaf_39",
        ]
        .map(literal)
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
        let choices = data
            .chunks_exact(2)
            .enumerate()
            .map(|(row, pair)| {
                let [input, header] = pair else {
                    unreachable!()
                };
                Choice {
                    input: input.clone(),
                    header: header.clone(),
                    main: row == 0,
                    scanner: (3..=7).contains(&row),
                    projector: row >= 8,
                    header_kind: match row {
                        18 => 1,
                        19 => 2,
                        _ => 0,
                    },
                }
            })
            .collect();
        (choices, None)
    };
    Ok(Rewrite {
        choices, metadata,
        operands: read_table("__command_operands")?,
        replacements: read_table("__command_lowered")?,
        leaf_operands: if multi { Vec::new() } else { read_table("__command_leaf_operands")? },
        leaf_replacements: if multi { Vec::new() } else { read_table("__command_leaf_lowered")? },
        bytes_helper: b"fn projector_bytes(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }\n".to_vec(),
        append_helper: b"fn projector_append(out: &mut Vec<u8>, bytes: &[u8]) { out.extend_from_slice(bytes); }\n".to_vec(),
        legacy_prologue: if multi { b"{ if source_mode > 3 { return Vec::new(); }\n".to_vec() } else { Vec::new() },
        scanner_operand: b"slice::len(".to_vec(),
        scanner_replacement: b"<[_]>::len(".to_vec(),
    })
}
