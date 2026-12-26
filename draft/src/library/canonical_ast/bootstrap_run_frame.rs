//! Closed comparison of the archived Linux bootstrap frame receive, render and send.

use super::{DirectCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "bootstrap_run_frame_comparison";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const APPEND_CONTRACT: &str = "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c";
const READ_CONTRACT: &str = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";
const STDOUT: &str = "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb";
const APPEND: &str = "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1";
const VALIDATOR: &str = super::BOOTSTRAP_SCALAR_FRAME_VALIDATOR;
const READ: &str = "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc";
const RENDERER: &str = super::BOOTSTRAP_SCALAR_FRAME_RENDERER;
const WRITE_ALL: &str = "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504";
const STDIN: &str = "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1";
const FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const READ_OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
const IO_ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const WRITE_ERROR: &str = "8d4877a2a761915f823c768bbc0aec04b211a6fb56f1257baec5ca1f6b39eb8f";

const CALLS: [(&str, &str); 7] = [
    (STDOUT, CONTRACT),
    (APPEND, APPEND_CONTRACT),
    (VALIDATOR, CONTRACT),
    (READ, READ_CONTRACT),
    (RENDERER, CONTRACT),
    (WRITE_ALL, CONTRACT),
    (STDIN, CONTRACT),
];

/// Encode the exact original call closure and ordered frame dispatch.
pub fn comparison_body(calls: &[DirectCall]) -> Result<Value> {
    if calls.len() != CALLS.len()
        || calls
            .iter()
            .zip(CALLS)
            .any(|(call, (implementation, contract))| {
                call.impl_hash != implementation || call.required_contract_hash != contract
            })
    {
        return Err(invalid(
            "archived run_frame requires its exact call closure",
        ));
    }
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "target": {"arch": "x86_64", "os": "linux"},
            "parameters": [],
            "result": "U8",
            "file": {"struct_impl_hash": FILE},
            "calls": calls,
            "receive": {
                "acquire": {"call": STDIN, "error": {"return": 2}},
                "buffer": {"element": "u8", "capacity": 1285, "initialized": 0},
                "initial_used": 0,
                "limit": 1285,
                "call": READ,
                "operands": ["exclusive_input", "exclusive_buffer_used_to_limit"],
                "read_outcome": {"constant_hash": READ_OUTCOME},
                "error": {"constant_hash": IO_ERROR},
                "bytes": "add_count_as_usize_reject_full",
                "full": {"return": 1},
                "eof": "break",
                "interrupted": "retry",
                "otherwise": {"return": 2},
                "input": "shared_buffer_prefix_used"
            },
            "dispatch": {
                "fallback_arity": {"type": "u8", "value": 255},
                "paired": {
                    "select": {"min_used": 3, "prefix": [76, 83, 67]},
                    "min_header": 5,
                    "split": {"base": 5, "size_indices": [3, 4], "endian": "big"},
                    "split_bounds": {"minimum": 14, "maximum": "used", "min_tail": 9},
                    "inputs": {"helper": [5, "split"], "caller": ["split", "used"]},
                    "wide_tag": {"index": 2, "byte": 87},
                    "callee_arity": {"helper_index": 3},
                    "validate_in_order": [
                        {"call": VALIDATOR, "operands": ["helper", "fallback_arity"]},
                        {"call": VALIDATOR, "operands": ["caller", "callee_arity"]}
                    ],
                    "render_in_order": [
                        {"call": RENDERER, "operands": ["helper", true, "fallback_arity"]},
                        {"call": RENDERER, "operands": ["caller", false, "callee_arity"]}
                    ],
                    "join": {"require_nonempty": ["module", "caller_rust"], "call": APPEND,
                        "operands": ["exclusive_module", "shared_caller_rust"], "return": "module"},
                    "reject": {"return": 1}
                },
                "single": {
                    "validate": {"call": VALIDATOR, "operands": ["input", "fallback_arity"]},
                    "reject": {"return": 1},
                    "render": {"call": RENDERER, "operands": ["input", false, "fallback_arity"]}
                }
            },
            "send": {
                "reject_empty": {"return": 1},
                "acquire": {"call": STDOUT, "error": {"return": 2}},
                "write": {"call": WRITE_ALL, "operands": ["exclusive_stdout", "shared_output"],
                    "error_type": {"struct_impl_hash": WRITE_ERROR}, "ok": 0, "error": 2}
            }
        }
    }))
}

