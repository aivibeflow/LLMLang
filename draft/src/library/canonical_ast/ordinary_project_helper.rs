//! Closed typed source for mode three's caller-owned projection.

use super::{
    byte_renderer_source::reserved::MAX_ADDITIONAL, ordinary_run_frame::Frame, PackageCall,
    AST_ENCODING_VERSION,
};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub const KIND: &str = "ordinary_project_helper";
pub const NAME: &str = "bootstrap_rust_compiller.project_helper";
pub const SIGNATURE: &str = r#"(frame: ByteSlice, implementation: ByteSlice, contract: ByteSlice, output: "&mut Allocation<U8>") -> U8"#;
pub const APPEND: &str = "stdlib.append_bytes";
pub const APPEND_PIN: &str = "c9272f7797e3d75f84560efffdd7dec6bfcd8e4295d5076bd1cf6a5bb0cfb18a";
pub const PREFIX: &[u8] = b"pub fn scalar";
pub const REPLACEMENT: &[u8] = b"fn pinned_";
pub const FIXED_BYTES: u64 = REPLACEMENT.len() as u64 + 1;

pub fn body(append: &PackageCall) -> Result<Value> {
    append.validate()?;
    if append.package_slot != "stdlib" || append.qualified_interface != APPEND {
        return Err(invalid(
            "ordinary project_helper requires the bounded byte append",
        ));
    }
    let [validator, renderer] = Frame::direct_calls();
    Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": KIND,
        "parameters": ["shared_frame", "shared_implementation", "shared_contract", "exclusive_output"],
        "result": "U8",
        "validator": {"kind": "direct_call", "reference": validator},
        "scratch": {"capacity": MAX_ADDITIONAL, "denial": 2, "render_error": "forward"},
        "renderer": {"kind": "direct_call", "reference": renderer},
        "original_prefix": PREFIX,
        "append": {"kind": "package_call", "reference": append, "implementation": APPEND_PIN},
        "preflight": {"fixed_bytes": FIXED_BYTES, "subtract_in_order": ["implementation", "contract", "suffix"]},
        "writes": [REPLACEMENT, "implementation", b"_", "contract", "suffix"],
        "statuses": {"malformed": 1, "insufficient_capacity": 2, "success": 0}
    }}))
}

pub fn requirement(ast: &Value) -> Result<PackageCall> {
    let append = serde_json::from_value(ast["body"]["append"]["reference"].clone())?;
    if body(&append)? != *ast {
        return Err(invalid("noncanonical ordinary project_helper"));
    }
    Ok(append)
}

pub(crate) fn project(source: &str, append: &PackageCall) -> Result<(String, Value)> {
    let size = proc_macro2::Literal::u64_unsuffixed(MAX_ADDITIONAL);
    let fixed = proc_macro2::Literal::u64_unsuffixed(FIXED_BYTES);
    let prefix = proc_macro2::Literal::byte_string(PREFIX);
    let replacement = proc_macro2::Literal::byte_string(REPLACEMENT);
    let expected: Block = parse_quote!({
        let no_callee = 255_u8;
        if !bootstrap_rust_compiller::validator(frame, no_callee) { return 1; }
        let reservation: Option<Allocation<U8>> = allocation::try_values(#size);
        let destination = match reservation { Some(owner) => owner, None => return 2 };
        let rendered = match bootstrap_rust_compiller::render_reserved(frame, false, no_callee, destination) {
            Ok(owner) => owner, Err(status) => return status,
        };
        let source = allocation::into_values(rendered);
        let prefix = #prefix;
        let width = slice::len(prefix);
        if slice::len(&source[..]) <= width || &source[..width] != prefix { return 1; }
        let suffix = &source[width..];
        let mut remaining = allocation::capacity(output) - allocation::len(output);
        if remaining < #fixed { return 2; }
        remaining -= #fixed;
        if slice::len(implementation) > remaining { return 2; }
        remaining -= slice::len(implementation);
        if slice::len(contract) > remaining { return 2; }
        remaining -= slice::len(contract);
        if slice::len(suffix) > remaining { return 2; }
        if !stdlib::append_bytes(output, #replacement) { return 2; }
        if !stdlib::append_bytes(output, implementation) { return 2; }
        if !stdlib::append_bytes(output, b"_") { return 2; }
        if !stdlib::append_bytes(output, contract) { return 2; }
        if !stdlib::append_bytes(output, suffix) { return 2; }
        0
    });
    let source: Block = syn::parse_str(source).map_err(|error| invalid(error.to_string()))?;
    let named = source.to_token_stream().to_string();
    if named != expected.to_token_stream().to_string() {
        return Err(invalid(
            "ordinary project_helper changed its checked reserve, capacity or prefix rewrite",
        ));
    }
    Ok((named, body(append)?))
}
