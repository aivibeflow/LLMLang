//! Closed comparison of archived wire-field collection renderers.

use super::AST_ENCODING_VERSION;
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Arm, Block, Expr, LitByteStr, LitInt};

pub(crate) const KIND: &str = "framing_collection_comparison";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const FIELD: &str = "49990f8e8880d104d1dbb6e0ab15953b4729c50f6143494ee2b44e049dd89c89";
const VARINT: &str = "55e78dd951522e79c08aa5f8cffb519b20e67079b7346fd5585002f7c5ac5086";
const DECIMAL: &str = "4c2f64de640216bbd3c57a0ecac833be1c9a451b5f44e930c5d116e0b6d36e5c";
const JSON: &str = "8506c4516fc1cd90a0cf6ff3eb0f69052d85a9aa742e18665dff440d52b5cbc4";
const MEMBER: &str = "c9fc831d7d10dcf0d454dabcf877c0cf2dd5d8a1fb6e5b1c7f8fb3cb9b492a7e";
const SOURCE: &str = "a81e2688e986d4fb3f5e6231acfa386e11533b524aba594566cc6382cc368852";
const CLAUSE: &str = "0fbbeeabeabd11017d2640e4bb32e29928d3ea0554ce2b1513a63c31b33b9f36";
const DECLARATION: &str = "6ec7526b361df0cad58bdd6a350814334d4e02b98e0ff25e43afc42c69525b3d";
const TRAP: &str = "877d265053498029f6b2e3b1a661ab31fc84e0d6576ade70ad894098e544b133";
const COMMANDS: &str = "e2c7a5f268e8edd90d5ef82444f6c88853fee71124074b6cd5c3eeed6a3539ba";
const OUTCOME: &str = "511e67e98575eefc489ce9ea3fa2beeb8730faf80ee4dcd915c58c521a4567a7";
const RECORDED_SYSCALL: &str = "970249afa0cc164d0e6f6d4d260c991fb473a52f76d3c1ec86bb5eaa5802bc2d";
const SYSCALL_DISPLAY: &str = "f899d4d0f546ef147a542a47e810b045afe3d1ac9988d143f0e9d284b5b8c26a";
const SYSCALL_ASSUMPTION: &str = "8004ea00af9376696ddb97a1fee110d4542e400ea646e36dbc8674966e33e3f9";

/// Select the exact table and field order of the archived record renderer.
#[derive(Clone, Copy)]
pub enum Schema {
    TrapBoundary,
    SourceText,
    Clause,
    Declaration,
    Commands,
    Outcome,
    RecordedSyscall,
    SyscallDisplay,
    SyscallAssumption,
    SyscallBoundary,
}

