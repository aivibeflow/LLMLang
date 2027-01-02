//! Canonical function signature text and its language-versioned identity.

pub(crate) mod size;

use super::{invalid, Manifest, Package, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

/// A canonical signature decoded to ordered typed parameters and result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(transparent)]
pub struct FunctionSignature {
    pub typed: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CallableKind {
    #[default]
    Synchronous,
    Async,
    Suspending,
}

/// Render canonical signature text for a resolved signature.
/// Exact capability used by the first read-only managed-region signature profile.
pub struct ManagedReadType<'a> {
    pub domain: &'a str,
    pub record: &'a str,
    pub mapping: &'a serde_json::Map<String, Value>,
    pub owned: bool,
}

pub fn managed_read_type(kind: &Value) -> Result<Option<ManagedReadType<'_>>> {
    let Some(region) = kind.get("managed_region") else { return Ok(None) };
    let invalid_type = || invalid("managed read type requires a shared or owned mode and exact domain, record and role_mapping");
    let exact = |value: &Value| value.as_str().is_some_and(|pin| super::check_hash(pin).is_ok());
    if kind.as_object().is_none_or(|fields| fields.len() != 1)
        || region.as_object().is_none_or(|fields| fields.len() != 4)
        || !matches!(region["mode"].as_str(), Some("shared" | "owned"))
        || !exact(&region["domain_contract_hash"])
        || region["record"].as_object().is_none_or(|fields| fields.len() != 1)
        || !exact(&region["record"]["struct_impl_hash"])
    {
        return Err(invalid_type());
    }
    let mapping = region["role_mapping"].as_object().filter(|mapping| {
        !mapping.is_empty() && mapping.iter().all(|(role, member)| {
            super::structure::identifier(role)
                && member.as_str().is_some_and(super::structure::identifier)
        })
    }).ok_or_else(invalid_type)?;
    check_distinct_managed_members(mapping)?;
    Ok(Some(ManagedReadType {
        domain: region["domain_contract_hash"].as_str().unwrap(),
        record: region["record"]["struct_impl_hash"].as_str().unwrap(),
        mapping,
        owned: region["mode"] == "owned",
    }))
}

/// The optional owned result of a closed managed-region admission.
pub fn managed_option_type(kind: &Value) -> Result<Option<ManagedReadType<'_>>> {
    let Some(value) = kind.get("option") else { return Ok(None) };
    let Some(handle) = managed_read_type(value)? else { return Ok(None) };
    if kind.as_object().is_none_or(|fields| fields.len() != 1) || !handle.owned {
        return Err(invalid("a managed optional result requires one owned region type"));
    }
    Ok(Some(handle))
}

fn contains_managed_region(kind: &Value) -> bool {
    match kind {
        Value::Object(fields) => fields.contains_key("managed_region")
            || fields.values().any(contains_managed_region),
        Value::Array(values) => values.iter().any(contains_managed_region),
        _ => false,
    }
}

fn check_distinct_managed_members(mapping: &serde_json::Map<String, Value>) -> Result<()> {
    let mut members = BTreeSet::new();
    if mapping.values().filter_map(Value::as_str).any(|member| !members.insert(member)) {
        return Err(invalid("managed region roles must map to distinct record members"));
    }
    Ok(())
}

fn check_rendered_managed_mappings(kind: &Value) -> Result<()> {
    if let Some(mapping) = kind.pointer("/managed_region/role_mapping").and_then(Value::as_object) {
        check_distinct_managed_members(mapping)?;
    }
    match kind {
        Value::Object(fields) => fields.values().try_for_each(check_rendered_managed_mappings),
        Value::Array(items) => items.iter().try_for_each(check_rendered_managed_mappings),
        _ => Ok(()),
    }
}

pub fn function_signature_text(typed: &Value) -> Result<String> {
    signature_text_for(typed, super::CALLABLE_EFFECTS_LANGUAGE_VERSION)
}

fn signature_text_for(typed: &Value, edition: &str) -> Result<String> {
    render_signature(typed, type_text, edition == super::CALLABLE_EFFECTS_LANGUAGE_VERSION)
}

fn render_signature(
    typed: &Value,
    render: fn(&Value) -> Result<String>,
    buffer_parameters: bool,
) -> Result<String> {
    let fields = typed
        .as_object()
        .filter(|fields| fields.keys().all(|key| {
            matches!(key.as_str(), "parameters" | "result" | "type_parameters" | "callable_kind" | "safety")
        }))
        .ok_or_else(|| invalid("expected ordered parameters and a function result"))?;
    let parameters = fields
        .get("parameters")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("function signature parameters must be ordered"))?;
    let result = fields
        .get("result")
        .ok_or_else(|| invalid("missing function result"))?;
    let mut names = BTreeSet::new();
    let mut entries = Vec::new();
    for parameter in parameters {
        let fields = parameter
            .as_object()
            .filter(|fields| fields.len() == 2)
            .ok_or_else(|| invalid("expected parameter name and type"))?;
        let name = fields
            .get("name")
            .and_then(Value::as_str)
            .filter(|name| identifier(name))
            .ok_or_else(|| invalid("invalid parameter name"))?;
        let kind = fields
            .get("type")
            .ok_or_else(|| invalid("missing parameter type"))?;
        if !names.insert(name) {
            return Err(invalid("duplicate function parameter"));
        }
        // An extent names another parameter, even when spelled like a type.
        let text = match kind.as_str() {
            Some(ty) if buffer_parameters && direct_buffer_parameter(ty).is_some() => ty.to_owned(),
            _ => render(kind)?,
        };
        entries.push(format!("{name}: {text}"));
    }
    let prefix = if let Some(parameters) = fields.get("type_parameters") {
        let parameters = parameters
            .as_array()
            .filter(|items| !items.is_empty())
            .ok_or_else(|| invalid("empty type parameter list"))?;
        let mut unique = BTreeSet::new();
        let mut names = Vec::new();
        for parameter in parameters {
            let name = parameter
                .as_str()
                .filter(|name| identifier(name))
                .filter(|name| unique.insert(*name))
                .ok_or_else(|| invalid("invalid or duplicate type parameter"))?;
            names.push(name);
        }
        format!("<{}>", names.join(", "))
    } else {
        String::new()
    };
    let (modifier, effect) = match fields.get("callable_kind") {
        None => ("", ""),
        Some(kind) if kind == "async" => ("async ", ""),
        Some(kind) if kind == "suspending" => ("", " effects(suspends)"),
        Some(kind) if kind == "movable_suspending" => ("", " effects(suspends, movable)"),
        _ => return Err(invalid("invalid callable kind")),
    };
    let safety = match fields.get("safety").map(Value::as_str) {
        None => "",
        Some(Some("safe")) => "safe ",
        Some(Some("unsafe")) => "unsafe ",
        _ => return Err(invalid("invalid callable safety")),
    };
    Ok(format!(
        "{safety}{modifier}{prefix}({}) -> {}{effect}",
        entries.join(", "),
        render(result)?
    ))
}

