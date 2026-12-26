//! Closed comparison of the archived consuming AArch64 macOS File close.

use super::{file_close, file_release::ARCHIVED_DARWIN_RECORD, DirectCall, AST_ENCODING_VERSION};
use crate::{invalid, FunctionSignature, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "darwin_file_close_comparison";
const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const CLOSE: &str = "d6c5773a7cca17eb39305f3f0b1d499536cd74d728726c27e701a0492c09fcb4";
const CLOSE_CONTRACT: &str = "a1f5ae672fc23062b8f4fa05074d8b2d983160fca0c8214647e5e33433ef1842";
const ERRNO: &str = "528a48fd142f1c26ebf81358ad82aa3b6292b1a2189613c5a721fa0beb9c90a1";
const ERRNO_CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

/// Encode the exact provider identities, owned release and the failure-only errno mapping.
pub fn comparison_body(close: &DirectCall, errno: &DirectCall) -> Result<Value> {
    if close.impl_hash != CLOSE
        || close.required_contract_hash != CLOSE_CONTRACT
        || errno.impl_hash != ERRNO
        || errno.required_contract_hash != ERRNO_CONTRACT
    {
        return Err(invalid(
            "archived Darwin File close requires both exact System calls",
        ));
    }
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "receiver": {"parameter": 0, "mode": "owned", "record_impl_hash": ARCHIVED_DARWIN_RECORD},
            "error": {"constant_hash": ERROR},
            "close": {"kind": "direct_call", "reference": close},
            "field": "fd",
            "release": "vacate_before_close",
            "result": {
                "negative": {
                    "kind": "map_errno",
                    "errno_location": {"kind": "direct_call", "reference": errno},
                    "read_type": "i32",
                    "converted_type": "i64"
                },
                "nonnegative": "unit"
            },
            "errno": [
                {"values": [1, 13, 30], "variant": "PermissionDenied"},
                {"values": [4], "variant": "Interrupted"},
                {"values": [28, 69], "variant": "StorageFull"},
                {"values": [45, 78, 102], "variant": "Unsupported"}
            ],
            "otherwise": "Other",
        }
    }))
}

/// Recognize the whole original close body and its exact owned File signature.
pub fn project(
    source: &str,
    signature: &FunctionSignature,
    close: &DirectCall,
    errno: &DirectCall,
) -> Result<Value> {
    let expected = source_block();
    let parsed: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived Darwin File close source"))?;
    if file_close::prototype(&signature.typed) != Some((ARCHIVED_DARWIN_RECORD, ERROR))
        || parsed.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(invalid(
            "changed archived Darwin File close signature or source",
        ));
    }
    comparison_body(close, errno)
}

pub(super) fn source_block() -> Block {
    let error = format_ident!("Constant_{ERROR}");
    let expected: Block = parse_quote!({
        let mut file = file;
        let status = resource::release(&mut file, |fd| unsafe { darwin_io::close(fd) });
        if status < 0i64 {
            return Err(match unsafe { *darwin_io::errno_location() } as I64 {
                1i64 | 13i64 | 30i64 => #error::PermissionDenied,
                4i64 => #error::Interrupted,
                28i64 | 69i64 => #error::StorageFull,
                45i64 | 78i64 | 102i64 => #error::Unsupported,
                _ => #error::Other,
            });
        }
        Ok(())
    });
    expected
}

/// Reject any change to the closed comparison encoding.
pub(crate) fn canonical_body(ast: &Value) -> Result<Value> {
    let body = &ast["body"];
    let close = serde_json::from_value(body["close"]["reference"].clone())?;
    let errno =
        serde_json::from_value(body["result"]["negative"]["errno_location"]["reference"].clone())?;
    let canonical = comparison_body(&close, &errno)?;
    if canonical != *ast {
        return Err(invalid(
            "noncanonical archived Darwin File close comparison",
        ));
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

    /// Keep the archived projection outside storage and both graph admission paths.
    #[test]
    fn archived_darwin_file_close_is_comparison_only() -> Result<()> {
        let close = DirectCall {
            impl_hash: CLOSE.into(),
            required_contract_hash: CLOSE_CONTRACT.into(),
        };
        let errno = DirectCall {
            impl_hash: ERRNO.into(),
            required_contract_hash: ERRNO_CONTRACT.into(),
        };
        let body = comparison_body(&close, &errno)?;
        assert_eq!(decode_body(&encode_body(&body)?)?, body);
        assert!(comparison_body(&errno, &close).is_err());
        assert!(file_close::close_requirement(&body)?.is_none());

        let mut wrong_errno = body.clone();
        wrong_errno["body"]["errno"][2]["values"][1] = json!(122);
        assert!(encode_body(&wrong_errno).is_err());
        let mut wrong_order = body.clone();
        wrong_order["body"]["release"] = json!("close_before_vacate");
        assert!(encode_body(&wrong_order).is_err());

        let manifest = super::super::file_acquisition::manifest();
        let prototype = format!(
            r#"safe (file: {{"struct_impl_hash":"{ARCHIVED_DARWIN_RECORD}"}}) -> {{"result":["Unit",{{"constant_hash":"{ERROR}"}}]}}"#
        );
        let signature = crate::parse_function_signature(&manifest, &prototype)?;
        for (arch, os) in [("aarch64", "macos"), ("x86_64", "linux")] {
            let mut package = Package::empty(manifest.clone()).as_unified_profile()?;
            let pin = package.stage_function_signature(&signature.typed)?;
            let function = SemanticFunction::new(&pin, body.clone(), &"bb".repeat(32), arch, os)?;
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
                Graph::from_named_package(&package, Some("stdlib")).map(|_| ()),
                Graph::from_linked_package(&package, Some("stdlib")).map(|_| ()),
            ] {
                assert!(
                    result.is_err_and(|error| error.to_string().contains("only for comparison"))
                );
            }
        }
        Ok(())
    }
}
