//! A private Linux test target for a selected exact-layout hosted binding.
//! The checked path lowers a literal LLMLang exit status. A separate Rust
//! fixture probes raw argument transport through the same selected adapter.

#[path = "hosted_report_tests.rs"]
mod report_tests;

use super::emit;
use crate::{changes, native::{InterfacePin, Target, LINUX_X86_64}, native_exact_body, native_record, validation, Package, Program, Result, Selection, Server};
use llmlang_spg::{language_component_registry_digest, CallableKind, Manifest, EXACT_LAYOUTS_LANGUAGE_VERSION};
use quote::quote;
use serde_json::{json, Value};
use std::{collections::BTreeMap, ffi::OsString, fs, os::unix::{ffi::OsStringExt, process::CommandExt}, process::Command};

fn exact_hosted_source(
    program: &Program,
    target: Target<'_>,
    expected: &InterfacePin,
    signature_hash: &str,
) -> Result<String> {
    exact_hosted_source_with_body(program, target, expected, signature_hash, true, native_exact_body::lower_hosted_entry)
}

fn exact_hosted_source_with_body(
    program: &Program,
    target: Target<'_>,
    expected: &InterfacePin,
    signature_hash: &str,
    standalone: bool,
    lower: impl FnOnce(&Package, &crate::native::Catalog, &Value, &str) -> Result<syn::Block>,
) -> Result<String> {
    let package = program.package();
    if target != LINUX_X86_64 || package.manifest.language_version != EXACT_LAYOUTS_LANGUAGE_VERSION {
        return Err(validation("the private hosted shim requires exact-layout Linux x86-64"));
    }
    let name = format!("{}.main", program.name);
    let catalog = Server::native_catalog(program)?;
    let binding = catalog.get(&name).filter(|binding| !binding.associated && &binding.pin == expected)
        .ok_or_else(|| validation("missing selected private-test public main binding pin"))?;
    let (scope, implementation) = binding.select(target, &package.tables["functions"])?;
    let row = &package.tables["functions"][implementation];
    let contract = expected.required_contract_hash.as_str();
    if changes::version_identity(&binding.version)? != expected.version_hash
        || changes::interface_identity(&name, contract)? != expected.interface_hash
    {
        return Err(validation("hosted main binding identity mismatch"));
    }
    if scope != target || llmlang_spg::target_scope(row).map_err(validation)? != target
        || llmlang_spg::is_c_import(row)
        || row["provided_contract_hash"] != contract
        || !package.tables["contracts"].get(contract).is_some_and(|row| row["contract_kind"] == "function")
        || package.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == contract)
    {
        return Err(validation("the private hosted shim requires a local exact-target provider and an empty matching contract"));
    }
    if row["function_signature_hash"] != signature_hash {
        return Err(validation("hosted main signature pin mismatch"));
    }
    let signature = package.function_signature(row).map_err(validation)?;
    if signature.callable_kind() != CallableKind::Synchronous
        || signature.typed["safety"] == "unsafe" || signature.typed.get("type_parameters").is_some()
    {
        return Err(validation("the private hosted shim requires an ordinary synchronous main"));
    }
    if changes::function_identity(&signature.typed, &row["canonical_body"], contract, target)? != implementation {
        return Err(validation("hosted main implementation identity mismatch"));
    }
    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing hosted test source"))?;
    let body = lower(&package, &catalog, &signature.typed, source)?;
    let (function, wrapper, requires_std) = emit(&signature.typed, body, Some(program.name.clone()))?;
    if !requires_std {
        return Err(validation("the private hosted shim exercises the LaunchArgs form only"));
    }
    let (functions, _) = native_record::emit(&package, native_record::Reachable::default(), vec![function], &BTreeMap::new())?;
    let aliases = standalone.then(|| quote! {
        type LaunchArgs = Vec<Vec<u8>>;
        type ExitStatus = i32;
    }).unwrap_or_default();
    Ok(format!("{aliases}\n{functions}\n{wrapper}\n"))
}

fn fixture(typed: Value, source: &str) -> (Program, InterfacePin, String) {
    fixture_for_edition(typed, source, EXACT_LAYOUTS_LANGUAGE_VERSION)
}

