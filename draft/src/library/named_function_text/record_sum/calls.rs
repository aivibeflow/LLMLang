//! A mixed call carries declaration pins. Other record calls use selected
//! layout hashes under the ordinary body type spelling. Keep the two
//! namespaces distinct in the AST and share the existing named wire.
use super::*;
use serde::de::Error;

pub(super) type Resolve<'a> = dyn FnMut(&str) -> Result<(Reference, RecordCallSignature)> + 'a;

pub(super) fn named(reference: Reference, signature: RecordCallSignature) -> ScalarReference {
    match reference {
        Reference::Direct(reference) => ScalarReference::RecordDirect {
            reference,
            signature,
        },
        Reference::Package(reference) => ScalarReference::RecordPackage {
            reference,
            signature,
        },
    }
}

pub(super) fn target(entry: &ScalarReference) -> Option<(Reference, RecordCallSignature)> {
    Some(match entry {
        ScalarReference::RecordDirect {
            reference,
            signature,
        } => (Reference::Direct(reference.clone()), signature.clone()),
        ScalarReference::RecordPackage {
            reference,
            signature,
        } => (Reference::Package(reference.clone()), signature.clone()),
        _ => return None,
    })
}

fn declaration(ty: &Ty) -> Result<Value> {
    Ok(match ty {
        Ty::Record(id) => json!({"struct_impl_hash":id}),
        _ => json!(ty.unified_annotation()?.replace(", ", ",")),
    })
}

pub(super) fn check(
    kind: &str,
    reference: &Reference,
    signature: &RecordCallSignature,
) -> Result<()> {
    match (kind, reference) {
        ("interface_call", Reference::Direct(r)) => r.validate()?,
        ("package_call", Reference::Package(r)) => r.validate()?,
        _ => return Err(bad()),
    }
    for ty in signature.parameters.iter().chain([&signature.result]) {
        if &parse_type(&declaration(ty)?)? != ty {
            return Err(bad());
        }
    }
    Ok(())
}

// Do not expose declaration pins as body-surface layout references to
// the graph walker. The retained signature rows own all nested declarations.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Prototype {
    inputs: Vec<Value>,
    output: Value,
}

pub(super) fn serialize<S: serde::Serializer>(
    sig: &RecordCallSignature,
    s: S,
) -> std::result::Result<S::Ok, S::Error> {
    use serde::ser::Error;
    Prototype {
        inputs: sig
            .parameters
            .iter()
            .map(declaration)
            .collect::<Result<_>>()
            .map_err(S::Error::custom)?,
        output: declaration(&sig.result).map_err(S::Error::custom)?,
    }
    .serialize(s)
}

pub(super) fn deserialize<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<RecordCallSignature, D::Error> {
    let proto = Prototype::deserialize(d)?;
    Ok(RecordCallSignature {
        parameters: proto
            .inputs
            .iter()
            .map(parse_type)
            .collect::<Result<_>>()
            .map_err(D::Error::custom)?,
        result: parse_type(&proto.output).map_err(D::Error::custom)?,
    })
}

// Ordinary body type decoding deliberately excludes record payloads.
// Admit their exact spelling only in a typed named reference.
pub(crate) fn wire_type(tag: String) -> Result<Ty> {
    let text = Value::String(tag);
    if let Some(s) = text
        .as_str()
        .filter(|s| s.contains("Record_") && s.contains('<'))
    {
        let ty = parse_type(&text)?;
        if serde_json::to_value(&ty)? != s {
            return Err(bad());
        }
        Ok(ty)
    } else {
        Ok(serde_json::from_value(text)?)
    }
}

pub(crate) fn wire_signature<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<RecordCallSignature, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Wire {
        parameters: Vec<String>,
        result: String,
    }
    let wire = Wire::deserialize(d)?;
    Ok(RecordCallSignature {
        parameters: wire
            .parameters
            .into_iter()
            .map(wire_type)
            .collect::<Result<_>>()
            .map_err(D::Error::custom)?,
        result: wire_type(wire.result).map_err(D::Error::custom)?,
    })
}
