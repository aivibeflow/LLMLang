//! Mutate only local model receipts in the disposable test state.
use llmlang_spg::{decode_object, encode_object};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

fn checksum(key: &str, rows: &Value) -> Value {
    json!(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&json!([key, rows])).unwrap())
    ))
}

fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).unwrap()).join("proof-cache");
    let mut seen = [0; 4];
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.is_file() {
            continue;
        }
        let key = path.file_name().unwrap().to_str().unwrap();
        let bytes = fs::read(&path).unwrap();
        let mut receipt = decode_object(&bytes).unwrap();
        let row = &receipt["rows"][0];
        if row.get("witness").is_none() {
            continue;
        }
        assert_eq!(receipt["digest"], checksum(key, &receipt["rows"]));
        let row = &mut receipt["rows"][0];
        if row["kind"] == "state_compatibility" {
            let witness = row["witness"].as_array_mut().unwrap();
            if witness.len() == 1 {
                fs::write(path, &bytes[..bytes.len() - 8]).unwrap();
                seen[0] += 1;
                continue;
            }
            if witness[0]["value"] == witness[1]["value"] {
                seen[3] += 1;
                continue;
            }
            // Violates left < right with both values inside the type.
            witness[0]["value"] = witness[1]["value"].clone();
            seen[1] += 1;
        } else {
            let w = &row["witness"];
            if w["left"] == w["right"] {
                seen[3] += 1;
                continue;
            }
            row["rules"].as_array_mut().unwrap().swap(1, 2);
            seen[2] += 1;
        }
        receipt["digest"] = checksum(key, &receipt["rows"]);
        fs::write(&path, encode_object(&receipt).unwrap()).unwrap();
        assert_eq!(decode_object(&fs::read(path).unwrap()).unwrap(), receipt);
    }
    assert_eq!(seen, [1, 1, 1, 2]);
}
