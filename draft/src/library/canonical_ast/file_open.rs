//! Closed comparison for the archived Linux File open body and its four calls.

use super::{DirectCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "file_open_comparison";
const OPTIONS: &str = "febd06e3ed1a6f90e91dd2c36e5cb035894a6dcd87f4d1c3e514c607379267d1";
const FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const ACCESS: &str = "04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b";
const CREATION: &str = "62b29fe74322e8e1c75efe95e0a318ce30f47e23fdf1b5c3fd91433506903f5b";
const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const AT_FDCWD: &str = "a2f8427f76986ec5a67fcf41cb0a3eaf0790d4cad5871ce8b2c8c1bd6c28f01d";
const MODE: &str = "c972c63d3449307ea6ff84f0236ede299037a7bcecb34769ea581c1518c20e6a";
const CLOEXEC: &str = "f1d4d233ce74192f075dcc2fdc04efa025a9a4fa4d12b8903221cc8b26f51819";
const NONBLOCK: &str = "4708f06e9afdf0e5cc9a3e1e9c093855dd1bf39b9feb200213178bb73313e522";
const NOCTTY: &str = "c3e1c8f4e49e408d29f5f58f2a5882581a17b8bac2c1ee7787f5653990b3bc07";
const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const PATH_CONTRACT: &str = "39cf0682270133c09d7e3c11c2317291fe299581c404d75b242bf4fb2bd560f6";
const PROVIDERS: [(&str, &str); 4] = [
    ("b4199476d83affc7e4b6f99a177496bdb6113947095c888f1331a40bfc42bcba", PATH_CONTRACT),
    ("e72cff0645c9ff149adeb33ddc72038e3613632c52596644c76bbfc0096f4d41", EMPTY),
    ("69fbc5a1878bb32d9bd16aab579c45d7c5df6ab95a84b9100ac3cdc43f2d912e", EMPTY),
    ("507db3c4e002153baf031401628a6fa66a0e0d43c55492db6bdc7b15111ba93f", EMPTY),
];

/// Check all archived provider identities and encode their ordered caller operations.
pub fn comparison_body(calls: &[DirectCall; 4]) -> Result<Value> {
    if calls.iter().zip(PROVIDERS).any(|(call, (implementation, contract))| {
        call.impl_hash != implementation || call.required_contract_hash != contract
    }) {
        return Err(invalid("archived File open requires its exact path and syscall calls"));
    }
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "types": {
                "file": FILE, "open_options": OPTIONS, "access": ACCESS,
                "creation": CREATION, "error": ERROR
            },
            "calls": calls,
            "preflight": {
                "reject": "readonly_with_nonexisting_creation_mode_truncate_or_append",
                "path": "cstring_from_bytes_once",
                "error": "InvalidInput"
            },
            "flags": {
                "fixed": [CLOEXEC, NONBLOCK, NOCTTY],
                "access": [["ReadOnly", 0], ["WriteOnly", 1], ["ReadWrite", 2]],
                "creation": [["OpenExisting", 0], ["OpenOrCreate", 64], ["CreateNew", 192]],
                "truncate": 512, "append": 1024, "combine": "bitwise_or"
            },
            "open": {
                "arguments": [AT_FDCWD, "borrowed_c_string", "flags", MODE],
                "acquire": {"resource": "file", "access": "options_access"},
                "specific_errors": [
                    {"status": -2, "error": "NotFound"},
                    {"status": -17, "when": "CreateNew", "error": "AlreadyExists"},
                    {"status": -21, "error": "NotRegularFile"},
                    {"status": -36, "error": "InvalidInput"},
                    {"status": -6, "branch": "stat_path"}
                ]
            },
            "metadata": {
                "allocation": {"element": "u64", "count": 18, "initial": 0, "borrow": "exclusive"},
                "mode": {"index": 3, "mask": 0o170000u64, "regular": 0o100000u64},
                "stat": {
                    "arguments": ["borrowed_c_string", "metadata"],
                    "status": "zero", "nonregular": "NotRegularFile", "otherwise": "Other"
                },
                "fstat": {
                    "arguments": ["borrowed_file_descriptor_u32", "metadata"],
                    "negative": "map_errno", "nonregular": "NotRegularFile",
                    "error_exit": "dispose_file", "success": "return_owned_file"
                }
            },
            "errno": [
                {"values": [-1, -13, -30], "error": "PermissionDenied"},
                {"values": [-4], "error": "Interrupted"},
                {"values": [-28, -122], "error": "StorageFull"},
                {"values": [-38, -95], "error": "Unsupported"}
            ],
            "otherwise": "Other"
        }
    }))
}

