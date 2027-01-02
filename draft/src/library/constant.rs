//! Canonical package constants and nominal enum declarations.

use super::canonical_ast::{ScalarConstant, ScalarType};
use super::{invalid, structure, Package, Result, Rows};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub use structure::Variant;

pub fn supports(version: &str) -> bool {
    matches!(version, super::SIMD_LANGUAGE_VERSION | super::CALLABLE_EFFECTS_LANGUAGE_VERSION)
}

/// Return an exact pin from a canonical source identifier.
pub fn source_constant_pin(identifier: &str) -> Option<&str> {
    identifier.strip_prefix("r#").unwrap_or(identifier).strip_prefix("Constant_").filter(|hash| {
        hash.len() == 64
            && hash.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

/// Read exact constant pins from body tokens without matching comments or strings.
pub fn body_constant_pins(source: &str) -> Result<BTreeSet<String>> {
    use proc_macro2::{TokenStream, TokenTree};

    fn scan(tokens: TokenStream, pins: &mut BTreeSet<String>) {
        for token in tokens {
            match token {
                TokenTree::Group(group) => scan(group.stream(), pins),
                TokenTree::Ident(name) => {
                    if let Some(pin) = source_constant_pin(&name.to_string()) {
                        pins.insert(pin.into());
                    }
                }
                _ => {}
            }
        }
    }

    let mut pins = BTreeSet::new();
    if source.contains("Constant_") {
        let tokens = source.parse().map_err(|error| invalid(format!("invalid constant source: {error}")))?;
        scan(tokens, &mut pins);
    }
    Ok(pins)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Declaration {
    Literal {
        #[serde(rename = "type")]
        kind: String,
        value: Value,
    },
    Enum {
        variants: Vec<Variant>,
        copy_policy: structure::CopyPolicy,
    },
}

/// Build a logical constant row independently of repository and edition admission.
pub fn row(name: &str, declaration: &Declaration) -> Result<Value> {
    if !name.contains('.') || !name.split('.').all(structure::identifier) {
        return Err(invalid("constant name must be qualified"));
    }
    match declaration {
        Declaration::Literal { kind, value } if kind == "Utf8" => {
            // A JSON string already holds the exact decoded Unicode scalar sequence.
            if !value.is_string() {
                return Err(invalid("Utf8 constant requires a string value"));
            }
        }
        Declaration::Literal { kind, value } => validate_literal(kind, value)?,
        Declaration::Enum { variants, .. } => structure::validate_variants(variants)?,
    }
    let declaration = serde_json::to_value(declaration)?;
    let mut bytes = Vec::new();
    super::record::canonical_json(&json!([name, declaration]), &mut bytes)?;
    let mut digest = Sha256::new();
    digest.update(b"llmlang-constant/v1\0");
    digest.update(bytes);
    Ok(json!({
        "constant_hash": format!("{:x}", digest.finalize()),
        "name": name,
        "canonical_declaration": declaration,
    }))
}

pub fn validate_row(hash: &str, name: &str, declaration: &Value) -> Result<()> {
    let decoded: Declaration = serde_json::from_value(declaration.clone())?;
    let expected = row(name, &decoded)?;
    if expected["constant_hash"] != hash || expected["canonical_declaration"] != *declaration {
        return Err(invalid("constant declaration identity mismatch"));
    }
    Ok(())
}

/// Validate literals supported by the current wire codecs and native lowering.
pub fn validate_literal(kind: &str, value: &Value) -> Result<()> {
    fn canonical<T: std::str::FromStr + ToString>(text: &str) -> bool {
        text.parse::<T>().is_ok_and(|number| number.to_string() == text)
    }

    if kind == "Bool" {
        return if value.is_boolean() {
            Ok(())
        } else {
            Err(invalid("Bool constant requires a Boolean value"))
        };
    }

    let text = value.as_str().ok_or_else(|| {
        invalid("integer constant requires a canonical decimal string")
    })?;
    let valid = match kind {
        "I8" => canonical::<i8>(text),
        "I16" => canonical::<i16>(text),
        "I32" => canonical::<i32>(text),
        "I64" => canonical::<i64>(text),
        "U8" => canonical::<u8>(text),
        "U16" => canonical::<u16>(text),
        "U32" => canonical::<u32>(text),
        "U64" => canonical::<u64>(text),
        _ => return Err(invalid(format!("unsupported literal constant type {kind}"))),
    };
    if !valid {
        return Err(invalid(format!("constant requires an in-range canonical {kind} decimal string")));
    }
    Ok(())
}

/// Only fixed-width integer and Boolean literals are scalar expressions.
/// Nominal enums and byte strings have their own admission paths.
pub fn scalar_literal_type(declaration: &Value) -> Result<Option<ScalarType>> {
    if declaration["kind"] != "literal" || declaration["type"] == "Utf8" {
        return Ok(None);
    }
    let kind = declaration["type"].as_str().ok_or_else(|| invalid("missing literal type"))?;
    validate_literal(kind, &declaration["value"])?;
    Ok(Some(serde_json::from_value(json!(kind.to_ascii_lowercase()))?))
}

/// Gather exact pins from typed expressions only. A local with the same
/// spelling as a pin and a nominal enum type are not literal dependencies.
pub fn scalar_constant_types(ast: &Value) -> Result<BTreeMap<String, ScalarType>> {
    fn visit(node: &Value, types: &mut BTreeMap<String, ScalarType>) -> Result<()> {
        match node {
            Value::Object(_) if node["kind"] == "constant" => {
                let reference: ScalarConstant = serde_json::from_value(node["reference"].clone())?;
                let ty = serde_json::from_value(node["ty"].clone())?;
                reference.register(ty, types)?;
            }
            Value::Object(fields) => {
                for item in fields.values() { visit(item, types)?; }
            }
            Value::Array(items) => {
                for item in items { visit(item, types)?; }
            }
            _ => {}
        }
        Ok(())
    }
    let mut types = BTreeMap::new();
    visit(ast, &mut types)?;
    Ok(types)
}

/// Recheck the retained row before substituting a value in proof or native IR.
pub fn scalar_literal<'a>(rows: &'a Rows, reference: &ScalarConstant, ty: ScalarType) -> Result<&'a Value> {
    reference.validate(ty)?;
    let hash = &reference.constant_hash;
    let row = rows.get(hash).ok_or_else(|| invalid("missing exact scalar constant"))?;
    let name = row["name"].as_str().ok_or_else(|| invalid("missing constant name"))?;
    let declaration = &row["canonical_declaration"];
    validate_row(hash, name, declaration)?;
    if row["constant_hash"] != *hash || scalar_literal_type(declaration)? != Some(ty) {
        return Err(invalid("scalar constant disagrees with its declaration"));
    }
    Ok(&declaration["value"])
}

impl Package {
    pub fn stage_constant(&mut self, name: &str, declaration: &Declaration) -> Result<String> {
        if matches!(declaration, Declaration::Literal { kind, .. } if kind == "Utf8") {
            return Err(invalid("Utf8 constants require an adopting repository profile"));
        }
        let row = row(name, declaration)?;
        let hash = row["constant_hash"].as_str().expect("canonical hash").to_owned();
        let table = self.tables.entry("constants".into()).or_default();
        if table.values().any(|existing| existing["name"] == name && existing != &row) {
            return Err(invalid(format!("duplicate constant name {name}")));
        }
        if table.get(&hash).is_some_and(|existing| existing != &row) {
            return Err(invalid(format!("conflicting constant identity {hash}")));
        }
        table.insert(hash.clone(), row);
        Ok(hash)
    }
}

/// Check the package-local names before linking dependency rows.
pub fn validate_names<'a>(rows: impl IntoIterator<Item = &'a Value>) -> Result<()> {
    let mut names = BTreeSet::new();
    for row in rows {
        let name = row["name"].as_str().ok_or_else(|| invalid("missing constant name"))?;
        if !names.insert(name) {
            return Err(invalid(format!("duplicate constant name {name}")));
        }
    }
    Ok(())
}
