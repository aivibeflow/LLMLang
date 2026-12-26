//! Closed comparison of the archived Linux child process example.

use super::{bootstrap_stdio::Provider, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT as EMPTY};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "child_process_archive_comparison";
const SYSCALLS_VERSION: &str = "12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df";
const SYSCALLS_SNAPSHOT: &str = "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661";
pub const BUILTIN_SNAPSHOT: &str =
    "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f";
const BUILTIN_VERSION: &str = "a9e51e5cd3c42107b5d2c9b05de1a0a58e0f40ee99600865349f9287c34917c3";
pub const TRAP: (&str, &str, &str) = (
    "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324",
    "8bb6dc2c3060c4ff6d9e80c017b1ba6a3e2b19a4e1280f9b94ad917e1b792156",
    "67794dc3f92b5bfd0be9780ae6796e04eeeb621090d64fa0551deba9965a8de3",
);

/// Archived operation, implementation, interface, signature, Linux number and arity.
pub const SYSCALLS: [(&str, &str, &str, &str, u16, usize); 4] = [
    (
        "fork",
        "ee28307faab25672c453e4c09e56aa192384a9fd17251c12f3d9f9cd626cf8d0",
        "62710ba9d0a521d962f9e011c52e5366d15437c66550f35a0a9be04c35715590",
        "52c509c911b2a47a67e1c51427d272c55bbe3f7d9cb11de741d5f8034aa738b0",
        57,
        0,
    ),
    (
        "execve",
        "a89451eab30b154c4ad45870a410e5b9a920d98cdd67257a5596d8e063d55b6c",
        "2c850209e078b35768cbd53c2433bec8bb21b6ce29640fc3a0ff4da11016397d",
        "cd384cc5ca618badc36569cce17c2d63d06172697940988da18e4b90c4227437",
        59,
        3,
    ),
    (
        "exit",
        "5c526d0fe2d18b5966d95aacfc1966e6d0bf67eb9c0510350ddf3204e76b47e4",
        "9d8b936253cc4822d3598572ef36010ab2d9b05df4db2c44b383b32df46d0b7d",
        "17b9a49ac583fd7d43610d26062fccfb2fc6edffff9b8eb6ba099f8d961a46c2",
        60,
        1,
    ),
    (
        "wait4",
        "52acebefaef2b32b3b863059291a98c104348ece224eb95fb56e6d6d5044bfc2",
        "d0c7971d591b3e88909647b3a47a5c823947721ac1fbe8a852061351841ea44e",
        "c3de63ae06bac33da8ae416ade51d64f11092b63b6ace9ce1460ceb89104ad11",
        61,
        4,
    ),
];

fn expected_providers() -> ([Provider; 4], Provider) {
    let syscalls = SYSCALLS.map(
        |(name, implementation, interface, signature, _, _)| Provider {
            version_hash: SYSCALLS_VERSION.into(),
            snapshot_id: SYSCALLS_SNAPSHOT.into(),
            qualified_interface: format!("syscalls.{name}"),
            interface_hash: interface.into(),
            required_contract_hash: EMPTY.into(),
            function_signature_hash: signature.into(),
            implementation_hash: implementation.into(),
        },
    );
    let trap = Provider {
        version_hash: BUILTIN_VERSION.into(),
        snapshot_id: BUILTIN_SNAPSHOT.into(),
        qualified_interface: "builtin.trap".into(),
        interface_hash: TRAP.1.into(),
        required_contract_hash: EMPTY.into(),
        function_signature_hash: TRAP.2.into(),
        implementation_hash: TRAP.0.into(),
    };
    (syscalls, trap)
}

/// Preserve exact C strings, branch order, wait arguments and normal-exit decoding.
pub fn comparison_body(syscalls: &[Provider; 4], trap: &Provider) -> Result<Value> {
    let (expected_syscalls, expected_trap) = expected_providers();
    if *syscalls != expected_syscalls || *trap != expected_trap {
        return Err(invalid("changed archived child process providers"));
    }
    let [fork, exec, exit, wait] = syscalls;
    Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": KIND,
        "signature":"() -> ExitStatus",
        "target":{"arch":"x86_64","os":"linux"},
        "exec_operands":{"path":b"/bin/sh\0","arguments":[b"sh\0".as_slice(),b"-c\0",b"exit 23\0"],
                         "terminating_null_argument":true,"environment":[null],
                         "path_borrow":"shared_at_call","pointer_array_borrows":"shared_at_call"},
        "fork":{"call":fork,"negative_status":1,"zero":"child","positive":"parent"},
        "child":{"exec":exec,"after_exec_returns":{"call":exit,"arguments":[127]},
                 "after_exit_returns":{"call":trap,"result":"never"}},
        "parent":{
            "status_slot":{"type":"i32","initial":0},
            "wait":{"call":wait,"pid_cast":"i32","status":"exclusive_status_slot","options":0,"usage":null},
            "repeat_on_signed_result":-4,
            "reject_if":{"wrong_pid":true,"status_and_mask":{"mask":127,"nonzero":true},"status":1},
            "exit_status":{"right_shift":8,"mask":255,"result_type":"ExitStatus"}
        }
    }}))
}

/// Project the entire pinned archive source body.
pub fn project(source: &str, syscalls: &[Provider; 4], trap: &Provider) -> Result<Value> {
    let expected: Block = parse_quote!({
        let path = c"/bin/sh";
        let args = [c"sh", c"-c", c"exit 23", null];
        let environment = [null];
        let child = unsafe { fork() };
        if child < 0 {
            return 1;
        }
        if child == 0 {
            unsafe { execve(path, &args, &environment) };
            unsafe { exit(127) };
            builtin::trap();
        }
        let mut status = 0_i32;
        loop {
            let waited = unsafe { wait4(child as I32, &mut status, 0, null) };
            if waited == -EINTR {
                continue;
            }
            if waited != child || status & 0x7f != 0 {
                return 1;
            }
            return ((status >> 8) & 0xff) as ExitStatus;
        }
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived child process source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived child process source"));
    }
    comparison_body(syscalls, trap)
}

/// Decode only the complete original archive comparison representation.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let (syscalls, trap) = expected_providers();
    let expected = comparison_body(&syscalls, &trap)?;
    if *ast != expected {
        return Err(invalid("noncanonical archived child process comparison"));
    }
    Ok(expected)
}