fn fixture_for_edition(typed: Value, source: &str, edition: &str) -> (Program, InterfacePin, String) {
    let mut package = Package::empty(Manifest {
        language_version: edition.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    });
    let signature = package.stage_function_signature(&typed).unwrap();
    let contract = changes::contract_identity(&package.manifest, "function", &Value::Null, std::iter::empty()).unwrap();
    let version = changes::version_identity("1").unwrap();
    let interface = changes::interface_identity("example.main", &contract).unwrap();
    let provider = changes::function_identity(&typed, &json!(source), &contract, LINUX_X86_64).unwrap();
    for (table, key, row) in [
        ("versions", version.as_str(), json!({"version": "1", "version_hash": version})),
        ("interfaces", interface.as_str(), json!({"name": "example.main", "public_contract_hash": contract})),
        ("bindings", "selected-main", json!({"version_hash": version, "interface_hash": interface,
            "impl_hash": provider, "arch": "x86_64", "os": "linux"})),
        ("functions", provider.as_str(), json!({"function_signature_hash": signature, "canonical_body": source,
            "provided_contract_hash": contract, "impl_hash": provider, "arch": "x86_64", "os": "linux"})),
        ("contracts", contract.as_str(), json!({"contract_kind": "function"})),
    ] {
        package.tables.get_mut(table).unwrap().insert(key.into(), row);
    }
    let program = Program {
        name: "example".into(),
        selection: Selection { binding_version: Some("1".into()), entry_point: None, publication_projection: false },
        manifest: package.manifest,
        tables: package.tables,
            unified: false,
    };
    let expected = InterfacePin {
        name: "example.main".into(), version_hash: version,
        interface_hash: interface, required_contract_hash: contract,
    };
    (program, expected, signature)
}

fn launch_signature() -> Value {
    json!({"parameters": [{"name": "args", "type": "LaunchArgs"}], "result": "ExitStatus"})
}

#[test]
fn exact_hosted_emitter_runs_the_pinned_main_with_raw_argv() {
    let body = r#"{
        if args == [vec![0xff, 0x80], vec![], b"a b".to_vec()] { 37 } else { 91 }
    }"#;
    let (program, expected, signature) = fixture(launch_signature(), body);
    let emitted = exact_hosted_source_with_body(
        &program, LINUX_X86_64, &expected, &signature, true, |_, _, _, source| syn::parse_str(source).map_err(validation),
    ).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("main.rs");
    let executable = directory.path().join("program");
    fs::write(&source, emitted).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let compiled = Command::new(&rustc).args(["--edition=2021", "-C", optimization])
            .arg(&source).arg("-o").arg(&executable).output().unwrap();
        assert!(compiled.status.success(), "{optimization}: {}", String::from_utf8_lossy(&compiled.stderr));
        let run = |bytes| Command::new(&executable)
            .arg0(OsString::from_vec(vec![0xfe, b'P'])).arg(OsString::from_vec(bytes))
            .arg("").arg("a b").status().unwrap().code();
        assert_eq!(run(vec![0xff, 0x80]), Some(37));
        assert_eq!(run(vec![0xff]), Some(91));
    }
}

#[test]
fn exact_hosted_emitter_refuses_wrong_shape_target_and_pins() {
    let (mut program, expected, signature) = fixture(launch_signature(), "{ 0 }");
    let error = |program: &Program, target: Target<'_>, expected: &InterfacePin, signature: &str| {
        exact_hosted_source(program, target, expected, signature).unwrap_err().message
    };
    assert!(error(&program, ("aarch64", "linux"), &expected, &signature).contains("Linux x86-64"));
    assert!(error(&program, LINUX_X86_64, &expected, "wrong-signature").contains("signature pin"));
    let mut wrong = expected.clone();
    wrong.version_hash = "wrong-version".into();
    assert!(error(&program, LINUX_X86_64, &wrong, &signature).contains("binding pin"));
    let mut wrong = expected.clone();
    wrong.interface_hash = "wrong-interface".into();
    assert!(error(&program, LINUX_X86_64, &wrong, &signature).contains("binding pin"));
    let row = program.tables.get_mut("functions").unwrap().values_mut().next().unwrap();
    row["canonical_body"] = json!("{ 91 }");
    assert!(error(&program, LINUX_X86_64, &expected, &signature).contains("implementation identity"));
    let (wrong_shape, binding, hash) = fixture(
        json!({"parameters": [{"name": "args", "type": "I32"}], "result": "ExitStatus"}), "{ 0 }",
    );
    assert!(error(&wrong_shape, LINUX_X86_64, &binding, &hash).contains("(LaunchArgs) -> ExitStatus"));
}

