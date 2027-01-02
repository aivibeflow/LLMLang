#![allow(dead_code)]

use serde_json::{json, Value};
use std::io::{self, Read};

#[path = "query_digest.rs"]
mod proof_receipts;

mod core {
    use crate::proof_receipts::digest;
    use serde_json::{json, Value};
    use std::collections::BTreeMap;

    const FORMAT: &str = "llmlang-bool-enumeration/v1";
    const MAX_VARIABLES: usize = 8;
    const MAX_INPUT: usize = 8192;
    include!("ordinary_kernel.rs");

    pub(super) fn observe(row: &Value) -> Value {
        let wire = row["wire"].as_str().expect("exact wire");
        let key = key(&row["manifest"], wire).expect("exact key");
        let Some(query) = Query::parse(wire) else {
            return json!({"supported": false, "key": key, "accepted": false});
        };
        let payload: Vec<u8> = row["payload"].as_array().expect("untrusted bytes")
            .iter().map(|value| u8::try_from(value.as_u64().expect("unsigned byte")).expect("payload byte")).collect();
        json!({"supported": true, "key": key, "accepted": query.check(&key, &payload)})
    }
}

fn main() {
    let mut encoded = String::new();
    io::stdin().read_to_string(&mut encoded).expect("benchmark input");
    let data: Value = serde_json::from_str(&encoded).expect("fixture JSON");
    let rows: Vec<_> = data.as_array().expect("exact fixture rows").iter().map(core::observe).collect();
    println!("{}", json!(rows));
}
