//! Prove bounds for the archived current launcher's command receive prefix.

use super::{
    hash, local_name, receive_loop_with_limit, receive_proof, same_statement, validation, Result,
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

const BUFFER: u64 = 98_305;
const LIMITS: [u64; 5] = [BUFFER, 16_385, 12_289, 8_193, 1_285];

/// Check the closed prefix and derive the cursor bounds for each selected limit.
/// The caller still needs ownership and the exact selected read-provider proof.
fn check(source: &Block) -> Result<Value> {
    let [mode, frame, prefix @ ..] = source.stmts.as_slice() else {
        return Err(validation(
            "command launcher requires its argument dispatch and receive prefix",
        ));
    };
    let mode = local_name(mode)?;
    if !same_statement(
        frame,
        parse_quote! {
            if #mode == 0 { return bootstrap_rust_compiller::run_frame() as I32; }
        },
    ) {
        return Err(validation(
            "command receive must follow the mode-zero return",
        ));
    }
    let [large, wide, middle, small, default] = LIMITS.map(proc_macro2::Literal::u64_unsuffixed);
    let pins = receive_loop_with_limit(prefix, BUFFER, |limit, _| {
        parse_quote! {
            let #limit: USize = match #mode {
                11 => #large, 9 | 10 => #wide, 7 => #middle, 6 | 8 => #small, _ => #default
            };
        }
    })?;
    let mut certificates = Vec::new();
    for limit in LIMITS {
        if limit > BUFFER {
            return Err(validation("command receive limit exceeds its allocation"));
        }
        certificates
            .push(json!({"limit": limit, "induction": receive_proof::check_induction(limit)?}));
    }
    let checked_prefix: Vec<_> = source.stmts[..8]
        .iter()
        .map(|stmt| stmt.to_token_stream().to_string())
        .collect();
    let mut result = json!({
        "status": "CHECKED_CONDITIONAL",
        "buffer_capacity": BUFFER,
        "read_outcome_pin": pins[0],
        "read_error_pin": pins[1],
        "limit_certificates": certificates,
    });
    result["query_hash"] = json!(hash(&(
        "llmlang-launcher-receive-bounds/v1",
        checked_prefix,
        &result
    ))?);
    Ok(result)
}

#[test]
fn archive_command_receive_bounds_follow_all_mode_limits() -> Result<()> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bootstrap_rust_compiller/functions.json");
    let rows: Vec<Value> = serde_json::from_slice(&std::fs::read(path).map_err(validation)?)?;
    let row = rows.iter().find(|row| {
        row["implHash"] == "217293a4911d3d5bcfe8c4a41fb16c094b2bee96d389962f8b321f7a29d733ac"
    });
    let row = row.ok_or_else(|| validation("missing exact archived launcher row"))?;
    let active = row["canonicalBody"]
        .as_str()
        .unwrap()
        .replace("Usize", "USize");
    let result = check(&syn::parse_str(&active).map_err(validation)?)?;
    assert_eq!(result["buffer_capacity"], BUFFER);
    let limits: Vec<u64> = result["limit_certificates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["limit"].as_u64().unwrap())
        .collect();
    assert_eq!(limits, LIMITS);

    let allocation = vec![0_u8; BUFFER as usize];
    for limit in LIMITS.map(|limit| limit as usize) {
        for used in 0..limit {
            let suffix = allocation
                .get(used..limit)
                .expect("exclusive suffix fits the allocation");
            assert!(!suffix.is_empty());
            for count in [1, suffix.len()] {
                let next = used + count;
                assert!(next > used && next <= limit);
                assert_eq!(next < limit, count < suffix.len());
                assert!(allocation.get(..next).is_some());
            }
        }
    }
    for (before, after) in [
        ("mode == 0", "mode == 1"),
        ("11 => 98305", "11 => 98306"),
        ("_ => 1285", "_ => 0"),
        ("used..limit", "used.."),
        ("used == limit", "used > limit"),
    ] {
        let changed = active.replacen(before, after, 1);
        assert_ne!(changed, active);
        assert!(
            check(&syn::parse_str(&changed).map_err(validation)?).is_err(),
            "{after}"
        );
    }
    println!(
        "launcher command receive arithmetic {}",
        result["query_hash"]
    );
    Ok(())
}
