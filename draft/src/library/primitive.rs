//! ADR-040 registrations used by unified primitive calls. Semantic references
//! commit to the reviewed entry. Runtime, target and verification premises
//! are deliberately outside the preimage (PC-4, PC-7 and PC-12).

#[path="../primitive_review.rs"]
mod review;

use crate::{
    invalid,
    semantic_identity::{identity, SemanticFunction},
    Manifest, Result,
};
use serde_json::{json, Value};
use std::sync::OnceLock;

const REGISTRY: &str = "llmlang-primitive-contracts/v1";
const ERRNO: &str = "llmlang-libc-io-primitive/v1";
const GUARDED: &str = "llmlang-guarded-floating-provider/v1";
/// The active registration commits the signed LLMLang word in its own domain.
pub const SYSCALL_I64_SCHEMA: &str = "llmlang-linux-syscall-i64/v1";
pub const SYSCALL_I64_SIGNATURE: &str =
    "(number: USize, arg0: USize, arg1: USize, arg2: USize, arg3: USize, arg4: USize, arg5: USize) -> I64";

struct Registration {
    primitive: String,
    contract: String,
    reference: String,
    entry: Value,
    guarded_provider: Option<String>,
}

impl Registration {
    fn new(schema: &str, primitive: &str, contract: &str, entry: &Value) -> Result<Self> {
        crate::check_hash(contract)?;
        let hash = identity(
            "llmlang-primitive-contract/v1",
            &json!({
                "schema": schema, "primitive": primitive, "entry": entry,
            }),
        )?;
        Ok(Self {
            primitive: primitive.into(),
            contract: contract.into(),
            reference: format!("sha256:{hash}"),
            entry: entry.clone(),
            guarded_provider: None,
        })
    }

    fn outcome(&self) -> Result<&Value> {
        if self.guarded_provider.is_some() {
            return Ok(&self.entry["outcome"]);
        }
        let Some([outcome]) = self.entry["outcomes"].as_array().map(Vec::as_slice) else {
            return Err(invalid("expected one registered primitive outcome"));
        };
        Ok(outcome)
    }

