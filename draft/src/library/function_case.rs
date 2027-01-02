//! ADR-086 concrete outcomes. This module validates storage and rule membership.
//! Argument types and the proof itself belong to each resolved application.
use crate::record::wire::{
    case_literal::Value as Tag, function_case, CaseLiteral, CaseRecord, CaseRecordField,
    FunctionCase,
};
use crate::{content_hash, invalid, Manifest, Result, CALLABLE_EFFECTS_LANGUAGE_VERSION};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// Count Option and Result constructors, including none. The outcome tag is separate.
pub const MAX_FUNCTION_CASE_DEPTH: usize = crate::canonical_ast::MAX_SUM_NESTING;

// Each field inherits the remaining sum budget. A record may occur again
// only below a sum constructor: direct subrecords have flat paths.
#[derive(Clone, Copy)]
enum Position {
    Value(usize),
    Field(usize),
}

impl Position {
    const ROOT: Self = Self::Value(MAX_FUNCTION_CASE_DEPTH);

    fn payload(self) -> Result<Self> {
        let (Self::Value(left) | Self::Field(left)) = self;
        left.checked_sub(1)
            .map(Self::Value)
            .ok_or_else(|| invalid("function_case literal exceeds the sum nesting limit"))
    }
}

fn field_path(path: &str) -> bool {
    path.split('.').all(|part| {
        let mut pieces = part.split('[');
        crate::structure::identifier(pieces.next().unwrap_or_default())
            && pieces.all(|piece| {
                piece.strip_suffix(']').is_some_and(|index| {
                    !index.is_empty()
                        && (index == "0" || !index.starts_with('0'))
                        && index.bytes().all(|byte| byte.is_ascii_digit())
                })
            })
    })
}

