//! Canonical function signature text and its language-versioned identity.

use super::{invalid, Manifest, Package, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

/// A canonical signature decoded to ordered typed parameters and result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionSignature {
    pub typed: Value,
}

/// Render canonical signature text for a resolved signature.
pub fn function_signature_text(typed: &Value) -> Result<String> {
    render_signature(typed, type_text)
}

fn render_signature(typed: &Value, render_type: fn(&Value) -> Result<String>) -> Result<String> {
    let fields = typed
        .as_object()
        .filter(|fields| {
            fields.len() == 2 || (fields.len() == 3 && fields.contains_key("type_parameters"))
        })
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
        entries.push(format!("{name}: {}", render_type(kind)?));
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
    Ok(format!(
        "{prefix}({}) -> {}",
        entries.join(", "),
        render_type(result)?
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

fn type_text(kind: &Value) -> Result<String> {
    if kind.as_str().is_some_and(|name| {
        name.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|part| {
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

fn read_type(input: &mut &str) -> Result<Value> {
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
    if function_signature_text(&typed)? != text {
        return Err(invalid("noncanonical function signature text"));
    }
    check_signature_types(manifest, &typed)?;
    Ok(FunctionSignature { typed })
}

fn decode_signature(text: &str) -> Result<Value> {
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
    if let Some(type_parameters) = type_parameters {
        typed["type_parameters"] = json!(type_parameters);
    }
    if !input.is_empty() {
        return Err(invalid("noncanonical function signature text"));
    }
    Ok(typed)
}

fn check_signature_types(manifest: &Manifest, typed: &Value) -> Result<()> {
    let parameters = typed["parameters"]
        .as_array()
        .expect("canonical parameters");
    if let Some((super::SimdType::ReadBlock | super::SimdType::WriteBlock, _, _)) = typed["result"]
        .as_str()
        .and_then(|name| super::simd_type(&manifest.language_version, name))
    {
        return Err(invalid("SIMD block borrows are parameter types"));
    }
    for kind in parameters
        .iter()
        .map(|parameter| &parameter["type"])
        .chain([&typed["result"]])
    {
        let Some(kind) = kind.as_str() else { continue };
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
            && super::simd_type(&manifest.language_version, kind).is_none()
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
            ) && super::float_kind(&manifest.language_version, name).is_none()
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

impl FunctionSignature {
    /// Convert the common typed signature to the scalar verifier's input shape.
    pub fn into_scalar(mut self) -> Result<Self> {
        if self.typed.get("type_parameters").is_some() {
            return Err(invalid(
                "generic signatures are outside the scalar fragment",
            ));
        }
        fn scalar_type(value: &Value) -> Result<&str> {
            match value.as_str() {
                Some("Bool") => Ok("bool"),
                Some(name) => scalar_integer_kind(name)
                    .ok_or_else(|| invalid("unsupported scalar signature type")),
                None => Err(invalid("unsupported scalar signature type")),
            }
        }
        let parameters = self.typed["parameters"]
            .as_array()
            .ok_or_else(|| invalid("missing signature parameters"))?
            .iter()
            .map(|parameter| Ok(json!([parameter["name"], scalar_type(&parameter["type"])?])))
            .collect::<Result<Vec<_>>>()?;
        self.typed = json!({"params": parameters, "result": scalar_type(&self.typed["result"])?});
        Ok(self)
    }
}

fn digest(manifest: &Manifest, text: &str) -> String {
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

/// Decode a stored v9 signature and check its original identity during offline migration.
#[doc(hidden)]
pub fn decode_v9_signature(manifest: &Manifest, hash: &str, text: &str) -> Result<Value> {
    let mut manifest = manifest.clone();
    if let Some(digest) = manifest.language_component_registry_digest.strip_prefix("sha256:") {
        manifest.language_component_registry_digest = digest.into();
    }
    super::check_manifest(&manifest, super::SUPPORTED_LANGUAGE_VERSIONS)?;
    if hash.strip_prefix("sha256:") != Some(digest(&manifest, text).as_str()) {
        return Err(invalid("function signature hash mismatch"));
    }
    let typed = decode_signature(text)?;
    if render_signature(&typed, render_type)? != text {
        return Err(invalid("noncanonical v9 function signature text"));
    }
    Ok(typed)
}

/// Parse the signature and verify its identity under the owning manifest.
pub fn resolve_function_signature(
    manifest: &Manifest,
    hash: &str,
    text: &str,
) -> Result<FunctionSignature> {
    let signature = parse_function_signature(manifest, text)?;
    if digest(manifest, text) != hash {
        return Err(invalid("function signature hash mismatch"));
    }
    Ok(signature)
}

impl Package {
    /// Stage a content-addressed signature, sharing rows across implementations.
    pub fn stage_function_signature(&mut self, typed: &Value) -> Result<String> {
        super::check_manifest(&self.manifest, super::SUPPORTED_LANGUAGE_VERSIONS)?;
        let text = function_signature_text(typed)?;
        check_signature_types(&self.manifest, typed)?;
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

    /// Resolve a function row using tables from the package and loaded dependencies.
    pub fn function_signature(&self, function: &Value) -> Result<FunctionSignature> {
        let hash = function["function_signature_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing function signature hash"))?;
        let row = self.tables["function_signatures"]
            .get(hash)
            .ok_or_else(|| invalid(format!("unresolved function signature {hash}")))?;
        let text = row["function_signature_content"]
            .as_str()
            .ok_or_else(|| invalid("missing function signature content"))?;
        resolve_function_signature(&self.manifest, hash, text)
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
