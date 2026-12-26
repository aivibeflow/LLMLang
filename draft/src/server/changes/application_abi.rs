//! Scoped record preflight and separate ABI projection on authoring errors.
//! Pointer spellings are review notation, never admitted types or address loans.
mod whole;
use super::{Operation, Reference};
use crate::{hash, native, obligations, Package, Result};
use llmlang_spg::{
    canonical_ast::{syscall_adapter::SyscallTail, PackageCall},
    unified_imports::Import,
};
use serde_json::{json, Value};

const VERSION: &str = "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc";
const IMPL: &str = "7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037";
const REQUIRED: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const INTERFACE: &str = "ff770f6fb402b2334146450bfb7ee3957f549f88449acffab47e42818e26bb6d";
const SIGNATURE: &str = "5b53e40873ea7f6caa58df1c20539be37d31eae4bd0f3a318416c5ede81de014";

pub(crate) fn project(name: &str, signature: &str, source: &str) -> Option<Value> {
    let tail = syn::parse_str::<SyscallTail>(source).ok()?;
    let (prototype,meaning,effects):(&str,&str,&[&str])=match (name,tail.number) {
        ("pipe2",293) => (
            "(fildes: MutPtr<I32>, flags: I32) -> I64",
            "status",
            &["allocate_descriptor","modify_user_buffer","create_pipe"],
        ),
        ("poll",7) => (
            "(ufds: MutPtr<pollfd>, nfds: U32, timeout_msecs: I32) -> I64",
            "event_count",
            &["modify_user_buffer","suspend_calling_thread"],
        ),
        ("socket",41) => (
            "(family: I32, socket_kind: I32, protocol: I32) -> I64",
            "file_descriptor",
            &["allocate_descriptor","control_socket"],
        ),
        ("accept",43) => (
            "(fd: I32, upeer_sockaddr: Nullable<MutPtr<sockaddr>>, upeer_addrlen: Nullable<MutPtr<I32>>) -> I64",
            "file_descriptor",
            &["allocate_descriptor","control_socket","modify_user_buffer"],
        ),
        ("bind",49) => (
            "(fd: I32, umyaddr: MutPtr<sockaddr>, addrlen: I32) -> I64",
            "status",
            &["control_socket"],
        ),
        ("listen",50) => (
            "(fd: I32, backlog: I32) -> I64",
            "status",
            &["control_socket"],
        ),
        ("getsockname",51) => (
            "(fd: I32, usockaddr: MutPtr<sockaddr>, usockaddr_len: MutPtr<I32>) -> I64",
            "status",
            &["modify_user_buffer","observe_socket"],
        ),
        ("connect",42) => (
            "(fd: I32, uservaddr: MutPtr<sockaddr>, addrlen: I32) -> I64",
            "status",
            &["control_socket"],
        ),
        _=>return None
    };
    if tail.main != "builtin::syscall" || tail.fallback.is_some() || signature != prototype {
        return None;
    }
    let mut params = prototype
        .strip_prefix('(')?
        .strip_suffix(") -> I64")?
        .split(", ");
    let mut words = vec![json!(tail.number)];
    for arg in tail.args {
        let (expected, ty) = params.next()?.split_once(": ")?;
        if arg != expected {
            return None;
        }
        let adaptation = match ty {
            "I32" => "sign_extend_i32",
            "U32" => "zero_extend_u32",
            "Nullable<MutPtr<sockaddr>>" | "Nullable<MutPtr<I32>>" => "require_null_zero",
            "MutPtr<I32>" | "MutPtr<sockaddr>" | "MutPtr<pollfd>" => "require_valid_address",
            _ => return None,
        };
        words.push(json!([expected, ty, adaptation]));
    }
    if params.next().is_some() {
        return None;
    }
    words.resize(7, json!(0));
    Some(json!({"role":name,"signature":signature,"source":source,
        "registers":["rax","rdi","rsi","rdx","r10","r8","r9"],"words":words,
        "return":"unchanged_rax_i64","proposed_effects":effects,"proposed_result":meaning,
        "success":[0,if meaning=="status"{0}else{i32::MAX}],"errno":[-4095,-1]}))
}

