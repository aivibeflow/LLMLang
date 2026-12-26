//! Execute the detached guarded item with ordinary selected native providers.

use super::{native, one_function, validation, Plan, Result, Server, Value, TARGET};
use quote::ToTokens;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{path::Path, process::Command};
use syn::{parse_quote, ItemFn};

fn root(renderer: &syn::Ident, case_count: usize, expected_total: usize) -> ItemFn {
    parse_quote! {
        fn main() {
            let mut arguments = std::env::args_os().skip(1);
            let path = arguments.next().expect("renderer observation corpus");
            assert!(arguments.next().is_none());
            let corpus = std::fs::read(path).expect("read observation corpus");
            let mut remaining = corpus.as_slice();
            let mut observed_bytes = 0usize;
            for index in 0..#case_count {
                let (header, rest) = remaining.split_at(8);
                let len = usize::from(u16::from_le_bytes(header[..2].try_into().unwrap()));
                let helper = match header[2] {
                    0 => false,
                    1 => true,
                    _ => panic!("invalid helper byte in case {index}"),
                };
                let arity = header[3];
                let expected_len = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
                let (frame, rest) = rest.split_at(len);
                let (expected, next) = rest.split_at(expected_len);
                let result: Result<Vec<u8>, LlmlangError> = #renderer(frame, helper, arity);
                let actual = result.expect("guarded renderer returned a checked Rust error");
                assert_eq!(actual, expected, "renderer case {index}");
                observed_bytes += actual.len();
                remaining = next;
            }
            assert!(remaining.is_empty(), "trailing corpus data");
            assert_eq!(observed_bytes, #expected_total);
            println!("checked {} complete results ({} bytes)", #case_count, observed_bytes);
        }
    }
}

fn check_root(plan: &Plan, source: &str, expected: &ItemFn) -> Result<()> {
    plan.check_assembled(source)?;
    let file = syn::parse_file(source).map_err(validation)?;
    let witness = one_function(&file, &expected.sig.ident)?;
    if witness.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(
            "assembled renderer executable changed its private observation root",
        ));
    }
    Ok(())
}

fn expected_bytes(corpus: &[u8], cases: usize) -> Result<usize> {
    let mut input = corpus;
    let mut expected_bytes = 0;
    for _ in 0..cases {
        let (header, rest) = input
            .split_at_checked(8)
            .ok_or_else(|| validation("missing guarded renderer corpus record header"))?;
        let len = usize::from(u16::from_le_bytes(
            header[..2].try_into().expect("header width"),
        ));
        let expected = u32::from_le_bytes(header[4..].try_into().expect("header width")) as usize;
        if header[2] > 1 || len > 1289 || expected > 164_931 {
            return Err(validation(
                "guarded renderer corpus exceeds its case domain",
            ));
        }
        input = rest
            .get(len + expected..)
            .ok_or_else(|| validation("incomplete guarded renderer corpus record"))?;
        expected_bytes += expected;
    }
    if !input.is_empty() {
        return Err(validation("trailing guarded renderer corpus records"));
    }
    Ok(expected_bytes)
}

pub(super) fn check(server: &Server, plan: &Plan, output: &mut native::Output) -> Result<Value> {
    let oracle = Command::new("python3")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"))
        .args([
            "-B",
            "bootstrap_guarded_renderer_cases.py",
            "--encoded-corpus",
        ])
        .output()?;
    if !oracle.status.success() {
        return Err(validation(String::from_utf8_lossy(&oracle.stderr)));
    }
    let [explicit, reference, pairs]: [usize; 3] = serde_json::from_slice(&oracle.stderr)?;
    if (explicit, reference, pairs) != (49, 595, 65_536) {
        return Err(validation(
            "guarded renderer oracle changed its exact corpus coverage",
        ));
    }
    let count = explicit + reference + pairs;
    let expected_count = expected_bytes(&oracle.stdout, count)?;
    let renderer = &plan.item.sig.ident;
    let witness = root(renderer, count, expected_count);
    let invalid_witness = root(
        &native::source_symbol(&plan.providers[0].call.callee_impl_hash),
        count,
        expected_count,
    );
    let invalid = format!("{}\n{}", output.source, invalid_witness.to_token_stream());
    assert!(check_root(plan, &invalid, &witness).is_err());
    output.source.push('\n');
    output
        .source
        .push_str(&witness.to_token_stream().to_string());
    check_root(plan, &output.source, &witness)?;
    output.executable = true;

    let work = crate::tests::private_state_directory();
    let corpus = work.path().join("guarded-renderer-corpus.bin");
    std::fs::write(&corpus, &oracle.stdout)?;
    let expected_stdout = format!("checked {count} complete results ({expected_count} bytes)\n");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let compiler = Command::new(&rustc).arg("--version").output()?;
    if !compiler.status.success() || !compiler.stderr.is_empty() {
        return Err(validation("cannot identify the guarded renderer compiler"));
    }
    let compiler = std::str::from_utf8(&compiler.stdout)
        .map_err(validation)?
        .trim();
    let mut profiles = Vec::new();
    for (name, optimize) in [("O0", false), ("O3", true)] {
        let binary = work.path().join(name);
        native::compile(output, &binary, TARGET, false, optimize, Some(&server.root))?;
        let observed = Command::new(&binary).arg(&corpus).output()?;
        assert!(
            observed.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&observed.stderr),
        );
        assert!(
            observed.stderr.is_empty(),
            "{name}: unexpected renderer witness stderr"
        );
        assert_eq!(observed.stdout, expected_stdout.as_bytes(), "{name}");
        profiles.push(json!({
            "optimization": name,
            "status":"ALL_OUTPUTS_MATCHED",
        }));
    }

    Ok(json!({
        "status":"OBSERVED_DETACHED_EXECUTION",
        "scope":"exact active vector providers on executions with successful reservation",
        "target":TARGET,
        "compiler":compiler,
        "observations_per_profile":count,
        "explicit_guard_cases":explicit,
        "standalone_reference_cases":reference,
        "single_record_opcode_operand_pairs":pairs,
        "matched_output_bytes_per_profile":expected_count,
        "corpus_sha256":format!("{:x}", Sha256::digest(&oracle.stdout)),
        "executable_rust_sha256":format!("{:x}", Sha256::digest(output.source.as_bytes())),
        "profiles":profiles,
    }))
}