/// Recognize every archived receive, dispatch and send statement before attaching its references.
pub fn project(source: &str, calls: &[DirectCall]) -> Result<Value> {
    let outcome = format_ident!("Constant_{READ_OUTCOME}");
    let error = format_ident!("Constant_{IO_ERROR}");
    let expected: Block = parse_quote!({
        let mut input = match stdlib::io::stdin() { Ok(file) => file, Err(_) => return 2, };
        let mut buffer = [0_u8; 1285];
        let limit: Usize = 1285;
        let mut used: Usize = 0;
        loop {
            match stdlib::io::read(&mut input, &mut buffer[used..limit]) {
                Ok(#outcome::Bytes(count)) => {
                    used += count as Usize;
                    if used == limit { return 1; }
                }
                Ok(#outcome::Eof) => break,
                Err(#error::Interrupted) => continue,
                _ => return 2,
            }
        }
        let bytes = &buffer[..used];
        let no_callee = 255_u8;
        let output = if used >= 3 && bytes[0] == b'L' && bytes[1] == b'S' && bytes[2] == b'C' {
            if used < 5 { return 1; }
            let split = 5 + (bytes[3] as Usize) * 256 + (bytes[4] as Usize);
            if split < 14 || split > used || used - split < 9 { return 1; }
            let helper_body = &bytes[5..split];
            let caller_body = &bytes[split..];
            if helper_body[2] != b'W' || caller_body[2] != b'W' { return 1; }
            let callee_arity = helper_body[3];
            if !call(#VALIDATOR, #CONTRACT, helper_body, no_callee)
                || !call(#VALIDATOR, #CONTRACT, caller_body, callee_arity)
            {
                return 1;
            }
            let mut module = call(#RENDERER, #CONTRACT, helper_body, true, no_callee);
            let caller = call(#RENDERER, #CONTRACT, caller_body, false, callee_arity);
            if slice::len(&module[..]) == 0 || slice::len(&caller[..]) == 0 { return 1; }
            stdlib::extend_from_slice(module, &caller[..]);
            module
        } else {
            if !call(#VALIDATOR, #CONTRACT, bytes, no_callee) { return 1; }
            call(#RENDERER, #CONTRACT, bytes, false, no_callee)
        };
        if slice::len(&output[..]) == 0 { return 1; }
        let mut stdout = match stdlib::io::stdout() { Ok(file) => file, Err(_) => return 2, };
        match stdlib::io::write_all(&mut stdout, &output[..]) { Ok(()) => 0, Err(_) => 2, }
    });
    let parsed: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived run_frame source"))?;
    if parsed.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived run_frame source"));
    }
    comparison_body(calls)
}

/// Rebuild the closed comparison instead of accepting a changed route or pin.
pub(crate) fn canonical_body(ast: &Value) -> Result<Value> {
    let calls: Vec<DirectCall> = serde_json::from_value(ast["body"]["calls"].clone())?;
    let canonical = comparison_body(&calls)?;
    if canonical != *ast {
        return Err(invalid("noncanonical archived run_frame comparison"));
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        canonical_ast::{decode_body, encode_body},
        semantic_identity::SemanticFunction,
        Graph, Package,
    };

    /// The closed frame codec preserves windows and keeps the archive outside production storage.
    #[test]
    fn archived_run_frame_is_comparison_only() -> Result<()> {
        let calls = CALLS.map(|(implementation, contract)| DirectCall {
            impl_hash: implementation.into(),
            required_contract_hash: contract.into(),
        });
        let body = comparison_body(&calls)?;
        assert_eq!(decode_body(&encode_body(&body)?)?, body);
        let mut reordered = calls.clone();
        reordered.swap(2, 4);
        assert!(comparison_body(&reordered).is_err());

        let mut altered_window = body.clone();
        altered_window["body"]["dispatch"]["paired"]["split_bounds"]["min_tail"] = json!(8);
        assert!(encode_body(&altered_window).is_err());
        let mut altered_exit = body.clone();
        altered_exit["body"]["send"]["write"]["error"] = json!(0);
        assert!(encode_body(&altered_exit).is_err());

        let manifest = super::super::file_acquisition::manifest();
        let mut package = Package::empty(manifest.clone()).as_unified_profile()?;
        let signature = crate::parse_function_signature(&manifest, "() -> U8")?;
        let pin = package.stage_function_signature(&signature.typed)?;
        let function = SemanticFunction::new(&pin, body, CONTRACT, "x86_64", "linux")?;
        let row = function.to_row()?;
        let storage =
            crate::unified_record_proto_json(&manifest, "functions", &function.impl_hash, &row);
        package
            .tables
            .get_mut("functions")
            .expect("unified function table")
            .insert(function.impl_hash, row);
        for result in [
            storage.map(|_| ()),
            Graph::from_named_package(&package, Some("bootstrap_rust_compiller")).map(|_| ()),
            Graph::from_linked_package(&package, Some("bootstrap_rust_compiller")).map(|_| ()),
        ] {
            assert!(result.is_err_and(|error| error.to_string().contains("only for comparison")));
        }
        Ok(())
    }
}
