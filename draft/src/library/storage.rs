//! Protobuf persistence for logical values and unified package metadata.

use crate::record::wire::{
    stored_value::Kind, StoredValue, UnifiedIndexEntry, UnifiedPackageManifest, UnifiedTableIndex,
};
use crate::{invalid, Error, Index, Manifest, Result};
use prost::Message;
use serde_json::{Map, Number, Value};

// Leave room in prost's recursion budget for enclosing record messages.
const MAX_DEPTH: usize = 96;

/// Encode a logical value as a deterministic Protobuf tree. The caller
/// enforces any size budget and validates the object's logical schema.
pub fn encode_object(value: &Value) -> Result<Vec<u8>> {
    Ok(to_wire(value)?.encode_to_vec())
}

/// Decode the canonical representation only. An object may be used in a
/// journal or as metadata, so a partial or ambiguous decode is an error.
pub fn decode_object(bytes: &[u8]) -> Result<Value> {
    from_wire(decode_strict(bytes, "object")?)
}

fn decode_strict<M: Message + Default>(bytes: &[u8], name: &str) -> Result<M> {
    let message = M::decode(bytes).map_err(Error::Protobuf)?;
    // Reject unknown and repeated singular fields, alternate field order
    // and non-minimal varints that an ordinary Protobuf decoder accepts.
    if message.encode_to_vec() != bytes {
        return Err(invalid(format!("noncanonical {name} Protobuf encoding")));
    }
    Ok(message)
}

pub(crate) fn to_wire(value: &Value) -> Result<StoredValue> {
    encode_node(value, None, 0)
}

fn encode_node(value: &Value, key: Option<String>, depth: usize) -> Result<StoredValue> {
    if depth > MAX_DEPTH {
        return Err(invalid("stored object exceeds nesting limit"));
    }
    let mut children = Vec::new();
    let kind = match value {
        Value::Null => Kind::Null(true),
        Value::Bool(b) => Kind::Boolean(*b),
        Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                Kind::Unsigned(u)
            } else if let Some(i) = n.as_i64() {
                Kind::Negative(i)
            } else {
                Kind::Real(n.as_f64().ok_or_else(|| invalid("invalid stored number"))?)
            }
        }
        Value::String(text) => Kind::Text(text.clone()),
        Value::Array(values) => {
            children = values
                .iter()
                .map(|v| encode_node(v, None, depth + 1))
                .collect::<Result<_>>()?;
            Kind::Array(true)
        }
        Value::Object(fields) => {
            children = fields
                .iter()
                .map(|(k, v)| encode_node(v, Some(k.clone()), depth + 1))
                .collect::<Result<_>>()?;
            // Independent of serde_json's optional preserve_order feature.
            children.sort_unstable_by(|a, b| a.key.cmp(&b.key));
            Kind::Object(true)
        }
    };
    Ok(StoredValue {
        key,
        kind: Some(kind),
        children,
    })
}

pub(crate) fn from_wire(value: StoredValue) -> Result<Value> {
    decode_node(value, 0)
}

fn decode_node(value: StoredValue, depth: usize) -> Result<Value> {
    if depth > MAX_DEPTH {
        return Err(invalid("stored object exceeds nesting limit"));
    }
    if value.key.is_some() {
        return Err(invalid("unexpected stored object key"));
    }
    let children = value.children;
    let value = match value.kind {
        Some(Kind::Object(true)) => {
            let mut fields = Map::new();
            let mut previous = None;
            for mut child in children {
                let key = child
                    .key
                    .take()
                    .ok_or_else(|| invalid("missing stored object key"))?;
                if previous.as_ref().is_some_and(|last| last >= &key) {
                    return Err(invalid("duplicate or unordered stored object key"));
                }
                previous = Some(key.clone());
                fields.insert(key, decode_node(child, depth + 1)?);
            }
            Value::Object(fields)
        }
        Some(Kind::Array(true)) => Value::Array(
            children
                .into_iter()
                .map(|v| decode_node(v, depth + 1))
                .collect::<Result<_>>()?,
        ),
        _ if !children.is_empty() => return Err(invalid("stored scalar has children")),
        Some(Kind::Null(true)) => Value::Null,
        Some(Kind::Boolean(b)) => Value::Bool(b),
        Some(Kind::Negative(i)) if i < 0 => Value::from(i),
        Some(Kind::Unsigned(u)) => Value::from(u),
        Some(Kind::Real(x)) => {
            Value::Number(Number::from_f64(x).ok_or_else(|| invalid("non-finite stored number"))?)
        }
        Some(Kind::Text(text)) => Value::String(text),
        _ => return Err(invalid("missing or invalid stored value kind")),
    };
    Ok(value)
}

