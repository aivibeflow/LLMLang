//! Closed comparison of the archived Darwin File open body.

use super::{DirectCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "darwin_file_open_comparison";
const FILE: &str = "41142a7528b9ef231d508978e271a0bfb8eb2f63e6e3c4ca2d84bae0099cabfb";
const OPTIONS: &str = "febd06e3ed1a6f90e91dd2c36e5cb035894a6dcd87f4d1c3e514c607379267d1";
const ACCESS: &str = "04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b";
const CREATION: &str = "62b29fe74322e8e1c75efe95e0a318ce30f47e23fdf1b5c3fd91433506903f5b";
const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const DISPOSE: &str = "55445ce133c451692b8e997a79b497b2353478414c7d87454aca3772a3c1a67a";
const PROVIDERS: [(&str, &str); 4] = [
    (
        "5d834c6bcb066348f4990f89dee9c35733f00448b6ca27aad878c7b630c1ee69",
        "d79b5c2f906a5a6dc1c87e09a01a6f9a4e6202faf2dacd09acaae371e8d3f0b1",
    ),
    (
        "af3ddeaa6dcd0cc7fc6c7b7a7ca75f3e45f21f64b1c84b17cdefb091da1f3f5a",
        "3be144eb56e0f2cf55febebdce22fad4c12d1d768cbef903818051a55096515d",
    ),
    (
        "ba3af4a9f75a3121adce9b3c0feca9413894683571ae489ee6cdbc27bd6c365d",
        "71ed2106ae621ec71ff89b1f8a4629a8f737864e1dba2f674f074fe7e008c937",
    ),
    (
        "528a48fd142f1c26ebf81358ad82aa3b6292b1a2189613c5a721fa0beb9c90a1",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
    ),
];

/// Recognize all named branches and attach the exact historical provider requirements.
pub fn project(source: &str, calls: &[DirectCall; 4]) -> Result<Value> {
    if calls
        .iter()
        .zip(PROVIDERS)
        .any(|(call, (implementation, contract))| {
            call.impl_hash != implementation || call.required_contract_hash != contract
        })
    {
        return Err(invalid(
            "archived Darwin File open requires its exact providers",
        ));
    }
    let expected = source_block(FILE, &format_ident!("Usize"));
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived Darwin File open source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("archived named Darwin File open body differs"));
    }
    Ok(body())
}

