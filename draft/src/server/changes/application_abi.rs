//! Scoped record preflight and separate ABI projection on authoring errors.
//! Pointer spellings are review notation, never admitted types or address loans.
mod whole;
pub(crate) use whole::{comparison_operation, WholeUse};
use super::{Operation, Reference};
use crate::{hash, native, obligations, Package, Result};
use llmlang_spg::{
    canonical_ast::{syscall_adapter::SyscallTail, PackageCall},
    unified_imports::Import,
};
use serde_json::{json, Value};
use std::borrow::Cow;

/// Review-only pointer notation is outside the admitted type language.
/// Parse just a sequence of named types and the returning status type.
struct ReviewSignature(Vec<(syn::Ident, String)>);

fn review_type(input: syn::parse::ParseStream<'_>, depth: usize) -> syn::Result<String> {
    let name: syn::Ident = input.parse()?;
    if !input.peek(syn::Token![<]) {
        return Ok(name.to_string());
    }
    // Review notation permits at most a nullable pointer around the base type.
    if depth == 2 {
        return Err(input.error("unsupported review type nesting"));
    }
    input.parse::<syn::Token![<]>()?;
    let inner = review_type(input, depth + 1)?;
    input.parse::<syn::Token![>]>()?;
    Ok(format!("{name}<{inner}>"))
}

impl syn::parse::Parse for ReviewSignature {
    fn parse(input: syn::parse::ParseStream<'_>) -> syn::Result<Self> {
        let params;
        syn::parenthesized!(params in input);
        let mut slots = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        while !params.is_empty() {
            if !slots.is_empty() {
                params.parse::<syn::Token![,]>()?;
            }
            let name: syn::Ident = params.parse()?;
            if slots.len() == 6 || !seen.insert(name.to_string()) {
                return Err(params.error("invalid review operand list"));
            }
            params.parse::<syn::Token![:]>()?;
            slots.push((name, review_type(&params, 0)?));
        }
        input.parse::<syn::Token![->]>()?;
        if input.parse::<syn::Ident>()? != "I64" {
            return Err(input.error("expected signed status word"));
        }
        Ok(Self(slots))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WholeFrame {
    DescriptorPair,
    PollEntry,
}

#[derive(Clone)]
struct Contract {
    // The private freestanding comparison is still reviewed byte for
    // byte. Preserve its local names without constraining authored names.
    frame: Option<(WholeFrame, &'static [&'static str])>,
    number: u16,
    role: &'static str,
    parameters: Cow<'static, [&'static str]>,
    meaning: &'static str,
    effects: &'static [&'static str],
}

// Pointer-only proposals have no whole-record assumptions.
const POINTER_ONLY: &[Contract] = &[
    Contract {
        frame: None,
        number: 41, role: "socket", parameters: Cow::Borrowed(&["I32", "I32", "I32"]),
        meaning: "file_descriptor", effects: &["allocate_descriptor", "control_socket"],
    },
    Contract {
        frame: None,
        number: 43, role: "accept",
        parameters: Cow::Borrowed(&["I32", "Nullable<MutPtr<sockaddr>>", "Nullable<MutPtr<I32>>"]),
        meaning: "file_descriptor", effects: &["allocate_descriptor", "control_socket", "modify_user_buffer"],
    },
    Contract {
        frame: None,
        number: 49, role: "bind", parameters: Cow::Borrowed(&["I32", "MutPtr<sockaddr>", "I32"]),
        meaning: "status", effects: &["control_socket"],
    },
    Contract {
        frame: None,
        number: 50, role: "listen", parameters: Cow::Borrowed(&["I32", "I32"]),
        meaning: "status", effects: &["control_socket"],
    },
    Contract {
        frame: None,
        number: 51, role: "getsockname", parameters: Cow::Borrowed(&["I32", "MutPtr<sockaddr>", "MutPtr<I32>"]),
        meaning: "status", effects: &["modify_user_buffer", "observe_socket"],
    },
    Contract {
        frame: None,
        number: 42, role: "connect", parameters: Cow::Borrowed(&["I32", "MutPtr<sockaddr>", "I32"]),
        meaning: "status", effects: &["control_socket"],
    },
];

fn declarations() -> impl Iterator<Item = Contract> {
    POINTER_ONLY.iter().cloned().chain(whole::projections())
}