#[test]
fn ordinary_no_argument_main_keeps_the_existing_runtime_choice() {
    let signature = json!({"parameters": [], "result": "ExitStatus"});
    let (_, wrapper, requires_std) = emit(&signature, syn::parse_quote!({ 0 }), None).unwrap();
    assert!(!requires_std);
    assert_eq!(wrapper.to_string(), quote! {
        fn main() { std::process::exit(llmlang_main()); }
    }.to_string());
}

#[test]
fn exact_hosted_entry_lowers_a_checked_llmlang_status() {
    let (program, binding, signature) = fixture(launch_signature(), "{ 37i32 }");
    let emitted = exact_hosted_source(&program, LINUX_X86_64, &binding, &signature).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("main.rs");
    let executable = directory.path().join("program");
    fs::write(&source, emitted).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let output = Command::new(&rustc).args(["--edition=2021", "-C", optimization])
            .arg(&source).arg("-o").arg(&executable).output().unwrap();
        assert!(output.status.success(), "{optimization}: {}", String::from_utf8_lossy(&output.stderr));
        let status = Command::new(&executable).arg(OsString::from_vec(vec![0xff])).status().unwrap();
        assert_eq!(status.code(), Some(37));
    }

    for (body, message) in [
        ("{ args }", "literal exit status"),
        ("{ 37u32 }", "I32 exit status"),
        ("{ 256i32 }", "0..=255"),
    ] {
        let (program, binding, signature) = fixture(launch_signature(), body);
        let error = exact_hosted_source(&program, LINUX_X86_64, &binding, &signature).unwrap_err();
        assert!(error.message.contains(message), "{body}: {error}");
    }
}

#[test]
fn exact_hosted_entry_types_remain_outside_library_lowering() {
    let (program, _, _) = fixture(launch_signature(), "{ 37i32 }");
    let package = Package::empty(program.manifest);
    let graph = llmlang_spg::Graph::from_package(&package).unwrap();
    let catalog = crate::native::Catalog::new();
    for signature in [
        json!({"parameters": [{"name": "args", "type": "LaunchArgs"}], "result": "I32"}),
        json!({"parameters": [], "result": "ExitStatus"}),
        byte_helper_signature(json!("U8")),
    ] {
        let Err(error) = native_exact_body::lower(&graph, &package, &catalog, &signature, "{ 37i32 }", true)
        else { panic!("entry-only signature accepted in library lowering: {signature}") };
        assert!(error.message.contains("unsupported exact-layout function type"), "{error}");
    }
}

#[test]
fn exact_hosted_entry_counts_raw_argument_elements() {
    let body = "{ if slice::len(args) != 2 { 91i32 } else { 37i32 } }";
    let (program, binding, signature) = fixture(launch_signature(), body);
    let emitted = exact_hosted_source(&program, LINUX_X86_64, &binding, &signature).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("main.rs");
    let executable = directory.path().join("program");
    fs::write(&source, emitted).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let output = Command::new(&rustc).args(["--edition=2021", "-C", optimization])
            .arg(&source).arg("-o").arg(&executable).output().unwrap();
        assert!(output.status.success(), "{optimization}: {}", String::from_utf8_lossy(&output.stderr));
        let raw = OsString::from_vec(vec![0xff, 0x80, 0xfe]);
        let name = OsString::from_vec(vec![0xfd]);
        let status = Command::new(&executable).arg0(&name).arg(&raw).arg("").status().unwrap();
        assert_eq!(status.code(), Some(37));
        let status = Command::new(&executable).arg0(&name).arg(&raw).status().unwrap();
        assert_eq!(status.code(), Some(91));
    }

    let mut catalog = Server::native_catalog(&program).unwrap();
    catalog.insert("slice.len".into(), catalog["example.main"].clone());
    let Err(shadowed) = native_exact_body::lower_hosted_entry(&program.package(), &catalog, &launch_signature(), body)
    else { panic!("private entry bypassed a selected slice.len binding") };
    assert!(shadowed.message.contains("unshadowed slice::len"));

    for body in [
        "{ if slice::len(args[0]) != 2 { 91i32 } else { 37i32 } }",
        "{ if slice::len(args) != 2i32 { 91i32 } else { 37i32 } }",
    ] {
        let (program, binding, signature) = fixture(launch_signature(), body);
        let error = exact_hosted_source(&program, LINUX_X86_64, &binding, &signature).unwrap_err();
        assert!(error.message.contains("unsuffixed Usize literal"), "{body}: {error}");
    }
}

