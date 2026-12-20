//! Closed comparison of the archived balance-transfer entry.

use super::{DirectCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "balance_entry_archive_comparison";

/// Original implementation, required contract, and source interface for each distinct call.
pub const CALLS: [(&str, &str, Option<&str>); 17] = [
    (
        "59cf0eff4d86cc9cd2f17e852b09ff70aa7dffbfc4b7192397ff3ab6ed92407e",
        "18fa62431b449f6237b5b73563c78a7e0d32da16c4a0238d23b5af8ed11486ac",
        Some("stdlib.zip"),
    ),
    (
        "13d2cafabf0d197bde35a4148da2caf57fb1d035ecde71a9eaf308c91565ef00",
        "8f6d9460e07f7c2ec4566ef6c9741a238ec484efdd2ee1d5881a1b1f464e8a3c",
        Some("stdlib.iter_mut"),
    ),
    (
        "99536059900a45d704e2563ac2643f6d47157f740ef90f6a39d170547d652846",
        "cdeea1c91c9aa35d29da111587958fb7d543fc4fca168eb81bc4557cb4735a52",
        Some("stdlib.iter"),
    ),
    (
        "eb5fd9f896223fa048c1d00a5560e7980b06ffd81bab97b73d8848331389c58f",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.is_empty"),
    ),
    (
        "47ab10b8cff94ecf988b54577a39325444b33868d407a5f70ab7ca49c2966e6e",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.is_ascii_digit"),
    ),
    (
        "c3b1e3b6d4e4b61792b0c12a52de47336aab3507a46d044aa6737d2fe7b1636d",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.and_then"),
    ),
    (
        "c0440759f7fe6c8a783e09fd80ffe8afdbe0ae6e351648100b8d8b8547320b02",
        "d03005eb596e6eee124d9203729523d61205a19891522f818f03b126834fd1cc",
        Some("stdlib.checked_mul"),
    ),
    (
        "6c62e86fad64f5b29a0c3fe524d8161cb1dea4c51f5e35b8cc526052f1de2c85",
        "0b63a74af5ea05181b63f677d87a987abcd3f220149ee950187d2c207932fffe",
        Some("stdlib.checked_add"),
    ),
    (
        "82b274493d26bc975456543af8c457404b456a1e6054abe95207c58a263c9e65",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.io.stderr"),
    ),
    (
        "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.io.write_all"),
    ),
    (
        "89f31b264e44ac67b68547b3677c2b8f4c3c5c1151b3a5342ede3ffde1959ae2",
        "839e2830941e10e4e94e6ea98ebfcff9888a561d4972e336507989a4d5e9b22a",
        None,
    ),
    (
        "3f1cb476211d4d615cc7407fad48364c796fc0c7a4db50c03d2ca97fab13acd4",
        "f14e87c866b42b7c935605a672f4d43311ffc59ba5cd19410fa8da7bd73b8440",
        None,
    ),
    (
        "b27ae42b046598cb3f66c51841eb2801e47bf62f55cbc0308debbca1f5321017",
        "0a92c07587793da8df7b41a7ba29056d7623e87963c9352ec40b0fb5ee02e04d",
        None,
    ),
    (
        "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832",
        "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f",
        Some("stdlib.to_vec"),
    ),
    (
        "9ec49a7e4d5c1fc2c79604042ec41ba723a9532a66b01eb0d360fc1accaa23b5",
        "75b2cd30fae106516f98523cf2cdf25bd7cb979ce0a1737a66ac4f9585916f37",
        Some("stdlib.push_value"),
    ),
    (
        "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1",
        "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c",
        Some("stdlib.extend_from_slice"),
    ),
    (
        "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.io.stdout"),
    ),
];

fn expected_calls() -> [DirectCall; 17] {
    CALLS.map(|(implementation, contract, _)| DirectCall {
        impl_hash: implementation.into(),
        required_contract_hash: contract.into(),
    })
}

/// Retain the parser, checked provider outcomes, journal gate and exact report order.
pub fn comparison_body(calls: &[DirectCall; 17]) -> Result<Value> {
    if *calls != expected_calls() {
        return Err(invalid("changed archived balance entry providers"));
    }
    let [zip, iter_mut, iter, empty, digit, and_then, checked_mul, checked_add, stderr, write_all, check_status, guarded_transfer, reconcile, to_vec, push, append, stdout] =
        calls;
    Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
        "kind":KIND,
        "signature":"(args: LaunchArgs) -> ExitStatus",
        "target":{"arch":"x86_64","os":"linux"},
        "parse":{
            "arity":3,"ordered_fields":["source","destination","amount"],"initial_slots":[0,0,0],"type":"u64",
            "zip":zip,"exclusive_slots":iter_mut,"shared_raw_arguments":iter,"reject_empty":empty,
            "digit_test":digit,"digit_origin":b'0',"radix":10,"multiply":checked_mul,
            "then":and_then,"add":checked_add,"update":"exclusive_slot",
            "reject_amount_zero":true,"invalid_status":2,"invalid_diagnostic":b"invalid input\n"
        },
        "journal":{
            "candidate":[["amount","amount"]],
            "before":["source","destination","empty_journal_slice"],
            "guard":check_status,
            "status_projections":{"1":["insufficient funds","before",1],"2":["balance overflow","before",1],
                                  "0":"check_candidate","otherwise":"inconsistent"},
            "projections":{"call":guarded_transfer,"arguments":["source","destination","amount"],
                           "ordered_recipients":[false,true],"require":"Ok"},
            "reconciliation":{"call":reconcile,"arguments":["source","destination","source_after",
                                "destination_after","debit","credit"],"require":"Ok(true)"},
            "commit":["source_after","destination_after","full_journal_slice"],
            "commit_label":"committed","commit_status":0,
            "inconsistent_status":2,"inconsistent_diagnostic":b"inconsistent transaction\n"
        },
        "report":{
            "owned_label":to_vec,"ordered_values":["source_after","destination_after","journal_length_as_u64"],
            "decimal":{"buffer_bytes":20,"initial_byte":0,"cursor":"buffer_length","direction":"backward",
                       "division":10,"digit_origin":b'0',"emit_zero":true,"stop":"remaining_zero"},
            "push":push,"append":append,"separator":b' ',"terminator":b'\n'
        },
        "stdio":{
            "stderr":stderr,"stdout":stdout,"write_all":write_all,"arguments":["exclusive_file","shared_bytes"],
            "diagnostic":"write_if_acquired_ignore_write_result","output":"write_entire_report",
            "output_error_status":2,"output_success":"selected_status","cleanup":"release_owned_acquired_files"
        }
    }}))
}