    /// The current registered facts reference parameters by name. Keep their
    /// first occurrence in premise order, then outcome order (PC-2).
    fn parameters(&self) -> Result<Vec<&str>> {
        let mut names = Vec::new();
        let facts = self.entry["requires"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(self.entry["outcomes"].as_array().into_iter().flatten())
            .chain(self.entry.get("outcome"));
        for fact in facts {
            for value in fact
                .get("number")
                .into_iter()
                .chain(fact["words"].as_array().into_iter().flatten())
                .chain(fact.get("parameter"))
            {
                let name = value
                    .as_str()
                    .ok_or_else(|| invalid("invalid primitive parameter name"))?;
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        Ok(names)
    }
}

/// Evidence for the two scoped libc registrations, shared with the verifier.
pub fn errno_evidence(primitive: &str) -> Option<Value> {
    let (origin, nullable, lifetime) = match primitive {
        "builtin__libc_task_errno_slot" => ("task", true, "active task execution interval"),
        "builtin__libc_thread_errno_slot" => ("thread", false, "current OS thread"),
        _ => return None,
    };
    Some(json!({
        "operation": primitive.strip_prefix("builtin__")?, "slot_type": "C int",
        "origin": origin, "nullable": nullable, "lifetime": lifetime,
        "storage": "initialized and address-stable",
    }))
}

fn registrations() -> Result<&'static [Registration]> {
    static TABLE: OnceLock<std::result::Result<Vec<Registration>, String>> = OnceLock::new();
    TABLE
        .get_or_init(|| read_registry().map_err(|error| error.to_string()))
        .as_deref()
        .map_err(|error| invalid(format!("invalid primitive registry: {error}")))
}

fn read_registry() -> Result<Vec<Registration>> {
    let contracts: Vec<Value> = match std::env::var_os("VERILANG_PRIMITIVE_DECLARATIONS") {
        Some(path) => serde_json::from_slice(&std::fs::read(path)
            .map_err(|error| invalid(format!("cannot read primitive declarations: {error}")))?)?,
        None => Vec::new(),
    };
    let mut entries = Vec::new();
    for entry in &contracts {
        let primitive = entry["primitive"]
            .as_str()
            .ok_or_else(|| invalid("missing primitive"))?;
        let contract = entry["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing contract"))?;
        if primitive == "builtin__syscall" {
            let mut active = entry.clone();
            active["result"] = json!("I64");
            entries.push(Registration::new(SYSCALL_I64_SCHEMA, primitive, contract, &active)?);
        } else {
            entries.push(Registration::new(REGISTRY, primitive, contract, entry)?);
        }
    }
    // A guarded model describes the complete provider. Its key is only a
    // lookup key and its context-dependent proof digest never enters a body.
    if let Some(review) = review::selected().map_err(invalid)? {
        let registry:Value=serde_json::from_str(&review.contracts)?;
        if registry["schema"]!=REGISTRY {return Err(invalid("unknown primitive registry schema"))}
        let empty = serde_json::Map::new();
        let providers = match registry.get("floating_providers") {
            None => &empty,
            Some(value) => value.as_object().ok_or_else(|| invalid("invalid guarded models"))?,
        };
        for (implementation, entry) in providers {
            let contract = entry["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| invalid("missing contract"))?;
            let mut registration =
                Registration::new(GUARDED, "guarded_floating_provider", contract, entry)?;
            registration.guarded_provider = Some(implementation.clone());
            entries.push(registration);
        }
    }
    // The scoped models declare the empty function contract of the enabled
    // edition. Re-derive it without reading any contract from the package.
    let contract = crate::content_hash(
        "llmlang-server-contract-v3",
        &json!({
            "kind": "function", "state_signature": null, "rules": [],
            "language_version": crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "language_component_registry_digest": format!("sha256:{}", crate::language_component_registry_digest()),
        }),
    )?;
    for primitive in [
        "builtin__libc_thread_errno_slot",
        "builtin__libc_task_errno_slot",
    ] {
        let evidence = errno_evidence(primitive).expect("known errno operation");
        entries.push(Registration::new(ERRNO, primitive, &contract, &evidence)?);
    }
    let hosted: std::collections::BTreeMap<String, Value> =
        serde_json::from_str(include_str!("hosted_contracts.json"))?;
    for (name, model) in hosted {
        let signature = hosted_signature(&name).ok_or_else(|| invalid("unknown hosted primitive"))?;
        entries.push(Registration::new(hosted_schema(&name), &name, &contract,
            &json!({"signature": signature, "model": model}))?);
    }
    Ok(entries)
}

pub fn hosted_schema(name: &str) -> &'static str {
    if name.starts_with("builtin__atomic_") {
        "llmlang-atomic-primitive/v1"
    } else {
        "llmlang-host-thread-primitive/v1"
    }
}

pub fn hosted_signature(name: &str) -> Option<&'static str> {
    crate::named_function_text::PRIMITIVE_TAILS.into_iter()
        .find(|(n, _, _)| *n == name && ["builtin__atomic_", "builtin__task_", "builtin__thread_"]
            .iter().any(|prefix| n.starts_with(prefix)))
        .map(|(_, _, signature)| signature)
}

/// Primitive implementing the element count of a shared sequence.
pub const SEQUENCE_LENGTH: &str = "builtin__len";

/// Portable source operations use the declared prototype for both named
/// text and the typed primitive call. A package cannot add a registration.
pub(crate) const SOURCE_SIGNATURES: &[(&str, &str)] = &[
    (SEQUENCE_LENGTH, "<T>(value: Sequence<T>) -> USize"),
];

pub fn source_signature(name: &str) -> Option<&'static str> {
    SOURCE_SIGNATURES.iter().find(|(operation, _)| *operation == name).map(|(_, signature)| *signature)
}

pub const SOURCE: &str = "source_primitive";
pub const HOSTED: &str = "hosted_primitive";