impl CaseRecord {
    fn parse(value: &Value, budget: usize) -> Result<Self> {
        let object = value
            .as_object()
            .ok_or_else(|| invalid("function_case record requires an object"))?;
        let mut fields = object
            .iter()
            .map(|(path, value)| {
                Ok(CaseRecordField {
                    path: path.clone(),
                    value: Some(CaseLiteral::parse(value, Position::Field(budget))?),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        fields.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        let record = Self { fields };
        record.check_paths()?;
        Ok(record)
    }

    fn check_paths(&self) -> Result<()> {
        let mut seen = BTreeSet::<&str>::new();
        for field in &self.fields {
            let path = field.path.as_str();
            if !field_path(path)
                || seen.last().is_some_and(|previous| *previous >= path)
                || path
                    .match_indices(['.', '['])
                    .any(|(i, _)| seen.contains(&path[..i]))
            {
                return Err(invalid(
                    "invalid, overlapping or unordered function_case record paths",
                ));
            }
            seen.insert(path);
        }
        Ok(())
    }

    fn render(&self, budget: usize, proto: bool) -> Result<Value> {
        self.check_paths()?;
        let mut fields = serde_json::Map::new();
        let mut rows = Vec::new();
        for field in &self.fields {
            let value = field
                .value
                .as_ref()
                .ok_or_else(|| invalid("missing function_case field value"))?
                .render(Position::Field(budget), proto)?;
            if proto {
                rows.push(json!({"path":field.path,"value":value}));
            } else {
                fields.insert(field.path.clone(), value);
            }
        }
        if !rows.is_empty() {
            fields.insert("fields".into(), Value::Array(rows));
        }
        Ok(Value::Object(fields))
    }
}

impl CaseLiteral {
    fn from_literal(value: &Value) -> Result<Self> {
        Self::parse(value, Position::ROOT)
    }

    fn parse(value: &Value, position: Position) -> Result<Self> {
        let value = if let Some(object) = value.as_object() {
            let (key, payload) = object
                .iter()
                .next()
                .filter(|_| object.len() == 1)
                .ok_or_else(|| invalid("function_case expects exactly one literal tag"))?;
            let child = || Self::parse(payload, position.payload()?).map(Box::new);
            match (key.as_str(), position) {
                ("record", Position::Value(left)) => Tag::Record(CaseRecord::parse(payload, left)?),
                ("some", _) => Tag::Some(child()?),
                ("none", _) if payload == true => {
                    position.payload()?;
                    Tag::None(true)
                }
                ("ok", _) => Tag::Ok(child()?),
                ("err", _) => Tag::Err(child()?),
                _ => return Err(invalid("invalid function_case literal tag or none marker")),
            }
        } else if let Some(b) = value.as_bool() {
            Tag::Boolean(b)
        } else if let Some(n) = value.as_u64() {
            Tag::Nonnegative(n)
        } else if let Some(n) = value.as_i64() {
            Tag::Negative(n)
        } else {
            return Err(invalid(
                "function_case expects a Boolean, exact 64-bit integer or tagged literal",
            ));
        };
        Ok(Self { value: Some(value) })
    }

    fn literal(&self) -> Result<Value> {
        self.render(Position::ROOT, false)
    }

    fn proto_json(&self) -> Option<Value> {
        self.render(Position::ROOT, true).ok()
    }

    // Validate independently of authoring: decoded wire data may violate the same depth bound.
    fn render(&self, position: Position, proto: bool) -> Result<Value> {
        let value = match (self.value.as_ref(), position) {
            (Some(Tag::Boolean(b)), _) => {
                if proto {
                    json!({"boolean": b})
                } else {
                    json!(b)
                }
            }
            (Some(Tag::Nonnegative(n)), _) => {
                if proto {
                    json!({"nonnegative": n.to_string()})
                } else {
                    json!(n)
                }
            }
            (Some(Tag::Negative(n)), _) if *n < 0 => {
                if proto {
                    json!({"negative": n.to_string()})
                } else {
                    json!(n)
                }
            }
            (Some(Tag::Record(x)), Position::Value(left)) => {
                json!({"record":x.render(left, proto)?})
            }
            (Some(Tag::Some(x)), _) => json!({"some":x.render(position.payload()?, proto)?}),
            (Some(Tag::None(true)), _) => {
                position.payload()?;
                json!({"none":true})
            }
            (Some(Tag::Ok(x)), _) => json!({"ok":x.render(position.payload()?, proto)?}),
            (Some(Tag::Err(x)), _) => json!({"err":x.render(position.payload()?, proto)?}),
            _ => {
                return Err(invalid(
                    "absent, noncanonical or over-depth function_case literal",
                ))
            }
        };
        Ok(value)
    }
}

impl FunctionCase {
    pub(crate) fn from_predicate(value: &Value) -> Result<Self> {
        use function_case::Expect;
        if !value.as_object().is_some_and(|o| o.len() == 2) {
            return Err(invalid("function_case requires exactly args and expect"));
        }
        let args = value["args"]
            .as_array()
            .ok_or_else(|| invalid("function_case requires an args array"))?
            .iter()
            .map(CaseLiteral::from_literal)
            .collect::<Result<_>>()?;
        let outcome = value["expect"]
            .as_object()
            .filter(|o| o.len() == 1)
            .ok_or_else(|| invalid("function_case expects exactly one outcome"))?;
        let expect = if let Some(result) = outcome.get("ok") {
            Expect::Ok(CaseLiteral::from_literal(result)?)
        } else {
            let label = outcome
                .get("error")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| invalid("function_case requires ok or a nonempty error label"))?;
            Expect::Error(label.to_owned())
        };
        Ok(Self {
            args,
            expect: Some(expect),
        })
    }

    pub(crate) fn predicate(&self) -> Result<Value> {
        use function_case::Expect;
        let args = self
            .args
            .iter()
            .map(CaseLiteral::literal)
            .collect::<Result<Vec<_>>>()?;
        let expect = match self.expect.as_ref() {
            Some(Expect::Ok(value)) => json!({"ok":value.literal()?}),
            Some(Expect::Error(label)) if !label.is_empty() => json!({"error":label}),
            _ => return Err(invalid("missing function_case outcome")),
        };
        Ok(json!({"args":args,"expect":expect}))
    }

    pub(crate) fn proto_json(&self) -> Option<Value> {
        use function_case::Expect;
        let mut row = match self.expect.as_ref()? {
            Expect::Ok(value) => json!({"ok":value.proto_json()?}),
            Expect::Error(label) => json!({"error":label}),
        };
        if !self.args.is_empty() {
            row["args"] = Value::Array(
                self.args
                    .iter()
                    .map(CaseLiteral::proto_json)
                    .collect::<Option<_>>()?,
            );
        }
        Some(row)
    }
}

/// Validate one untyped function_case predicate at the authoring boundary.
pub fn validate_function_case(predicate: &Value) -> Result<()> {
    FunctionCase::from_predicate(predicate).map(|_| ())
}

/// Check all rules of one contract, including declarations in any order.
pub fn validate_function_cases(rules: &[&Value]) -> Result<()> {
    check_membership(rules.iter().map(|rule| {
        (
            rule["kind"].as_str().unwrap_or_default(),
            rule.get("predicate"),
            rule["error_label"].as_str(),
        )
    }))
}

pub(crate) fn check_membership<'a>(
    rules: impl Iterator<Item = (&'a str, Option<&'a Value>, Option<&'a str>)>,
) -> Result<()> {
    let mut inputs = BTreeSet::new();
    let mut declarations = BTreeSet::new();
    let mut expected = BTreeSet::new();
    for (kind, predicate, label) in rules {
        match kind {
            "error_declaration" => declarations.extend(label),
            "function_case" => {
                let case = predicate.ok_or_else(|| invalid("missing function_case predicate"))?;
                validate_function_case(case)?;
                if !inputs.insert(serde_json::to_vec(&case["args"])?) {
                    return Err(invalid("duplicate function_case input tuple"));
                }
                if let Some(error) = case["expect"]["error"].as_str() {
                    expected.insert(error);
                }
            }
            _ => {}
        }
    }
    if let Some(error) = expected.difference(&declarations).next() {
        return Err(invalid(format!("undeclared function_case error {error}")));
    }
    Ok(())
}

pub(crate) fn check_profile(unified: bool, manifest: &Manifest) -> Result<()> {
    if !unified || manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return Err(invalid(
            "function_case requires the unified callable-effects profile",
        ));
    }
    Ok(())
}

pub(crate) fn check_row(table: &str, row: &Value, unified: bool) -> Result<()> {
    if table == "contract_rules" && row["predicate"].get("expect").is_some() && row["kind"] != "function_case" {
        return Err(invalid(
            "function_case predicate requires function_case rule kind",
        ));
    }
    if row["kind"] != "function_case" || !matches!(table, "contract_rules" | "verification_obligations") {
        return Ok(());
    }
    if !unified {
        return Err(invalid("function_case requires a unified package"));
    }
    if table == "contract_rules" {
        if ["error_label", "check_boundary", "allowed_features"]
            .iter()
            .any(|key| row.get(*key).is_some())
        {
            return Err(invalid("function_case admits only a predicate"));
        }
        validate_function_case(&row["predicate"])?;
        let rule = json!({"kind":"function_case","predicate":row["predicate"]});
        if row["rule_hash"] != content_hash("llmlang-server-rule-v1", &rule)? {
            return Err(invalid("invalid function_case rule identity"));
        }
    } else {
        let callee = row.get("callee_impl_hash");
        let required = row.get("caller_required_contract_hash");
        let public = row.get("public_contract_hash");
        if row.get("struct_impl_hash").is_some()
            || !matches!(
                (callee, required, public),
                (None, None, _) | (Some(_), Some(_), None)
            )
            || [callee, required, public]
                .into_iter()
                .flatten()
                .any(|v| !v.is_string())
        {
            return Err(invalid("invalid function_case obligation role"));
        }
    }
    Ok(())
}

/// A history row cannot introduce a new call edge or bind a different
/// provider. Use only the references of the admitted bodies and bindings.
pub(crate) fn check_obligations(graph: &crate::Graph) -> Result<()> {
    use crate::{Relation, Row};
    for node in graph.objects_in_tables(&["verification_obligations"]) {
        let Row::VerificationObligation(row) = &node.object().row else {
            continue;
        };
        if row.kind != "function_case" {
            continue;
        }
        let caller = graph
            .get("functions", &[&row.caller_impl_hash])
            .ok_or_else(|| invalid("missing function_case subject"))?;
        let contract = if let Some(required) = &row.caller_required_contract_hash {
            if !caller.call_references().any(|(callee, pin)| {
                Some(&callee.object().storage_key) == row.callee_impl_hash.as_ref()
                    && &pin.object().storage_key == required
            }) {
                return Err(invalid("function_case does not match a pinned call"));
            }
            required
        } else if let Some(public) = &row.public_contract_hash {
            if !caller.incoming().any(|(relation, binding)| {
                relation == Relation::Implementation
                    && matches!(&binding.object().row, Row::Binding(_))
                    && binding.outgoing().any(|(kind, api)| {
                        kind == Relation::Interface
                            && matches!(&api.object().row, Row::UnifiedInterface(i) if &i.public_contract_hash == public)
                    })
            }) {
                return Err(invalid("function_case does not match a public binding"));
            }
            public
        } else {
            let Row::UnifiedFunction(provider) = &caller.object().row else {
                return Err(invalid("function_case requires a unified function"));
            };
            &provider.provided_contract_hash
        };
        let subject = graph
            .get("contracts", &[contract])
            .ok_or_else(|| invalid("missing function_case contract"))?;
        if !subject.incoming().any(|(kind, rule)| {
            kind == Relation::OwningContract
                && matches!(&rule.object().row, Row::ContractRule(r) if r.kind == "function_case")
        }) {
            return Err(invalid(
                "function_case obligation requires a matching case contract",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