fn compile_legacy_cli(body: &str, executable: &std::path::Path, optimize: bool) {
    let (program, pin, _) = fixture_for_edition(
        launch_signature(), body, llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
    );
    let package = program.package();
    let catalog = Server::native_catalog(&program).unwrap();
    let (_, implementation) = catalog[&pin.name].select(LINUX_X86_64, &package.tables["functions"]).unwrap();
    let exports = BTreeMap::from([(pin.name, implementation.to_owned())]);
    let owners = BTreeMap::from([(implementation.to_owned(), Some(program.name.clone()))]);
    let mut bindings = crate::native::CallBindings::default();
    bindings.interfaces.insert(implementation.into(), catalog.into());
    let output = crate::native::lower(
        &program.name, &package, &exports, &bindings, &owners, LINUX_X86_64, None, None, None,
    ).unwrap();
    crate::native::compile(&output, executable, LINUX_X86_64, false, optimize, None).unwrap();
}

#[test]
fn exact_hosted_cli_matches_legacy_for_guarded_raw_arguments() {
    // The first body is the terminal CLI case in native_build_e2e.check_slice_length.
    // The second compares bytes at a guarded index so the parity test distinguishes
    // two non-UTF-8 inputs of the same length.
    let cases = [
        ("{ if slice::len(args) == 3 && slice::len(args[1]) == 0 { 0 } else { 5 } }", [0, 0, 5]),
        (r#"{ if slice::len(args) == 3 && args[2] == b"\xff" { 0 } else { 5 } }"#, [0, 5, 5]),
    ];
    let inputs: [&[&[u8]]; 3] = [&[b"first", b"", b"\xff"], &[b"first", b"", b"\xfe"], &[b"first"]];
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("exact.rs");
    let exact = directory.path().join("exact");
    let legacy = directory.path().join("legacy");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for (body, expected) in cases {
        let (program, binding, signature) = fixture(launch_signature(), body);
        fs::write(&source, exact_hosted_source(&program, LINUX_X86_64, &binding, &signature).unwrap()).unwrap();
        for optimize in [false, true] {
            compile_legacy_cli(body, &legacy, optimize);
            let level = if optimize { "opt-level=3" } else { "opt-level=0" };
            let compiled = Command::new(&rustc).args(["--edition=2021", "-C", level])
                .arg(&source).arg("-o").arg(&exact).output().unwrap();
            assert!(compiled.status.success(), "{level}: {}", String::from_utf8_lossy(&compiled.stderr));
            for (argv, status) in inputs.iter().zip(expected) {
                let run = |executable: &std::path::Path| {
                    let result = Command::new(executable).arg0(OsString::from_vec(vec![0xfd]))
                        .args(argv.iter().map(|arg| OsString::from_vec(arg.to_vec()))).output().unwrap();
                    (result.status.code(), result.stdout, result.stderr)
                };
                let baseline = run(&legacy);
                assert_eq!(baseline, (Some(status), Vec::new(), Vec::new()), "{level} {argv:?}");
                assert_eq!(run(&exact), baseline, "{level} {argv:?}");
            }
        }
    }

    for body in [
        r#"{ if slice::len(args) == 2 && args[2] == b"\xff" { 0 } else { 5 } }"#,
        r#"{ if args[0] == b"\xff" { 0 } else { 5 } }"#,
        r#"{ if slice::len(args) == 3 && args[2] == "text" { 0 } else { 5 } }"#,
    ] {
        let (program, binding, signature) = fixture(launch_signature(), body);
        assert!(exact_hosted_source(&program, LINUX_X86_64, &binding, &signature).is_err(), "{body}");
    }
}

fn byte_helper_signature(result: Value) -> Value {
    json!({
        "parameters": [{"name": "token", "type": {"borrow": "shared", "type": {"slice": "U8"}}}],
        "result": result,
    })
}

fn byte_helper_entry(signature: Value, body: &str, operand: &str, unknown_pin: bool) -> Result<String> {
    let (_, public, _) = fixture(launch_signature(), "{ 0i32 }");
    let provider = changes::function_identity(&signature, &json!(body), &public.required_contract_hash,
                                               LINUX_X86_64).unwrap();
    let callee = if unknown_pin { "f".repeat(64) } else { provider.clone() };
    let entry = format!(r#"{{ if slice::len(args) == 1 && call("{callee}", "{}", {operand}) == 0xffu8 {{ 37i32 }} else {{ 91i32 }} }}"#,
                        public.required_contract_hash);
    let (mut program, public, main_signature) = fixture(launch_signature(), &entry);
    let mut package = program.package();
    let signature = package.stage_function_signature(&signature).unwrap();
    package.tables.get_mut("functions").unwrap().insert(provider.clone(), json!({
        "impl_hash": provider, "function_signature_hash": signature, "canonical_body": body,
        "provided_contract_hash": public.required_contract_hash, "arch": "x86_64", "os": "linux",
    }));
    program.tables = package.tables;
    exact_hosted_source(&program, LINUX_X86_64, &public, &main_signature)
}

#[test]
fn exact_hosted_entry_passes_one_scoped_raw_byte_view() {
    let valid = "{ if slice::len(token) == 1 { token[0] } else { 0u8 } }";
    let borrowed = "&args[0][..]";
    let emitted = byte_helper_entry(byte_helper_signature(json!("U8")), valid, borrowed, false).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("view.rs");
    let executable = directory.path().join("view-cli");
    fs::write(&source, emitted).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let output = Command::new(&rustc).args(["--edition=2021", "-C", optimization])
            .arg(&source).arg("-o").arg(&executable).output().unwrap();
        assert!(output.status.success(), "{optimization}: {}", String::from_utf8_lossy(&output.stderr));
        let cases: &[(&[&[u8]], i32)] = &[
            (&[&[0xff]], 37), (&[&[0xfe]], 91), (&[b""], 91), (&[], 91), (&[&[0xff], b""], 91),
        ];
        for (argv, expected) in cases {
            let status = Command::new(&executable).arg0(OsString::from_vec(vec![0xfd]))
                .args(argv.iter().map(|arg| OsString::from_vec(arg.to_vec()))).status().unwrap().code();
            assert_eq!(status, Some(*expected), "{optimization} {argv:?}");
        }
    }
}