pub fn check_typed_wrapper(body: &Value) -> Result<()> {
    let signature = match body["body"]["kind"].as_str() {
        Some(HOSTED) => hosted_signature,
        Some(SOURCE) => source_signature,
        _ => return Err(invalid("unknown typed primitive family")),
    };
    let reference = body["body"]["statements"][0]["value"]["reference"].as_str()
        .ok_or_else(|| invalid("missing typed primitive registration"))?;
    let row = registrations()?.iter().find(|r| r.reference == reference && signature(&r.primitive).is_some())
        .ok_or_else(|| invalid("unknown typed primitive registration"))?;
    wrapper_name(body, &row.contract)?;
    Ok(())
}

// The unified empty-contract trap has a language definition even on a
// toolchain without any native trap record. Preserve its existing wire
// reference domain. Historical nonempty contracts still need their entries.
fn language_trap() -> &'static Registration {
    static TRAP: OnceLock<Registration> = OnceLock::new();
    TRAP.get_or_init(|| {
        let contract = crate::canonical_ast::memory_read::plain_contract();
        let entry = json!({
            "primitive": "builtin__trap", "provided_contract_hash": contract,
            "requires": [], "outcomes": [{"kind": "aborts_process"}],
            "effects": ["terminate_process"],
        });
        Registration::new(REGISTRY, "builtin__trap", contract, &entry)
            .expect("fixed language trap declaration")
    })
}

fn named(primitive: &str, contract: &str) -> Result<&'static Registration> {
    let trap = language_trap();
    if primitive == trap.primitive && contract == trap.contract {
        return Ok(trap);
    }
    raw_registration(registrations()?, primitive, contract)
}

fn raw_registration<'a>(
    rows: &'a [Registration],
    primitive: &str,
    contract: &str,
) -> Result<&'a Registration> {
    let mut matches = rows.iter().filter(|row| {
        row.guarded_provider.is_none() && row.primitive == primitive && row.contract == contract
    });
    let entry = matches
        .next()
        .ok_or_else(|| invalid("no matching primitive registration"))?;
    if matches.any(|other| other.reference != entry.reference) {
        return Err(invalid("ambiguous primitive registration"));
    }
    Ok(entry)
}

fn by_reference(reference: &str, contract: &str) -> Result<&'static Registration> {
    let trap = language_trap();
    if contract == trap.contract && reference == trap.reference {
        return Ok(trap);
    }
    resolve_entry(registrations()?, reference, contract)
}

/// PC-4 and PC-5 apply to each referenced entry. A reader must be able to
/// author the same raw reference, even for a call nested inside a body.
/// Guarded models are selected by provider instead of the shared model name.
fn resolve_entry<'a>(
    rows: &'a [Registration],
    reference: &str,
    contract: &str,
) -> Result<&'a Registration> {
    let row = rows.iter().find(|row| row.reference == reference && row.contract == contract)
        .ok_or_else(|| invalid("primitive_call reference does not match a registered primitive and provided contract"))?;
    let trap = language_trap();
    if contract == trap.contract && row.primitive == trap.primitive && reference != trap.reference {
        return Err(invalid("trap reference differs from the language declaration"));
    }
    if row.guarded_provider.is_none() {
        return raw_registration(rows, &row.primitive, contract);
    }
    Ok(row)
}

/// Resolve the semantic reference of an exact raw primitive registration.
pub fn reference(primitive: &str, provided_contract_hash: &str) -> Result<String> {
    Ok(named(primitive, provided_contract_hash)?.reference.clone())
}

/// The entry committed to by a raw primitive's semantic reference.
pub fn registration(primitive: &str, provided_contract_hash: &str) -> Result<Value> {
    Ok(named(primitive, provided_contract_hash)?.entry.clone())
}

/// Resolve the semantic reference of a reviewed floating provider.
pub fn guarded_reference(implementation: &str) -> Result<String> {
    registrations()?
        .iter()
        .find(|row| row.guarded_provider.as_deref() == Some(implementation))
        .map(|row| row.reference.clone())
        .ok_or_else(|| invalid("unknown guarded floating provider"))
}

/// Re-derive the exact primitive selected by a stored reference and contract.
pub fn resolve(reference: &str, provided_contract_hash: &str) -> Result<&'static str> {
    Ok(&by_reference(reference, provided_contract_hash)?.primitive)
}