/// Project the complete original archive source under its exact call requirements.
pub fn project(source: &str, calls: &[DirectCall; 17]) -> Result<Value> {
    let (guard, guard_contract, _) = CALLS[10];
    let (transfer, transfer_contract, _) = CALLS[11];
    let (reconcile, reconcile_contract, _) = CALLS[12];
    let expected: Block = parse_quote! {
        {
            let mut values = [0_u64; 3];
            let valid = 'parse: {
                if slice::len(args) != 3 { break 'parse false; }
                for (value, token) in stdlib::zip(stdlib::iter_mut(values), stdlib::iter(args)) {
                    if stdlib::is_empty(token) { break 'parse false; }
                    for &byte in token {
                        if !stdlib::is_ascii_digit(byte) { break 'parse false; }
                        let digit = (byte - b'0') as U64;
                        let Some(parsed) = stdlib::and_then(stdlib::checked_mul(value, 10), |prefix| stdlib::checked_add(prefix, digit)) else {
                            break 'parse false;
                        };
                        *value = parsed;
                    }
                }
                values[2] != 0
            };
            if !valid {
                if let Ok(mut error) = stdlib::io::stderr() {
                    let _ = stdlib::io::write_all(&mut error, &b"invalid input\n"[..]);
                }
                return 2;
            }
            let [source, destination, amount] = values;
            let entry = [(amount, amount)];
            let before = (source, destination, &entry[..0]);
            let (outcome, state, status) = 'transfer: {
                let [(debit, credit)] = entry;
                match call(#guard, #guard_contract, source, destination, amount) {
                    Ok(1) => break 'transfer (&b"insufficient funds"[..], before, 1),
                    Ok(2) => break 'transfer (&b"balance overflow"[..], before, 1),
                    Ok(0) => (),
                    _ => {
                        if let Ok(mut error) = stdlib::io::stderr() {
                            let _ = stdlib::io::write_all(&mut error, &b"inconsistent transaction\n"[..]);
                        }
                        return 2;
                    }
                }
                let Ok(source_after) = call(#transfer, #transfer_contract, source, destination, amount, false) else {
                    if let Ok(mut error) = stdlib::io::stderr() {
                        let _ = stdlib::io::write_all(&mut error, &b"inconsistent transaction\n"[..]);
                    }
                    return 2;
                };
                let Ok(destination_after) = call(#transfer, #transfer_contract, source, destination, amount, true) else {
                    if let Ok(mut error) = stdlib::io::stderr() {
                        let _ = stdlib::io::write_all(&mut error, &b"inconsistent transaction\n"[..]);
                    }
                    return 2;
                };
                let Ok(true) = call(#reconcile, #reconcile_contract, source, destination, source_after, destination_after, debit, credit) else {
                    if let Ok(mut error) = stdlib::io::stderr() {
                        let _ = stdlib::io::write_all(&mut error, &b"inconsistent transaction\n"[..]);
                    }
                    return 2;
                };
                (&b"committed"[..], (source_after, destination_after, &entry[..]), 0)
            };
            let (source_after, destination_after, ledger) = state;
            let mut report = stdlib::to_vec(outcome);
            for value in [source_after, destination_after, slice::len(ledger) as U64] {
                let mut digits = [0u8; 20];
                let mut start = slice::len(digits);
                let mut remaining = value;
                loop {
                    start -= 1;
                    digits[start] = b'0' + (remaining % 10) as U8;
                    remaining /= 10;
                    if remaining == 0 { break; }
                }
                stdlib::push_value(report, b' ');
                stdlib::extend_from_slice(report, &digits[start..]);
            }
            stdlib::push_value(report, b'\n');
            let mut output = match stdlib::io::stdout() {
                Ok(file) => file,
                Err(_) => return 2,
            };
            match stdlib::io::write_all(&mut output, &report[..]) {
                Ok(()) => status,
                Err(_) => 2,
            }
        }
    };
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived balance entry source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived balance entry source"));
    }
    comparison_body(calls)
}

/// Decode only the complete original archive comparison representation.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body(&expected_calls())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived balance entry comparison"));
    }
    Ok(expected)
}
