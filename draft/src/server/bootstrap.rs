//! ADR-016 Stage 0 profile for emitting Rust from a canonical SPG package.

use std::collections::BTreeSet;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use crate::{
    native, read_json, scalar_source, validation, Program, Result, Server, ServerError, StateStore,
};

const BUNDLE_INDEX: &str = "stage0-bundle.json";
const HOSTED_PROFILE: &str = "llmlang.stage0.linux-x86_64.v1";
const FREESTANDING_PROFILE: &str = "llmlang.stage0.linux-x86_64.freestanding.v1";
// These are the system snapshots whose native runtime this profile admits,
// ordered so each import can resolve all of its own dependencies.
const SYSTEM_SNAPSHOTS: [(&str, &str); 3] = [
    (
        "builtin",
        "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f",
    ),
    (
        "syscalls",
        "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661",
    ),
    (
        "stdlib",
        "8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c",
    ),
];

fn unsupported(message: impl Into<String>) -> ServerError {
    ServerError::new("UnsupportedProfile", message)
}

fn check_edition(program: &Program) -> Result<()> {
    if program.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return Err(unsupported("Stage 0 requires language edition 2.5.8.1.1"));
    }
    Ok(())
}

fn check_local_tables(program: &Program) -> Result<()> {
    for table in [
        "constants",
        "exports",
        "structures",
        "structure_bindings",
        "structure_layouts",
        "structure_types",
    ] {
        if !program.tables[table].is_empty() {
            return Err(unsupported(format!("Stage 0 does not support local {table}")));
        }
    }
    Ok(())
}