/// Build the canonical tail wrapper of a registered builtin operation.
pub fn wrapper_body(primitive: &str, provided_contract_hash: &str) -> Result<Value> {
    let row = named(primitive, provided_contract_hash)?;
    if let Some(signature) = hosted_signature(primitive).or_else(|| source_signature(primitive)) {
        let kind = if source_signature(primitive).is_some() {
            if row.outcome()?["kind"] != "source_operation"
                || row.outcome()?["operation"].as_str() != primitive.strip_prefix("builtin__")
            {
                return Err(invalid("source primitive differs from its operation contract"));
            }
            SOURCE
        } else { HOSTED };
        let typed = crate::signature::decode_signature(signature)?;
        let parameters: Vec<_> = typed["parameters"].as_array().unwrap().iter().map(|p| &p["type"]).collect();
        let arguments: Vec<_> = (0..parameters.len()).map(|id| json!({"kind":"binding", "id":id})).collect();
        return Ok(json!({
            "encoding_version": crate::canonical_ast::AST_ENCODING_VERSION,
            "body": {"kind": kind, "parameters": parameters, "result": typed["result"],
                "statements": [{"kind": "return", "value": {"kind": "primitive_call",
                    "reference": row.reference, "arguments": arguments, "result": typed["result"]}}]},
        }));
    }
    let parameters = row.parameters()?;
    let result = match primitive {
        "builtin__syscall"
            if row.outcome()?["kind"] == "raw_linux_syscall_result" && parameters.len() == 7 =>
        {
            "i64"
        }
        "builtin__trap" if row.outcome()?["kind"] == "aborts_process" && parameters.is_empty() => {
            "Never"
        }
        "builtin__libc_thread_errno_slot" | "builtin__libc_task_errno_slot" => "CMutPtr<I32>",
        _ => return Err(invalid("unsupported primitive wrapper registration")),
    };
    let mut node = json!({
        "kind": "primitive_call", "reference": row.reference,
        "result": if result == "Never" { "Unit" } else { result },
    });
    if !parameters.is_empty() {
        node["arguments"] = Value::Array(
            (0..parameters.len())
                .map(|id| json!({"kind": "binding", "id": id}))
                .collect(),
        );
    }
    Ok(json!({
        "encoding_version": crate::canonical_ast::AST_ENCODING_VERSION,
        "body": {"parameters": vec!["usize"; parameters.len()], "result": result,
            "statements": [{"kind": if result == "Never" { "discard" } else { "return" }, "value": node}]},
    }))
}

/// Return the primitive of a complete registered wrapper. Ordinary bodies
/// are not wrappers, even if a nested expression calls a primitive.
pub fn wrapper_name(body: &Value, provided_contract_hash: &str) -> Result<Option<&'static str>> {
    let wrapper = &body["body"];
    let tail = &wrapper["statements"][0]["value"];
    if wrapper["kind"] != HOSTED && wrapper["kind"] != SOURCE && !matches!(wrapper["result"].as_str(), Some("AbiResult" | "Never" | "CMutPtr<I32>"))
        && !(wrapper["result"] == "i64" && tail["kind"] == "primitive_call")
    {
        return Ok(None);
    }
    let reference = body["body"]["statements"][0]["value"]["reference"]
        .as_str()
        .ok_or_else(|| invalid("missing primitive wrapper reference"))?;
    let name = resolve(reference, provided_contract_hash)?;
    if wrapper_body(name, provided_contract_hash)? != *body {
        return Err(invalid(
            "primitive_call body does not match its registration",
        ));
    }
    Ok(Some(name))
}

/// Check ownership before combining the local rows of different packages.
pub fn contains_call(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(contains_call),
        Value::Object(fields) => {
            value["kind"] == "primitive_call" || fields.values().any(contains_call)
        }
        _ => false,
    }
}

