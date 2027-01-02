//! ADR-080. Interpret type tokens only after the signature has been decoded.
//! Neither the manifest edition alone nor a hash identifies the wire profile.
use super::{direct_buffer_parameter, invalid, FunctionSignature, Result, Value};

#[derive(Clone, Copy)]
pub(crate) enum Direction {
    SourceToWire,
    WireToSource,
}

fn word_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("iword") || name.eq_ignore_ascii_case("uword")
}

/// Map the size leaf in a type descriptor. The v1 body codec uses its
/// original CamelCase annotations inside composites and lowercase scalar tags.
pub(crate) fn size_descriptor(text: &str, direction: Direction) -> Result<String> {
    let mut result = String::with_capacity(text.len());
    for (token, word) in super::type_tokens(text) {
        let mapped = match (direction, word) {
            (Direction::SourceToWire, "USize") => "Usize",
            (Direction::WireToSource, "Usize") => "USize",
            (_, word) if word.eq_ignore_ascii_case("usize") => {
                return Err(invalid("unified scalar signatures require USize"));
            }
            (_, word) if word.eq_ignore_ascii_case("isize") => {
                return Err(invalid("ISize is reserved and has no signed size type"));
            }
            // No word alias is converted. Opaque prototypes and nested type
            // descriptors must agree with the scalar author's spelling.
            (Direction::SourceToWire, word) if word_name(word) && !matches!(word, "IWord" | "UWord") => {
                return Err(invalid("word names require IWord or UWord"));
            }
            _ => word,
        };
        result.push_str(mapped);
        result.push_str(&token[word.len()..]);
    }
    Ok(result)
}

fn check_type_value(value: &Value) -> Result<()> {
    match value {
        Value::String(text) => {
            // A dependent extent is a parameter identifier, never a type.
            // The signature's ordinary borrow check resolves it separately.
            if direct_buffer_parameter(text).is_some() {
                return Ok(());
            }
            size_descriptor(text, Direction::SourceToWire)?;
        }
        Value::Array(items) => {
            for item in items {
                check_type_value(item)?;
            }
        }
        Value::Object(_) if crate::signature_bindings::structure_name(value).is_some() => {}
        // Managed descriptors contain only a mode, exact pins and member
        // identifiers. Validate the complete shape before skipping the names.
        Value::Object(fields) if fields.contains_key("managed_region") => {
            super::managed_read_type(value)?;
        }
        Value::Object(fields) => {
            for child in fields.values() {
                check_type_value(child)?;
            }
        }
        _ => {}
    }
    Ok(())
}

impl FunctionSignature {
    /// Validate source spelling without normalizing a supplied pin.
    pub fn check_unified_size_types(&self) -> Result<()> {
        if let Some(variables) = self.typed["type_parameters"].as_array() {
            if variables.iter().filter_map(Value::as_str).any(word_name) {
                return Err(invalid("a type variable cannot shadow IWord or UWord"));
            }
            if variables.iter().filter_map(Value::as_str).any(|name| {
                name.eq_ignore_ascii_case("usize") || name.eq_ignore_ascii_case("isize")
            }) {
                return Err(invalid(
                    "a type variable cannot shadow USize or reserved ISize",
                ));
            }
        }
        for parameter in self
            .typed
            .get("parameters")
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("missing parameters"))?
        {
            check_type_value(
                parameter
                    .get("type")
                    .ok_or_else(|| invalid("missing parameter type"))?,
            )?;
        }
        check_type_value(
            self.typed
                .get("result")
                .ok_or_else(|| invalid("missing result"))?,
        )
    }
}