impl Schema {
    fn fields(self) -> &'static [(&'static str, u8, u8, u8)] {
        match self {
            Self::TrapBoundary => &[("kind", 10, 0, 1), ("trap_implementation_hash", 18, 0, 0)],
            Self::SourceText => &[("sources", 18, 0, 2), ("text", 10, 0, 1)],
            Self::Clause => &[("clause", 18, 10, 1), ("kind", 10, 0, 1)],
            Self::Declaration => &[
                ("conditions", 10, 10, 1),
                ("errors", 26, 11, 1),
                ("observable_effects", 34, 10, 1),
                ("qualifications", 42, 10, 3),
                ("success", 18, 10, 1),
            ],
            Self::Commands => &[("commands", 10, 6, 1), ("declaration", 18, 12, 1)],
            Self::Outcome => &[
                ("availability", 122, 0, 0),
                ("buffer_access", 66, 0, 0),
                ("buffer_parameter", 58, 0, 0),
                ("can_fail", 40, 3, 0),
                ("count_parameter", 50, 0, 0),
                ("errno", 74, 4, 0),
                ("evidence", 130, 0, 3),
                ("groups", 98, 14, 3),
                ("kind", 10, 0, 1),
                ("max_success", 16, 2, 0),
                ("meaning", 34, 0, 0),
                ("min_success", 24, 2, 0),
                ("mode", 82, 0, 0),
                ("mode", 114, 13, 0),
                ("outside_profile", 106, 0, 0),
                ("selector", 90, 0, 0),
            ],
            Self::RecordedSyscall => &[
                ("declaration", 66, 12, 1),
                ("effects", 50, 0, 2),
                ("number", 16, 1, 4),
                ("outcome", 42, 15, 1),
                ("primitive_implementation_hash", 34, 0, 1),
                ("provided_contract_hash", 26, 0, 1),
                ("sources", 58, 0, 2),
                ("state", 2, 0, 5),
                ("syscall", 10, 0, 1),
            ],
            Self::SyscallDisplay => &[("", 10, 16, 1)],
            Self::SyscallAssumption => &[
                ("abi_call_sources", 34, 0, 2),
                ("abi_error_sources", 42, 0, 2),
                ("assumptions", 26, 0, 2),
                ("entry", 58, 17, 1),
                ("implementation_hash", 10, 0, 1),
                ("kernel_commit", 18, 0, 1),
                ("legacy_builtin_implementations", 50, 5, 1),
            ],
            Self::SyscallBoundary => &[("syscall_boundary", 50, 18, 1)],
        }
    }

    fn nested_renderers(self) -> &'static [(u8, &'static str)] {
        match self {
            Self::TrapBoundary | Self::SourceText => &[],
            Self::Clause => &[(10, SOURCE)],
            Self::Declaration => &[(10, SOURCE), (11, CLAUSE)],
            Self::Commands => &[(12, DECLARATION)],
            Self::Outcome => &[(13, TRAP), (14, COMMANDS)],
            Self::RecordedSyscall => &[(12, DECLARATION), (15, OUTCOME)],
            Self::SyscallDisplay => &[(16, RECORDED_SYSCALL)],
            Self::SyscallAssumption => &[(17, SYSCALL_DISPLAY)],
            Self::SyscallBoundary => &[(18, SYSCALL_ASSUMPTION)],
        }
    }

    /// Compare the complete renderer grammar, including branches shared by the fixed tables.
    pub fn project(self, source: &Block) -> Result<Value> {
        let fields = self.fields();
        let elide_object = matches!(self, Self::SyscallDisplay);
        let widths = fields.iter().map(|&(_, key, kind, mode)| -> Expr {
            let [key, kind, mode] = [key, kind, mode]
                .map(|value| LitInt::new(&format!("{value}_u8"), proc_macro2::Span::call_site()));
            parse_quote!((#key, #kind, #mode))
        });
        let names = fields
            .iter()
            .map(|(name, ..)| LitByteStr::new(name.as_bytes(), proc_macro2::Span::call_site()));
        let nested = self
            .nested_renderers()
            .iter()
            .map(|&(kind, implementation)| {
                let kind = LitInt::new(&kind.to_string(), proc_macro2::Span::call_site());
                let arm: Arm = parse_quote!(
                    #kind => {
                        output = call(#implementation, #CONTRACT, bytes, &output[..]);
                        if slice::len(output) == 0 { return output; }
                    },
                );
                arm
            });
        let expected: Block = parse_quote!({
            let mut output = stdlib::to_vec(prefix);
            if slice::len(input) > 32768 { return stdlib::to_vec(&b""[..]); }
            let widths = [#(#widths),*];
            let names = [#(&#names[..]),*];
            let mut accounted: Usize = 0;
            let mut item: Usize = 0;
            let mut wrote = false;
            let mut last = &b""[..];
            if !#elide_object { stdlib::push_value(output, b'{'); }
            while item < slice::len(widths) {
                let spec = widths[item];
                let key = spec.0;
                let kind = spec.1;
                let mode = spec.2;
                let name = names[item];
                let mut cursor: Usize = 0;
                let mut count: Usize = 0;
                let mut previous: U8 = 0;
                while cursor < slice::len(input) && mode != 5 {
                    let field = call(#FIELD, #CONTRACT, input, cursor);
                    if field == 0 { return stdlib::to_vec(&b""[..]); }
                    let tag = (field & 255) as U8;
                    if tag < previous { return stdlib::to_vec(&b""[..]); }
                    previous = tag;
                    let start = ((field >> 8) & 65535) as Usize;
                    let number = field >> 24;
                    let end = if tag & 7 == 2 { start + (number as Usize) } else { start };
                    if tag == key {
                        accounted += end - cursor;
                        if count == 0 && !#elide_object {
                            if last == name { return stdlib::to_vec(&b""[..]); }
                            if wrote { stdlib::push_value(output, b','); }
                            wrote = true;
                            last = name;
                            output = call(#JSON, #CONTRACT, name, &output[..]);
                            if slice::len(output) == 0 { return output; }
                            stdlib::push_value(output, b':');
                            if mode == 2 || mode == 3 { stdlib::push_value(output, b'['); }
                            if kind == 5 || kind == 6 { stdlib::push_value(output, b'{'); }
                        } else if count != 0 {
                            if mode != 2 && mode != 3 && kind != 5 && kind != 6 {
                                return stdlib::to_vec(&b""[..]);
                            }
                            stdlib::push_value(output, b',');
                        }
                        let bytes = &input[start..end];
                        match kind {
                            0 => {
                                output = call(#JSON, #CONTRACT, bytes, &output[..]);
                                if slice::len(output) == 0 { return output; }
                            }
                            1 | 2 | 3 => {
                                let numeric = call(#VARINT, #CONTRACT, &input[cursor + 1..end]);
                                if (kind == 1 && numeric > 4294967295) || (kind == 3 && numeric > 1) {
                                    return stdlib::to_vec(&b""[..]);
                                }
                                if kind == 3 {
                                    stdlib::extend_from_slice(output, if numeric == 0 { &b"false"[..] } else { &b"true"[..] });
                                } else {
                                    output = call(#DECIMAL, #CONTRACT, numeric, kind == 2, &output[..]);
                                }
                            }
                            4 => {
                                stdlib::push_value(output, b'[');
                                let mut index: Usize = 0;
                                while index < slice::len(bytes) {
                                    if index != 0 { stdlib::push_value(output, b','); }
                                    let mut value: U64 = 0;
                                    let mut shift: Usize = 0;
                                    loop {
                                        if index == slice::len(bytes) || shift >= 35 {
                                            return stdlib::to_vec(&b""[..]);
                                        }
                                        let byte = bytes[index];
                                        index += 1;
                                        value |= ((byte & 127) as U64) << shift;
                                        if byte < 128 {
                                            if (shift != 0 && byte == 0) || value > 4294967295 {
                                                return stdlib::to_vec(&b""[..]);
                                            }
                                            break;
                                        }
                                        shift += 7;
                                    }
                                    output = call(#DECIMAL, #CONTRACT, value, false, &output[..]);
                                }
                                if index == 0 { return stdlib::to_vec(&b""[..]); }
                                stdlib::push_value(output, b']');
                            }
                            5 | 6 => {
                                output = call(#MEMBER, #CONTRACT, bytes, kind == 5, &output[..]);
                                if slice::len(output) == 0 { return output; }
                            }
                            #(#nested)*
                            _ => return stdlib::to_vec(&b""[..]),
                        }
                        count += 1;
                    }
                    cursor = end;
                }
                if count == 0 {
                    if mode == 1 { return stdlib::to_vec(&b""[..]); }
                    if mode == 2 || mode == 4 || mode == 5 {
                        if wrote { stdlib::push_value(output, b','); }
                        wrote = true;
                        last = name;
                        output = call(#JSON, #CONTRACT, name, &output[..]);
                        if slice::len(output) == 0 { return output; }
                        stdlib::push_value(output, b':');
                        match mode {
                            2 => stdlib::extend_from_slice(output, b"[]"),
                            4 => stdlib::push_value(output, b'0'),
                            _ => stdlib::extend_from_slice(output, b"\"recorded\""),
                        }
                    }
                } else {
                    if mode == 2 || mode == 3 { stdlib::push_value(output, b']'); }
                    if kind == 5 || kind == 6 { stdlib::push_value(output, b'}'); }
                }
                item += 1;
            }
            if !#elide_object { stdlib::push_value(output, b'}'); }
            if accounted != slice::len(input) { return stdlib::to_vec(&b""[..]); }
            output
        });
        if source.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(invalid("changed archived framing collection body"));
        }
        Ok(self.body())
    }

    /// Encode the fixed rendering rules, original direct requirements and ordered tables.
    fn body(self) -> Value {
        let name = match self {
            Self::TrapBoundary => "trap_boundary",
            Self::SourceText => "source_text",
            Self::Clause => "clause",
            Self::Declaration => "declaration",
            Self::Commands => "commands",
            Self::Outcome => "outcome",
            Self::RecordedSyscall => "recorded_syscall",
            Self::SyscallDisplay => "syscall_display",
            Self::SyscallAssumption => "syscall_assumption",
            Self::SyscallBoundary => "syscall_boundary",
        };
        let mut body = json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": KIND,
                "schema": name,
                "fields": self.fields().iter().map(|(name, tag, kind, mode)| {
                    json!({"name": name, "tag": tag, "kind": kind, "mode": mode})
                }).collect::<Vec<_>>(),
                "input": {"limit": 32768, "copy_prefix_first": true, "result": "json_object_or_empty"},
                "scan": {
                    "order": "schema_fields_then_wire_order",
                    "packed_field": {"tag_bits": 8, "offset_bits": 16, "payload_shift": 24},
                    "length_delimited_end": "offset_plus_payload_length",
                    "reject": ["invalid_field", "decreasing_tag", "duplicate_name", "unaccounted_bytes"],
                    "accounting": "sum_matched_spans_with_wire_keys",
                    "skip_scan_for_mode": 5
                },
                "values": {
                    "0": "quoted_json_bytes",
                    "1": "unsigned_u32_decimal",
                    "2": "signed_decimal",
                    "3": "boolean_zero_or_one",
                    "4": {"kind": "packed_u32_array", "shift_limit": 35,
                          "reject": ["empty", "truncated", "excess_u32", "redundant_final_zero"]},
                    "5": "record_member_mode_true",
                    "6": "record_member_mode_false"
                },
                "repetition": {"array_modes": [2, 3], "member_kinds": [5, 6], "otherwise": "reject_duplicate"},
                "absence": {"1": "reject", "2": "empty_array", "4": "zero", "5": "recorded", "otherwise": "omit"},
                "calls": [
                    {"impl_hash": FIELD, "required_contract_hash": CONTRACT},
                    {"impl_hash": VARINT, "required_contract_hash": CONTRACT},
                    {"impl_hash": DECIMAL, "required_contract_hash": CONTRACT},
                    {"impl_hash": JSON, "required_contract_hash": CONTRACT},
                    {"impl_hash": MEMBER, "required_contract_hash": CONTRACT}
                ],
                "vector_operations": ["stdlib.to_vec", "stdlib.push_value", "stdlib.extend_from_slice"]
            }
        });
        let nested = self.nested_renderers();
        if !nested.is_empty() {
            body["body"]["nested_renderers"] = json!({
                "on_empty": "return_empty",
                "calls": nested.iter().map(|(kind, implementation)| json!({
                    "kind": kind,
                    "impl_hash": implementation,
                    "required_contract_hash": CONTRACT
                })).collect::<Vec<_>>()
            });
        }
        if matches!(self, Self::SyscallDisplay) {
            body["body"]["output_framing"] = json!("delegate_without_outer_object_or_field_name");
        }
        body
    }
}

/// Rebuild one exact comparison shape and reject changes before hashing it.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let schema = match ast["body"]["schema"].as_str() {
        Some("trap_boundary") => Schema::TrapBoundary,
        Some("source_text") => Schema::SourceText,
        Some("clause") => Schema::Clause,
        Some("declaration") => Schema::Declaration,
        Some("commands") => Schema::Commands,
        Some("outcome") => Schema::Outcome,
        Some("recorded_syscall") => Schema::RecordedSyscall,
        Some("syscall_display") => Schema::SyscallDisplay,
        Some("syscall_assumption") => Schema::SyscallAssumption,
        Some("syscall_boundary") => Schema::SyscallBoundary,
        _ => return Err(invalid("unknown archived framing collection schema")),
    };
    let expected = schema.body();
    if *ast != expected {
        return Err(invalid("noncanonical archived framing collection body"));
    }
    Ok(expected)
}
