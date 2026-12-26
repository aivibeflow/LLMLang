//! Closed comparison for the archived framing file-reader state machine.

use super::{bootstrap_stdio::Provider, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "framing_read_file_comparison";
pub const OPEN: &str = "3ee9d60d9bc755e416bb90c2cb7aa370f359e599c55cef3a140342782e929449";
pub const READ: &str = "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc";
pub const OPTIONS: &str = "febd06e3ed1a6f90e91dd2c36e5cb035894a6dcd87f4d1c3e514c607379267d1";
pub const ACCESS: &str = "04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b";
pub const CREATION: &str = "62b29fe74322e8e1c75efe95e0a318ce30f47e23fdf1b5c3fd91433506903f5b";
pub const OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
pub const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";

const VERSION: &str = "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1";
const SNAPSHOT: &str = "eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f";
const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const PREFIX: &str = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";

fn expected_providers() -> [Provider; 2] {
    [
        (
            "stdlib.io.open",
            OPEN,
            EMPTY,
            "e0b28c27ee4a9b592ac58a4a1d52532c774ee90708d9442bc8f7b67b5e8c08f6",
            "926b7994edaffde61e1241142b389fc7f5a394bad4c6a275fe8c42dea0d83807",
        ),
        (
            "stdlib.io.read",
            READ,
            PREFIX,
            "b7086ac3119dc35bc68058bb320cb9d9039d49b3079e874286fc287b1e3bf6d2",
            "9e9610983589e01ffab5f14095d7a77cfc12f8c5f4c6f55c6069898ecf0d13d6",
        ),
    ]
    .map(
        |(name, implementation, contract, interface, signature)| Provider {
            version_hash: VERSION.into(),
            snapshot_id: SNAPSHOT.into(),
            qualified_interface: name.into(),
            interface_hash: interface.into(),
            required_contract_hash: contract.into(),
            function_signature_hash: signature.into(),
            implementation_hash: implementation.into(),
        },
    )
}

/// Encode the ordered call and return rules for the recognized archive body.
pub fn comparison_body(providers: &[Provider; 2]) -> Result<Value> {
    if *providers != expected_providers() {
        return Err(invalid("changed archived framing file reader providers"));
    }
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "target": {"arch":"x86_64","os":"linux"},
            "parameters": ["shared_path", "exclusive_output_bytes"],
            "result": "native_usize",
            "open": {"provider": providers[0], "arguments": ["path", "options"],
                     "options": {"record": OPTIONS, "access": [ACCESS, "ReadOnly"],
                                 "creation": [CREATION, "OpenExisting"], "truncate": false, "append": false},
                     "success": "bind_owned_file", "error_return": 0},
            "loop": {
                "length_start": 0, "provider": providers[1], "arguments": ["exclusive_file_reborrow", "exclusive_suffix_at_length"],
                "outcome_type": OUTCOME, "error_type": ERROR,
                "bytes": {"advance_by": "count_as_usize", "when_equal_to_destination_length_return": 1},
                "eof": {"return_length_plus": 2},
                "interrupted": "continue",
                "otherwise_return": 0
            },
            "cleanup": {"record": super::framing_stdout::FILE, "implementation": super::framing_stdout::CLEANUP,
                        "scope": "after_successful_acquisition"}
        }
    }))
}

/// Recognize the full historical body, including the error arms and mutable suffix.
pub fn project(source: &str, providers: &[Provider; 2]) -> Result<Value> {
    let options = format_ident!("Record_{OPTIONS}");
    let access = format_ident!("Constant_{ACCESS}");
    let creation = format_ident!("Constant_{CREATION}");
    let outcome = format_ident!("Constant_{OUTCOME}");
    let error = format_ident!("Constant_{ERROR}");
    let expected: Block = parse_quote!({
        let options = #options {
            access: #access::ReadOnly,
            creation: #creation::OpenExisting,
            truncate: false,
            append: false,
        };
        let mut file = match stdlib::io::open(path, options) {
            Ok(file) => file,
            Err(_) => return 0,
        };
        let mut length: Usize = 0;
        loop {
            match stdlib::io::read(&mut file, &mut bytes[length..]) {
                Ok(#outcome::Bytes(count)) => {
                    length += count as Usize;
                    if length == slice::len(bytes) {
                        return 1;
                    }
                }
                Ok(#outcome::Eof) => return length + 2,
                Err(#error::Interrupted) => continue,
                _ => return 0,
            }
        }
    });
    let actual: Block = syn::parse_str(source)
        .map_err(|_| invalid("invalid archived framing file reader source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived framing file reader body"));
    }
    comparison_body(providers)
}

/// Reject any changed archive comparison shape or provider identity.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body(&expected_providers())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived framing file reader body"));
    }
    Ok(expected)
}