/// Only the private comparison supports these whole initialized frames.
/// The source spelling of a pointer alone does not establish its extent.
fn whole_frame(number: u16) -> Option<WholeFrame> {
    Some(numbered_contract(number)?.frame?.0)
}

fn numbered_contract(number: u16) -> Option<Contract> {
    let mut contracts = declarations().filter(|c| c.number == number);
    let contract = contracts.next()?;
    contracts.next().is_none().then_some(contract)
}

fn named_contract(name: &str) -> Option<Contract> {
    let mut contracts = declarations().filter(|c| c.role == name);
    let contract = contracts.next()?;
    if contracts.next().is_some() {
        return None;
    }
    Some(contract)
}

/// Private comparisons have no authored wrapper. Bind parameters by ABI
/// position and never claim that a source or signature was supplied.
pub(crate) fn comparison_plan(name: &str) -> Option<Value> {
    let contract = named_contract(name)?;
    let (frame, names) = contract.frame?;
    if whole_frame(contract.number)? != frame {
        return None;
    }
    contract_plan(&contract, names.iter().map(|name| name.to_string()))
}

/// Bind the complete evidence to one declaration before emitting or
/// checking a wrapper. A register vector alone cannot authorize a loan.
pub(crate) fn checked_frame(plan: &Value) -> Option<WholeFrame> {
    let name = plan["role"].as_str()?;
    let expected = match (plan.get("signature"), plan.get("source")) {
        (None, None) => comparison_plan(name)?,
        (Some(signature), Some(source)) => {
            let tail = syn::parse_str::<SyscallTail>(source.as_str()?).ok()?;
            if llmlang_spg::primitive::operation_path(&tail.main) != Some("syscall") {
                return None;
            }
            project(name, signature.as_str()?, source.as_str()?)?
        }
        _ => return None,
    };
    if *plan != expected {
        return None;
    }
    whole_frame(u16::try_from(plan["words"][0].as_u64()?).ok()?)
}

pub(crate) fn project(name: &str, signature: &str, source: &str) -> Option<Value> {
    project_contract(&named_contract(name)?, signature, source)
}

fn project_contract(contract: &Contract, signature: &str, source: &str) -> Option<Value> {
    let tail = syn::parse_str::<SyscallTail>(source).ok()?;
    project_tail(contract, signature, source, &tail)
}

fn project_tail(contract: &Contract, signature: &str, source: &str, tail: &SyscallTail) -> Option<Value> {
    let ReviewSignature(slots) = syn::parse_str(signature).ok()?;
    if tail.number != contract.number || tail.fallback.is_some()
        || slots.len() != contract.parameters.len() || tail.args.len() != slots.len()
    {
        return None;
    }
    for (((binding, actual), arg), &ty) in slots.iter().zip(&tail.args).zip(contract.parameters.iter()) {
        if binding != arg || actual != ty {
            return None;
        }
    }
    let mut plan = contract_plan(contract, slots.into_iter().map(|(binding, _)| binding.to_string()))?;
    plan["signature"] = json!(signature);
    plan["source"] = json!(source);
    Some(plan)
}

fn contract_plan(contract: &Contract, bindings: impl ExactSizeIterator<Item = String>) -> Option<Value> {
    if bindings.len() != contract.parameters.len() || bindings.len() > 6 {
        return None;
    }
    let (name, meaning, effects) = (contract.role, contract.meaning, contract.effects);
    let mut words = vec![json!(contract.number)];
    for (binding, &ty) in bindings.zip(contract.parameters.iter()) {
        let adaptation = match ty {
            "I32" => "sign_extend_i32",
            "U32" => "zero_extend_u32",
            "Nullable<MutPtr<sockaddr>>" | "Nullable<MutPtr<I32>>" => "require_null_zero",
            "MutPtr<I32>" | "MutPtr<sockaddr>" | "MutPtr<pollfd>" => "require_valid_address",
            _ => return None,
        };
        words.push(json!([binding, ty, adaptation]));
    }
    words.resize(7, json!(0));
    Some(json!({"role":name,
        "registers":["rax","rdi","rsi","rdx","r10","r8","r9"],"words":words,
        "return":"unchanged_rax_i64","proposed_effects":effects,"proposed_result":meaning,
        "success":[0,if meaning=="status"{0}else{i32::MAX}],"errno":[-4095,-1]}))
}