#[test]
fn exact_hosted_entry_refuses_unbounded_and_escaping_byte_views() {
    let valid = "{ if slice::len(token) == 1 { token[0] } else { 0u8 } }";
    let borrowed = "&args[0][..]";
    let scalar = byte_helper_signature(json!("U8"));
    let view = scalar["parameters"][0]["type"].clone();
    for (signature, helper, operand, unknown) in [
        (scalar.clone(), valid, "&args[1][..]", false),
        (scalar.clone(), valid, "&mut args[0][..]", false),
        (scalar.clone(), valid, "&args[0][1..]", false),
        (scalar.clone(), valid, "args[0]", false),
        (scalar.clone(), valid, borrowed, true),
        (scalar.clone(), "{ token[0] }", borrowed, false),
        (scalar.clone(), "{ if slice::len(token) == 1 { token[1] } else { 0u8 } }", borrowed, false),
        (scalar.clone(), "{ let callback = || token[0]; callback() }", borrowed, false),
        (scalar, "{ let owner = token.to_vec(); owner[0] }", borrowed, false),
        (byte_helper_signature(view), "{ token }", borrowed, false),
    ] {
        assert!(byte_helper_entry(signature, helper, operand, unknown).is_err(), "{helper} {operand}");
    }
}

const CHECKED_DECIMAL: &str = r#"{
    if slice::len(token) == 0 { return None; }
    let mut value = 0u64;
    for &byte in token {
        if byte < b'0' || byte > b'9' { return None; }
        let digit = (byte - b'0') as U64;
        if value > (18446744073709551615u64 - digit) / 10u64 { return None; }
        value = value * 10u64 + digit;
    }
    Some(value)
}"#;