pub(crate) fn encode_manifest(manifest: &Manifest) -> Vec<u8> {
    UnifiedPackageManifest {
        profile: Some(manifest.language_version.clone()),
        language_version: Some(manifest.language_version.clone()),
        language_component_registry_digest: Some(
            manifest.language_component_registry_digest.clone(),
        ),
    }
    .encode_to_vec()
}

pub(crate) fn decode_manifest(data: &[u8]) -> Result<Manifest> {
    let stored: UnifiedPackageManifest = decode_strict(data, "unified manifest")?;
    let version = stored
        .language_version
        .ok_or_else(|| invalid("missing language_version"))?;
    if stored.profile.as_ref() != Some(&version) {
        return Err(invalid(
            "unified manifest profile must equal language_version",
        ));
    }
    Ok(Manifest {
        language_version: version,
        language_component_registry_digest: stored
            .language_component_registry_digest
            .ok_or_else(|| invalid("missing language component registry digest"))?,
        dependencies: Default::default(),
    })
}

pub(crate) fn encode_index(index: &Index) -> Result<Vec<u8>> {
    let entries = index
        .iter()
        .map(|(key, &offset)| {
            let content_hash = hex::decode(key).map_err(|_| invalid("invalid index hash"))?;
            Ok(UnifiedIndexEntry {
                content_hash,
                offset,
            })
        })
        .collect::<Result<_>>()?;
    Ok(UnifiedTableIndex { entries }.encode_to_vec())
}

pub(crate) fn decode_index(data: &[u8]) -> Result<Index> {
    let stored: UnifiedTableIndex = decode_strict(data, "unified index")?;
    let mut index = Index::new();
    for entry in stored.entries {
        let hash = hex::encode(entry.content_hash);
        if index.last_key_value().is_some_and(|(key, _)| key >= &hash) {
            return Err(invalid("duplicate or unordered index hash"));
        }
        index.insert(hash, entry.offset);
    }
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn object_round_trip_preserves_numeric_types_and_empty_values() {
        let value = json!({
            "": [],
            "a": [i64::MIN, -1, 0, 1_u64 << 53, (1_u64 << 53) + 1, u64::MAX],
            "b": [0.0, -0.0, 1.0, 1.125, f64::MIN_POSITIVE, f64::MAX],
            "c": [true, false, null, "", {}, "é\0𐀀"],
        });
        let bytes = encode_object(&value).unwrap();
        let restored = decode_object(&bytes).unwrap();
        assert_eq!(value, restored);
        assert_ne!(value.to_string().as_bytes(), bytes);
        assert_eq!(restored["a"][5].as_u64(), Some(u64::MAX));
        assert!(restored["b"][1].as_f64().unwrap().is_sign_negative());
        assert_eq!(bytes, encode_object(&restored).unwrap());
        // The sequence and key ordering are also part of the wire contract.
        assert_eq!(
            hex::encode(encode_object(&json!({"b": -1, "a": 1})).unwrap()),
            "480152050a0161280152050a01622001"
        );
    }

    #[test]
    fn noncanonical_and_ambiguous_objects_are_rejected() {
        for invalid in [
            "",
            "1000",
            "4000",
            "4800",
            "2002",
            "31000000000000f87f", // invalid kinds
            "10011001",
            "10011800",
            "108100",
            "10015800", // duplicate, overlong or unknown
            "0a001001",
            "400152040a001001",
            "480152021001",
            "180152021001",                     // key or child
            "480152050a0161100152050a01611001", // duplicate keys
            "480152050a0162100152050a01611001", // unordered keys
        ] {
            assert!(
                decode_object(&hex::decode(invalid).unwrap()).is_err(),
                "{invalid}"
            );
        }
        assert!(decode_object(br#"{"valid":"JSON"}"#).is_err());
    }

    #[test]
    fn storage_nesting_limit_applies_on_both_paths() {
        let mut value = Value::Null;
        for _ in 0..MAX_DEPTH {
            value = Value::Array(vec![value]);
        }
        let bytes = encode_object(&value).unwrap();
        assert_eq!(value, decode_object(&bytes).unwrap());
        let too_deep = StoredValue {
            key: None,
            kind: Some(Kind::Array(true)),
            children: vec![to_wire(&value).unwrap()],
        };
        assert!(decode_object(&too_deep.encode_to_vec()).is_err());
        assert!(encode_object(&Value::Array(vec![value])).is_err());
    }
}
