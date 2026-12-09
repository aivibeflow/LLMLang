//! A private Linux test target for a selected exact-layout hosted binding.
//! The fixture supplies a Rust-compatible test body. This exercises selection,
//! signature identity, argument conversion and emission without admitting
//! LaunchArgs or ExitStatus into the public exact-layout body checker.

use super::emit;
use crate::{changes, native::{InterfacePin, Target, LINUX_X86_64}, native_record, validation, Package, Program, Result, Selection, Server};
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
    let body = syn::parse_str(source).map_err(validation)?;
    let (function, wrapper, requires_std) = emit(&signature.typed, body, Some(program.name.clone()))?;
    if !requires_std {
        return Err(validation("the private hosted shim exercises the LaunchArgs form only"));
    }
    let (functions, _) = native_record::emit(&package, native_record::Reachable::default(), vec![function], &BTreeMap::new())?;
    let aliases = quote! {
        type LaunchArgs = Vec<Vec<u8>>;
        type ExitStatus = i32;
    };
    Ok(format!("{aliases}\n{functions}\n{wrapper}\n"))
}

fn fixture(typed: Value, source: &str) -> (Program, InterfacePin, String) {
    let mut package = Package::empty(Manifest {
        language_version: EXACT_LAYOUTS_LANGUAGE_VERSION.into(),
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
            "provided_contract_hash": contract, "arch": "x86_64", "os": "linux"})),
        ("contracts", contract.as_str(), json!({"contract_kind": "function"})),
    ] {
        package.tables.get_mut(table).unwrap().insert(key.into(), row);
    }
    let program = Program {
        name: "example".into(),
        selection: Selection { binding_version: Some("1".into()), entry_point: None },
        manifest: package.manifest,
        tables: package.tables,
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
    let emitted = exact_hosted_source(&program, LINUX_X86_64, &expected, &signature).unwrap();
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
    assert!(error(&wrong_shape, LINUX_X86_64, &binding, &hash).contains("ordinary main parameters"));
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
