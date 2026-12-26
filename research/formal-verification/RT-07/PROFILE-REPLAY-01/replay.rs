// Compile the maintained modules directly. Only expose their ordinary replay call.
#[path = "../../../../draft/src/server/cache_stats.rs"]
mod cache_stats;
#[path = "../../../../draft/src/server/proof_receipts.rs"]
mod proof_receipts;
#[path = "../../../../draft/src/server/boolean_certificates.rs"]
mod boolean_certificates;

fn main() {
    let input: serde_json::Value = serde_json::from_reader(std::io::stdin()).unwrap();
    let wire = input["wire"].as_str().unwrap();
    let key = boolean_certificates::key(&input["manifest"], wire).unwrap();
    let payload: Vec<u8> = serde_json::from_value(input["payload"].clone()).unwrap();
    let mut report = serde_json::json!({});
    let valid = boolean_certificates::replay(wire, &key, &payload, &mut report);
    println!("{}", serde_json::json!({"key": key, "valid": valid, "report": report}));
}
