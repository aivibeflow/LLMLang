//! Closed comparison of the archived domain-separated identity builder.
//! No assumption about the correctness of the separately pinned digest.
use super::{
    framing_digest_match_archive::PROVIDER as DIGEST,
    framing_structure_shape_archive::VECTORS, DirectCall, AST_ENCODING_VERSION,
    BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "framing_identity_archive_comparison";

fn comparison_body() -> Value {
    let reference = DirectCall {
        impl_hash: DIGEST.into(),
        required_contract_hash: EMPTY.into(),
    };
    let vectors = VECTORS.map(|(name, implementation, requirement)| {
        json!({"name":name,"impl_hash":implementation,"required_contract_hash":requirement})
    });
    json!({"encoding_version":AST_ENCODING_VERSION,"body":{
        "kind":KIND,
        "signature":"(domain: ByteSlice, material: ByteSlice) -> ByteVec",
        "vectors":vectors,
        "input":[{"clone":"domain"},{"append":b"\0\x32.5.8.1.1\0"},{"append":"material"}],
        "digest":{"element":"u8","extent":32,"fill":0},
        "call":{"reference":reference,"arguments":["shared_entire_input","exclusive_entire_digest"]},
        "on_false":"return_new_empty_vector",
        "on_true":{"initial":"new_empty_vector","alphabet":b"0123456789abcdef",
            "for_each_digest_byte":{"start":0,"end_exclusive":32,"step":1,
                "push_indices":[{"shift_right":4},{"bit_and":15}]},"return":"owned_output"}
    }})
}

pub fn project(source: &Block) -> Result<Value> {
    // Compare the decoded separator bytes, since the printer may emit
    // the decimal digit directly in place of its hexadecimal escape.
    let [_, syn::Stmt::Expr(syn::Expr::Call(append), Some(_)), ..] = source.stmts.as_slice() else {
        return Err(invalid("missing identity separator append"));
    };
    let Some(syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::ByteStr(separator), .. })) =
        append.args.get(1) else {
        return Err(invalid("missing identity separator bytes"));
    };
    if !separator.suffix().is_empty() || separator.value() != b"\0\x32.5.8.1.1\0" {
        return Err(invalid("changed identity separator bytes"));
    }
    let expected: Block = parse_quote!({
        let mut input = stdlib::to_vec(domain);
        stdlib::extend_from_slice(input, #separator);
        stdlib::extend_from_slice(input, material);
        let mut digest = [0_u8; 32];
        if !call(#DIGEST, #EMPTY, &input[..], &mut digest[..]) {
            return stdlib::to_vec(&b""[..]);
        }
        let hex = b"0123456789abcdef";
        let mut output = stdlib::to_vec(&b""[..]);
        let mut i: Usize = 0;
        while i < 32 {
            stdlib::push_value(output, hex[(digest[i] >> 4) as Usize]);
            stdlib::push_value(output, hex[(digest[i] & 15) as Usize]);
            i += 1;
        }
        output
    });
    if source.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived identity construction"));
    }
    Ok(comparison_body())
}

pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body();
    if *ast != expected {
        return Err(invalid("noncanonical archived identity comparison"));
    }
    Ok(expected)
}