/// Host policy is read once, before accepting raw operations. No manifest,
/// import, inferred interface name or serialized server state can grant it.
/// The grant controls access only. Registration, signature, effect, target
/// and evidence checks remain mandatory for every selected operation.
pub fn authority() -> Option<&'static str> {
    static SLOT: OnceLock<Option<String>> = OnceLock::new();
    SLOT.get_or_init(|| {
        std::env::var("LLMLANG_PRIMITIVE_AUTHORITY").ok().filter(|slot| {
            slot.split('.').all(|part| syn::parse_str::<syn::Ident>(part)
                .is_ok_and(|ident| ident == part))
        })
    }).as_deref()
}

pub fn authorized_owner(owner: &str) -> bool {
    authority() == Some(owner)
}

/// Qualified spelling of a registered operation in the host-selected slot.
pub fn operation_source(operation: &str) -> Option<String> {
    Some(format!("{}::{operation}", authority()?.replace('.', "::")))
}

/// Classify qualified source syntax for checking callback scopes before
/// linking. This does not authorize a call or supply a default binding.
pub fn operation_path(path: &str) -> Option<&str> {
    let (owner, operation) = path.rsplit_once("::")?;
    authorized_owner(&owner.replace("::", ".")).then_some(operation)
}

pub(crate) fn check_owner(body: &Value, package_name: Option<&str>) -> Result<()> {
    if contains_call(body) && !package_name.is_some_and(authorized_owner) {
        return Err(invalid(
            "primitive_call requires an operator-authorized provider",
        ));
    }
    Ok(())
}

/// Resolve a selected wrapper against both its provider's retained declaration
/// and the registered prototype. The caller checks catalog scope and ownership.
pub fn selected_wrapper(
    manifest: &Manifest, function: &SemanticFunction, declaration: &str,
) -> Result<&'static str> {
    crate::resolve_function_signature(manifest, &function.function_signature_hash, declaration)?;
    let name = wrapper_name(&function.canonical_body, &function.provided_contract_hash)?
        .ok_or_else(|| invalid("selected implementation is not a registered wrapper"))?;
    check_function(manifest, function)?;
    Ok(name)
}

/// PC-2/4/5/8/11. Check identities and signatures against toolchain
/// registrations on both sides of the wire. The owner is available only
/// at graph admission. Availability on a concrete target is a build check.
pub(crate) fn check_function(manifest: &Manifest, function: &SemanticFunction) -> Result<()> {
    let body = &function.canonical_body;
    if !contains_call(body) {
        return Ok(());
    }
    if manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return Err(invalid(
            "primitive_call is disabled for this language edition",
        ));
    }
    let contract = &function.provided_contract_hash;
    let signature = if let Some(name) = wrapper_name(body, contract)? {
        let registration = named(name, contract)?;
        let parameters = registration
            .parameters()?
            .into_iter()
            .map(|name| format!("{name}: USize"))
            .collect::<Vec<_>>()
            .join(", ");
        if let Some(signature) = source_signature(name) {
            if !function.arch.is_empty() || !function.os.is_empty() || function.named_text.is_none() {
                return Err(invalid("source primitive requires portable named scope"));
            }
            signature.to_owned()
        } else if let Some(signature) = hosted_signature(name) {
            if function.arch != "x86_64" || function.os != "linux" || function.named_text.is_none() {
                return Err(invalid("hosted primitive requires named Linux x86-64 scope"));
            }
            signature.to_owned()
        } else if name == "builtin__syscall" {
            if function.arch != "x86_64" || function.os != "linux" {
                return Err(invalid("the I64 syscall primitive wrapper requires Linux x86-64 scope"));
            }
            SYSCALL_I64_SIGNATURE.to_owned()
        } else {
            let result = body["body"]["result"].as_str().expect("checked wrapper");
            format!("({parameters}) -> {result}")
        }
    } else {
        // The remaining registered outcomes have one floating input. An
        // ordinary observable trap discard may also occur inside a body.
        return check_calls(&body["body"], manifest, function);
    };
    crate::resolve_function_signature(manifest, &function.function_signature_hash, &signature)
        .map_err(|_| invalid("primitive_call wrapper does not match the registered signature"))?;
    Ok(())
}

