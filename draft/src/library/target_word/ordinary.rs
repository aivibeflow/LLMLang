//! Resolve conversions only after validating the original named AST.
use super::*;
use crate::canonical_ast::{
    AstEnvelope, BodyType, ConversionMode, Expression, ScalarType, Statement,
};
use serde_json::Value;

type Range = (i128, i128);

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Fit {
    source: ScalarType,
    target: ScalarType,
    mode: ConversionMode,
    possible: (String, String),
    destination: (String, String),
}

/// Evidence for one implementation and the exact ordered conversion sites.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WordReceipt {
    implementation: String,
    body_hash: String,
    signed: WordInputs,
    unsigned: WordInputs,
    obligations: Vec<Fit>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    record_layouts: std::collections::BTreeMap<String,String>,
}

fn decimal((low, high): Range) -> (String, String) {
    (low.to_string(), high.to_string())
}

impl WordReceipt {
    /// The record path checks the named literals and exact fields before
    /// emission. Keep the layout pins separate from scalar conversion sites.
    pub fn record(implementation: &str, ast: &Value, abi: &TargetAbiProfile,
        record_layouts: std::collections::BTreeMap<String,String>) -> Result<Self> {
        if record_layouts.is_empty() { return Err(invalid("missing word record layouts")); }
        Ok(Self {
            implementation: implementation.into(),
            body_hash: crate::semantic_identity::body_hash(ast)?,
            signed: WordInteger::IWord.resolve(abi)?.inputs,
            unsigned: WordInteger::UWord.resolve(abi)?.inputs,
            obligations: vec![],
            record_layouts,
        })
    }

    pub fn rust_type(&self, signed: bool) -> Result<&'static str> {
        let word = if signed { &self.signed } else { &self.unsigned };
        Ok(word
            .integer
            .replay(&word.target_abi_profile, word)?
            .rust_type())
    }

    fn range(&self, ty: ScalarType) -> Result<Range> {
        let word = match ty {
            ScalarType::IWord => &self.signed,
            ScalarType::UWord => &self.unsigned,
            _ => {
                return ty
                    .integer_bounds()
                    .ok_or_else(|| invalid("expected integer"))
            }
        };
        Ok(word
            .integer
            .replay(&word.target_abi_profile, word)?
            .limits())
    }

    fn evaluate(&mut self, expr: &Expression, bindings: &[Range]) -> Result<Range> {
        match expr {
            Expression::CheckedArithmetic { left, right, .. }
            | Expression::Compare { left, right, .. } => {
                self.evaluate(left, bindings)?;
                self.evaluate(right, bindings)?;
                // Checked operators can return any value of their declared type.
                // Widen at the next binding or conversion, never assume wrapping.
                Ok((i128::MIN, i128::MAX))
            }
            Expression::Binding { id } => bindings
                .get(*id as usize)
                .copied()
                .ok_or_else(|| invalid("missing word binding")),
            Expression::I64 { value } => Ok((*value as i128, *value as i128)),
            Expression::Integer { value, .. } => {
                let n = value
                    .parse::<i128>()
                    .map_err(|_| invalid("invalid integer"))?;
                Ok((n, n))
            }
            Expression::IntegerConversion {
                source,
                target,
                mode,
                operand,
            } => {
                let (low, high) = self.evaluate(operand, bindings)?;
                let source_range = self.range(*source)?;
                let possible = (low.max(source_range.0), high.min(source_range.1));
                let destination = self.range(*target)?;
                if *mode == ConversionMode::Disable {
                    return Err(invalid("unchecked word conversion"));
                }
                if *mode == ConversionMode::Proof
                    && (possible.0 < destination.0 || possible.1 > destination.1)
                {
                    return Err(invalid("word conversion exceeds selected target range"));
                }
                self.obligations.push(Fit {
                    source: *source,
                    target: *target,
                    mode: *mode,
                    possible: decimal(possible),
                    destination: decimal(destination),
                });
                Ok((possible.0.max(destination.0), possible.1.min(destination.1)))
            }
            _ => Err(invalid("unsupported word expression")),
        }
    }

    pub fn derive(implementation: &str, ast: &Value, abi: &TargetAbiProfile) -> Result<Self> {
        crate::check_hash(implementation)?;
        if !uses_words(ast) {
            return Err(invalid("word evidence requires a named word type"));
        }
        let envelope: AstEnvelope = serde_json::from_value(ast.clone())?;
        envelope.validate()?;
        let mut receipt = Self {
            implementation: implementation.into(),
            body_hash: crate::semantic_identity::body_hash(ast)?,
            signed: WordInteger::IWord.resolve(abi)?.inputs,
            unsigned: WordInteger::UWord.resolve(abi)?.inputs,
            obligations: vec![],
            record_layouts: Default::default(),
        };
        let mut bindings = Vec::new();
        for ty in &envelope.body.parameters {
            let BodyType::Scalar(ty) = ty else {
                return Err(invalid("expected scalar parameter"));
            };
            bindings.push(receipt.range(*ty)?);
        }
        for statement in &envelope.body.statements {
            match statement {
                Statement::Let {
                    id, initializer, ..
                } if *id as usize == bindings.len() => {
                    bindings.push(receipt.evaluate(initializer, &bindings)?);
                }
                Statement::Return { value } => {
                    receipt.evaluate(value, &bindings)?;
                }
                _ => return Err(invalid("unsupported word statement")),
            }
        }
        Ok(receipt)
    }

    pub fn replay(&self, implementation: &str, ast: &Value, abi: &TargetAbiProfile) -> Result<()> {
        if *self != Self::derive(implementation, ast, abi)? {
            return Err(invalid(
                "word target, subject or conversion evidence changed",
            ));
        }
        Ok(())
    }

    /// Specialize only type positions. Local names may themselves be "iword".
    fn specialize_tag(&self, tag: &mut Value) -> Result<()> {
        let word = match tag.as_str() {
            Some("iword") => &self.signed,
            Some("uword") => &self.unsigned,
            _ => return Ok(()),
        };
        *tag = Value::from(
            word.integer
                .replay(&word.target_abi_profile, word)?
                .rust_type(),
        );
        Ok(())
    }

    pub fn specialize_ir(&self, ir: &mut Value) -> Result<()> {
        if let Some(items) = ir.as_array_mut() {
            if items.len() == 6 && items[0] == "integer_conversion" {
                self.specialize_tag(&mut items[1])?;
            }
            for child in items {
                self.specialize_ir(child)?;
            }
        }
        Ok(())
    }

    pub fn specialize_signature(&self, signature: &mut Value) -> Result<()> {
        for parameter in signature["params"]
            .as_array_mut()
            .ok_or_else(|| invalid("missing parameters"))?
        {
            self.specialize_tag(&mut parameter[1])?;
        }
        self.specialize_tag(&mut signature["result"])
    }
}

/// Find named type positions in a canonical scalar envelope.
pub fn uses_words(ast: &Value) -> bool {
    let named = |value: &Value| matches!(value.as_str(), Some("iword" | "uword"));
    match ast {
        Value::Array(items) => items.iter().any(uses_words),
        Value::Object(fields) => fields.iter().any(|(key, child)| match key.as_str() {
            "result" | "source" | "target" | "ty" if named(child) => true,
            "parameters"
                if child
                    .as_array()
                    .is_some_and(|types| types.iter().any(named)) =>
            {
                true
            }
            _ => uses_words(child),
        }),
        _ => false,
    }
}
