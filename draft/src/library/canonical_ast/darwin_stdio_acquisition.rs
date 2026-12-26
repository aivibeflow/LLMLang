//! Closed comparison forms for the archived Darwin standard streams.

use super::{DirectCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "darwin_stdio_acquisition_comparison";
const FILE: &str = "41142a7528b9ef231d508978e271a0bfb8eb2f63e6e3c4ca2d84bae0099cabfb";
const ACCESS: &str = "04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b";
const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const DISPOSE: &str = "55445ce133c451692b8e997a79b497b2353478414c7d87454aca3772a3c1a67a";
const DUPLICATE: &str = "5ec4fa30be5fa99ab4c89538ba2f036118a7c20ddb99aff188f9a809ccfc5384";
const DUPLICATE_CONTRACT: &str = "86ddd46ccdfb9b115299400d1c536dd43c4828011c4ea8d14f87880aeb9eb7ac";
const FLAGS: &str = "3d6bfe66bac5b1a5aa7df0c8c9043110f767740d9ca1d9ee7f821fc46562ca78";
const FLAGS_CONTRACT: &str = "0f16a63fbd5b9bc2179579af2ecedf2e785e734cb9a62fbc27080bb70c14a101";
const ERRNO: &str = "528a48fd142f1c26ebf81358ad82aa3b6292b1a2189613c5a721fa0beb9c90a1";
const EMPTY_CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

/// Select the exact archived descriptor and allowed access for one standard stream.
#[derive(Clone, Copy)]
pub enum Stream {
    Stdin,
    Stdout,
    Stderr,
}

impl Stream {
    fn settings(self) -> (i32, &'static str, i32) {
        match self {
            Self::Stdin => (0, "ReadOnly", 0),
            Self::Stdout => (1, "WriteOnly", 1),
            Self::Stderr => (2, "WriteOnly", 1),
        }
    }

    /// Recognize the complete archived named body with the exact duplicate, flags and errno requirements.
    pub fn project(self, source: &str, calls: &[DirectCall; 3]) -> Result<Value> {
        if calls
            .iter()
            .zip([
                (DUPLICATE, DUPLICATE_CONTRACT),
                (FLAGS, FLAGS_CONTRACT),
                (ERRNO, EMPTY_CONTRACT),
            ])
            .any(|(call, (implementation, contract))| {
                call.impl_hash != implementation || call.required_contract_hash != contract
            })
        {
            return Err(invalid(
                "archived Darwin stdio acquisition requires its exact providers",
            ));
        }
        let actual: Block = syn::parse_str(source)
            .map_err(|_| invalid("invalid archived Darwin stdio acquisition source"))?;
        let expected = self.source_block(FILE);
        if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(invalid(
                "archived named Darwin stdio acquisition body differs",
            ));
        }
        Ok(self.body())
    }

    pub(super) fn source_block(self, record: &str) -> Block {
        let (descriptor, access, mode) = self.settings();
        let access_variant = format_ident!("{access}");
        let owner = format_ident!("Record_{record}");
        let access = format_ident!("Constant_{ACCESS}");
        let error = format_ident!("Constant_{ERROR}");
        let arms = quote! {
            9i64 => #error::InvalidAccess,
            1i64 | 13i64 | 30i64 => #error::PermissionDenied,
            4i64 => #error::Interrupted,
            28i64 | 69i64 => #error::StorageFull,
            45i64 | 78i64 | 102i64 => #error::Unsupported,
            _ => #error::Other,
        };
        let expected: Block = parse_quote! {
            {
                let stream = match resource::acquire(
                    #owner { access: #access::#access_variant },
                    unsafe { darwin_io::duplicate(#descriptor, 67i32, 3i32) },
                ) {
                    Ok(stream) => stream,
                    Err(_) => return Err(match unsafe { *darwin_io::errno_location() } as I64 { #arms }),
                };
                let flags = unsafe { darwin_io::get_flags(resource::get(&stream), 3i32) };
                if flags < 0i32 {
                    return Err(match unsafe { *darwin_io::errno_location() } as I64 { #arms });
                }
                let mode = flags & 3i32;
                if mode != #mode && mode != 2i32 { return Err(#error::InvalidAccess); }
                Ok(stream)
            }
        };
        expected
    }

    /// Encode the exact nominal owner, operation operands and ownership exits.
    fn body(self) -> Value {
        let (descriptor, access, mode) = self.settings();
        json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": KIND,
                "file": {"struct_impl_hash": FILE},
                "access": {"constant_hash": ACCESS, "variant": access},
                "error": {"constant_hash": ERROR},
                "dispose_impl_hash": DISPOSE,
                "duplicate": {
                    "reference": {"impl_hash": DUPLICATE, "required_contract_hash": DUPLICATE_CONTRACT},
                    "descriptor": descriptor, "command": 67, "minimum": 3,
                    "abi_variadic_after": 2, "effect": "acquire_descriptor"
                },
                "flags": {
                    "reference": {"impl_hash": FLAGS, "required_contract_hash": FLAGS_CONTRACT},
                    "descriptor": "shared_duplicate", "command": 3, "abi_variadic_after": 2
                },
                "errno_location": {"reference": {"impl_hash": ERRNO, "required_contract_hash": EMPTY_CONTRACT},
                                   "read_type": "i32", "converted_type": "i64"},
                "access_mask": 3,
                "allowed_modes": [mode, 2],
                "exits": ["duplicate_errno", "flags_errno_then_drop", "access_rejection_then_drop", "return_owner"],
                "errno": [
                    {"values": [9], "variant": "InvalidAccess"},
                    {"values": [1, 13, 30], "variant": "PermissionDenied"},
                    {"values": [4], "variant": "Interrupted"},
                    {"values": [28, 69], "variant": "StorageFull"},
                    {"values": [45, 78, 102], "variant": "Unsupported"}
                ],
                "otherwise": "Other"
            }
        })
    }
}

/// Reject swapped streams, providers, variadic boundaries and ownership exits before hashing.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let stream = match ast["body"]["duplicate"]["descriptor"].as_i64() {
        Some(0) => Stream::Stdin,
        Some(1) => Stream::Stdout,
        Some(2) => Stream::Stderr,
        _ => return Err(invalid("unknown archived Darwin standard descriptor")),
    };
    let expected = stream.body();
    if *ast != expected {
        return Err(invalid(
            "noncanonical archived Darwin stdio acquisition body",
        ));
    }
    Ok(expected)
}
