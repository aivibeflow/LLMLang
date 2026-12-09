//! Private ADR-032 adapter conformance after public binding resolution.
//!
//! The inputs represent the selected public interface and the signature of
//! its bound implementation. Snapshot and target binding, contract admission,
//! exact native lowering and platform status mapping belong to the caller.

#![cfg(all(test, unix))]

use llmlang_spg::{
    language_component_registry_digest, parse_function_signature, CallableKind, FunctionSignature,
    Manifest, EXACT_LAYOUTS_LANGUAGE_VERSION,
};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;

#[derive(Debug, PartialEq, Eq)]
enum HostedInvocation {
    NoArguments,
    LaunchArgs(Vec<Vec<u8>>),
}

fn hosted_invocation(
    package: &str,
    public_interface: &str,
    signature: &FunctionSignature,
    argv: impl IntoIterator<Item = OsString>,
) -> Option<HostedInvocation> {
    let typed = &signature.typed;
    if public_interface.rsplit_once('.') != Some((package, "main"))
        || signature.callable_kind() != CallableKind::Synchronous
        || typed.get("type_parameters").is_some()
        || typed["safety"] == "unsafe"
        || typed["result"] != "ExitStatus"
    {
        return None;
    }
    match typed["parameters"].as_array()?.as_slice() {
        [] => Some(HostedInvocation::NoArguments),
        [parameter] if parameter["type"] == "LaunchArgs" => Some(HostedInvocation::LaunchArgs(
            argv.into_iter().skip(1).map(OsStringExt::into_vec).collect(),
        )),
        _ => None,
    }
}

fn signature(source: &str) -> FunctionSignature {
    parse_function_signature(
        &Manifest {
            language_version: EXACT_LAYOUTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: language_component_registry_digest(),
            dependencies: Default::default(),
        },
        source,
    )
    .unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn unread_argv() -> impl Iterator<Item = OsString> {
    std::iter::from_fn(|| panic!("this decision must leave argv unread"))
}

#[test]
fn ordinary_main_without_parameters_needs_no_arguments() {
    assert_eq!(
        hosted_invocation("balance", "balance.main", &signature("() -> ExitStatus"), unread_argv()),
        Some(HostedInvocation::NoArguments),
    );
}

#[test]
fn launch_args_preserve_unix_bytes_order_and_boundaries_after_argv_zero() {
    let signature = signature("(command_line: LaunchArgs) -> ExitStatus");
    let argv = [b"\xfe-program".as_slice(), b"\xff\x80", b"", b"a b", b"last"]
        .map(|bytes| OsString::from_vec(bytes.to_vec()));
    assert_eq!(
        hosted_invocation("balance", "balance.main", &signature, argv),
        Some(HostedInvocation::LaunchArgs(vec![
            vec![0xff, 0x80], vec![], b"a b".to_vec(), b"last".to_vec(),
        ])),
    );
    assert_eq!(
        hosted_invocation("balance", "balance.main", &signature, [OsString::from("program")]),
        Some(HostedInvocation::LaunchArgs(vec![])),
    );
}

#[test]
fn hosted_startup_rejects_other_public_interfaces_and_signature_shapes() {
    let ordinary = signature("() -> ExitStatus");
    for public_interface in ["main", "other.main", "balance._entry", "balance.Worker.main"] {
        assert_eq!(
            hosted_invocation("balance", public_interface, &ordinary, unread_argv()),
            None,
            "{public_interface}",
        );
    }
    for source in [
        "() -> I32",
        "(args: I64) -> ExitStatus",
        "(args: LaunchArgs, extra: I64) -> ExitStatus",
        "async () -> ExitStatus",
        "() -> ExitStatus effects(suspends)",
        "unsafe () -> ExitStatus",
        "<T>() -> ExitStatus",
    ] {
        assert_eq!(
            hosted_invocation("balance", "balance.main", &signature(source), unread_argv()),
            None,
            "{source}",
        );
    }
}
