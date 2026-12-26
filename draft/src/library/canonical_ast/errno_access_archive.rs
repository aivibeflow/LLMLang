//! Closed comparison forms for the archived current-errno selector and accessors.

use super::{bootstrap_stdio::Provider, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "errno_access_archive_comparison";
pub const GET: &str = "4226c3a9abcc2c6ab28dbe68cc467c16b83536f05a70fa92d86c05df4ac369a8";
pub const SET: &str = "630c38509772dada714b205481185e4c2a9ac2d0b4fad13e65f0a0daf9a3862f";
pub const LOCATION: &str = "72b2f60dc04bcb32df0e9a60e56ee9de43fa5da9346ef2da9c7767f7a69c6507";
pub const TASK: &str = "f3cc4a28d37a4af343cf421eb66ff19846fcc11b032688fae443ee81e61bba0e";
pub const THREAD: &str = "b6d54c41086c956721544b77365366fe10f889058654060daee0bbf5c9e07a47";
pub const LOCATION_SIGNATURE: &str =
    "d3a93c7eaa60ab4d8a7dc267a18b262dea74e5ca70e7ad7c3fd6c7aad085b543";
pub const LOCATION_CONTRACT: &str =
    "eddd3fa4890dbc2145f1d9d3b0cecd6a032964baa0d118965145198e11ed4a35";
pub const GET_SIGNATURE: &str = "0ef748ab753e674eb09ca639f337cd33ee115ce3556c17f71ef6482cdd61c479";
pub const GET_CONTRACT: &str = "e299c22fb12394631f94858a1f95c9761eed5e2bb4c145783346a9c83ae19638";
pub const SET_SIGNATURE: &str = "192639a4362929bc3c620d717ad45d571441057fd24d62ec70d7dd43d8773469";
pub const SET_CONTRACT: &str = "af3b7977fe7046ac06c5388beb8a304c99adc9fd63708753f0d059021a25e083";
pub const LIBC_SNAPSHOT: &str = "4c0d06fdcc0202f36fe117f26aef2ebdf42a855deb9e7809123eccb73203acab";
pub const BUILTIN_SNAPSHOT: &str =
    "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f";

const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const LIBC_VERSION: &str = "7b4bc2ff5e5156f04d685c683fc05856ca7c5f20b052b1c2d8ea6a8a42db20e4";
const BUILTIN_VERSION: &str = "a9e51e5cd3c42107b5d2c9b05de1a0a58e0f40ee99600865349f9287c34917c3";

#[derive(Clone, Copy)]
pub enum Operation {
    Location,
    Get,
    Set,
}

impl Operation {
    fn requirements(self) -> Vec<Provider> {
        let entries: &[(&str, &str, &str, &str, &str, &str)] = match self {
            Self::Location => &[
                (
                    "builtin.libc_task_errno_slot",
                    TASK,
                    "e25eed11e7f525f5fb1d2d29171f1979e5559cf055d00635bb9985895129621b",
                    EMPTY,
                    BUILTIN_VERSION,
                    BUILTIN_SNAPSHOT,
                ),
                (
                    "builtin.libc_thread_errno_slot",
                    THREAD,
                    "82110dbd640182ad2e50e3aca903f033acab2328870eb410cb293a6340c0ff40",
                    EMPTY,
                    BUILTIN_VERSION,
                    BUILTIN_SNAPSHOT,
                ),
            ],
            Self::Get | Self::Set => &[(
                "libc.errno_location",
                LOCATION,
                "543b83f8bb9daf67d7c46c25a0ed05af1abf9fd45163faa151ed08432d997572",
                LOCATION_CONTRACT,
                LIBC_VERSION,
                LIBC_SNAPSHOT,
            )],
        };
        entries
            .iter()
            .map(
                |&(name, implementation, interface, contract, version, snapshot)| Provider {
                    version_hash: version.into(),
                    snapshot_id: snapshot.into(),
                    qualified_interface: name.into(),
                    interface_hash: interface.into(),
                    required_contract_hash: contract.into(),
                    function_signature_hash: LOCATION_SIGNATURE.into(),
                    implementation_hash: implementation.into(),
                },
            )
            .collect()
    }

    /// Encode the exact slot origin or the single scoped dereference/store.
    pub fn comparison_body(self, providers: &[Provider]) -> Result<Value> {
        if providers != self.requirements() {
            return Err(invalid("changed archived errno access requirements"));
        }
        let (name, operation) = match self {
            Self::Location => (
                "location",
                json!({
                    "evaluate_once_in_order": ["task_slot", "thread_slot"],
                    "if_task_slot_is_null": "thread_slot",
                    "otherwise": "task_slot",
                    "result": "mutable_i32_pointer"
                }),
            ),
            Self::Get => (
                "get",
                json!({
                    "acquire_once": "current_errno_location",
                    "load": {"through": "current_errno_location", "type": "i32"},
                    "result": "loaded_value"
                }),
            ),
            Self::Set => (
                "set",
                json!({
                    "parameter": "value_i32",
                    "acquire_once": "current_errno_location",
                    "store": {"through": "current_errno_location", "value": "unchanged_parameter"},
                    "result": "unit"
                }),
            ),
        };
        Ok(json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {"kind": KIND, "target": {"arch":"x86_64","os":"linux"},
                     "name": name, "providers": providers, "operation": operation},
        }))
    }

    /// Recognize the complete named source before building closed comparison evidence.
    pub fn project(self, source: &str, providers: &[Provider]) -> Result<Value> {
        let expected: Block = match self {
            Self::Location => parse_quote!({
                unsafe {
                    let task = builtin::libc_task_errno_slot();
                    let thread_slot = builtin::libc_thread_errno_slot();
                    if c_is_null(task) {
                        thread_slot
                    } else {
                        task
                    }
                }
            }),
            Self::Get => parse_quote!({ unsafe { *libc::errno_location() } }),
            Self::Set => parse_quote!({
                unsafe {
                    *libc::errno_location() = value;
                }
            }),
        };
        let actual: Block =
            syn::parse_str(source).map_err(|_| invalid("invalid archived errno access body"))?;
        if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(invalid("changed archived errno access body"));
        }
        self.comparison_body(providers)
    }
}

/// Decode only a complete archive comparison with its original exact providers.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let operation = match ast["body"]["name"].as_str() {
        Some("location") => Operation::Location,
        Some("get") => Operation::Get,
        Some("set") => Operation::Set,
        _ => return Err(invalid("unknown archived errno access operation")),
    };
    let expected = operation.comparison_body(&operation.requirements())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived errno access body"));
    }
    Ok(expected)
}