/// Intercept the two ordinary named record tails before scalar fallback.
/// A matching storage layout and exact trap requirement still cannot
/// express ADR-065 ownership or post-return process conditions in ADR-064.
pub(super) fn preflight(
    package: &Package,
    parsed: &llmlang_spg::FunctionSignature,
    source: &str,
    provided: &str,
    number: u16,
) -> Result<()> {
    let name = match number {
        293 => "pipe2",
        7 => "poll",
        _ => return Ok(()),
    };
    let signature = llmlang_spg::function_signature_text(&parsed.typed).map_err(crate::validation)?;
    let Some(role) = whole::Address::parse(name, &signature, source) else {
        return Ok(());
    };
    role.validate_storage(package)?;
    super::check_exact_function_contract(package, provided)?;
    let import = super::pinned_native_import(package, "builtin")?;
    let reference = super::pinned_package_requirement(package, "builtin", "builtin.syscall")?;
    if import.version.as_deref() != Some(VERSION)
        || reference.required_interface_hash != INTERFACE
        || reference.function_signature_hash != SIGNATURE
        || reference.required_contract_hash != REQUIRED
    {
        return Err(crate::validation("whole-record syscall requires the reviewed builtin pin"));
    }
    let resource = match role {
        whole::Address::PipeSlots => "protected ordered pair acquisition and cleanup",
        whole::Address::PollFd => "a live protected reader and revents-only output",
    };
    Err(crate::validation(format!(
        "{name} requires {resource}, an exclusive whole loan through final return and process-wide restart exclusion; scalar contracts cannot discharge these conditions"
    )))
}

pub(super) fn diagnostic(
    owner: &str,
    package: &Package,
    ops: &[Operation],
    resolve: &mut impl FnMut(&Import, &PackageCall) -> Result<obligations::ResolvedCall>,
) -> Result<Option<Value>> {
    let [Operation::PutContract {
        id: plain,
        rules,
        previous: None,
        expected_hash: None,
        user_request_texts,
    }, Operation::PutFunction {
        id,
        signature,
        canonical_body: Value::String(source),
        arch,
        os,
        provided_contract: Reference::Local { local },
        previous: None,
        expected_hash: None,
        c_import: None,
    }] = ops
    else {
        return Ok(None);
    };
    if owner != "syscalls"
        || !package.is_unified_profile()
        || (arch.as_str(), os.as_str()) != native::LINUX_X86_64
        || !rules.is_empty()
        || !user_request_texts.is_empty()
        || local != plain
        || local == id
    {
        return Ok(None);
    }
    let whole = whole::Address::parse(id, signature, source);
    let plan = project(id, signature, source);
    if whole.is_none() && plan.is_none() {
        return Ok(None);
    }
    let import = super::pinned_native_import(package, "builtin")?;
    let reference = super::pinned_package_requirement(package, "builtin", "builtin.syscall")?;
    if import.version.as_deref() != Some(VERSION)
        || reference.required_interface_hash != INTERFACE
        || reference.function_signature_hash != SIGNATURE
        || reference.required_contract_hash != REQUIRED
    {
        return Ok(None);
    }
    let edge = resolve(&import, &reference)?;
    let Some(b) = &edge.binding else {
        return Ok(None);
    };
    let inputs = obligations::dependent_provider_inputs(VERSION, &json!({}))?;
    if edge.callee_impl_hash != IMPL
        || edge.required_contract_hash != REQUIRED
        || b.interface.name != "builtin.syscall"
        || b.interface.version_hash != VERSION
        || b.interface.interface_hash != INTERFACE
        || b.interface.required_contract_hash != REQUIRED
        || b.provider_inputs_hash.as_ref() != Some(&inputs)
        || (b.target_arch.as_str(), b.target_os.as_str()) != native::LINUX_X86_64
        || (b.binding_arch.as_str(), b.binding_os.as_str()) != native::LINUX_X86_64
    {
        return Ok(None);
    }
    if let Some(role) = whole {
        return role.review(package, signature, &edge).map(Some);
    }
    let query = json!({"plan":plan,"primitive":edge,"signature_hash":SIGNATURE,
        "status":"PROPOSAL_ONLY","kernel_checked":false,"memory_checked":false,
        "wrapper_admitted":false,"native_checked":false,"owners_issued":0});
    Ok(Some(
        json!({"application_abi":{"query_hash":hash(&("llmlang-application-abi-review/v1",&query))?,"query":query}}),
    ))
}

#[test]
fn projection_requires_complete_calls_and_positional_types() {
    let signature = "(family: I32, socket_kind: I32, protocol: I32) -> I64";
    let valid = "{ builtin::syscall(41, family, socket_kind, protocol) }";
    let projection = project("socket", signature, valid).unwrap();
    assert_eq!(
        projection["words"],
        json!([
            41,
            ["family", "I32", "sign_extend_i32"],
            ["socket_kind", "I32", "sign_extend_i32"],
            ["protocol", "I32", "sign_extend_i32"],
            0,
            0,
            0
        ])
    );
    for bad in [
        valid.replace("41", "43"),
        valid.replace("family", "protocol"),
        valid.replace(") }", "); builtin::trap() }"),
        valid.replace("builtin", "other"),
        valid.replace("41", "41u32"),
        valid.replace("protocol", "protocol, family"),
    ] {
        assert!(project("socket", signature, &bad).is_none());
    }
    for bad in [
        signature.replace("I32", "U32"),
        signature.replace("I64", "AbiResult"),
    ] {
        assert!(project("socket", &bad, valid).is_none());
    }
}
