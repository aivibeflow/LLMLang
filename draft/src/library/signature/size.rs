//! ADR-080. Interpret type tokens only after the signature has been decoded.
//! Neither the manifest edition alone nor a hash identifies the wire profile.
use super::{identifier, invalid, FunctionSignature, Result, Value};

#[derive(Clone, Copy)]
pub(crate) enum Direction {
    ActiveSource,
    HistoricalSource,
}

fn identifier_part(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn word_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("iword") || name.eq_ignore_ascii_case("uword")
}

/// Map the size leaf in a type descriptor. The v1 body codec uses its
/// original CamelCase annotations inside composites and lowercase scalar tags.
pub(crate) fn size_descriptor(text: &str, direction: Direction) -> Result<String> {
    let mut result = String::with_capacity(text.len());
    for token in text.split_inclusive(|c| !identifier_part(c)) {
        let word = token.trim_end_matches(|c| !identifier_part(c));
        let mapped = match (direction, word) {
            (Direction::ActiveSource, "USize") => "Usize",
            (Direction::HistoricalSource, "Usize") => "USize",
            (_, word) if word.eq_ignore_ascii_case("usize") => {
                return Err(invalid("unified scalar signatures require USize"));
            }
            (_, word) if word.eq_ignore_ascii_case("isize") => {
                return Err(invalid("ISize is reserved and has no signed size type"));
            }
            // No word alias is converted. Opaque prototypes and nested type
            // descriptors must agree with the scalar author's spelling.
            (Direction::ActiveSource, word) if word_name(word) && !matches!(word, "IWord" | "UWord") => {
                return Err(invalid("word names require IWord or UWord"));
            }
            _ => word,
        };
        result.push_str(mapped);
        result.push_str(&token[word.len()..]);
    }
    Ok(result)
}

fn type_value(value: &mut Value, direction: Direction) -> Result<()> {
    match value {
        Value::String(text) => {
            // A dependent extent is a parameter identifier, never a type.
            // The signature's ordinary borrow check resolves it separately.
            if ["ReadBuffer<", "WriteBuffer<"].iter().any(|prefix| {
                text.strip_prefix(prefix)
                    .and_then(|x| x.strip_suffix('>'))
                    .is_some_and(identifier)
            }) {
                return Ok(());
            }
            let mapped = size_descriptor(text, direction)?;
            if matches!(direction, Direction::HistoricalSource) {
                *text = mapped;
            }
        }
        Value::Array(items) => {
            for item in items {
                type_value(item, direction)?;
            }
        }
        // Managed descriptors contain only a mode, exact pins and member
        // identifiers. Validate the complete shape before skipping the names.
        Value::Object(fields) if fields.contains_key("managed_region") => {
            super::managed_read_type(value)?;
        }
        Value::Object(fields) => {
            for child in fields.values_mut() {
                type_value(child, direction)?;
            }
        }
        _ => {}
    }
    Ok(())
}

impl FunctionSignature {
    fn map_size_types(&mut self, direction: Direction) -> Result<()> {
        if let Some(variables) = self.typed["type_parameters"].as_array() {
            if matches!(direction, Direction::ActiveSource)
                && variables.iter().filter_map(Value::as_str).any(word_name)
            {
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
            .get_mut("parameters")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| invalid("missing parameters"))?
        {
            type_value(
                parameter
                    .get_mut("type")
                    .ok_or_else(|| invalid("missing parameter type"))?,
                direction,
            )?;
        }
        type_value(
            self.typed
                .get_mut("result")
                .ok_or_else(|| invalid("missing result"))?,
            direction,
        )
    }

    /// Validate the source spelling without normalizing or restamping a supplied pin.
    pub fn check_unified_size_types(&self) -> Result<()> {
        self.clone().map_size_types(Direction::ActiveSource)
    }

    /// Produce typed inputs for an explicitly authorized restamp. The caller
    /// still has to re-stage and verify the entire affected reference closure.
    pub fn restamp_historical_size_types(mut self) -> Result<Self> {
        self.map_size_types(Direction::HistoricalSource)?;
        Ok(self)
    }
}
