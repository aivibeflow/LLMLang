//! Exit schedule for a checked single-owner allocation renderer. The input
//! operation is distinct from the byte vector returned by the projector.
use super::*;

#[derive(Default)]
struct Exits {
    writes: Vec<String>,
    releases: Vec<(String, u8)>,
    transfers: Vec<String>,
}

impl Exits {
    // Walk the validated wire expression recursively, including statements
    // nested in value matches. Every use of the owner must be accounted for.
    fn walk(&mut self, v: &Value, path: &str, owner: &Value, append: &PackageCall) -> Result<()> {
        if v == owner {
            return Err(invalid("unaccounted allocation use"));
        }
        match v["kind"].as_str() {
            Some("return") => {
                let value = &v["value"];
                match value["kind"].as_str() {
                    Some("ok") if value["operand"] == *owner => self.transfers.push(path.into()),
                    Some("err")
                        if value["operand"]["kind"] == "integer"
                            && value["operand"]["ty"] == "u8" =>
                    {
                        let status = value["operand"]["value"]
                            .as_str()
                            .and_then(|s| s.parse().ok())
                            .ok_or_else(|| invalid("invalid error code"))?;
                        self.releases.push((path.into(), status));
                    }
                    _ => return Err(invalid("unsupported allocation exit")),
                }
                return Ok(());
            }
            Some("if")
                if v["condition"]["kind"] == "logical_not"
                    && v["condition"]["operand"]["kind"] == "package_call" =>
            {
                let condition: S = serde_json::from_value(v.clone())?;
                let S::If {
                    condition: E::LogicalNot { operand },
                    then_branch,
                    else_branch,
                } = condition
                else {
                    return Err(invalid("missing checked append"));
                };
                let E::PackageCall {
                    reference,
                    signature,
                    arguments,
                } = *operand
                else {
                    return Err(invalid("missing bounded call"));
                };
                if reference != *append
                    || signature != PackageCallSignature::bounded_byte_append(append)?
                    || arguments.len() != 2
                    || serde_json::to_value(&arguments[0])? != *owner
                    || !else_branch.is_empty()
                    || !matches!(then_branch.as_slice(), [S::Return { value: E::Err { operand } }]
                        if matches!(operand.as_ref(), E::Integer { ty: ScalarType::U8, value }
                            if value == &ast::byte_renderer_source::reserved::INSUFFICIENT_CAPACITY.to_string()))
                {
                    return Err(invalid(
                        "expected a checked exclusive append and immediate error",
                    ));
                }
                self.writes.push(path.into());
                self.walk(
                    &v["condition"]["operand"]["arguments"][1],
                    &format!("{path}/condition/operand/arguments/1"),
                    owner,
                    append,
                )?;
                return self.walk(
                    &v["then_branch"],
                    &format!("{path}/then_branch"),
                    owner,
                    append,
                );
            }
            Some("allocation_capacity" | "allocation_len") if v["owner"] == *owner => return Ok(()),
            Some("package_call" | "direct_call" | "fail") => {
                return Err(invalid("unsupported allocation effect"))
            }
            _ => {}
        }
        match v {
            Value::Object(map) => {
                for (key, child) in map {
                    self.walk(child, &format!("{path}/{key}"), owner, append)?;
                }
            }
            Value::Array(items) => {
                for (i, child) in items.iter().enumerate() {
                    self.walk(child, &format!("{path}/{i}"), owner, append)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

// Call only on a renderer independently reopened from its closed named
// record. Normalization checks types, lexical control and ownership.
pub(super) fn schedule(entry: &SemanticFunction, append: &PackageCall) -> Result<Value> {
    let envelope: AstEnvelope = serde_json::from_value(entry.canonical_body.clone())?;
    envelope.validate()?;
    let b = &envelope.body;
    let allocation = ast::utf8_transfer::owner_type();
    if b.parameters
        != [
            view_type(),
            BodyType::Scalar(ScalarType::Bool),
            BodyType::Scalar(ScalarType::U8),
            allocation.clone(),
        ]
        || b.result
            != BodyType::Result(
                Box::new(allocation),
                Box::new(BodyType::Scalar(ScalarType::U8)),
            )
    {
        return Err(invalid("wrong allocation renderer boundary"));
    }
    let mut exits = Exits::default();
    let owner = serde_json::to_value(E::Binding { id: 3 })?;
    exits.walk(
        &entry.canonical_body["body"]["statements"],
        "/body/statements",
        &owner,
        append,
    )?;
    if exits.writes.is_empty()
        || exits.releases.is_empty()
        || exits.transfers != [format!("/body/statements/{}", b.statements.len() - 1)]
    {
        return Err(invalid("expected a unique terminal allocation transfer"));
    }
    Ok(
        json!({"owner":3,"writes":exits.writes,"release_on_error":exits.releases,
        "release_on_provider_error":exits.writes,"transfer":exits.transfers[0]}),
    )
}
