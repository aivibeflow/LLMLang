//! Exact, comparison-only form of the archived table-record JSON renderer.

use super::AST_ENCODING_VERSION;
use crate::{invalid, Result};
use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "framing_record_comparison";
const CERTIFICATE: &str = "c1d64056d7e173fa49d4275ebc24f629fff935c6f9061dcb77889281798ea72b";
const BOUNDARY: &str = "f3e694fc1aa6ad3ea887f2b4cec91a748f38460ad4edbe0246f1fed9909e4178";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

/// Describe the only accepted token grammar, including every selector and table.
fn grammar() -> Block {
    parse_quote!({
        let function_order = [4, 1, 3, 0, 5, 2];
        let signature_order = [1, 0];
        let version_order = [2, 1, 0];
        let interface_order = [0, 1, 2];
        let binding_order = [3, 2, 1, 4, 0];
        let structure_binding_order = [3, 1, 4, 2, 0];
        let portable_structure_order = [1, 2, 0];
        let contract_order = [0, 1];
        let obligation_order = [3, 2, 4, 1, 0, 5];
        let body_order = [2, 1, 0, 3];
        let rule_order = [0, 2, 3, 1];
        let body = (mode == 14 || mode == 17) && &record[68..84] == b"body_conformance";
        let public = mode == 17 && &record[68..85] == b"public_refinement";
        let public_order = [2, 1, 0, 3, 4];
        let certificate_order = [5, 4, 1, 0, 2, 3];
        let certificate = mode == 18 && (fields[44] != 0 || fields[45] != 0 || fields[46] != 0);
        let run_order = [4, 1, 0, 2, 3];
        let order = match mode {
            1 => &function_order[..],
            2 => &signature_order[..],
            3 => &version_order[..],
            4 => &interface_order[..],
            5 => &binding_order[..],
            8 if fields[28] == 0 => &portable_structure_order[..],
            8 => &structure_binding_order[..],
            7 | 16 => &rule_order[..],
            17 if public => &public_order[..],
            14 | 17 if body => &body_order[..],
            14 | 17 => &obligation_order[..],
            18 if certificate => &certificate_order[..],
            15 | 18 => &run_order[..],
            _ => &contract_order[..],
        };
        let function_names = [
            &b"impl_hash"[..], &b"canonical_body"[..], &b"provided_contract_hash"[..],
            &b"function_signature_hash"[..], &b"arch"[..], &b"os"[..],
        ];
        let signature_names = [&b"function_signature_hash"[..], &b"function_signature_content"[..]];
        let version_names = [&b"version_hash"[..], &b"version"[..], &b"binding_hash"[..]];
        let interface_names = [&b"interface_hash"[..], &b"name"[..], &b"public_contract_hash"[..]];
        let binding_names = [&b"version_hash"[..], &b"interface_hash"[..], &b"impl_hash"[..], &b"arch"[..], &b"os"[..]];
        let structure_binding_names = [&b"version_hash"[..], &b"name"[..], &b"struct_impl_hash"[..], &b"arch"[..], &b"os"[..]];
        let contract_names = [&b"contract_hash"[..], &b"contract_kind"[..]];
        let obligation_names = [
            &b"obligation_hash"[..], &b"kind"[..], &b"caller_impl_hash"[..],
            &b"callee_impl_hash"[..], &b"caller_required_contract_hash"[..],
            &b"verification_context_hash"[..],
        ];
        let body_names = [&b"obligation_hash"[..], &b"kind"[..], &b"caller_impl_hash"[..], &b"verification_context_hash"[..]];
        let rule_names = [&b"contract_hash"[..], &b"rule_hash"[..], &b"kind"[..], &b"predicate"[..]];
        let public_names = [&b"obligation_hash"[..], &b"kind"[..], &b"caller_impl_hash"[..],
            &b"public_contract_hash"[..], &b"verification_context_hash"[..]];
        let run_names = [
            &b"run_id"[..], &b"obligation_hash"[..], &b"status"[..],
            &b"toolchain_digest"[..], &b"checked_at"[..], &b"certificate"[..],
        ];
        let names = match mode {
            1 => &function_names[..],
            2 => &signature_names[..],
            3 => &version_names[..],
            4 => &interface_names[..],
            5 => &binding_names[..],
            8 => &structure_binding_names[..],
            7 | 16 => &rule_names[..],
            17 if public => &public_names[..],
            14 | 17 if body => &body_names[..],
            14 | 17 => &obligation_names[..],
            15 | 18 => &run_names[..],
            _ => &contract_names[..],
        };
        let hex = b"0123456789abcdef";
        let mut material: Vec<u8> = stdlib::to_vec(&b"{"[..]);
        let count = slice::len(order);
        let mut item: Usize = 0;
        let mut wrote = false;
        while item < count {
            let field = order[item];
            if omit_key && field == 0 {
                item += 1;
                continue;
            }
            if wrote {
                stdlib::push_value(material, b',');
            }
            wrote = true;
            stdlib::push_value(material, b'"');
            stdlib::extend_from_slice(material, names[field]);
            stdlib::extend_from_slice(material, b"\":");
            let base = field * 8;
            let mut start: Usize = 0;
            let mut length: Usize = 0;
            let mut part: Usize = 0;
            while part < 4 {
                start |= (fields[base + part] as Usize) << (part * 8);
                length |= (fields[base + 4 + part] as Usize) << (part * 8);
                part += 1;
            }
            let end = start + length;
            if mode == 18 && field == 5 {
                material = call(#CERTIFICATE, #CONTRACT, &record[start..end], &material[..]);
                if slice::len(material) == 0 { return material; }
                item += 1;
                continue;
            }
            if mode == 16 && field == 3 {
                material = call(#BOUNDARY, #CONTRACT, &record[start..end], &material[..]);
                if slice::len(material) == 0 { return material; }
                item += 1;
                continue;
            }
            stdlib::push_value(material, b'"');
            while start < end {
                let byte = record[start];
                match byte {
                    8 => stdlib::extend_from_slice(material, b"\\b"),
                    9 => stdlib::extend_from_slice(material, b"\\t"),
                    10 => stdlib::extend_from_slice(material, b"\\n"),
                    12 => stdlib::extend_from_slice(material, b"\\f"),
                    13 => stdlib::extend_from_slice(material, b"\\r"),
                    b'"' => stdlib::extend_from_slice(material, b"\\\""),
                    b'\\' => stdlib::extend_from_slice(material, b"\\\\"),
                    0..=31 => {
                        let escape = [b'\\', b'u', b'0', b'0', hex[(byte >> 4) as Usize], hex[(byte & 15) as Usize]];
                        stdlib::extend_from_slice(material, &escape[..]);
                    }
                    _ => stdlib::push_value(material, byte),
                }
                start += 1;
            }
            stdlib::push_value(material, b'"');
            item += 1;
        }
        if mode == 6 {
            stdlib::extend_from_slice(material, b",\"review_records\":[],\"user_request_texts\":[]");
        }
        stdlib::push_value(material, b'}');
        material
    })
}

/// Encode lexical structure without spans or source formatting.
fn tokens(stream: TokenStream) -> Vec<Value> {
    stream
        .into_iter()
        .map(|token| match token {
            TokenTree::Group(group) => {
                let delimiter = match group.delimiter() {
                    Delimiter::Parenthesis => "parenthesis",
                    Delimiter::Brace => "brace",
                    Delimiter::Bracket => "bracket",
                    Delimiter::None => "none",
                };
                json!({"group": {"delimiter":delimiter, "tokens":tokens(group.stream())}})
            }
            TokenTree::Ident(ident) => json!({"identifier":ident.to_string()}),
            TokenTree::Punct(punct) => json!({
                "punctuation":punct.as_char(),
                "joint":punct.spacing() == Spacing::Joint
            }),
            TokenTree::Literal(literal) => json!({"literal":literal.to_string()}),
        })
        .collect()
}

fn body(block: &Block) -> Value {
    json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {"kind": KIND, "tokens": tokens(block.to_token_stream())}
    })
}

/// Compare the complete body with the archived grammar before encoding it.
pub fn project(source: &Block) -> Result<Value> {
    let expected = body(&grammar());
    if body(source) != expected {
        return Err(invalid("changed archived framing record body"));
    }
    Ok(expected)
}

/// Require the exact token encoding when an archived comparison is decoded.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = body(&grammar());
    if *ast != expected {
        return Err(invalid("noncanonical archived framing record body"));
    }
    Ok(expected)
}
