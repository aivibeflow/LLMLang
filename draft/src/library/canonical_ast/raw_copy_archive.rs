//! Closed canonical comparison of the archived two-descriptor file copy.

use super::{
    bootstrap_stdio::Provider,
    raw_echo_archive::{DIAGNOSTIC, READ},
    raw_hello_archive::{RAW, WRITE},
    AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "raw_copy_archive_comparison";
pub const OPENAT: &str = "e72cff0645c9ff149adeb33ddc72038e3613632c52596644c76bbfc0096f4d41";
pub const CLOSE: &str = "f110cded299a0c02ce07b3155baa9b8967a466786208f8aa0d16841fbf6b1fdd";
pub const CSTRING: &str = "b4199476d83affc7e4b6f99a177496bdb6113947095c888f1331a40bfc42bcba";
const SYS: &str = "12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df";
const SYS_SNAPSHOT: &str = "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661";

fn expected_providers() -> [Provider; 6] {
    [
        (
            "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1",
            "eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f",
            "stdlib.cstring_from_bytes",
            "a4a5dc7fcf10f64f62d939947e007bf89f7fc3187d85d646929810010a59af06",
            "39cf0682270133c09d7e3c11c2317291fe299581c404d75b242bf4fb2bd560f6",
            "9b617d3ea2252441de8374b11028c7cd34eabf2348819f344b2a832b95a5fd68",
            CSTRING,
        ),
        (
            SYS,
            SYS_SNAPSHOT,
            "syscalls.openat",
            "3564f56600dc71d6f35e116ae51480b137bd39c0491cad900d31c22a6283f168",
            EMPTY,
            "9533ed413e28343e62f0b8a0aacfc247b9e4b04cd00a911a3e199142bb89f28e",
            OPENAT,
        ),
        (
            SYS,
            SYS_SNAPSHOT,
            "syscalls.close",
            "26dffaf28d2476bee8eee5fa3f2979d4dba68c69351d9d457b466085dcbeb201",
            EMPTY,
            "07a0a26887555c9a1f9fb3b9e323289603d9967ca8eee4b4720d42cda371b64f",
            CLOSE,
        ),
        (
            SYS,
            SYS_SNAPSHOT,
            "syscalls.read",
            "8cf33cac0ee2dad9a642eca6ca6605652e16a80ce4448cbfe4f5260efe946dc3",
            EMPTY,
            "5d7d3787f28fd24aae4c86a129ce1ec5291fdb59132bff45dd2b70131a66b96b",
            READ,
        ),
        (
            SYS,
            SYS_SNAPSHOT,
            "syscalls.write",
            "93eb0d9b033af50dea2da855154a8a42099a1dd476b2c475a1df62a4d8693731",
            EMPTY,
            "1858ad92e63e7d588c52742695a41cc721d32c0273772ccd5600221f59f074ce",
            WRITE,
        ),
        (
            "7b4bc2ff5e5156f04d685c683fc05856ca7c5f20b052b1c2d8ea6a8a42db20e4",
            "4c0d06fdcc0202f36fe117f26aef2ebdf42a855deb9e7809123eccb73203acab",
            "libc.errno_message",
            "217234669afd2d5b24a7b8d576c1022d9c2d641d1ae986841f39f749b74d1e6e",
            "26dd5509c35bd711c9a34574b7f6037ea07612b32dd3c02d9441e9207fb9d0a4",
            "92b696984278223664d796554e8236a6d3104f06e11fd7fc80ac753e547a6c6c",
            DIAGNOSTIC,
        ),
    ]
    .map(
        |(version, snapshot, name, interface, contract, signature, implementation)| Provider {
            version_hash: version.into(),
            snapshot_id: snapshot.into(),
            qualified_interface: name.into(),
            interface_hash: interface.into(),
            required_contract_hash: contract.into(),
            function_signature_hash: signature.into(),
            implementation_hash: implementation.into(),
        },
    )
}

/// Preserve the exact owned paths, returning raw calls, and cleanup priority.
pub fn comparison_body(providers: &[Provider; 6]) -> Result<Value> {
    if *providers != expected_providers() {
        return Err(invalid("changed archived raw copy providers"));
    }
    let [cstring, open, close, read, write, diagnostic] = providers;
    Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
        "kind":KIND,
        "target":{"arch":"x86_64","os":"linux"},
        "signature":"(args: LaunchArgs) -> ExitStatus",
        "argv":{"skip_program_name":true,"conversion":"unix_os_bytes","arity":2,"wrong_arity_status":2},
        "path_conversion":{"provider":cstring,"operands":[0,1],"error_status":2,
                           "success":"own_each_c_string_through_both_opens"},
        "raw_syscall_implementation":RAW,
        "acquisition":{
            "provider":open,"number":257,"directory_fd":-100,"path_operand":"shared_nul_terminated",
            "input":{"path":0,"flags":0o2000000,"mode":0,"failure":"return_signed_input_error"},
            "output":{"path":1,"flags":0o2000301,"mode":0o600,
                      "failure":["close_input_discard_result","return_signed_output_error"]}
        },
        "transfer":{
            "buffer":{"initialized_byte":0,"extent":16384},
            "read":{"provider":read,"number":0,"descriptor":"input",
                    "arguments":["descriptor","whole_exclusive_buffer","buffer_extent"],
                    "outcomes":[{"result":-4,"action":"retry_read"},
                        {"result":"other_negative","action":"finish_transfer_with_error"},
                        {"result":0,"action":"finish_transfer_with_zero"},
                        {"result":"positive","action":"widen_count_and_enter_write_loop"}]},
            "write":{"provider":write,"number":1,"descriptor":"output","sent_initial":0,
                     "guard":"sent_lt_count",
                     "arguments":["descriptor","shared_buffer_sent_to_count","count_minus_sent"],
                     "outcomes":[{"result":-4,"action":"retry_same_suffix"},
                        {"result":"other_negative","action":"finish_transfer_with_error"},
                        {"result":0,"action":"finish_transfer_with_one"},
                        {"result":"positive","action":"advance_sent_by_count"}],
                     "completed":"read_next_chunk"}
        },
        "cleanup":{"provider":close,"number":3,"order":["output","input"],
                   "disposition_priority":["nonzero_transfer_result","negative_output_close",
                                            "input_close"]},
        "exit":{"negative":{"formatter":diagnostic,"argument":"negated_signed_error",
                           "write_provider":"same_syscalls_write","descriptor":2,
                           "arguments":["descriptor","shared_complete_formatted_bytes","formatted_bytes_length"],
                           "write_result":"discard_once"},
                "nonzero_status":1,"zero_status":0}
    }}))
}