fn decimal_entry(parser: &str, amount_index: usize) -> Result<String> {
    decimal_entry_with_transfer(parser, amount_index, None, "0i32")
}

fn decimal_entry_with_transfer(
    parser: &str,
    amount_index: usize,
    transfer: Option<&native_exact_body::HostedTransfer>,
    on_parsed: &str,
) -> Result<String> {
    let typed = byte_helper_signature(json!({"option": "U64"}));
    let (_, public, _) = fixture(launch_signature(), "{ 0i32 }");
    let contract = &public.required_contract_hash;
    let provider = changes::function_identity(&typed, &json!(parser), contract, LINUX_X86_64).unwrap();
    let entry = format!(r#"{{
        if slice::len(args) == 3 {{
            match (
                call("{provider}", "{contract}", &args[0][..]),
                call("{provider}", "{contract}", &args[1][..]),
                call("{provider}", "{contract}", &args[{amount_index}][..])
            ) {{
                (Some(_source), Some(_destination), Some(amount)) if amount > 0u64 => {on_parsed},
                _ => 2i32,
            }}
        }} else {{ 2i32 }}
    }}"#);
    let (mut program, public, main_signature) = fixture(launch_signature(), &entry);
    let mut package = program.package();
    let signature = package.stage_function_signature(&typed).unwrap();
    package.tables.get_mut("functions").unwrap().insert(provider.clone(), json!({
        "impl_hash": provider, "function_signature_hash": signature, "canonical_body": parser,
        "provided_contract_hash": contract, "arch": "x86_64", "os": "linux",
    }));
    program.tables = package.tables;
    exact_hosted_source_with_body(&program, LINUX_X86_64, &public, &main_signature, transfer.is_none(), |package, catalog, signature, source| {
        native_exact_body::lower_hosted_entry_with_transfer(package, catalog, signature, source, transfer)
    })
}

#[test]
fn exact_hosted_entry_checks_balance_transfer_decimal_inputs() {
    let source_code = decimal_entry(CHECKED_DECIMAL, 2).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("decimal.rs");
    let executable = directory.path().join("decimal-cli");
    fs::write(&source, source_code).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let cases: &[(&[&[u8]], i32)] = &[
        (&[b"100", b"50", b"30"], 0),
        (&[b"00100", b"00050", b"000030"], 0),
        (&[b"18446744073709551615", b"0", b"18446744073709551615"], 0),
        (&[b"18446744073709551615", b"0", b"00000000000000000000000001"], 0),
        (&[b"100", b"", b"30"], 2),
        (&[b"100", b"50", b"3\xff"], 2),
        (&[b"18446744073709551615", b"0", b"18446744073709551616"], 2),
        (&[b"184467440737095516150", b"50", b"30"], 2),
        (&[b"100", b"50", b"0000"], 2),
        (&[b"100", b"50"], 2),
        (&[b"100", b"50", b"30", b"1"], 2),
    ];
    for optimization in ["opt-level=0", "opt-level=3"] {
        let output = Command::new(&rustc).args(["--edition=2021", "-C", optimization])
            .arg(&source).arg("-o").arg(&executable).output().unwrap();
        assert!(output.status.success(), "{optimization}: {}", String::from_utf8_lossy(&output.stderr));
        for (argv, expected) in cases {
            let status = Command::new(&executable).arg0(OsString::from_vec(vec![0xfd]))
                .args(argv.iter().map(|arg| OsString::from_vec(arg.to_vec()))).status().unwrap().code();
            assert_eq!(status, Some(*expected), "{optimization} {argv:?}");
        }
    }
}