fn check_calls(value: &Value, manifest: &Manifest, function: &SemanticFunction) -> Result<()> {
    match value {
        Value::Array(items) => {
            for item in items {
                check_calls(item, manifest, function)?;
            }
        }
        Value::Object(fields) => {
            if value["kind"] == "primitive_call" {
                let reference = value["reference"]
                    .as_str()
                    .ok_or_else(|| invalid("missing primitive reference"))?;
                let row = by_reference(reference, &function.provided_contract_hash)?;
                let outcome = row.outcome()?;
                if row.primitive == "builtin__trap"
                    && outcome["kind"] == "aborts_process"
                    && value["result"] == "Unit"
                    && value.get("operand").is_none()
                    && value.get("arguments").is_none()
                {
                    return Ok(());
                }
                check_float_call(value, outcome, row, manifest, function)?;
            }
            for child in fields.values() {
                check_calls(child, manifest, function)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn check_float_call(
    node: &Value,
    outcome: &Value,
    row: &Registration,
    manifest: &Manifest,
    function: &SemanticFunction,
) -> Result<()> {
    let body = &function.canonical_body["body"];
    let Some([parameter]) = body["parameters"].as_array().map(Vec::as_slice) else {
        return Err(invalid("floating primitive_call requires one parameter"));
    };
    let ty = parameter
        .as_str()
        .and_then(crate::float_literal::FloatType::from_wire_name)
        .ok_or_else(|| invalid("primitive_call requires a floating parameter"))?;
    let input = ty.canonical_annotation();
    let result = match outcome["kind"].as_str() {
        Some("floating_square_root") => input,
        Some("source_operation") => {
            let operation = outcome["operation"].as_str().unwrap_or_default();
            let (op, format) = operation
                .rsplit_once('_')
                .ok_or_else(|| invalid("unsupported primitive_call outcome"))?;
            let format = crate::float_literal::FloatType::parse(&format.to_ascii_uppercase())
                .ok_or_else(|| invalid("unsupported primitive_call float format"))?;
            match op {
                "abs" if ty == format => input,
                "is_finite" | "is_nan" if ty == format => "Bool",
                "from_f32" if input == "F32" => format.canonical_annotation(),
                "to_f32" if ty == format => "F32",
                _ => return Err(invalid("unsupported primitive_call operand or outcome")),
            }
        }
        _ => return Err(invalid("unsupported primitive_call outcome")),
    };
    let parameters = row.parameters()?;
    let name = match parameters.as_slice() {
        [name] => *name,
        [] if outcome["kind"] == "source_operation" => "value",
        _ => return Err(invalid("invalid floating primitive parameter count")),
    };
    let signature = format!("({name}: {input}) -> {result}");
    crate::resolve_function_signature(manifest, &function.function_signature_hash, &signature)
        .map_err(|_| invalid("floating primitive_call signature mismatch"))?;
    if node["operand"] != json!({"kind": "binding", "id": 0})
        || node.get("arguments").is_some()
        || node["result"] != result.to_ascii_lowercase()
        || body["result"] != node["result"]
    {
        return Err(invalid(
            "floating primitive_call operand or result mismatch",
        ));
    }
    Ok(())
}

#[test]
fn reading_a_raw_call_requires_the_same_unambiguous_local_registration() {
    let contract = crate::canonical_ast::memory_read::plain_contract();
    let operation = "builtin__sample";
    let entry = |name: &str, effect: &str| {
        let facts = json!({
            "primitive": name, "provided_contract_hash": contract, "requires": [],
            "outcomes": [{"kind": "source_operation", "operation": "sample"}],
            "effects": [effect],
        });
        Registration::new(REGISTRY, name, contract, &facts).unwrap()
    };
    let writer = entry(operation, "observe");
    let read = |rows: &[Registration]| {
        resolve_entry(rows, &writer.reference, contract).map(|row| row.entry.clone())
    };
    assert!(read(&[]).is_err());
    assert!(read(&[entry(operation, "update")]).is_err());
    let mut reader = vec![entry("builtin__other", "observe"), entry(operation, "observe")];
    assert_eq!(read(&reader).unwrap(), writer.entry);
    reader.push(entry(operation, "update"));
    assert!(read(&reader).is_err());
    reader.reverse();
    assert!(read(&reader).is_err());
}