/// Validate every authored operation of the immutable archive.
pub fn project(source: &str, providers: &[Provider; 6]) -> Result<Value> {
    let output_flags: syn::Expr = parse_quote!(O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC);
    let expected: Block = parse_quote!({
        if slice::len(args) != 2 {
            return 2;
        }
        let source = match stdlib::cstring_from_bytes(&args[0]) {
            Ok(path) => path,
            Err(_) => return 2,
        };
        let destination = match stdlib::cstring_from_bytes(&args[1]) {
            Ok(path) => path,
            Err(_) => return 2,
        };
        let result = 'transfer: {
            let input = unsafe { syscalls::openat(AT_FDCWD, source, O_RDONLY | O_CLOEXEC, 0) };
            if input < 0 {
                break 'transfer input;
            }
            let output = unsafe { syscalls::openat(AT_FDCWD, destination, #output_flags, 0o600) };
            if output < 0 {
                unsafe { syscalls::close(input as U32) };
                break 'transfer output;
            }
            let mut buffer = [0_u8; 16384];
            let capacity = slice::len(buffer);
            let result = 'copy: loop {
                let count = unsafe { syscalls::read(input as U32, &mut buffer, capacity) };
                if count == -EINTR {
                    continue;
                }
                if count < 0 {
                    break count;
                }
                if count == 0 {
                    break 0;
                }
                let count = count as Usize;
                let mut sent = 0;
                while sent < count {
                    let written = unsafe {
                        syscalls::write(output as U32, &buffer[sent..count], count - sent)
                    };
                    if written == -EINTR {
                        continue;
                    }
                    if written < 0 {
                        break 'copy written;
                    }
                    if written == 0 {
                        break 'copy 1;
                    }
                    sent += written as Usize;
                }
            };
            let output_closed = unsafe { syscalls::close(output as U32) };
            let input_closed = unsafe { syscalls::close(input as U32) };
            if result != 0 {
                break 'transfer result;
            }
            if output_closed < 0 {
                break 'transfer output_closed;
            }
            input_closed
        };
        if result < 0 {
            let diagnostic = libc::errno_message(-result);
            unsafe { syscalls::write(2, &diagnostic[..], slice::len(diagnostic)) };
        }
        if result != 0 {
            return 1;
        }
        return 0;
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived raw copy source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived raw copy source"));
    }
    comparison_body(providers)
}

/// Decode only the original comparison representation.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body(&expected_providers())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived raw copy body"));
    }
    Ok(expected)
}