#[test]
fn exact_hosted_entry_refuses_unchecked_decimal_helpers_and_token_projection() {
    let guard = "if value > (18446744073709551615u64 - digit) / 10u64 { return None; }";
    let altered = [
        CHECKED_DECIMAL.replace(guard, ""),
        CHECKED_DECIMAL.replace("value > ", "value >= "),
        CHECKED_DECIMAL.replace("Some(value)", "Some(token)"),
        CHECKED_DECIMAL.replace("for &byte in token", "for &byte in &token[1..]"),
    ];
    for parser in altered {
        let error = decimal_entry(&parser, 2).unwrap_err().to_string();
        assert!(error.contains("requires the checked ASCII U64 accumulation loop"), "{error}");
    }
    for index in [1, 3] {
        assert!(decimal_entry(CHECKED_DECIMAL, index).is_err());
    }
}

#[test]
#[ignore = "requires LLMLANG_HOSTED_MANAGED_PACKAGE and the normal managed proof toolchain"]
fn exact_hosted_entry_calls_the_published_managed_transfer() {
    let directory = tempfile::tempdir().unwrap();
    let package = std::env::var("LLMLANG_HOSTED_MANAGED_PACKAGE").unwrap();
    let mut server = Server::open(&directory.path().join("server")).unwrap();
    let imported = server.call("import_package", json!({"path": package})).unwrap();
    let managed = &server.state.snapshots[imported["snapshot_id"].as_str().unwrap()];
    let transfer = native_exact_body::HostedTransfer::select(managed).unwrap();
    let native = server.native_output(managed, &mut managed.package(), LINUX_X86_64).unwrap();
    let symbol = crate::native::source_symbol(&transfer.implementation);
    assert!(!native.executable && !native.freestanding && native.imports.is_empty());
    assert_eq!(native.exports["managed_balance_transfer.transfer"], symbol.to_string());

    let implementation = &transfer.implementation;
    let contract = &transfer.contract;
    let call = format!(r#"match call("{implementation}", "{contract}", _source, _destination, amount, false).status {{
        0 => 0i32,
        1 | 3 => 1i32,
        _ => 2i32,
    }}"#);
    let hosted = decimal_entry_with_transfer(CHECKED_DECIMAL, 2, Some(&transfer), &call).unwrap();
    for rejected in [
        call.replace(implementation, &"f".repeat(64)),
        call.replace(contract, &"e".repeat(64)),
        call.replace("_source, _destination", "_destination, _source"),
        call.replace("amount, false", "amount, true"),
        call.replace("1 | 3 => 1i32", "1 | 3 => 0i32"),
        "0i32".to_owned(),
    ] {
        assert!(decimal_entry_with_transfer(CHECKED_DECIMAL, 2, Some(&transfer), &rejected).is_err(), "{rejected}");
    }

    let source = directory.path().join("hosted-transfer.rs");
    let executable = directory.path().join("hosted-transfer");
    fs::write(&source, format!("{}\n{hosted}", native.source)).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for level in ["opt-level=0", "opt-level=3"] {
        let compiled = Command::new(&rustc).args(["--edition=2021", "-C", level])
            .arg(&source).arg("-o").arg(&executable).output().unwrap();
        assert!(compiled.status.success(), "{level}: {}", String::from_utf8_lossy(&compiled.stderr));
        for (argv, expected) in [
            (["00100", "50", "030"], 0),
            (["20", "50", "30"], 1),
            (["0", "18446744073709551615", "1"], 1),
            (["100", "18446744073709551615", "1"], 1),
            (["18446744073709551615", "0", "18446744073709551615"], 0),
            (["100", "50", "000"], 2),
            (["100", "50", "18446744073709551616"], 2),
        ] {
            let actual = Command::new(&executable).args(argv).output().unwrap();
            assert_eq!((actual.status.code(), actual.stdout, actual.stderr),
                       (Some(expected), Vec::new(), Vec::new()), "{level} {argv:?}");
        }
    }
}
