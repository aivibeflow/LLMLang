//! Closed comparison of two archived C veneers over the hosted thread runtime.

use super::{DirectCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "libc_pthread_archive_comparison";
pub const CREATE: &str = "0e4465aa9c88c0df0aac01a37f27e54df337e57c669ae100094e739741eec0e3";
pub const JOIN: &str = "862ccea35b54313f72b19271eb49d289e56cc65e91284cc6f8d0d609d8cf2f2e";
pub const CREATE_SIGNATURE: &str =
    "7e53366a62da9e9b04dd48552b222e5ca10f62e8711c05da71df569b9e204ad2";
pub const JOIN_SIGNATURE: &str = "f3e6eb68494a61d4f5843ef55c385a87cbc92ad9896fda2da0f34522c7729bdb";
pub const CREATE_INPUT: (&str, &str) = (
    "29b71b77b0ede32e25c033e311c3646ace3a67f19ccee3e2870770abe413d3a9",
    "dd68274c677e97feefb24002279d701fffdfd5bbd332e4ba5076973980cc3017",
);
pub const JOIN_ERROR: (&str, &str) = (
    "9f7ae7b0059efb7020e8a4c38267d8afa8fed9d5b2cc53ebb2901c842f3d0fbf",
    "1970e582b51666af6e4e523a12c677a6fe67443d9b8bed875fa80bcca2655fd8",
);
pub const WRITE_OUTPUT: (&str, &str) = (
    "eb500bc722d251c6256e79ef6f4cd5abb326ffa4ff11c269399b2af21d722d4f",
    "49c248a72ff77b4ba03f3145f657e98c7b3c4768e1be590860212c031848725b",
);
pub const PTHREAD_RUNTIME: &str =
    "e0caf0c5c288419e589a2b9f6af1b04fa5b1f3dc2cae8ec4fad776b2edc79d98";
pub const HOST_THREAD_RUNTIME: &str =
    "4977d856800ce755423d90e2c40ca138ca2f5a3fdedcbe5c0558fcab557ae976";

#[derive(Clone, Copy)]
pub enum Operation {
    Create,
    Join,
}

impl Operation {
    /// The graph deduplicates calls, but the body retains the two join failure sites.
    pub fn dependencies(self) -> [DirectCall; 2] {
        let first = match self {
            Self::Create => CREATE_INPUT,
            Self::Join => JOIN_ERROR,
        };
        [first, WRITE_OUTPUT].map(|(implementation, contract)| DirectCall {
            impl_hash: implementation.into(),
            required_contract_hash: contract.into(),
        })
    }

    pub fn comparison_body(self, direct: &[DirectCall]) -> Result<Value> {
        if direct != self.dependencies() {
            return Err(invalid("changed archived pthread direct requirements"));
        }
        let (name, symbol, operation, premise) = match self {
            Self::Create => (
                "create",
                "llmlang_c_pthread_create",
                json!({
                    "validate": ["nonnull_handle", "entry_present", "nonnull_attributes"],
                    "invalid_status": "return_validation_status",
                    "missing_entry_status": 22,
                    "start_unregistered": ["callback", "context"],
                    "start_failure": {"os_status": "unchanged", "unavailable": 11},
                    "register_started": "started_thread",
                    "store_handle": {"if": "write_output(0,true)", "value": "registered_identifier"},
                    "success": 0
                }),
                json!([
                    "callback_and_context_valid_on_worker_through_callback_return",
                    "handle_writable_when_present",
                    "callback_result_valid_for_receiving_context"
                ]),
            ),
            Self::Join => (
                "join",
                "llmlang_c_pthread_join",
                json!({
                    "claim_registered": "handle",
                    "claim_failure": {"missing": "join_error(false)", "self_join": "join_error(true)"},
                    "wait_claimed": "claimed_thread",
                    "wait_failure_status": 22,
                    "store_result": {"if": "write_output(0,nonnull_result)", "value": "callback_pointer"},
                    "success": 0
                }),
                json!([
                    "caller_holds_join_authority",
                    "result_storage_writable_when_present"
                ]),
            ),
        };
        Ok(json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {"kind": KIND, "name": name, "target": "linux-x86_64", "c_symbol": symbol,
                     "direct": direct, "operation": operation, "unsafe_caller_premise": premise,
                     "runtime": {"pthread_source_sha256": PTHREAD_RUNTIME,
                                 "host_thread_source_sha256": HOST_THREAD_RUNTIME}},
        }))
    }

    /// Compare complete source including guards, pointer writes, result channels and direct pins.
    pub fn project(self, source: &str, direct: &[DirectCall]) -> Result<Value> {
        let (helper, helper_contract) = match self {
            Self::Create => CREATE_INPUT,
            Self::Join => JOIN_ERROR,
        };
        let (output, output_contract) = WRITE_OUTPUT;
        let expected: Block = match self {
            Self::Create => parse_quote!({
                let entry_present = match entry { Some(_) => true, None => false };
                let input_status = call(#helper, #helper_contract, !c_is_null(handle), entry_present, !c_is_null(attributes));
                if input_status != 0i32 { return input_status; }
                let callback = match entry { Some(value) => value, None => return 22i32 };
                let started = match unsafe { thread::start_unregistered(callback, context) } {
                    Ok(value) => value,
                    Err(Some(os_status)) => return os_status,
                    Err(None) => return 11i32,
                };
                let identifier = thread::register_started(started);
                if call(#output, #output_contract, 0i32, true) { unsafe { *handle = identifier; } }
                0i32
            }),
            Self::Join => parse_quote!({
                let claim = match unsafe { thread::claim_registered(handle) } {
                    Ok(value) => value,
                    Err(JoinClaimError::Missing) => return call(#helper, #helper_contract, false),
                    Err(JoinClaimError::SelfJoin) => return call(#helper, #helper_contract, true),
                };
                let pointer = match thread::wait_claimed(claim) {
                    Ok(value) => value,
                    Err(_) => return 22i32,
                };
                if call(#output, #output_contract, 0i32, !c_is_null(result)) { unsafe { *result = pointer; } }
                0i32
            }),
        };
        let actual: Block =
            syn::parse_str(source).map_err(|_| invalid("invalid archived pthread body"))?;
        if expected.to_token_stream().to_string() != actual.to_token_stream().to_string() {
            return Err(invalid("changed archived pthread source"));
        }
        self.comparison_body(direct)
    }
}

pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let operation = match ast["body"]["name"].as_str() {
        Some("create") => Operation::Create,
        Some("join") => Operation::Join,
        _ => return Err(invalid("unknown archived pthread operation")),
    };
    let expected = operation.comparison_body(&operation.dependencies())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived pthread comparison"));
    }
    Ok(expected)
}