fn check_library(program: &Program) -> Result<()> {
    check_edition(program)?;
    if !program.manifest.dependencies.is_empty() {
        return Err(unsupported("Stage 0 requires a bundle for package dependencies"));
    }
    check_local_tables(program)?;
    let package = program.package();
    if program.selection.entry_point.is_some()
        || package.tables["interfaces"].values().any(|row| {
            row["name"]
                .as_str()
                .is_some_and(|name| name.rsplit('.').next() == Some("main"))
        })
    {
        return Err(unsupported("Stage 0 requires a bundle for executable entry points"));
    }
    for row in package.tables["functions"]
        .values()
        .chain(package.tables["bindings"].values())
    {
        if llmlang_spg::target_scope(row).map_err(validation)? != ("", "") {
            return Err(unsupported("Stage 0 requires portable functions and bindings"));
        }
    }
    for (implementation, row) in &package.tables["functions"] {
        if !scalar_source::supported_signature(&package, row)
            || scalar_source::is_total_source(&package, row)
        {
            return Err(unsupported(format!(
                "Stage 0 requires a checked scalar function: {implementation}"
            )));
        }
        let (body, premises) = scalar_source::proof_body(&package, row)?;
        if !premises.is_empty() || scalar_source::requires_narrowing_proof(&body) {
            return Err(unsupported(format!(
                "Stage 0 does not support proof-dependent lowering: {implementation}"
            )));
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    profile: String,
    package: SnapshotInput,
    dependencies: Vec<SnapshotInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapshotInput {
    path: PathBuf,
    snapshot_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingSelection {
    entry_point: String,
    bindings: Vec<BindingInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingInput {
    interface: String,
    implementation: String,
    required_contract: String,
}

impl SnapshotInput {
    fn load(&self, root: &Path) -> Result<(Program, String)> {
        if self.path.as_os_str().is_empty()
            || self.path.components().any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(validation("bundle snapshot path must be relative to the bundle"));
        }
        let path = root.join(&self.path).canonicalize()?;
        if path == root || !path.starts_with(root) {
            return Err(validation("bundle snapshot path escapes the bundle"));
        }
        let (program, id) = Server::load_snapshot(&path)?;
        if id != self.snapshot_id {
            return Err(validation(format!(
                "bundle snapshot pin mismatch for {}",
                self.path.display()
            )));
        }
        Ok((program, id))
    }
}

fn check_binding_selection(program: &Program, selection: Option<&BindingSelection>) -> Result<()> {
    let catalog = Server::native_catalog(program)?;
    let main = format!("{}.main", program.name);
    if program.selection.entry_point.is_some() || !catalog.contains_key(&main) {
        return Err(unsupported("Stage 0 executable requires an ordinary main binding"));
    }
    let Some(selection) = selection else {
        return if catalog.len() == 1 {
            Ok(())
        } else {
            Err(unsupported("Stage 0 executable with multiple public bindings requires an explicit binding selection"))
        };
    };
    if selection.entry_point != main {
        return Err(validation("Stage 0 binding selection must select the ordinary main interface"));
    }

    let (arch, os) = native::LINUX_X86_64;
    let mut seen = BTreeSet::new();
    for requested in &selection.bindings {
        let name = requested.interface.as_str();
        if !seen.insert(name) {
            return Err(validation(format!("duplicate Stage 0 binding selection for {name}")));
        }
        let binding = catalog
            .get(name)
            .ok_or_else(|| validation(format!("unknown Stage 0 selected binding {name}")))?;
        // Native output includes the entire selected catalog.
        if binding.implementations.len() != 1
            || !binding.implementations.get(arch).is_some_and(|rows| {
                rows.len() == 1 && rows.contains_key(os)
            })
        {
            return Err(unsupported(format!(
                "Stage 0 requires one exact Linux x86-64 binding for {name}"
            )));
        }
        let (_, implementation) =
            binding.select(native::LINUX_X86_64, &program.tables["functions"])?;
        if implementation != requested.implementation
            || binding.pin.required_contract_hash != requested.required_contract
        {
            return Err(validation(format!("Stage 0 selected binding pin mismatch for {name}")));
        }
    }
    if seen.len() != catalog.len() {
        return Err(validation("Stage 0 binding selection must list every public binding"));
    }
    Ok(())
}

fn check_executable(program: &Program, selection: Option<&BindingSelection>) -> Result<()> {
    check_edition(program)?;
    check_local_tables(program)?;
    let dependencies = &program.manifest.dependencies;
    if dependencies.len() != 2
        || dependencies.get("builtin").map(String::as_str) != Some("0.4.32")
        || dependencies.get("stdlib").map(String::as_str) != Some("0.9.41")
    {
        return Err(unsupported(
            "Stage 0 executable requires builtin 0.4.32 and stdlib 0.9.41",
        ));
    }
    check_binding_selection(program, selection)?;
    let package = program.package();
    for row in program.tables["functions"].values() {
        let signature = package.function_signature(row).map_err(validation)?;
        let source = row["canonical_body"]
            .as_str()
            .ok_or_else(|| unsupported("Stage 0 executable requires local source bodies"))?;
        let target = llmlang_spg::target_scope(row).map_err(validation)?;
        if llmlang_spg::is_c_import(row)
            || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
            || native::requires_unsafe_call(&program.manifest.language_version, &signature.typed, row)
            || native::uses_unsafe_source(source)
            || !matches!(target, ("", "") | native::LINUX_X86_64)
        {
            return Err(unsupported(
                "Stage 0 executable requires safe synchronous Linux x86-64 source",
            ));
        }
    }
    Ok(())
}

fn emit_bundle(
    server: &mut Server,
    root: &Path,
    bundle: Bundle,
    selection: Option<&BindingSelection>,
) -> Result<String> {
    let freestanding = match bundle.profile.as_str() {
        HOSTED_PROFILE => false,
        FREESTANDING_PROFILE => true,
        _ => return Err(unsupported("unrecognized Stage 0 bundle profile")),
    };
    if freestanding && selection.is_some() {
        return Err(unsupported("Stage 0 binding selection requires a hosted executable bundle"));
    }
    let (program, _) = bundle.package.load(root)?;
    check_executable(&program, selection)?;
    if bundle.dependencies.len() != SYSTEM_SNAPSHOTS.len() {
        return Err(unsupported(
            "Stage 0 bundle requires builtin, syscalls, and stdlib snapshots",
        ));
    }
    for (input, (name, expected_id)) in bundle.dependencies.iter().zip(SYSTEM_SNAPSHOTS) {
        if input.snapshot_id != expected_id {
            return Err(unsupported(format!(
                "expected the Stage 0 {name} snapshot at this position"
            )));
        }
        let (dependency, id) = input.load(root)?;
        server.import_snapshot(dependency, id)?;
    }
    server.package_path(&program)?;
    let mut package = server.validate(&program)?;
    let output = server.native_output(&program, &mut package, native::LINUX_X86_64)?;
    output.require_stage0_executable(freestanding)?;
    Ok(output.source)
}

/// Validate a canonical SPG library or an explicit executable bundle and emit Rust.
///
/// The profiles target Linux x86-64 and use the existing native symbol
/// convention. The bundle profile selects the hosted or freestanding linker inputs.
pub fn emit_rust(package_dir: &Path) -> Result<String> {
    emit_rust_with_optional_selection(package_dir, None)
}

/// Emit a hosted executable after checking an explicit public binding list.
pub fn emit_rust_with_binding_selection(package_dir: &Path, selection: &Path) -> Result<String> {
    let selection = read_json(selection)?;
    emit_rust_with_optional_selection(package_dir, Some(&selection))
}

fn emit_rust_with_optional_selection(
    package_dir: &Path,
    selection: Option<&BindingSelection>,
) -> Result<String> {
    let state = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let mut server = Server::open_with_store(state.path(), StateStore::Memory)?;
    let index = package_dir.join(BUNDLE_INDEX);
    if index.try_exists()? {
        return emit_bundle(
            &mut server,
            &package_dir.canonicalize()?,
            read_json(&index)?,
            selection,
        );
    }
    if selection.is_some() {
        return Err(unsupported("Stage 0 binding selection requires a hosted executable bundle"));
    }
    let (program, _) = Server::load_snapshot(package_dir)?;
    check_library(&program)?;
    server.package_path(&program)?;
    let mut package = server.validate(&program)?;
    let output = server.native_output(&program, &mut package, native::LINUX_X86_64)?;
    Ok(output.source)
}

#[cfg(test)]
mod tests {
    use std::{fs, process::Command};

    use llmlang_spg::SaveOptions;
    use serde_json::json;

    use super::*;
    use crate::{snapshot_id, write_atomic, PackageMetadata};

    fn save_fixture(path: &Path, signature: &str, body: &str) -> String {
        let state = crate::tests::private_state_directory();
        let mut server = Server::open_with_store(state.path(), StateStore::Memory).unwrap();
        let workspace = server
            .call("create_package", json!({
                "name": "stage0_smoke",
                "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            }))
            .unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        server
            .call("apply_change_set", json!({
                "workspace_id": id,
                "expected_revision": 0,
                "idempotency_key": "stage0-fixture",
                "operations": [
                    {"op": "set_version", "version": "1", "expected_version": null},
                    {"op": "put_contract", "id": "plain", "rules": []},
                    {"op": "put_function", "id": "calculate", "signature": signature,
                     "canonical_body": body, "provided_contract": {"local": "plain"}},
                    {"op": "put_interface", "id": "api", "name": "stage0_smoke.calculate",
                     "public_contract": {"local": "plain"}},
                    {"op": "bind", "interface": {"local": "api"},
                     "implementation": {"local": "calculate"}, "expected_implementation": null},
                ],
            }))
            .unwrap();
        let program = &server.state.workspaces[id].program;
        llmlang_spg::save(path, &program.package(), SaveOptions::default()).unwrap();
        write_atomic(
            &path.join("package.json"),
            &PackageMetadata {
                name: program.name.clone(),
                selection: program.selection.clone(),
                snapshot_id: snapshot_id(program).unwrap(),
            },
        )
        .unwrap();
        program.tables["functions"].keys().next().unwrap().clone()
    }

    #[test]
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn emits_deterministic_rust_with_checked_scalar_outcomes() {
        let temp = tempfile::tempdir().unwrap();
        let package = temp.path().join("package");
        let implementation = save_fixture(
            &package,
            "(add: Bool, left: I32, right: I32) -> I32",
            "{ if add { return left + right; } return left / right; }",
        );
        let mut source = emit_rust(&package).unwrap();
        assert_eq!(source, emit_rust(&package).unwrap());
        let symbol = native::source_symbol(&implementation);
        source.push_str(&format!(
            r#"
fn main() {{
    assert_eq!({symbol}(true, 20, 22), Ok(42));
    assert_eq!({symbol}(true, i32::MAX, 1), Err(LlmlangError::ArithmeticOverflow));
    assert_eq!({symbol}(false, -20, 3), Ok(-6));
    assert_eq!({symbol}(false, 20, 0), Err(LlmlangError::DivisionByZero));
    assert_eq!({symbol}(false, i32::MIN, -1), Err(LlmlangError::ArithmeticOverflow));
}}
"#
        ));
        let rust = temp.path().join("generated.rs");
        fs::write(&rust, source).unwrap();
        let binary = temp.path().join("observe");
        let compilation = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .args(["--edition=2021", "-C", "opt-level=3", "-C", "overflow-checks=no"])
            .arg(&rust)
            .arg("-o")
            .arg(&binary)
            .output()
            .unwrap();
        assert!(
            compilation.status.success(),
            "{}",
            String::from_utf8_lossy(&compilation.stderr)
        );
        assert!(Command::new(binary).status().unwrap().success());
    }

    #[test]
    fn rejects_unsupported_and_forged_snapshots() {
        let temp = tempfile::tempdir().unwrap();
        let package = temp.path().join("package");
        save_fixture(
            &package,
            "(value: I32) -> I32",
            "{ total_scalar({ return value + 1i32; }) }",
        );
        let error = emit_rust(&package).unwrap_err();
        assert_eq!(error.code, "UnsupportedProfile");

        let metadata_path = package.join("package.json");
        let mut metadata: PackageMetadata = crate::read_json(&metadata_path).unwrap();
        metadata.snapshot_id = "forged".into();
        write_atomic(&metadata_path, &metadata).unwrap();
        let error = emit_rust(&package).unwrap_err();
        assert_eq!(error.code, "ValidationFailed");
        assert_eq!(error.message, "package snapshot identity mismatch");
    }
}