/// Recognize the entire named archive body before attaching resolved call identities.
pub fn project(source: &str, calls: &[DirectCall; 4]) -> Result<Value> {
    let file = format_ident!("Record_{FILE}");
    let access = format_ident!("Constant_{ACCESS}");
    let creation = format_ident!("Constant_{CREATION}");
    let error = format_ident!("Constant_{ERROR}");
    let dirfd = format_ident!("Constant_{AT_FDCWD}");
    let mode = format_ident!("Constant_{MODE}");
    let cloexec = format_ident!("Constant_{CLOEXEC}");
    let nonblock = format_ident!("Constant_{NONBLOCK}");
    let noctty = format_ident!("Constant_{NOCTTY}");
    let expected: Block = parse_quote!({
        if options.access == #access::ReadOnly
            && (options.creation != #creation::OpenExisting || options.truncate || options.append)
        {
            return Err(#error::InvalidInput);
        }
        let native_path = match stdlib::cstring_from_bytes(path) {
            Ok(path) => path,
            Err(_) => return Err(#error::InvalidInput),
        };
        let access_mode = match options.access {
            #access::ReadOnly => 0i32,
            #access::WriteOnly => 1i32,
            #access::ReadWrite => 2i32,
        };
        let creation = match options.creation {
            #creation::OpenExisting => 0i32,
            #creation::OpenOrCreate => 64i32,
            #creation::CreateNew => 192i32,
        };
        let truncate = if options.truncate { 512i32 } else { 0i32 };
        let append = if options.append { 1024i32 } else { 0i32 };
        let flags = #cloexec | #nonblock | #noctty | access_mode | creation | truncate | append;
        let file = match resource::acquire(
            #file { access: options.access },
            unsafe { syscalls::openat(#dirfd, native_path, flags, #mode) },
        ) {
            Ok(file) => file,
            Err(opened) => return Err(match opened {
                -2i64 => #error::NotFound,
                -17i64 if options.creation == #creation::CreateNew => #error::AlreadyExists,
                -21i64 => #error::NotRegularFile,
                -36i64 => #error::InvalidInput,
                -6i64 => {
                    let mut metadata = [0u64; 18];
                    let status = unsafe { syscalls::stat(native_path, &mut metadata) };
                    if status == 0 && metadata[3] & 0o170000u64 != 0o100000u64 {
                        #error::NotRegularFile
                    } else {
                        #error::Other
                    }
                },
                -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                -4i64 => #error::Interrupted,
                -28i64 | -122i64 => #error::StorageFull,
                -38i64 | -95i64 => #error::Unsupported,
                _ => #error::Other,
            }),
        };
        let mut metadata = [0u64; 18];
        let status = unsafe { syscalls::fstat(resource::get(&file) as U32, &mut metadata) } as I64;
        if status < 0i64 {
            return Err(match status {
                -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                -4i64 => #error::Interrupted,
                -28i64 | -122i64 => #error::StorageFull,
                -38i64 | -95i64 => #error::Unsupported,
                _ => #error::Other,
            });
        }
        if metadata[3] & 0o170000u64 != 0o100000u64 {
            return Err(#error::NotRegularFile);
        }
        Ok(file)
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived File open source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("archived named File open body differs"));
    }
    comparison_body(calls)
}

/// Reconstruct the canonical body and reject changed control flow or provider provenance.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let calls: [DirectCall; 4] = serde_json::from_value(ast["body"]["calls"].clone())?;
    let expected = comparison_body(&calls)?;
    if expected != *ast {
        return Err(invalid("noncanonical archived File open comparison"));
    }
    Ok(expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archived_open_rejects_changed_call_order_flags_and_owner_outcome() -> Result<()> {
        let rows: Vec<Value> =
            serde_json::from_str(include_str!("../../../packages/stdlib/functions.json"))?;
        let archived = rows.iter().find(|row| {
            row["implHash"] == "3ee9d60d9bc755e416bb90c2cb7aa370f359e599c55cef3a140342782e929449"
        }).expect("immutable Linux open row");
        let source = archived["canonicalBody"].as_str().expect("archived open block");
        let calls = PROVIDERS.map(|(implementation, contract)| DirectCall {
            impl_hash: implementation.into(),
            required_contract_hash: contract.into(),
        });
        let body = project(source, &calls)?;
        assert_eq!(canonical_body(&body)?, body);

        for (before, after) in [
            ("1024i32", "512i32"),
            ("Ok (file) }", "Err (Constant_invalid :: Other) }"),
        ] {
            let changed = source.replacen(before, after, 1);
            assert_ne!(source, changed);
            assert!(project(&changed, &calls).is_err());
        }
        let mut permuted = calls;
        permuted.swap(2, 3);
        assert!(comparison_body(&permuted).is_err());
        let mut changed = body;
        changed["body"]["metadata"]["stat"]["status"] = json!("nonnegative");
        assert!(canonical_body(&changed).is_err());
        Ok(())
    }
}
