//! Exact comparison of the archived framing stdout adapter.

use super::{bootstrap_stdio::Provider, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "framing_stdout_comparison";
pub const STDOUT: &str = "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb";
pub const WRITE_ALL: &str = "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504";
pub const CLEANUP: &str = "c5a8150dd3cedc57b118bd05ccf800ddfbe32a73f5aff0b76f18ae68eb35d7ac";
pub const FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";

const STDLIB_VERSION: &str = "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1";
const STDLIB_SNAPSHOT: &str = "eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f";
const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

fn expected_providers() -> [Provider; 2] {
    [
        (
            "stdlib.io.stdout",
            "dfe2932b86bc1bb8def8ab67c371bbc0543e87ac3f3d04070d024ec6b89e88aa",
            "44b786f36d8032fd152ca9bb85da8620c77b0d5653af0e6c9bb2765708b8d9d0",
            STDOUT,
        ),
        (
            "stdlib.io.write_all",
            "22cd7dfd4d2ce3007711aa83f67f71b9dd2f3b9d9764a1042fd3e23af05c9079",
            "e0d017fe3c3759e78280b0c2dbcd34ccbc4b73ff8072975527d17da9325e1ef4",
            WRITE_ALL,
        ),
    ]
    .map(|(name, interface, signature, implementation)| Provider {
        version_hash: STDLIB_VERSION.into(),
        snapshot_id: STDLIB_SNAPSHOT.into(),
        qualified_interface: name.into(),
        interface_hash: interface.into(),
        required_contract_hash: EMPTY.into(),
        function_signature_hash: signature.into(),
        implementation_hash: implementation.into(),
    })
}

/// Bind the exact resolved edges and ownership operation to the comparison.
pub fn comparison_body(providers: &[Provider; 2]) -> Result<Value> {
    if *providers != expected_providers() {
        return Err(invalid("changed archived framing stdout providers"));
    }
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "target": {"arch":"x86_64","os":"linux"},
            "parameter": "shared_bytes",
            "return_type": "i32",
            "acquisition": {"provider": providers[0], "success": "bind_owned_file", "error_return": 2},
            "write": {
                "provider": providers[1], "arguments": ["exclusive_file_reborrow", "original_shared_bytes"],
                "success_return": 0, "error_return": 2,
            },
            "cleanup": {"record": FILE, "implementation": CLEANUP, "scope": "after_successful_acquisition"}
        }
    }))
}

/// Recognize the entire named body before encoding the fixed operations.
pub fn project(source: &str, providers: &[Provider; 2]) -> Result<Value> {
    let expected: Block = parse_quote!({
        let mut stdout = match stdlib::io::stdout() {
            Ok(file) => file,
            Err(_) => return 2,
        };
        match stdlib::io::write_all(&mut stdout, bytes) {
            Ok(()) => 0,
            Err(_) => 2,
        }
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived framing stdout source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived framing stdout body"));
    }
    comparison_body(providers)
}

/// Decode only the complete archive comparison encoding.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body(&expected_providers())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived framing stdout body"));
    }
    Ok(expected)
}