pub(super) fn source_block(record: &str, size: &syn::Ident) -> Block {
    let file = format_ident!("Record_{record}");
    let access = format_ident!("Constant_{ACCESS}");
    let creation = format_ident!("Constant_{CREATION}");
    let error = format_ident!("Constant_{ERROR}");
    let common_errno = quote! {
        1i64 | 13i64 | 30i64 => #error::PermissionDenied,
        4i64 => #error::Interrupted,
        28i64 | 69i64 => #error::StorageFull,
        45i64 | 78i64 | 102i64 => #error::Unsupported,
        _ => #error::Other,
    };
    let expected: Block = parse_quote!({
        if options.access == #access::ReadOnly
            && (options.creation != #creation::OpenExisting || options.truncate || options.append)
        {
            return Err(#error::InvalidInput);
        }
        let length = slice::len(path);
        if length == 0 { return Err(#error::NotFound); }
        if length >= 1024 { return Err(#error::InvalidInput); }
        let mut native_path = [0u8; 1024];
        let mut index: #size = 0;
        while index < length {
            let byte = path[index];
            if byte == 0 { return Err(#error::InvalidInput); }
            native_path[index] = byte;
            index = index + 1;
        }
        let access = match options.access {
            #access::ReadOnly => 0i32,
            #access::WriteOnly => 1i32,
            #access::ReadWrite => 2i32,
        };
        let creation = match options.creation {
            #creation::OpenExisting => 0i32,
            #creation::OpenOrCreate => 0x0200i32,
            #creation::CreateNew => 0x0a00i32,
        };
        let truncate = if options.truncate { 0x0400i32 } else { 0i32 };
        let append = if options.append { 0x0008i32 } else { 0i32 };
        let flags = 0x01020004i32 | access | creation | truncate | append;
        let file = match resource::acquire(
            #file { access: options.access },
            unsafe { darwin_io::open(&native_path, flags, 0o666i32) },
        ) {
            Ok(file) => file,
            Err(_) => return Err(match unsafe { *darwin_io::errno_location() } as I64 {
                2i64 => #error::NotFound,
                17i64 if options.creation == #creation::CreateNew => #error::AlreadyExists,
                21i64 => #error::NotRegularFile,
                63i64 | 92i64 => #error::InvalidInput,
                error @ (6i64 | 19i64 | 102i64) => {
                    let mut metadata = [0u64; 18];
                    let status = unsafe { darwin_io::stat(&native_path, metadata) };
                    if status == 0 && ((metadata[0] >> 32) & 0o170000u64) != 0o100000u64 {
                        #error::NotRegularFile
                    } else if error == 102i64 {
                        #error::Unsupported
                    } else {
                        #error::Other
                    }
                },
                #common_errno
            }),
        };
        let mut metadata = [0u64; 18];
        let status = unsafe { darwin_io::fstat(resource::get(&file), metadata) };
        if status < 0i32 {
            return Err(match unsafe { *darwin_io::errno_location() } as I64 { #common_errno });
        }
        if ((metadata[0] >> 32) & 0o170000u64) != 0o100000u64 {
            return Err(#error::NotRegularFile);
        }
        Ok(file)
    });
    expected
}

fn body() -> Value {
    let calls = PROVIDERS.map(|(implementation, contract)| {
        json!({"impl_hash": implementation, "required_contract_hash": contract})
    });
    json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "types": {"file": FILE, "open_options": OPTIONS, "access": ACCESS,
                      "creation": CREATION, "error": ERROR},
            "dispose_impl_hash": DISPOSE,
            "calls": calls,
            "preflight": {
                "reject": "readonly_with_nonexisting_creation_mode_truncate_or_append",
                "empty": "NotFound", "maximum_excluded": 1024, "embedded_zero": "InvalidInput",
                "path_copy": {"element": "u8", "count": 1024, "initial": 0, "order": "checked_byte_prefix"}
            },
            "flags": {
                "fixed": 0x01020004,
                "access": [["ReadOnly", 0], ["WriteOnly", 1], ["ReadWrite", 2]],
                "creation": [["OpenExisting", 0], ["OpenOrCreate", 0x0200], ["CreateNew", 0x0a00]],
                "truncate": 0x0400, "append": 0x0008, "combine": "bitwise_or"
            },
            "open": {
                "arguments": ["shared_nul_path", "flags", 0o666u32],
                "abi": {"pointer_only": [0], "variadic_after": 2},
                "acquire": {"resource": "file", "access": "options_access"},
                "specific_errors": [
                    {"errno": 2, "error": "NotFound"},
                    {"errno": 17, "when": "CreateNew", "error": "AlreadyExists"},
                    {"errno": 21, "error": "NotRegularFile"},
                    {"errno": [63, 92], "error": "InvalidInput"},
                    {"errno": [6, 19, 102], "branch": "stat_path"}
                ]
            },
            "metadata": {
                "allocation": {"element": "u64", "count": 18, "initial": 0, "borrow": "exclusive",
                               "distinct_allocation_per_call": true},
                "mode_expression": {"index": 0, "shift_right": 32, "mask": 0o170000u64, "regular": 0o100000u64},
                "stat": {"arguments": ["shared_nul_path", "metadata"], "pointer_only": [0, 1],
                         "inspect_only_on": "zero", "nonregular": "NotRegularFile",
                         "otherwise_on_errno_102": "Unsupported", "otherwise": "Other"},
                "fstat": {"arguments": ["shared_file_descriptor_i32", "metadata"], "pointer_only": [1],
                          "negative": "read_errno_then_dispose", "inspect_only_on": "nonnegative",
                          "nonregular": "dispose_and_return_NotRegularFile", "success": "return_owned_file"}
            },
            "errno_load": {"type": "i32", "convert": "i64", "guards": ["open_acquisition_error", "negative_fstat"]},
            "errno": [
                {"values": [1, 13, 30], "error": "PermissionDenied"},
                {"values": [4], "error": "Interrupted"},
                {"values": [28, 69], "error": "StorageFull"},
                {"values": [45, 78, 102], "error": "Unsupported"}
            ],
            "otherwise": "Other"
        }
    })
}

/// Admit only the complete comparison encoding of the archived Darwin open body.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = body();
    if *ast != expected {
        return Err(invalid("noncanonical archived Darwin File open body"));
    }
    Ok(expected)
}
