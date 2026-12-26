//! Closed semantic comparison of the four archived Linux bootstrap stdio forwards.

use super::AST_ENCODING_VERSION;
use crate::{invalid, Result};
use quote::ToTokens;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "bootstrap_stdio_comparison";
const VERSION: &str = "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1";
const SNAPSHOT: &str = "eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f";
const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const ACQUIRE_SIGNATURE: &str = "44b786f36d8032fd152ca9bb85da8620c77b0d5653af0e6c9bb2765708b8d9d0";

/// Resolved archive identity and exact callable signature of a wrapper's sole provider.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    pub version_hash: String,
    pub snapshot_id: String,
    pub qualified_interface: String,
    pub interface_hash: String,
    pub required_contract_hash: String,
    pub function_signature_hash: String,
    pub implementation_hash: String,
}

/// The four supported archived forwarders, each returning its provider result unchanged.
#[derive(Clone, Copy)]
pub enum Operation {
    Stdin,
    Stdout,
    Read,
    WriteAll,
}

impl Operation {
    /// Build the exact archived requirement with its selected implementation.
    fn provider(self) -> Provider {
        let (name, interface, contract, signature, implementation) = match self {
            Self::Stdin => (
                "stdlib.io.stdin",
                "556416676efdfe3e5e51ec4f77908ca344b6551582e700f001c7fca309a71060",
                EMPTY,
                ACQUIRE_SIGNATURE,
                "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1",
            ),
            Self::Stdout => (
                "stdlib.io.stdout",
                "dfe2932b86bc1bb8def8ab67c371bbc0543e87ac3f3d04070d024ec6b89e88aa",
                EMPTY,
                ACQUIRE_SIGNATURE,
                "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb",
            ),
            Self::Read => (
                "stdlib.io.read",
                "b7086ac3119dc35bc68058bb320cb9d9039d49b3079e874286fc287b1e3bf6d2",
                "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907",
                "9e9610983589e01ffab5f14095d7a77cfc12f8c5f4c6f55c6069898ecf0d13d6",
                "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc",
            ),
            Self::WriteAll => (
                "stdlib.io.write_all",
                "22cd7dfd4d2ce3007711aa83f67f71b9dd2f3b9d9764a1042fd3e23af05c9079",
                EMPTY,
                "e0d017fe3c3759e78280b0c2dbcd34ccbc4b73ff8072975527d17da9325e1ef4",
                "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504",
            ),
        };
        Provider {
            version_hash: VERSION.into(),
            snapshot_id: SNAPSHOT.into(),
            qualified_interface: name.into(),
            interface_hash: interface.into(),
            required_contract_hash: contract.into(),
            function_signature_hash: signature.into(),
            implementation_hash: implementation.into(),
        }
    }

    /// Encode the only supported borrow roles in their argument order.
    fn body(self, provider: &Provider) -> Value {
        let arguments: &[&str] = match self {
            Self::Stdin | Self::Stdout => &[],
            Self::Read => &["exclusive_file", "exclusive_bytes"],
            Self::WriteAll => &["exclusive_file", "shared_bytes"],
        };
        json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": KIND,
                "provider": provider,
                "arguments": arguments,
            }
        })
    }

    /// Project one qualified tail call and check its resolved archive identity.
    pub fn project(self, source: &str, provider: &Provider) -> Result<Value> {
        let expected: Block = match self {
            Self::Stdin => parse_quote!({ stdlib::io::stdin() }),
            Self::Stdout => parse_quote!({ stdlib::io::stdout() }),
            Self::Read => parse_quote!({ stdlib::io::read(file, dst) }),
            Self::WriteAll => parse_quote!({ stdlib::io::write_all(file, src) }),
        };
        let actual: Block = syn::parse_str(source).map_err(|_| invalid("invalid bootstrap stdio source"))?;
        if *provider != self.provider()
            || actual.to_token_stream().to_string() != expected.to_token_stream().to_string()
        {
            return Err(invalid("changed archived bootstrap stdio wrapper or provider"));
        }
        Ok(self.body(provider))
    }
}

/// Accept only the reconstructed closed body and exact provider before hashing.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let provider: Provider = serde_json::from_value(ast["body"]["provider"].clone())?;
    let operation = match provider.qualified_interface.as_str() {
        "stdlib.io.stdin" => Operation::Stdin,
        "stdlib.io.stdout" => Operation::Stdout,
        "stdlib.io.read" => Operation::Read,
        "stdlib.io.write_all" => Operation::WriteAll,
        _ => return Err(invalid("unknown archived bootstrap stdio provider")),
    };
    let expected = operation.body(&operation.provider());
    if *ast != expected {
        return Err(invalid("noncanonical archived bootstrap stdio wrapper"));
    }
    Ok(expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archived_read_checks_borrow_order_and_the_exact_prefix_contract() -> Result<()> {
        let operation = Operation::Read;
        let source = "{ stdlib::io::read(file, dst) }";
        let provider = operation.provider();
        let canonical = operation.project(source, &provider)?;
        assert_eq!(canonical_body(&canonical)?, canonical);
        assert!(operation.project("{ stdlib::io::read(dst, file) }", &provider).is_err());
        assert!(operation.project("{ stdlib::io::read(file, dst); 0 }", &provider).is_err());

        let mut general_contract = operation.provider();
        general_contract.required_contract_hash = EMPTY.into();
        assert!(operation.project(source, &general_contract).is_err());

        for (field, changed) in [
            ("/body/arguments/1", json!("shared_bytes")),
            ("/body/provider/snapshot_id", json!(VERSION)),
            ("/body/provider/function_signature_hash", json!(ACQUIRE_SIGNATURE)),
        ] {
            let mut mutated = canonical.clone();
            *mutated.pointer_mut(field).expect("known comparison field") = changed;
            assert!(canonical_body(&mutated).is_err(), "{field}");
        }
        Ok(())
    }
}
