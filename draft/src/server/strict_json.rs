//! Decode JSON without choosing a winner for ambiguous object members.
//! Compare decoded names within each object, including objects inside arrays.

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::fmt;

struct Unique(Value);

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        input.deserialize_any(Json)
    }
}

struct Json;

impl<'de> Visitor<'de> for Json {
    type Value = Unique;

    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("JSON with unique object keys")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut input: A) -> Result<Unique, A::Error> {
        let mut fields = Map::new();
        while let Some(key) = input.next_key::<String>()? {
            if fields.contains_key(&key) {
                return Err(A::Error::custom("duplicate JSON key"));
            }
            fields.insert(key, input.next_value::<Unique>()?.0);
        }
        Ok(Unique(Value::Object(fields)))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut input: A) -> Result<Unique, A::Error> {
        let mut values = Vec::new();
        while let Some(Unique(value)) = input.next_element()? {
            values.push(value);
        }
        Ok(Unique(Value::Array(values)))
    }

    fn visit_unit<E>(self) -> Result<Unique, E> {
        Ok(Unique(Value::Null))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Unique, E> {
        serde_json::Number::from_f64(value)
            .map(|n| Unique(Value::Number(n)))
            .ok_or_else(|| E::custom("non-finite JSON number"))
    }

    fn visit_str<E>(self, value: &str) -> Result<Unique, E> {
        Ok(Unique(value.into()))
    }
}

pub(super) fn from_slice(bytes: &[u8]) -> serde_json::Result<Value> {
    serde_json::from_slice(bytes).map(|Unique(value)| value)
}

#[cfg(test)]
mod tests {
    use super::super::parse_message;
    use serde_json::{json, Value};

    // The two rules share a field name but are separate objects.
    const CALL: &str = r#"{"jsonrpc":"2.0","id":9,"method":"tools/call",
        "params":{"name":"apply_change_set","arguments":{
            "workspace_id":"current","expected_revision":0,"idempotency_key":"checked",
            "operations":[{"op":"put_contract","id":"checked","rules":[
                {"kind":"error_declaration","error_label":"ArithmeticOverflow"},
                {"kind":"conversion_check","predicate":{"binding":"v1","level":"runtime"}}
            ]}]}}}"#;

    #[test]
    fn valid_messages_keep_their_values() {
        for raw in [
            CALL,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"values":[null,false,true,-1,18446744073709551615,-0.0,1.25e-9,"é"]}"#,
        ] {
            assert_eq!(
                parse_message(raw.as_bytes()).unwrap(),
                serde_json::from_str::<Value>(raw).unwrap()
            );
        }
    }

    #[test]
    fn duplicate_members_at_any_depth_are_parse_errors() {
        let expected = json!({"jsonrpc":"2.0","id":null,
            "error":{"code":-32700,"message":"Parse error"}});
        for raw in [
            CALL.replace(r#""method":"#, r#""method":"tools/call","method":"#),
            CALL.replace(r#""arguments":"#, r#""arguments":{},"arguments":"#),
            CALL.replace(r#""op":"#, r#""op":"put_contract","op":"#),
            CALL.replace(r#""predicate":"#, r#""predicate":false,"predicate":"#),
            CALL.replace(r#""binding":"#, r#""binding":"v1","binding":"#),
        ] {
            assert_eq!(
                serde_json::from_str::<Value>(&raw).unwrap(),
                serde_json::from_str::<Value>(CALL).unwrap()
            );
            assert_eq!(parse_message(raw.as_bytes()).unwrap_err(), expected);
        }
        let ambiguous = br#"{"jsonrpc":"2.0","id":1,"id":2,"method":"tools/list"}"#;
        assert_eq!(parse_message(ambiguous).unwrap_err(), expected);
        for raw in [b"{".as_slice(), b"{} null", b"\xff"] {
            assert_eq!(parse_message(raw).unwrap_err(), expected);
        }
    }
}