/// Never fall back to scalar admission for a recognized whole-record
/// declaration. Storage and the trap pin alone cannot discharge caller duties.
pub(super) fn preflight(
    owner: &str,
    package: &Package,
    parsed: &llmlang_spg::FunctionSignature,
    tail: &SyscallTail,
    provided: &str,
) -> Result<()> {
    let Some(role) = whole::lookup(tail.number) else {
        return Ok(());
    };
    if !role.matches(&parsed.typed, tail) {
        return Ok(());
    }
    role.validate_storage(owner, package, &parsed.typed)?;
    super::check_exact_function_contract(package, provided)?;
    let (name, resource) = (role.name, role.resource);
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
    if !package.is_unified_profile()
        || (arch.as_str(), os.as_str()) != native::LINUX_X86_64
        || !rules.is_empty()
        || !user_request_texts.is_empty()
        || local != plain
        || local == id
    {
        return Ok(None);
    }
    let Ok(tail) = syn::parse_str::<SyscallTail>(source) else { return Ok(None) };
    let Some(contract) = numbered_contract(tail.number) else { return Ok(None) };
    // A batch-local ID does not select the operation. A contradictory
    // declared role still prevents attaching evidence under that label.
    if super::require_text(id, "local ID").is_err()
        || named_contract(contract.role).is_none()
        || declarations().any(|other| other.role == id && other.number != contract.number)
    {
        return Ok(None);
    }
    let whole = whole::lookup(tail.number).filter(|role| {
        llmlang_spg::parse_function_signature(&package.manifest, signature)
            .is_ok_and(|parsed| role.matches(&parsed.typed, &tail))
    });
    let plan = project_tail(&contract, signature, source, &tail);
    if whole.is_none() && plan.is_none() {
        return Ok(None);
    }
    let Some(reference) = super::syscall_requirement(package, owner, &tail.main)? else {
        return Ok(None);
    };
    let import = super::pinned_native_import(package, &reference.package_slot)?;
    let edge = resolve(&import, &reference)?;
    let Some(b) = &edge.binding else {
        return Ok(None);
    };
    if edge.required_contract_hash != reference.required_contract_hash
        || b.interface.name != reference.qualified_interface
        || import.version.as_deref() != Some(b.interface.version_hash.as_str())
        || b.interface.interface_hash != reference.required_interface_hash
        || b.interface.required_contract_hash != reference.required_contract_hash
        || b.provider_inputs_hash.is_none()
        || (b.target_arch.as_str(), b.target_os.as_str()) != native::LINUX_X86_64
        || (b.binding_arch.as_str(), b.binding_os.as_str()) != native::LINUX_X86_64
    {
        return Ok(None);
    }
    if let Some(role) = whole {
        return role.review(owner, package, signature, &edge).map(Some);
    }
    let query = json!({"plan":plan,"primitive":edge,"signature_hash":reference.function_signature_hash,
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
        valid.replace("builtin::", ""),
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

#[test]
fn application_review_binds_fresh_names_to_ordered_types_and_operands() {
    let contract = Contract {
        frame: None,
        number: 60101, role: "probe", parameters: Cow::Borrowed(&["I32", "I32", "MutPtr<I32>"]),
        meaning: "status", effects: &["modify_user_buffer"],
    };
    let signature = "(left: I32, right: I32, region: MutPtr < I32 >) -> I64";
    let source = "{ builtin::syscall(60101, left, right, region) }";
    let plan = project_contract(&contract, signature, source).unwrap();
    assert_eq!(plan["words"][3], json!(["region", "MutPtr<I32>", "require_valid_address"]));
    assert!(project_contract(&contract, signature, &source.replace("left, right", "right, left")).is_none());
    for invalid in [
        signature.replace("left", "right"),
        signature.replace("MutPtr", "Ptr"),
        signature.replace("region:", "mut region:"),
        signature.replace("I64", "I64 where T: Copy"),
    ] {
        assert!(project_contract(&contract, &invalid, source).is_none());
    }
    assert!(project("pipe2", "(out: MutPtr<I32>, opts: I32) -> I64",
        "{ builtin::syscall(293, out, opts) }").is_some());
}