fn identifier(value: &str) -> bool {
    let mut chars = value.bytes();
    chars
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && chars.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn bare_type(value: &str) -> bool {
    value
        .as_bytes()
        .first()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_.:<>-,".contains(&byte))
}

/// Split a type into original fragments and type words. A qualified
/// structure operand is a declaration name even when a component happens
/// to spell a built-in type. Keep it intact during size normalization.
fn type_tokens(text: &str) -> impl Iterator<Item = (&str, &str)> {
    fn separator(c: char) -> bool {
        !c.is_ascii_alphanumeric() && c != '_'
    }
    let mut structure = false;
    text.split_inclusive(['<', '>', ',']).flat_map(move |part| {
        let name = structure && part.strip_suffix('>').is_some_and(crate::structure::qualified_name);
        structure = matches!(part.trim_start(), "Structure<" | crate::signature_bindings::SPELLING);
        part.split_inclusive(separator).map(move |token| {
            let word = if name { "" } else { token.trim_end_matches(separator) };
            (token, word)
        })
    })
}

fn type_text(kind: &Value) -> Result<String> {
    if kind.as_str().is_some_and(|name| {
        type_tokens(name)
            .any(|(_, part)| {
                matches!(
                    part,
                    "UI8"
                        | "UI16"
                        | "UI32"
                        | "UI64"
                        | "ui8"
                        | "ui16"
                        | "ui32"
                        | "ui64"
                        | "u8"
                        | "u16"
                        | "u32"
                        | "u64"
                )
            })
    }) {
        return Err(invalid(
            "unsigned integer types in signatures are spelled U8, U16, U32, or U64",
        ));
    }
    if matches!(kind.as_str(), Some("i64" | "bool")) {
        return Err(invalid("scalar signature types are spelled I64 and Bool"));
    }
    check_rendered_managed_mappings(kind)?;
    render_type(kind)
}

fn render_type(kind: &Value) -> Result<String> {
    if let Some(name) = kind.as_str().filter(|name| bare_type(name)) {
        return Ok(name.into());
    }
    if !kind.is_object() && !kind.is_array() && kind.as_str().is_none_or(str::is_empty) {
        return Err(invalid("invalid function type"));
    }
    let mut bytes = Vec::new();
    super::record::canonical_json(kind, &mut bytes)?;
    Ok(String::from_utf8(bytes).expect("JSON is UTF-8"))
}

pub(super) fn read_type(input: &mut &str) -> Result<Value> {
    if input.starts_with(['{', '[', '"']) {
        let mut value = serde_json::Deserializer::from_str(input).into_iter::<Value>();
        let decoded = value
            .next()
            .transpose()?
            .ok_or_else(|| invalid("missing function type"))?;
        *input = &input[value.byte_offset()..];
        return Ok(decoded);
    }
    let mut depth = 0u32;
    let mut end = input.len();
    for (index, byte) in input.bytes().enumerate() {
        match byte {
            b'<' => depth += 1,
            b'>' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid("unbalanced type arguments"))?
            }
            b',' | b')' if depth == 0 => {
                end = index;
                break;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err(invalid("unbalanced type arguments"));
    }
    let (kind, rest) = input.split_at(end);
    if !bare_type(kind) {
        return Err(invalid("invalid function type"));
    }
    *input = rest;
    Ok(json!(kind))
}

/// Parse canonical signature text under its owning package language definition.
pub fn parse_function_signature(manifest: &Manifest, text: &str) -> Result<FunctionSignature> {
    super::check_manifest(manifest, super::SUPPORTED_LANGUAGE_VERSIONS)?;
    let typed = decode_signature(text)?;
    if signature_text_for(&typed, &manifest.language_version)? != text {
        return Err(invalid("noncanonical function signature text"));
    }
    check_signature_types(manifest, &typed)?;
    Ok(FunctionSignature { typed })
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum NamedType {
    Structure,
    Enum,
}

fn named_type(name: &str) -> bool {
    // Pinned callback operands are already resolved. Only the complete
    // registry spelling may bypass ordinary source-name elaboration.
    (name.contains("Structure<") || name.contains("Enum<"))
        && super::c_function_type(super::CALLABLE_EFFECTS_LANGUAGE_VERSION, name).is_none()
}

fn map_type_names(value: &mut Value, map: &mut impl FnMut(NamedType, &str) -> Result<Option<Value>>) -> Result<()> {
    match value {
        Value::String(name) if name.starts_with(crate::signature_bindings::SPELLING) => {
            *value = json!({"structure_name": crate::signature_bindings::qualified(name)?});
        }
        Value::String(name) if name.starts_with("Result<") && named_type(name) => {
            let arguments = name.strip_prefix("Result<").and_then(|name| name.strip_suffix('>'))
                .ok_or_else(|| invalid("invalid Result type descriptor"))?;
            let mut input = arguments;
            let success = read_type(&mut input)?;
            let mut input = input.strip_prefix(',')
                .ok_or_else(|| invalid("Result requires two type arguments"))?;
            let error = read_type(&mut input)?;
            if !input.is_empty() {
                return Err(invalid("Result requires two type arguments"));
            }
            *value = json!({"result": [success, error]});
            map_type_names(value, map)?;
        }
        Value::String(name) if named_type(name) => {
            let (category, name) = name.strip_prefix("Structure<")
                .map(|name| (NamedType::Structure, name))
                .or_else(|| name.strip_prefix("Enum<").map(|name| (NamedType::Enum, name)))
                .ok_or_else(|| invalid("use Structure<package.Name> or Enum<package.Name> as a complete type descriptor"))?;
            let name = name.strip_suffix('>')
                .filter(|name| super::structure::qualified_name(name))
                .ok_or_else(|| invalid("named type requires a qualified declaration name"))?;
            if let Some(resolved) = map(category, name)? {
                *value = resolved;
            }
        }
        Value::Array(values) => {
            for value in values {
                map_type_names(value, map)?;
            }
        }
        Value::Object(fields) => {
            for value in fields.values_mut() {
                map_type_names(value, map)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// List names whose selected record bindings must exist at signature authoring.
pub fn authored_structure_names(text: &str) -> Result<BTreeSet<String>> {
    authored_names(text, NamedType::Structure)
}

/// List enum constant declarations needed by an authored signature.
pub fn authored_constant_names(text: &str) -> Result<BTreeSet<String>> {
    authored_names(text, NamedType::Enum)
}

fn authored_names(text: &str, category: NamedType) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    if named_type(text) {
        map_type_names(&mut decode_signature(text)?, &mut |kind, name| {
            if kind == category {
                names.insert(name.to_owned());
            }
            Ok(None)
        })?;
    }
    Ok(names)
}

/// Resolve authored names to declaration or type hashes under the owning edition.
pub fn parse_authored_function_signature(
    manifest: &Manifest, text: &str, resolve: impl FnMut(&str) -> Result<String>,
) -> Result<FunctionSignature> {
    parse_authored_function_signature_with_constants(manifest, text, resolve, |name| {
        Err(invalid(format!("no enum declaration {name}")))
    })
}

pub fn parse_authored_function_signature_with_constants(
    manifest: &Manifest,
    text: &str,
    mut resolve_structure: impl FnMut(&str) -> Result<String>,
    mut resolve_constant: impl FnMut(&str) -> Result<String>,
) -> Result<FunctionSignature> {
    if !named_type(text) && !text.contains(crate::signature_bindings::SPELLING) {
        return parse_function_signature(manifest, text);
    }
    super::check_manifest(manifest, super::SUPPORTED_LANGUAGE_VERSIONS)?;
    let mut typed = decode_signature(text)?;
    if signature_text_for(&typed, &manifest.language_version)? != text {
        return Err(invalid("noncanonical function signature text"));
    }
    map_type_names(&mut typed, &mut |kind, name| Ok(Some(match kind {
        NamedType::Structure if manifest.language_version == super::CALLABLE_EFFECTS_LANGUAGE_VERSION => {
            json!({"struct_impl_hash": resolve_structure(name)?})
        }
        NamedType::Structure if manifest.language_version == super::EXACT_LAYOUTS_LANGUAGE_VERSION => {
            json!({"type_hash": resolve_structure(name)?})
        }
        NamedType::Enum if super::constant::supports(&manifest.language_version) => {
            json!({"constant_hash": resolve_constant(name)?})
        }
        _ => return Err(invalid("named type is unavailable in this language edition")),
    })))?;
    check_signature_types(manifest, &typed)?;
    Ok(FunctionSignature { typed })
}

pub(crate) fn decode_signature(text: &str) -> Result<Value> {
    let (text, safety) = if let Some(rest) = text.strip_prefix("safe ") {
        (rest, Some("safe"))
    } else if let Some(rest) = text.strip_prefix("unsafe ") {
        (rest, Some("unsafe"))
    } else {
        (text, None)
    };
    let (text, is_async) = text.strip_prefix("async ").map_or((text, false), |rest| (rest, true));
    let (text, suspension) = if let Some(rest) = text.strip_suffix(" effects(suspends, movable)") {
        (rest, Some("movable_suspending"))
    } else {
        text.strip_suffix(" effects(suspends)").map_or((text, None), |rest| (rest, Some("suspending")))
    };
    if is_async && suspension.is_some() {
        return Err(invalid("an async signature cannot declare the stackful suspension effect"));
    }
    let (type_parameters, body) = if let Some(generic) = text.strip_prefix('<') {
        let (parameters, body) = generic
            .split_once('>')
            .ok_or_else(|| invalid("expected type parameters"))?;
        (Some(parameters.split(", ").collect::<Vec<_>>()), body)
    } else {
        (None, text)
    };
    let mut input = body
        .strip_prefix('(')
        .ok_or_else(|| invalid("function signature requires a parameter list"))?;
    let mut parameters = Vec::new();
    if !input.starts_with(')') {
        loop {
            let (name, rest) = input
                .split_once(": ")
                .ok_or_else(|| invalid("missing parameter type"))?;
            input = rest;
            let kind = read_type(&mut input)?;
            parameters.push(json!({"name": name, "type": kind}));
            match input.strip_prefix(", ") {
                Some(rest) => input = rest,
                None => break,
            }
        }
    }
    input = input
        .strip_prefix(") -> ")
        .ok_or_else(|| invalid("missing function result"))?;
    let result = read_type(&mut input)?;
    let mut typed = json!({"parameters": parameters, "result": result});
    if let Some(safety) = safety {
        typed["safety"] = json!(safety);
    }
    if let Some(type_parameters) = type_parameters {
        typed["type_parameters"] = json!(type_parameters);
    }
    if is_async {
        typed["callable_kind"] = json!("async");
    } else if let Some(suspension) = suspension {
        typed["callable_kind"] = json!(suspension);
    }
    if !input.is_empty() {
        return Err(invalid("noncanonical function signature text"));
    }
    Ok(typed)
}

/// Search type tokens without interpreting managed record members as types.
/// A validated handle contains only a mode, exact pins and member identifiers.
fn contains_type_name(kind: &Value, predicate: fn(&str) -> bool) -> bool {
    match kind {
        Value::String(name) => type_tokens(name).any(|(_, word)| predicate(word)),
        Value::Array(values) => values.iter().any(|value| contains_type_name(value, predicate)),
        Value::Object(_) if crate::signature_bindings::structure_name(kind).is_some()
            || matches!(managed_read_type(kind), Ok(Some(_))) => false,
        Value::Object(fields) => fields.values().any(|value| contains_type_name(value, predicate)),
        _ => false,
    }
}

fn check_signature_types(manifest: &Manifest, typed: &Value) -> Result<()> {
    crate::checked_callback::check_signature(manifest, typed)?;
    if !crate::signature_bindings::declared_names(typed)?.is_empty()
        && manifest.language_version != super::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(invalid("structure names require a callable-effects interface"));
    }
    fn contains_cancel_request(kind: &Value) -> bool {
        contains_type_name(kind, |name| name == "MovableFiberCancelRequestRef")
    }

    fn channel_borrow(kind: &str) -> bool {
        matches!(kind, "TaskChannelSenderI64Mut" | "TaskChannelReceiverI64Mut"
            | "TaskChannelSenderCancelTokenMut" | "TaskChannelReceiverCancelTokenMut")
    }

    fn mutex_borrow(kind: &str) -> bool {
        kind == "TaskMutexI64Ref"
    }

    fn condition_borrow(kind: &str) -> bool {
        kind == "TaskConditionI64Ref"
    }

    fn validate_constant_references(kind: &Value, supported: bool) -> Result<()> {
        match kind {
            Value::String(name) if name.contains("Enum<") => {
                return Err(invalid("canonical signatures require exact enum references"));
            }
            Value::Object(fields) => {
                if let Some(pin) = fields.get("constant_hash") {
                    if !supported || fields.len() != 1
                        || !pin.as_str().is_some_and(|pin| super::check_hash(pin).is_ok())
                    {
                        return Err(invalid("invalid exact enum type reference"));
                    }
                }
                fields.values().try_for_each(|kind| validate_constant_references(kind, supported))?;
            }
            Value::Array(values) => {
                values.iter().try_for_each(|kind| validate_constant_references(kind, supported))?;
            }
            _ => {}
        }
        Ok(())
    }

    fn validate_structure_references(
        kind: &Value,
        record_types: bool,
        exact_layouts: bool,
        direct: bool,
    ) -> Result<()> {
        match kind {
            Value::String(_) if (!direct || exact_layouts) && crate::callback_records(kind).next().is_some() => {
                return Err(invalid("aggregate C callbacks require direct callable-effects slots"));
            }
            Value::String(name) if record_types && named_type(name) => {
                return Err(invalid("canonical signatures require exact named type references"));
            }
            Value::Object(fields) => {
                if record_types {
                    if let Some(result) = fields.get("result") {
                        if fields.len() != 1 || !result.as_array().is_some_and(|items| items.len() == 2) {
                            return Err(invalid("Result requires two type arguments"));
                        }
                    }
                    if let Some(slice) = fields.get("slice") {
                        if fields.len() != 1 || slice != "U8" {
                            return Err(invalid("unsupported slice element type"));
                        }
                    }
                }
                if let Some(pin) = fields.get("type_hash") {
                    if !exact_layouts || fields.len() != 1
                        || !pin.as_str().is_some_and(super::structure::exact_digest)
                    {
                        return Err(invalid("invalid exact structure type reference"));
                    }
                }
                if let Some(pin) = fields.get("struct_impl_hash") {
                    if exact_layouts {
                        return Err(invalid("exact-layout signatures require type hashes"));
                    }
                    if record_types && (fields.len() != 1
                        || !pin.as_str().is_some_and(super::structure::exact_digest))
                    {
                        return Err(invalid("invalid exact named type reference"));
                    }
                }
                if exact_layouts && fields.get("type").is_some_and(|kind| kind.get("type_hash").is_some())
                    && super::structure::exact_receiver_type(kind).is_none()
                {
                    return Err(invalid("borrowed exact structure types require shared or exclusive mode"));
                }
                for value in fields.values() {
                    validate_structure_references(value, record_types, exact_layouts, false)?;
                }
            }
            Value::Array(values) => {
                for value in values {
                    validate_structure_references(value, record_types, exact_layouts, false)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    let exact_layouts = manifest.language_version == super::EXACT_LAYOUTS_LANGUAGE_VERSION;
    let native_type_edition = if exact_layouts {
        super::CALLABLE_EFFECTS_LANGUAGE_VERSION
    } else {
        &manifest.language_version
    };
    let callable_effects = native_type_edition == super::CALLABLE_EFFECTS_LANGUAGE_VERSION;
    if typed.get("safety").is_some() {
        if !callable_effects
            || typed.get("callable_kind").is_some()
        {
            return Err(invalid("explicit callable safety requires a synchronous callable-effects signature"));
        }
        if typed["safety"] == "safe"
            && (typed["result"] == "AbiResult"
                || super::c_pointer_signature(native_type_edition, typed))
        {
            return Err(invalid("raw C pointer or kernel ABI signatures cannot be explicitly safe"));
        }
    }
    if typed.get("callable_kind").is_some()
        && !callable_effects
    {
        return Err(invalid(format!(
            "callable effects are unavailable in LLMLang {}",
            manifest.language_version
        )));
    }
    let parameters = typed["parameters"]
        .as_array()
        .expect("canonical parameters");
    if contains_managed_region(typed) {
        let invalid_projection = || invalid(
            "a managed region read requires a synchronous projection of one region to a scalar or record",
        );
        let result = &typed["result"];
        let factory = managed_option_type(result)?.is_some();
        if manifest.language_version != super::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || typed.get("callable_kind").is_some()
            || typed.get("type_parameters").is_some()
            || typed["safety"] == "unsafe"
        {
            return Err(invalid_projection());
        }
        if factory {
            if !parameters.is_empty() {
                return Err(invalid("a managed region factory takes no parameters"));
            }
        } else {
            let [parameter] = parameters.as_slice() else {
                return Err(invalid("a managed projection requires one exact region parameter"));
            };
            let Some(handle) = managed_read_type(&parameter["type"])? else {
                return Err(invalid_projection());
            };
            if managed_read_type(result)?.is_some() {
                if !handle.owned {
                    return Err(invalid_projection());
                }
                if result != &parameter["type"] {
                    return Err(invalid("a managed result requires an identical owned region parameter"));
                }
            } else {
                let scalar = matches!(result.as_str(), Some("I64" | "U64" | "Bool"));
                if handle.owned && !scalar {
                    return Err(invalid("a managed region read with an owned handle must return a scalar"));
                }
                if !scalar && result.get("struct_impl_hash").is_none() {
                    return Err(invalid_projection());
                }
            }
        }
    }
    if callable_effects {
        for (index, parameter) in parameters.iter().enumerate() {
            if parameter["name"] != "self" {
                continue;
            }
            let receiver = if exact_layouts {
                super::structure::exact_receiver_type(&parameter["type"])
            } else {
                super::structure::receiver_type(&parameter["type"])
            };
            let ty = &parameter["type"];
            let deferred = ty.get("structure_name").is_some()
                || (ty.get("borrow").is_some() && ty["type"].get("structure_name").is_some());
            if index != 0 || (receiver.is_none() && !deferred) {
                return Err(invalid("self must be the first parameter with an owned or borrowed structure type"));
            }
        }
    }
    if let Some((super::SimdType::ReadBlock | super::SimdType::WriteBlock, _, _)) = typed["result"]
        .as_str()
        .and_then(|name| super::simd_type(native_type_edition, name))
    {
        return Err(invalid("SIMD block borrows are parameter types"));
    }
    if callable_effects
        && typed["result"] == "TaskCancelRef"
    {
        return Err(invalid("task cancellation control borrows are parameter types"));
    }
    if callable_effects
        && typed["result"] == "TaskCompletionRef"
    {
        return Err(invalid("task completion view borrows are parameter types"));
    }
    let parameter_types = || parameters.iter().map(|parameter| &parameter["type"]).filter(|kind| {
        manifest.language_version != super::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || kind.as_str().and_then(direct_buffer_parameter).is_none()
    });
    if callable_effects
        && (contains_cancel_request(&typed["result"]) || parameter_types().any(|kind| {
            contains_cancel_request(kind)
                && (kind != "MovableFiberCancelRequestRef" || typed.get("callable_kind").is_some())
        }))
    {
        return Err(invalid("movable fiber cancellation request borrows are synchronous parameter types"));
    }
    if callable_effects {
        for (is_borrow, name) in [
            (channel_borrow as fn(&str) -> bool, "task channel"),
            (mutex_borrow, "task mutex"),
            (condition_borrow, "task condition"),
        ] {
            if contains_type_name(&typed["result"], is_borrow) || parameter_types().any(|kind| {
                contains_type_name(kind, is_borrow) && !kind.as_str().is_some_and(is_borrow)
            }) {
                return Err(invalid(format!("{name} borrows are direct parameter types")));
            }
        }
    }
    if matches!(typed["result"].as_str().and_then(|name| super::atomic_type(native_type_edition, name)),
        Some((super::AtomicType::Borrow, _))
    ) {
        return Err(invalid("atomic borrows are parameter types"));
    }
    for kind in parameter_types().chain([&typed["result"]]) {
        // The complete managed shape and its two pins were checked above.
        // Role names such as "result" or "constant_hash" are identifiers.
        if managed_read_type(kind)?.is_some() || managed_option_type(kind)?.is_some() {
            continue;
        }
        validate_constant_references(kind, super::constant::supports(&manifest.language_version))?;
        validate_structure_references(kind, callable_effects, exact_layouts, true)?;
        let Some(kind) = kind.as_str() else { continue };
        if kind.split(['<', '>', ',']).any(|name| name == "CFunction" || super::c_pointer_constructor(name)) {
            if !super::is_c_indirect_type(native_type_edition, kind) {
                let name = if kind.starts_with("CFunction") { "C function pointer" } else { "C pointer" };
                return Err(invalid(format!("unsupported {name} type {kind} in LLMLang {}", manifest.language_version)));
            }
            if typed.get("callable_kind").is_some() {
                return Err(invalid("C pointer signatures require a synchronous function"));
            }
        }
        if kind == "AtomicOrder" && !callable_effects {
            return Err(invalid("atomic orders require the callable-effects edition"));
        }
        if kind.split(['<', '>', ',']).any(super::is_atomic_constructor)
            && super::atomic_type(native_type_edition, kind).is_none()
        {
            return Err(invalid(format!("unsupported native atomic type {kind} in LLMLang {}", manifest.language_version)));
        }
        // Builtin generic collection descriptors already use Vector<T>.
        let generic_collection = kind
            .strip_prefix("Vector<")
            .and_then(|parameter| parameter.strip_suffix('>'))
            .is_some_and(|parameter| {
                typed["type_parameters"]
                    .as_array()
                    .is_some_and(|variables| variables.iter().any(|name| name == parameter))
            });
        if kind
            .split(['<', '>', ','])
            .map(str::trim)
            .any(super::is_simd_constructor)
            && !generic_collection
            && super::simd_type(native_type_edition, kind).is_none()
        {
            return Err(invalid(format!(
                "unsupported SIMD type {kind} in LLMLang {}",
                manifest.language_version,
            )));
        }
        for name in kind.split(['<', '>', ',']).map(str::trim) {
            if matches!(
                name,
                "F16" | "F32" | "F64" | "F80" | "F8E4M3FN" | "F8E5M2" | "E4M3FN" | "E5M2"
            ) && super::float_kind(native_type_edition, name).is_none()
            {
                return Err(invalid(format!(
                    "{name} is unavailable in LLMLang {}",
                    manifest.language_version
                )));
            }
        }
    }
    Ok(())
}

/// Map a scalar integer type name to its canonical verifier kind.
pub fn scalar_integer_kind(name: &str) -> Option<&'static str> {
    match name {
        "I8" => Some("i8"),
        "I16" => Some("i16"),
        "I32" => Some("i32"),
        "I64" => Some("i64"),
        "U8" => Some("u8"),
        "U16" => Some("u16"),
        "U32" => Some("u32"),
        "U64" => Some("u64"),
        _ => None,
    }
}

/// Access granted by a dependent byte-buffer parameter during a call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ByteBufferAccess {
    /// A shared initialized byte range.
    Read,
    /// An exclusive writable byte range.
    Write,
}

/// A dependent borrow in a resolved prototype, using zero-based positions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DependentByteBuffer {
    pub parameter: usize,
    pub length_parameter: usize,
    pub access: ByteBufferAccess,
}

/// Only USize extents participate in the current forwarding rules. The
/// other ABI integer types retain their identity in unbound declarations.
pub(crate) enum BufferDeclarations {
    Resolved(Vec<DependentByteBuffer>),
    NeedsRangeProof,
}

pub(crate) const EXTENT_PROOF_REQUIRED: &str =
    "dependent I32 or U64 extent requires range and buffer bounds proofs";

/// Check forwarded dependent loans against the callee's resolved prototype.
/// Each argument slot names a caller parameter or is `None` for an expression
/// without direct forwarding evidence. Type checking of other arguments is separate.
pub fn check_forwarded_byte_buffers(
    caller: &[DependentByteBuffer],
    callee: &[DependentByteBuffer],
    arguments: &[Option<usize>],
) -> Result<()> {
    let mut exclusive = BTreeSet::new();
    for required in callee {
        let resolve = |slot| {
            arguments.get(slot).copied().flatten()
                .ok_or_else(|| invalid("dependent byte buffer and extent require direct forwarding evidence"))
        };
        let buffer = resolve(required.parameter)?;
        let count = resolve(required.length_parameter)?;
        let actual = caller.iter().find(|loan| loan.parameter == buffer)
            .ok_or_else(|| invalid("dependent byte buffer operand has no declared borrow"))?;
        if actual.length_parameter != count || actual.access != required.access {
            return Err(invalid("dependent byte buffer access or length operand differs from its declared borrow"));
        }
        if actual.access == ByteBufferAccess::Write && !exclusive.insert(buffer) {
            return Err(invalid("an exclusive dependent byte buffer cannot be forwarded twice in one call"));
        }
    }
    Ok(())
}

/// A direct byte buffer takes a parameter identifier, never a nested type.
fn direct_buffer_parameter(kind: &str) -> Option<(&str, ByteBufferAccess)> {
    let (constructor, extent) = kind.strip_suffix('>')?.split_once('<')?;
    let access = match constructor {
        "ReadBuffer" => ByteBufferAccess::Read,
        "WriteBuffer" => ByteBufferAccess::Write,
        _ => return None,
    };
    identifier(extent).then_some((extent, access))
}

/// Detect the reserved buffer constructors inside canonical type descriptors.
fn contains_dependent_buffer(ty: &Value) -> bool {
    contains_type_name(ty, |name| matches!(name, "ReadBuffer" | "WriteBuffer"))
}

impl FunctionSignature {
    /// Check the synchronous descriptor, dependent byte loan and count ABI.
    /// The access is from the callee's perspective. Provider identity and
    /// operand correspondence are checked separately by the caller.
    pub fn check_descriptor_transfer(&self, access: ByteBufferAccess) -> Result<()> {
        crate::canonical_ast::scoped_syscall::DescriptorUse::transfer(access.into()).check_abi(self)
    }


    /// Use the same declaration checks when staging and resolving in-memory
    /// rows as when reading the stored package. Calls need separate evidence.
    pub(crate) fn check_unified_declaration(&self) -> Result<()> {
        self.buffer_declarations()?;
        self.check_unified_size_types()
    }

    /// Implementations must resolve all deferred prototype requirements.
    pub(crate) fn check_unified_implementation(&self) -> Result<()> {
        self.dependent_byte_buffers()?;
        self.check_unified_size_types()?;
        crate::signature_bindings::require_concrete(self)
    }

    /// Return positional loans only for extents supported by call checking.
    pub fn dependent_byte_buffers(&self) -> Result<Vec<DependentByteBuffer>> {
        match self.buffer_declarations()? {
            BufferDeclarations::Resolved(loans) => Ok(loans),
            BufferDeclarations::NeedsRangeProof => Err(invalid(EXTENT_PROOF_REQUIRED)),
        }
    }

    /// Validate the entire declaration, including parameters that follow
    /// an extent whose conversion still requires a proof.
    pub(crate) fn buffer_declarations(&self) -> Result<BufferDeclarations> {
        let parameters = self.typed["parameters"].as_array()
            .ok_or_else(|| invalid("missing dependent-buffer signature parameters"))?;
        if contains_dependent_buffer(&self.typed["result"]) {
            return Err(invalid("a dependent byte buffer cannot escape as a result"));
        }
        let mut loans = Vec::new();
        let mut needs_proof = false;
        for (parameter, entry) in parameters.iter().enumerate() {
            let kind = &entry["type"];
            if contains_dependent_buffer(kind) {
                let (name, access) = kind.as_str().and_then(direct_buffer_parameter)
                    .ok_or_else(|| invalid("expected a direct ReadBuffer or WriteBuffer parameter"))?;
                let mut lengths = parameters.iter().enumerate().filter(|(_, entry)| entry["name"] == name);
                let (length_parameter, length) = lengths.next()
                    .ok_or_else(|| invalid("dependent byte buffer length must name a parameter"))?;
                let extent = &length["type"];
                if lengths.next().is_some()
                    || self.typed["type_parameters"].as_array().is_some_and(|vars| vars.contains(extent))
                {
                    return Err(invalid("dependent byte buffer length requires one concrete integer parameter"));
                }
                match extent.as_str() {
                    Some("USize") => {}
                    Some("I32" | "U64") => needs_proof = true,
                    _ => return Err(invalid("dependent byte buffer length requires USize, I32 or U64")),
                }
                loans.push(DependentByteBuffer { parameter, length_parameter, access });
            }
        }
        Ok(if needs_proof { BufferDeclarations::NeedsRangeProof } else { BufferDeclarations::Resolved(loans) })
    }

    /// Interface declarations can name opaque types. Neither the hosted
    /// executor operand nor an inferred cold local carries a callable pin
    /// across a unified function boundary. Check executable rows only.
    pub fn check_unified_computation_signature(&self) -> Result<()> {
        let check = |kind: &Value, role: &str| -> Result<()> {
            let Some(name) = kind.as_str() else { return Ok(()) };
            if self.typed["type_parameters"].as_array().is_some_and(|vars| vars.contains(kind)) {
                return Ok(());
            }
            let origin = if name == "ComputationI64" {
                "a hosted executor operand"
            } else if name.starts_with("Computation<") && name.ends_with('>') {
                "an inferred cold local"
            } else {
                return Ok(());
            };
            Err(invalid(format!(
                "unsupported unified future {role}: {name} is {origin} without a signature-level provider, result contract, capture lifetime or activation effect binding"
            )))
        };
        for param in self.typed["parameters"].as_array().into_iter().flatten() {
            check(&param["type"], "parameter")?;
        }
        check(&self.typed["result"], "result")
    }

    /// Return the execution mode of a validated canonical signature.
    pub fn callable_kind(&self) -> CallableKind {
        match self.typed["callable_kind"].as_str() {
            Some("async") => CallableKind::Async,
            Some("suspending" | "movable_suspending") => CallableKind::Suspending,
            _ => CallableKind::Synchronous,
        }
    }

    pub fn is_movable_fiber(&self) -> bool {
        self.typed["callable_kind"] == "movable_suspending"
    }

    /// Recover the scalar result used by checked arithmetic without changing
    /// the original Option prototype retained for identity and native calls.
    pub fn arithmetic_option_payload(mut self) -> Result<Self> {
        let integer = self.typed["result"].as_str()
            .and_then(|result| result.strip_prefix("Option<"))
            .and_then(|result| result.strip_suffix('>'))
            .filter(|name| scalar_integer_kind(name).is_some())
            .ok_or_else(|| invalid("checked arithmetic requires a fixed-width integer option"))?;
        self.typed["result"] = json!(integer);
        Ok(self)
    }

    /// Convert the common typed signature to the scalar verifier's input shape.
    pub fn into_scalar(self) -> Result<Self> {
        self.scalar_signature(false)
    }

    /// Select the unified scalar verifier surface without changing the stored signature.
    pub fn into_unified_scalar(self) -> Result<Self> {
        self.scalar_signature(true)
    }

    fn scalar_signature(mut self, unified: bool) -> Result<Self> {
        if self.typed.get("safety").is_some() {
            return Err(invalid("explicit callable safety is outside the scalar fragment"));
        }
        self.typed = self.scalar_contract_types(unified)?;
        Ok(self)
    }

    /// Project just the value bindings for checking unified contract predicates.
    /// Explicit call safety still belongs to the original signature. This projection
    /// neither selects the scalar verifier nor changes call-site obligations.
    pub fn unified_scalar_contract_types(&self) -> Result<Value> {
        self.scalar_contract_types(true)
    }

    fn scalar_contract_types(&self, unified: bool) -> Result<Value> {
        if self.callable_kind() != CallableKind::Synchronous {
            return Err(invalid("callable effects are outside the scalar fragment"));
        }
        if self.typed.get("type_parameters").is_some() {
            return Err(invalid(
                "generic signatures are outside the scalar fragment",
            ));
        }
        let scalar_type = |value: &Value| -> Result<&'static str> {
            match value.as_str() {
                Some("Bool") => Ok("bool"),
                Some("USize") if unified => Ok("usize"),
                Some("IWord") if unified => Ok("iword"),
                Some("UWord") if unified => Ok("uword"),
                Some(name) => scalar_integer_kind(name)
                    .ok_or_else(|| invalid("unsupported scalar signature type")),
                None => Err(invalid("unsupported scalar signature type")),
            }
        };
        let parameters = self.typed["parameters"]
            .as_array()
            .ok_or_else(|| invalid("missing signature parameters"))?
            .iter()
            .map(|parameter| Ok(json!([parameter["name"], scalar_type(&parameter["type"])?])))
            .collect::<Result<Vec<_>>>()?;
        Ok(json!({"params": parameters, "result": scalar_type(&self.typed["result"])?}))
    }
}

pub(crate) fn digest(manifest: &Manifest, text: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(b"llmlang-function-signature/v2\0");
    digest.update(manifest.language_version.as_bytes());
    digest.update(b"\0");
    // Retain the v2 hash input so the v11 storage change only changes the spelling.
    digest.update(b"sha256:");
    digest.update(manifest.language_component_registry_digest.as_bytes());
    digest.update(b"\0");
    digest.update(text.as_bytes());
    format!("{:x}", digest.finalize())
}

/// Parse the signature and verify its identity under the owning manifest.
pub fn resolve_function_signature(
    manifest: &Manifest,
    hash: &str,
    text: &str,
) -> Result<FunctionSignature> {
    let signature = crate::record_checks::prototype(manifest, text)?;
    if digest(manifest, text) != hash {
        return Err(invalid("function signature hash mismatch"));
    }
    Ok(signature)
}

impl Package {
    /// Stage a content-addressed signature, sharing rows across implementations.
    pub fn stage_function_signature(&mut self, typed: &Value) -> Result<String> {
        super::check_manifest(&self.manifest, super::SUPPORTED_LANGUAGE_VERSIONS)?;
        let text = signature_text_for(typed, &self.manifest.language_version)?;
        check_signature_types(&self.manifest, typed)?;
        if self.is_unified_profile() {
            FunctionSignature { typed: typed.clone() }.check_unified_declaration()?;
        } else if !crate::signature_bindings::declared_names(typed)?.is_empty() {
            return Err(invalid("structure names require a unified interface"));
        }
        let hash = digest(&self.manifest, &text);
        let rows = self
            .tables
            .get_mut("function_signatures")
            .expect("signature table");
        let row = json!({"function_signature_hash": hash, "function_signature_content": text});
        let stored = rows.entry(hash.clone()).or_insert_with(|| row.clone());
        if stored != &row {
            return Err(invalid("conflicting function signature content"));
        }
        Ok(hash)
    }

    /// Verify a retained declaration against its exact content pin before inspecting its type.
    pub fn retained_function_signature(&self, hash: &str) -> Result<FunctionSignature> {
        let row = self.tables["function_signatures"]
            .get(hash)
            .ok_or_else(|| invalid(format!("unresolved function signature {hash}")))?;
        let text = row["function_signature_content"]
            .as_str()
            .ok_or_else(|| invalid("missing function signature content"))?;
        resolve_function_signature(&self.manifest, hash, text)
    }

    /// Resolve a function row using tables from the package and loaded dependencies.
    pub fn function_signature(&self, function: &Value) -> Result<FunctionSignature> {
        let hash = function["function_signature_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing function signature hash"))?;
        let signature = self.retained_function_signature(hash)?;
        if !self.is_unified_profile() {
            crate::signature_bindings::require_concrete(&signature)?;
        } else if function.get("impl_hash").is_some() || function.get("canonical_body").is_some()
            || function.get("named_text").is_some()
        {
            signature.check_unified_implementation()?;
        } else {
            signature.check_unified_declaration()?;
        }
        if let Some(text) = function.get("named_text") {
            if !crate::named_function_text::shared_call::check_retained(
                function, text, &signature, &self.tables["function_signatures"],
            )? {
                crate::record_checks::named_signature(text, &signature)?;
            }
        }
        Ok(signature)
    }
}

pub(crate) fn validate_block(source: &str) -> Result<()> {
    use proc_macro2::{Delimiter, TokenStream, TokenTree};

    let mut tokens = source
        .parse::<TokenStream>()
        .map_err(|error| invalid(format!("invalid function body text: {error}")))?
        .into_iter();
    if !matches!(tokens.next(), Some(TokenTree::Group(block)) if block.delimiter() == Delimiter::Brace)
        || tokens.next().is_some()
    {
        return Err(invalid("expected a body-only block"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_callback_requires_a_direct_slot_and_canonical_pins() {
        let manifest = Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let operand = format!("Structure<{}:{}>", "ab".repeat(32), "cd".repeat(32));
        let callback = format!("CFunction<{operand},{operand}>");
        let text = format!("unsafe (cb: {callback}) -> {callback}");
        let signature = parse_authored_function_signature(&manifest, &text, |_| unreachable!()).unwrap();
        assert_eq!(function_signature_text(&signature.typed).unwrap(), text);
        for value in [json!({"borrow":"shared","type":callback}), json!({"result":[callback,"I32"]})] {
            assert!(parse_function_signature(&manifest, &format!("unsafe (cb: {value}) -> I32")).is_err());
        }
    }

    #[test]
    fn computation_spelling_is_not_an_executable_future_pin() {
        let manifest = Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        for text in [
            "async (held: Computation<I64>) -> I64",
            "(value: I64) -> Computation<Bool>",
            "(held: ComputationI64) -> I64",
            "(value: I64) -> ComputationI64",
        ] {
            let signature = parse_function_signature(&manifest, text).unwrap();
            assert_eq!(function_signature_text(&signature.typed).unwrap(), text);
            assert!(signature.check_unified_computation_signature().is_err());
        }
        for text in ["async (value: I64) -> I64", "(value: I64) -> I64"] {
            parse_function_signature(&manifest, text).unwrap()
                .check_unified_computation_signature().unwrap();
        }
    }

    #[test]
    fn dependent_byte_buffers_resolve_separate_slots_for_access_and_extent() {
        let manifest = Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let resolve = |text| parse_function_signature(&manifest, text).unwrap().dependent_byte_buffers();
        let buffers = resolve("(capacity: USize, dst: WriteBuffer<capacity>, src: ReadBuffer<initialized>, initialized: USize) -> I64").unwrap();
        assert_eq!(buffers, [
            DependentByteBuffer { parameter: 1, length_parameter: 0, access: ByteBufferAccess::Write },
            DependentByteBuffer { parameter: 2, length_parameter: 3, access: ByteBufferAccess::Read },
        ]);
        assert_eq!(resolve("(limit: USize, output: WriteBuffer<limit>, input: ReadBuffer<len>, len: USize) -> I64").unwrap(), buffers);
        let callee = resolve("(input: ReadBuffer<length>, output: WriteBuffer<capacity>, length: USize, capacity: USize) -> I64").unwrap();
        assert!(check_forwarded_byte_buffers(&buffers, &callee, &[Some(2), Some(1), Some(3), Some(0)]).is_ok());
        for arguments in [
            [Some(2), Some(1), Some(0), Some(3)],
            [Some(1), Some(2), Some(0), Some(3)],
            [Some(2), Some(1), Some(3), None],
        ] {
            assert!(check_forwarded_byte_buffers(&buffers, &callee, &arguments).is_err());
        }

        let twice = resolve("(a: WriteBuffer<limit>, b: WriteBuffer<limit>, limit: USize) -> I64").unwrap();
        assert!(check_forwarded_byte_buffers(&buffers, &twice, &[Some(1), Some(1), Some(0)]).is_err());
        let twice = resolve("(a: ReadBuffer<length>, b: ReadBuffer<length>, length: USize) -> I64").unwrap();
        assert!(check_forwarded_byte_buffers(&buffers, &twice, &[Some(2), Some(2), Some(3)]).is_ok());

        let mut unified = Package::empty(manifest.clone()).as_unified_profile().unwrap();
        for text in [
            "(count: USize, buf: WriteBuffer<missing>) -> I64",
            "(count: I64, buf: WriteBuffer<count>) -> I64",
            "(count: U32, buf: ReadBuffer<count>) -> I64",
            "<I32>(count: I32, buf: ReadBuffer<count>) -> I64",
            "(len: U64, data: ReadBuffer<len>, tail: WriteBuffer<missing>) -> I64",
            "(count: Usize, buf: WriteBuffer<count>) -> I64",
            "(count: USize, buf: Option<ReadBuffer<count>>) -> I64",
            "(count: USize) -> ReadBuffer<count>",
        ] {
            let signature = parse_function_signature(&manifest, text).unwrap();
            assert!(signature.dependent_byte_buffers().is_err(), "{text}");
            assert!(unified.stage_function_signature(&signature.typed).is_err(), "{text}");
            let hash = digest(&manifest, text);
            let row = json!({"function_signature_hash": hash, "function_signature_content": text});
            assert!(crate::check_semantic_record(
                crate::record::WireProfile::Unified, &manifest, "function_signatures", &hash, &row, true,
            ).is_err(), "{text}");
            let mut candidate = unified.clone();
            candidate.tables.get_mut("function_signatures").unwrap().insert(hash, row.clone());
            assert!(candidate.function_signature(&row).is_err(), "{text}");
        }
        assert!(unified.tables["function_signatures"].is_empty());
        let mut identities = BTreeSet::new();
        for (name, extent) in [
            ("n", "USize"), ("n", "I32"), ("n", "U64"),
            ("u64", "I32"), ("Vector", "U64"),
        ] {
            let text = format!("unsafe (dst: WriteBuffer<{name}>, {name}: {extent}, src: ReadBuffer<{name}>) -> I64");
            let signature = parse_function_signature(&manifest, &text).unwrap();
            let hash = unified.stage_function_signature(&signature.typed).unwrap();
            assert!(identities.insert(hash.clone()));
            let row = &unified.tables["function_signatures"][&hash];
            assert_eq!(row["function_signature_content"], text);
            crate::check_semantic_record(
                crate::record::WireProfile::Unified, &manifest, "function_signatures", &hash, row, true,
            ).unwrap();
            let parsed = unified.function_signature(row).unwrap();
            let loans = parsed.dependent_byte_buffers();
            let implementation = unified.function_signature(&json!({
                "function_signature_hash": hash, "impl_hash": "ab".repeat(32),
            }));
            if extent == "USize" {
                assert_eq!(loans.unwrap().len(), 2);
                assert_eq!(implementation.unwrap(), parsed);
            } else {
                assert!(loans.unwrap_err().to_string().contains(EXTENT_PROOF_REQUIRED));
                assert!(implementation.unwrap_err().to_string().contains(EXTENT_PROOF_REQUIRED));
            }
        }
        assert!(resolve("(count: USize, value: OtherReadBuffer) -> I64").unwrap().is_empty());
    }

    #[test]
    fn managed_signatures_require_distinct_role_members() {
        let manifest = Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = Package::empty(manifest.clone()).as_unified_profile().unwrap();
        let member_error = "managed region roles must map to distinct record members";
        for mode in ["shared", "owned"] {
            let mut handle = json!({
                "managed_region": {
                    "mode": mode,
                    "domain_contract_hash": "a".repeat(64),
                    "record": {"struct_impl_hash": "b".repeat(64)},
                    "role_mapping": {"source": "left", "destination": "right"},
                }
            });
            let reader = |handle: &Value| json!({
                "parameters": [{"name": "region", "type": handle}], "result": "I64",
            });
            let factory = |handle: &Value| json!({"parameters": [], "result": {"option": handle}});
            let mut signatures = vec![reader(&handle)];
            if mode == "owned" {
                signatures.push(factory(&handle));
            }
            for signature in signatures {
                let previous_text = render_signature(&signature, render_type, false).unwrap();
                let text = function_signature_text(&signature).unwrap();
                assert_eq!(text, previous_text);
                let hash = package.stage_function_signature(&signature).unwrap();
                assert_eq!(hash, digest(&manifest, &previous_text));
                let decoded = resolve_function_signature(&manifest, &hash, &text).unwrap();
                assert_eq!(decoded.typed, signature);
                let authored = parse_authored_function_signature(&manifest, &text, |_| unreachable!()).unwrap();
                assert_eq!(authored, decoded);
                let duplicate_role = text.replace("\"source\":\"left\"", "\"source\":\"left\",\"source\":\"left\"");
                assert_ne!(duplicate_role, text);
                let error = parse_authored_function_signature(&manifest, &duplicate_role, |_| unreachable!()).unwrap_err();
                assert_eq!(error.to_string(), "noncanonical function signature text");
            }

            // Role names and member names can coincide with type constructors.
            let mut fields = handle.clone();
            fields["managed_region"]["role_mapping"] = json!({
                "callable":"ReadBuffer", "struct_impl_hash":"TaskMutexI64Ref",
                "constant_hash":"WriteBuffer", "type_hash":"TaskConditionI64Ref",
            });
            package.stage_function_signature(&reader(&fields)).unwrap();
            if mode == "owned" {
                package.stage_function_signature(&factory(&fields)).unwrap();
            }

            let mut named = reader(&handle);
            named["parameters"][0]["type"]["managed_region"]["record"] = json!("Structure<ledger.Owner>");
            let text = function_signature_text(&named).unwrap();
            let authored = parse_authored_function_signature(&manifest, &text, |name| {
                assert_eq!(name, "ledger.Owner");
                Ok("b".repeat(64))
            }).unwrap();
            assert_eq!(authored.typed, reader(&handle));

            handle["managed_region"]["role_mapping"]["destination"] = json!("left");
            let mut signatures = vec![reader(&handle)];
            if mode == "owned" {
                signatures.push(factory(&handle));
            }
            for signature in signatures {
                let text = render_signature(&signature, render_type, false).unwrap();
                let before = package.tables["function_signatures"].len();
                let imported = resolve_function_signature(&manifest, &digest(&manifest, &text), &text).unwrap_err();
                let authored = parse_authored_function_signature(&manifest, &text, |_| unreachable!()).unwrap_err();
                let staged = package.stage_function_signature(&signature).unwrap_err();
                assert_eq!(imported.to_string(), member_error);
                assert_eq!(authored.to_string(), member_error);
                assert_eq!(staged.to_string(), member_error);
                assert_eq!(package.tables["function_signatures"].len(), before);
                let rendered = function_signature_text(&signature).unwrap_err();
                assert_eq!(rendered.to_string(), member_error);
            }
        }
    }
}
