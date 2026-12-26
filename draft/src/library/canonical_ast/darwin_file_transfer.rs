//! Closed canonical comparison forms for the archived Darwin File transfers.

use super::{DirectCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr};

pub(crate) const KIND: &str = "darwin_file_transfer_comparison";
const FILE: &str = "41142a7528b9ef231d508978e271a0bfb8eb2f63e6e3c4ca2d84bae0099cabfb";
const ACCESS: &str = "04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b";
const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
const READ: &str = "51daa8c2aa95d672aeeb9414ffc80c1ccdcea9f181c710265066085aa7cddaad";
const WRITE: &str = "728a8e54a66bf27d7213843e36bf52c367ced39fc7c497084a14c13599630c47";
const ERRNO: &str = "528a48fd142f1c26ebf81358ad82aa3b6292b1a2189613c5a721fa0beb9c90a1";
const EMPTY_CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const READ_PREFIX: &str = "6f0c9513e66ad8a179e93c4c6360654c341f6d483db1f31dacfe615e42f115fc";

/// Select the complete archived function and its byte buffer role.
#[derive(Clone, Copy)]
pub enum Mode {
    Read,
    Write,
}

impl Mode {
    /// Project the complete named source using the exact archived requirements.
    pub fn project(self, source: &str, transfer: &DirectCall, errno: &DirectCall) -> Result<Value> {
        let (pin, contract) = match self {
            Self::Read => (READ, READ_PREFIX),
            Self::Write => (WRITE, EMPTY_CONTRACT),
        };
        if transfer.impl_hash != pin || transfer.required_contract_hash != contract
            || errno.impl_hash != ERRNO || errno.required_contract_hash != EMPTY_CONTRACT
        {
            return Err(invalid("archived Darwin File transfer requires its exact providers"));
        }
        let actual: Block = syn::parse_str(source)
            .map_err(|_| invalid("invalid archived Darwin File transfer source"))?;
        let expected = self.source_block();
        if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(invalid("archived named Darwin File transfer body differs"));
        }
        Ok(self.body())
    }

    pub(super) fn source_block(self) -> Block {
        let access = format_ident!("Constant_{ACCESS}");
        let error = format_ident!("Constant_{ERROR}");
        let outcome = format_ident!("Constant_{OUTCOME}");
        let cap: Expr = parse_quote!(if count > 2147483647 { 2147483647 } else { count });
        let (buffer, empty, forbidden, call, zero, positive): (_, Expr, _, Expr, Expr, Expr) =
            match self {
                Self::Read => (
                    format_ident!("dst"),
                    parse_quote!(Ok(#outcome::EmptyRequest)),
                    format_ident!("WriteOnly"),
                    parse_quote!(darwin_io::read(resource::get(file), &mut dst[..#cap])),
                    parse_quote!(Ok(#outcome::Eof)),
                    parse_quote!(Ok(#outcome::Bytes(result as U64))),
                ),
                Self::Write => (
                    format_ident!("src"),
                    parse_quote!(Ok(0u64)),
                    format_ident!("ReadOnly"),
                    parse_quote!(darwin_io::write(resource::get(file), &src[..#cap])),
                    parse_quote!(Err(#error::WriteZero)),
                    parse_quote!(Ok(result as U64)),
                ),
            };
        let expected: Block = parse_quote! {
            {
                let count = slice::len(#buffer);
                if count == 0 { return #empty; }
                if file.access == #access::#forbidden { return Err(#error::InvalidAccess); }
                let result = unsafe { #call } as I64;
                if result < 0i64 {
                    return Err(match unsafe { *darwin_io::errno_location() } as I64 {
                        1i64 | 13i64 | 30i64 => #error::PermissionDenied,
                        4i64 => #error::Interrupted,
                        28i64 | 69i64 => #error::StorageFull,
                        45i64 | 78i64 | 102i64 => #error::Unsupported,
                        _ => #error::Other,
                    });
                }
                if result == 0i64 { return #zero; }
                #positive
            }
        };
        expected
    }

    /// Encode the exact nominal parameters, ordered guards, prefix and result branches.
    fn body(self) -> Value {
        let (name, pin, contract, borrow, forbidden, empty, zero, positive) = match self {
            Self::Read => ("read", READ, READ_PREFIX, "exclusive", "WriteOnly", "EmptyRequest", "Eof", "Bytes"),
            Self::Write => ("write", WRITE, EMPTY_CONTRACT, "shared", "ReadOnly", "OkZero", "WriteZero", "OkBytes"),
        };
        let mut canonical = json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": KIND,
                "operation": name,
                "file": {"struct_impl_hash": FILE},
                "access": {"constant_hash": ACCESS},
                "error": {"constant_hash": ERROR},
                "transfer": {"kind": "direct_call", "reference": {
                    "impl_hash": pin, "required_contract_hash": contract
                }},
                "operands": [
                    {"descriptor_parameter": 0, "receiver": "exclusive", "type": "i32"},
                    {"buffer_parameter": 1, "borrow": borrow, "prefix": {"maximum": 2147483647, "length": "slice_len"}}
                ],
                "guards": [{"empty_request": empty}, {"invalid_access": forbidden}],
                "results": [
                    {"negative": {"errno_location": {"kind": "direct_call", "reference": {
                        "impl_hash": ERRNO, "required_contract_hash": EMPTY_CONTRACT
                    }}, "read_type": "i32", "converted_type": "i64"}},
                    {"zero": zero},
                    {"positive": positive, "representation": "u64"}
                ],
                "errno": [
                    {"values": [1, 13, 30], "variant": "PermissionDenied"},
                    {"values": [4], "variant": "Interrupted"},
                    {"values": [28, 69], "variant": "StorageFull"},
                    {"values": [45, 78, 102], "variant": "Unsupported"}
                ],
                "otherwise": "Other"
            }
        });
        if matches!(self, Self::Read) {
            canonical["body"]["outcome"] = json!({"constant_hash": OUTCOME});
        }
        canonical
    }
}

/// Reject malformed pins, prefix geometry, guard order and result handling before hashing.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let mode = match ast["body"]["operation"].as_str() {
        Some("read") => Mode::Read,
        Some("write") => Mode::Write,
        _ => return Err(invalid("unknown archived Darwin File transfer")),
    };
    let expected = mode.body();
    if *ast != expected {
        return Err(invalid("noncanonical archived Darwin File transfer body"));
    }
    Ok(expected)
}
