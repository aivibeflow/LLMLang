//! ADR-016 Stage 0 profile for emitting Rust from a canonical SPG package.

use std::collections::BTreeSet;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    native, read_json, scalar_source, unified_source, validation, Package, Program, Result, Server,
    ServerError, StateStore,
};

use serde_json::Value;

const BUNDLE_INDEX: &str = "stage0-bundle.json";
const UNIFIED_BUNDLE: &str = "stage0-bundle.pb";
const HOSTED_PROFILE: &str = "llmlang.stage0.linux-x86_64.v1";
const FREESTANDING_PROFILE: &str = "llmlang.stage0.linux-x86_64.freestanding.v1";
const CHECKED_UNIFIED_PROFILE: &str = "llmlang.stage0.linux-x86_64.checked-unified.v1";
const PROVIDER_ROWS: [&str; 2] = ["constants", "structures"];
const CLOSED_LOCAL_TABLES: [&str; 4] =
    ["exports", "structure_bindings", "structure_layouts", "structure_types"];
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
    reject_local_tables(program, ["constants", "exports", "structures",
        "structure_bindings", "structure_layouts", "structure_types"])
}

fn reject_local_tables<'a>(program: &Program, tables: impl IntoIterator<Item = &'a str>) -> Result<()> {
    for table in tables {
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
    if program.unified {
        // A unified-profile library declares its dependencies through the
        // IMPORTS native_package slots (U-IMP-3) instead of the manifest
        // member the historical profile uses. Like that member, Stage 0
        // admits the slots only through the executable bundle, where the
        // bundle supplies the provider snapshots and the production
        // resolver selects the exact pinned versions.
        let imports = llmlang_spg::unified_imports::from_rows(&program.tables["imports"], false)
            .map_err(validation)?;
        if imports.iter().any(|row| {
            row.kind == llmlang_spg::unified_imports::ImportType::NativePackage
        }) {
            return Err(unsupported(
                "Stage 0 requires a bundle for unified package dependencies",
            ));
        }
    }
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
        if program.unified {
            // Package loading reconstructs and validates the semantic AST
            // of a named body before Stage 0 lowers it. Foreign declarations
            // remain outside the Stage 0 library profile.
            if unified_source::is_foreign_row(&package, row) {
                return Err(unsupported(format!(
                    "Stage 0 does not support foreign declarations: {implementation}"
                )));
            }
            if !unified_source::is_unified_row(&package, row) {
                return Err(unsupported(format!(
                    "Stage 0 requires a checked scalar function: {implementation}"
                )));
            }
            check_unified_library_body(&package, implementation, row)?;
            continue;
        }
        if !scalar_source::supported_signature(&package, row)
            || scalar_source::is_total_source(&package, row)
        {
            return Err(unsupported(format!(
                "Stage 0 requires a checked scalar function: {implementation}"
            )));
        }
        let (body, premises) = scalar_source::proof_body(&package, row)?;
        if !premises.is_empty() || scalar_source::requires_narrowing_proof(&body) || scalar_source::requires_array_proof(&body) {
            return Err(unsupported(format!(
                "Stage 0 does not support proof-dependent lowering: {implementation}"
            )));
        }
    }
    Ok(())
}

/// The Rust seed emits checked scalar bodies and the closed byte operations
/// whose range and termination checks are complete on the canonical AST.
/// Stage 0 has no solver to establish a stronger public byte-operation contract.
fn check_unified_library_body(package: &Package, implementation: &str, row: &Value) -> Result<()> {
    let signature = package.function_signature(row).map_err(validation)?;
    let checked_byte_operation = if super::token_guard::quoted_call(package, row)
        .map_err(|error| unsupported(error.message))?.is_some()
        || super::token_guard::checked_binary(package, row)
            .map_err(|error| unsupported(error.message))?.is_some()
        || super::token_guard::checked_call_operands(package, row)
            .map_err(|error| unsupported(error.message))?.is_some()
        || super::shared_byte_order::checked_row(package, row)
            .map_err(|error| unsupported(error.message))?.is_some()
    {
        true
    } else if super::token_guard::covers(&signature.typed)
        && row["canonical_body"]["body"]["kind"] != llmlang_spg::canonical_ast::byte_program::KIND
    {
        super::token_guard::row_call(package, row).map_err(|error| unsupported(error.message))?;
        true
    } else {
        unified_source::checked_byte_read(package, row)
            .map_err(|error| unsupported(error.message))?
            .is_some()
    };
    if checked_byte_operation {
        for binding in package.tables["bindings"]
            .values()
            .filter(|binding| binding["impl_hash"] == implementation)
        {
            let interface = binding["interface_hash"]
                .as_str()
                .and_then(|hash| package.tables["interfaces"].get(hash))
                .ok_or_else(|| validation("missing Stage 0 guarded byte read interface"))?;
            if interface["public_contract_hash"] != row["provided_contract_hash"] {
                return Err(unsupported(
                    "Stage 0 guarded byte reads require the exact empty public contract",
                ));
            }
        }
        return Ok(());
    }
    if scalar_source::proof_signature(package, row).is_err()
        || unified_source::is_total_row(package, row)?
    {
        return Err(unsupported(format!(
            "Stage 0 requires a checked scalar function: {implementation}"
        )));
    }
    let body =
        unified_source::scalar_ir(package, row).map_err(|error| unsupported(error.message))?;
    if unified_source::contains_package_call(&body) {
        return Err(unsupported(format!(
            "Stage 0 requires locally resolved calls: {implementation}"
        )));
    }
    if scalar_source::requires_narrowing_proof(&body) || scalar_source::requires_array_proof(&body) {
        return Err(unsupported(format!(
            "Stage 0 does not support proof-dependent lowering: {implementation}"
        )));
    }
    Ok(())
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    profile: String,
    package: BundleInput,
    dependencies: Vec<BundleInput>,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
enum BundleInput {
    Unified {
        path: PathBuf,
        package_name: String,
        version_hash: String,
        imports: std::collections::BTreeMap<String, Option<String>>,
    },
    Historical { path: PathBuf, snapshot_id: String },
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

impl BundleInput {
    fn load(&self, root: &Path, unified: bool) -> Result<(Program, String)> {
        let relative = match self {
            Self::Unified { path, .. } if unified => path,
            Self::Historical { path, .. } if !unified => path,
            _ => return Err(validation("bundle entry uses the wrong profile")),
        };
        if relative.as_os_str().is_empty()
            || relative.components().any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(validation("bundle snapshot path must be relative to the bundle"));
        }
        let path = root.join(relative).canonicalize()?;
        if path == root || !path.starts_with(root) {
            return Err(validation("bundle snapshot path escapes the bundle"));
        }
        let (program, id) = Server::load_snapshot(&path)?;
        let matches = match self {
            Self::Historical { snapshot_id, .. } => !program.unified && &id == snapshot_id,
            Self::Unified { package_name, version_hash, imports, .. } => {
                program.unified && &program.name == package_name
                    && program.publication_inputs()? == serde_json::json!({
                        "version_hash": version_hash, "imports": imports,
                    })
            }
        };
        if !matches {
            return Err(validation(format!("bundle {} pin mismatch for {}",
                if unified { "publication" } else { "snapshot" }, relative.display())));
        }
        Ok((program, id))
    }
}

fn check_binding_selection(
    program: &Program, selection: Option<&BindingSelection>, checked_unified: bool,
) -> Result<()> {
    let catalog = Server::native_catalog(program)?;
    let main = format!("{}.main", program.name);
    let Some(main_binding) = catalog.get(&main) else {
        return Err(unsupported("Stage 0 executable requires an ordinary main binding"));
    };
    if checked_unified {
        let (_, implementation) = main_binding.select(native::LINUX_X86_64, &program.tables["functions"])?;
        if program.selection.entry_point.as_deref() != Some(implementation) {
            return Err(unsupported("checked Stage 0 requires the selected ordinary main entry point"));
        }
    } else if program.selection.entry_point.is_some() {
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
        if !checked_unified && (binding.implementations.len() != 1
            || !binding.implementations.get(arch).is_some_and(|rows| {
                rows.len() == 1 && rows.contains_key(os)
            }))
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
    if program.unified {
        // The unified executable declares builtin and stdlib through its
        // IMPORTS native_package slots instead of the manifest member, and
        // the same Stage 0 requirement applies to the slots.
        let imports = llmlang_spg::unified_imports::from_rows(&program.tables["imports"], false)
            .map_err(validation)?;
        let slots: BTreeSet<_> = imports
            .iter()
            .filter(|row| row.kind == llmlang_spg::unified_imports::ImportType::NativePackage)
            .map(|row| row.library.as_str())
            .collect();
        if slots.len() != 2 || !slots.contains("builtin") || !slots.contains("stdlib") {
            return Err(unsupported(
                "Stage 0 executable requires builtin and stdlib",
            ));
        }
    } else {
        let dependencies = &program.manifest.dependencies;
        if dependencies.len() != 2
            || !dependencies.contains_key("builtin")
            || !dependencies.contains_key("stdlib")
        {
            return Err(unsupported(
                "Stage 0 executable requires builtin and stdlib",
            ));
        }
    }
    check_binding_selection(program, selection, false)?;
    check_executable_source(program)
}

fn check_executable_source(program: &Program) -> Result<()> {
    let package = program.package();
    for row in program.tables["functions"].values() {
        let signature = package.function_signature(row).map_err(validation)?;
        let target = llmlang_spg::target_scope(row).map_err(validation)?;
        // A unified foreign declaration is the canonical foreign envelope
        // (U-FN-1): like every C import row it stays outside the Stage 0
        // executable profile.
        if unified_source::is_foreign_row(&package, row)
            || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
            || native::requires_unsafe_call(&program.manifest.language_version, &signature.typed, row)
            || !matches!(target, ("", "") | native::LINUX_X86_64)
        {
            return Err(unsupported(
                "Stage 0 executable requires safe synchronous Linux x86-64 source",
            ));
        }
        if unified_source::is_unified_row(&package, row) {
            // The body is the canonical AST, not source text (U-FN-6): the
            // admission below is signature-level, and the supported AST
            // subset of this increment cannot express an unsafe source.
            continue;
        }
        let source = row["canonical_body"]
            .as_str()
            .ok_or_else(|| unsupported("Stage 0 executable requires local source bodies"))?;
        if llmlang_spg::is_c_import(row) || native::uses_unsafe_source(source) {
            return Err(unsupported(
                "Stage 0 executable requires safe synchronous Linux x86-64 source",
            ));
        }
    }
    Ok(())
}

fn emit_checked_unified_bundle(
    server: &mut Server,
    root: &Path,
    bundle: Bundle,
    selection: Option<&BindingSelection>,
) -> Result<(String, Option<Value>)> {
    let (program, id) = bundle.package.load(root, true)?;
    check_edition(&program)?;
    reject_local_tables(&program, CLOSED_LOCAL_TABLES)?;
    if selection.is_none() {
        return Err(unsupported("checked Stage 0 requires an explicit binding selection"));
    }
    check_binding_selection(&program, selection, true)?;
    check_executable_source(&program)?;

    let mut inputs = BTreeSet::new();
    for input in &bundle.dependencies {
        let (dependency, provider_id) = input.load(root, true)?;
        if provider_id == id || !inputs.insert(provider_id.clone()) {
            return Err(validation("duplicate package in checked Stage 0 bundle"));
        }
        server.import_snapshot(dependency, provider_id)?;
    }
    let providers = server.resolve_unified_dependencies(&program)?;
    if !providers.keys().eq(inputs.iter()) {
        return Err(validation("checked Stage 0 bundle must contain exactly the pinned provider closure"));
    }
    for table in PROVIDER_ROWS {
        for (key, claim) in &program.tables[table] {
            if !providers.values().any(|provider| provider.tables[table].get(key) == Some(claim)) {
                return Err(unsupported(format!(
                    "checked Stage 0 requires local {table} row {key} to match a pinned provider"
                )));
            }
        }
    }

    // Validate the root publication just as for a cold import, including
    // recomputing its selected manifest and replaying linked Rust proofs.
    let report = server.import_snapshot(program, id.clone())?;
    let program = server.state.snapshots.get(&id)
        .ok_or_else(|| validation("missing imported checked Stage 0 root"))?;
    let main = format!("{}.main", program.name);
    let bindings = Server::native_catalog(program)?;
    let (_, implementation) = bindings[&main].select(native::LINUX_X86_64, &program.tables["functions"])?;
    if report["ordinary_compiler_launcher"][implementation]["status"] != "CHECKED_LINKED_RUST" {
        return Err(unsupported("checked Stage 0 requires an ordinary launcher with linked Rust evidence"));
    }
    let mut package = server.validate(program)?;
    let mut output = server.native_output(program, &mut package, native::LINUX_X86_64)?;
    output.require_stage0_executable(false)?;
    if output.ordinary_launchers.subjects.get(implementation)
        != Some(&report["ordinary_compiler_launcher"][implementation])
    {
        return Err(validation("checked Stage 0 launcher evidence does not match emitted Rust"));
    }
    let entry = super::bootstrap_package_entry::attach(server, program, &mut output)?;
    Ok((output.source, entry))
}

fn emit_bundle(
    server: &mut Server,
    root: &Path,
    bundle: Bundle,
    unified: bool,
    selection: Option<&BindingSelection>,
) -> Result<String> {
    if bundle.profile == CHECKED_UNIFIED_PROFILE {
        if !unified {
            return Err(unsupported("checked Stage 0 requires a unified Protobuf bundle"));
        }
        return emit_checked_unified_bundle(server, root, bundle, selection).map(|(source, _)| source);
    }
    let freestanding = match bundle.profile.as_str() {
        HOSTED_PROFILE => false,
        FREESTANDING_PROFILE => true,
        _ => return Err(unsupported("unrecognized Stage 0 bundle profile")),
    };
    if freestanding && selection.is_some() {
        return Err(unsupported("Stage 0 binding selection requires a hosted executable bundle"));
    }
    let (program, _) = bundle.package.load(root, unified)?;
    check_executable(&program, selection)?;
    if program.unified {
        // The bundle lists the provider snapshots of the executable's
        // IMPORTS native_package slots instead of the positional dependency
        // names of the historical profiles: every listed snapshot is
        // imported and authenticated, and the production resolver selects
        // each slot's exact pinned VersionHash during validation, so a
        // missing, ambiguous or mismatched provider fails closed with the
        // resolver's diagnostic.
        for input in &bundle.dependencies {
            let (dependency, id) = input.load(root, unified)?;
            server.import_snapshot(dependency, id)?;
        }
    } else {
        let dependency_names: &[&str] = match bundle.dependencies.len() {
            3 => &["builtin", "syscalls", "stdlib"],
            4 => &["builtin", "syscalls", "darwin_io", "stdlib"],
            _ => return Err(unsupported("Stage 0 bundle requires the standard library dependency closure")),
        };
        for (input, name) in bundle.dependencies.iter().zip(dependency_names) {
            let (dependency, id) = input.load(root, unified)?;
            if dependency.name != *name {
                return Err(unsupported(format!(
                    "expected the Stage 0 {name} package at this position"
                )));
            }
            server.import_snapshot(dependency, id)?;
        }
    }
    server.package_path(&program)?;
    let mut package = server.validate(&program)?;
    let output = server.native_output(&program, &mut package, native::LINUX_X86_64)?;
    output.require_stage0_executable(freestanding)?;
    Ok(output.source)
}

fn stage0_server() -> Result<(tempfile::TempDir, Server)> {
    let state = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let server = Server::open_with_store(state.path(), StateStore::Memory)?;
    Ok((state, server))
}

/// Return the checked Rust seed and its archive entry together, before discarding
/// the private Stage 0 store. A plain executable cannot authorize a self-build.
pub fn emit_bootstrap_seed(package_dir: &Path, selection: &Path) -> Result<String> {
    let root = package_dir.canonicalize()?;
    if root.join(BUNDLE_INDEX).try_exists()? || !root.join(UNIFIED_BUNDLE).try_exists()? {
        return Err(unsupported("bootstrap seed requires only a unified Protobuf bundle index"));
    }
    let bundle: Bundle = crate::read_object(&root.join(UNIFIED_BUNDLE))?;
    if bundle.profile != CHECKED_UNIFIED_PROFILE {
        return Err(unsupported("bootstrap seed requires the checked unified profile"));
    }
    let selection = read_json(selection)?;
    let (_state, mut server) = stage0_server()?;
    let (rust, entry) =
        emit_checked_unified_bundle(&mut server, &root, bundle, Some(&selection))?;
    let entry = entry.ok_or_else(|| unsupported("checked launcher has no bootstrap package entry"))?;
    Ok(serde_json::to_string(&serde_json::json!({
        "rust": rust, "bootstrap_package_entry": entry, "entry_point": selection.entry_point,
    }))?)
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
    let (_state, mut server) = stage0_server()?;
    let index = package_dir.join(BUNDLE_INDEX);
    let protobuf = package_dir.join(UNIFIED_BUNDLE);
    let unified = protobuf.try_exists()?;
    if unified && index.try_exists()? {
        return Err(validation("ambiguous Stage 0 bundle format"));
    }
    if unified || index.try_exists()? {
        return emit_bundle(
            &mut server,
            &package_dir.canonicalize()?,
            if unified { crate::read_object(&protobuf)? } else { read_json(&index)? },
            unified,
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

    /// Author and publish one unified-profile workspace through the
    /// production MCP calls and return the staged and committed responses.
    fn unified_commit(server: &mut Server, name: &str, operations: Value) -> (Value, Value) {
        let workspace = server
            .call("create_package", json!({
                "name": name,
                "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                "unified": true,
            }))
            .unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        let staged = server
            .call("apply_change_set", json!({
                "workspace_id": id,
                "expected_revision": workspace["revision"],
                "idempotency_key": format!("{name}-stage0-fixture"),
                "operations": operations,
            }))
            .unwrap();
        let committed = server
            .call("commit_workspace", json!({
                "workspace_id": id,
                "expected_revision": staged["revision"],
            }))
            .unwrap();
        // The unified publication is content-addressed: no version label.
        assert_eq!(committed["version"], json!(null), "{committed}");
        (staged, committed)
    }

    fn compile_and_run(temp: &Path, source: &str, expected_exit: i32) {
        let rust = temp.join("unified.rs");
        fs::write(&rust, source).unwrap();
        let binary = temp.join("unified");
        let compilation = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .args(["--edition=2021", "-C", "opt-level=0", "-C", "overflow-checks=yes"])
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
        let status = Command::new(binary).status().unwrap();
        assert_eq!(status.code(), Some(expected_exit), "unexpected exit status");
    }

    #[test]
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn emits_deterministic_rust_from_a_unified_profile_library() {
        let temp = tempfile::tempdir().unwrap();
        let state = crate::tests::private_state_directory();
        let mut server = Server::open_with_store(state.path(), StateStore::Memory).unwrap();
        let (staged, committed) = unified_commit(
            &mut server,
            "unified_stage0",
            json!([
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "calculate",
                 "signature": "(add: Bool, left: I32, right: I32) -> I32",
                 "canonical_body": "{ if add { return left + right; } return left / right; }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "(add: Bool, left: I32, right: I32) -> I32", "id": "api", "name": "unified_stage0.calculate",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "api"},
                 "implementation": {"local": "calculate"}, "expected_implementation": null},
            ]),
        );
        let package = PathBuf::from(committed["package_path"].as_str().unwrap());
        let implementation = staged["identities"]["calculate"].as_str().unwrap().to_owned();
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
}}
"#
        ));
        compile_and_run(temp.path(), &source, 0);
    }

    #[test]
    fn stage0_rechecks_canonical_byte_bounds_and_contract() {
        let state = crate::tests::private_state_directory();
        let mut server = Server::open_with_store(state.path(), StateStore::Memory).unwrap();
        let (_, committed) = unified_commit(&mut server, "guarded_seed", json!([
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "read",
             "signature": "(input: ByteSlice, offset: I32) -> I32",
             "canonical_body": "{ if offset < 0_i32 { return -1_i32; } let index = offset as USize; if index >= slice::len(input) { return -1_i32; } return input[index] as I32; }",
             "provided_contract": {"local": "plain"}},
            {"op": "put_interface", "id": "api", "name": "guarded_seed.read",
             "signature": "(input: ByteSlice, offset: I32) -> I32", "public_contract": {"local": "plain"}},
            {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "read"},
             "expected_implementation": null},
        ]));
        let directory = Path::new(committed["package_path"].as_str().unwrap());
        let mut package = Server::load_snapshot(directory).unwrap().0.package();
        let (implementation, row) = package.tables["functions"].iter().next().unwrap();
        let implementation = implementation.clone();
        check_unified_library_body(&package, &implementation, row).unwrap();
        let mut unguarded = row.clone();
        unguarded["canonical_body"]["body"]["statements"][2]["condition"]["operator"] = json!("greater");
        // Exercise the Stage 0 semantic check without relying on hash admission.
        let error = check_unified_library_body(&package, &implementation, &unguarded).unwrap_err();
        assert!(error.message.contains("strict length bound"), "{error}");

        let interface = package.tables.get_mut("interfaces").unwrap().values_mut().next().unwrap();
        interface["public_contract_hash"] = json!("f".repeat(64));
        let error = check_unified_library_body(&package, &implementation,
            &package.tables["functions"][&implementation]).unwrap_err();
        assert!(error.message.contains("exact empty public contract"), "{error}");
    }

    #[test]
    fn rejects_unified_bodies_outside_the_checked_scalar_profile() {
        let state = crate::tests::private_state_directory();
        let mut server = Server::open_with_store(state.path(), StateStore::Memory).unwrap();
        // The tampered fixtures stage the workspace without committing: the
        // rejections below fire in the Stage 0 admission gate, before any
        // validation or verification, so the suite stays solver-free.
        let workspace = server
            .call("create_package", json!({
                "name": "unified_refusals",
                "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                "unified": true,
            }))
            .unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        server
            .call("apply_change_set", json!({
                "workspace_id": id,
                "expected_revision": workspace["revision"],
                "idempotency_key": "unified-refusal-fixture",
                "operations": [
                    {"op": "put_contract", "id": "plain", "rules": [
                        // The explicit narrowing conversion authors only
                        // against a matching conversion_check rule: the
                        // unified converter names the let binding v1
                        // (parameters keep their authored spellings). The
                        // disable level needs no proof; the tamper below
                        // flips the wire mode to proof, which the Stage 0
                        // profile refuses without ever reaching a solver.
                        {"kind": "conversion_check", "predicate": {"binding": "v1", "level": "disable"}},
                    ]},
                    {"op": "put_function", "id": "narrowing",
                     "signature": "(value: I64) -> I32",
                     "canonical_body": "{ let narrow: I32 = narrow_i32(value, disable); return narrow; }",
                     "provided_contract": {"local": "plain"}},
                    {"op": "put_interface", "signature": "(value: I64) -> I32", "id": "api", "name": "unified_refusals.narrowing",
                     "public_contract": {"local": "plain"}},
                    {"op": "bind", "interface": {"local": "api"},
                     "implementation": {"local": "narrowing"}, "expected_implementation": null},
                ],
            }))
            .unwrap();
        let program = &server.state.workspaces[id].program;
        let implementation = program.tables["functions"].keys().next().unwrap().clone();

        // Recompute the ADR-074 identity of each mutated body and
        // re-stamp each selection that is valid at graph admission.
        let mutate = |temp: &Path, name: &str, mutate_row: &dyn Fn(&mut Value)| -> Result<PathBuf> {
            let mut tampered = program.clone();
            let row = tampered
                .tables
                .get_mut("functions")
                .unwrap()
                .get_mut(&implementation)
                .unwrap();
            let signature_hash = row["function_signature_hash"].as_str().unwrap().to_owned();
            let contract = row["provided_contract_hash"].as_str().unwrap().to_owned();
            let (arch, os) = (
                row["arch"].as_str().unwrap().to_owned(),
                row["os"].as_str().unwrap().to_owned(),
            );
            mutate_row(row);
            let rebuilt = llmlang_spg::semantic_identity::SemanticFunction::new(
                &signature_hash,
                row["canonical_body"].clone(),
                &contract,
                &arch,
                &os,
            )
            .unwrap();
            let rebuilt_row = rebuilt.to_row().unwrap();
            let functions = tampered.tables.get_mut("functions").unwrap();
            functions.remove(&implementation);
            functions.insert(rebuilt.impl_hash.clone(), rebuilt_row);
            // The single binding selects the mutated implementation.
            let binding = tampered
                .tables
                .get_mut("bindings")
                .unwrap()
                .values_mut()
                .next()
                .unwrap();
            binding["impl_hash"] = json!(rebuilt.impl_hash);
            if name == "foreign" {
                tampered.tables.get_mut("imports").unwrap().insert(
                    "libc:shared_library_only".into(),
                    json!({"library": "libc", "type": "shared_library_only"}),
                );
            }
            if name == "package-call" {
                // The forged reference cannot enter a package graph. Check
                // the independent Stage 0 scalar boundary on the body too.
                let error = check_unified_library_body(&tampered.package(), &rebuilt.impl_hash,
                    &tampered.tables["functions"][&rebuilt.impl_hash]).unwrap_err();
                assert!(error.message.contains("locally resolved calls"), "{error}");
            } else {
                let mut package = tampered.package();
                let bindings = package.tables["bindings"].values().map(|row| (
                    row["interface_hash"].as_str().unwrap().to_owned(),
                    String::new(), String::new(), rebuilt.impl_hash.clone(),
                )).collect::<Vec<_>>();
                crate::changes::stamp_unified_selection(
                    &tampered.name, &mut package, None, bindings,
                ).unwrap();
                tampered.tables = package.tables;
            }
            let package = temp.join(name);
            llmlang_spg::save(&package, &tampered.package(), SaveOptions::default()).map_err(validation)?;
            crate::write_package_metadata(&package, &tampered)?;
            Ok(package)
        };
        let temp = tempfile::tempdir().unwrap();

        // A total callable form is proof-dependent lowering, like the
        // historical total_scalar source.
        let package = mutate(temp.path(), "total", &|row| {
            row["canonical_body"]["body"]["callable_form"] = json!("total");
        });
        let error = emit_rust(&package.unwrap()).unwrap_err();
        assert_eq!(error.code, "UnsupportedProfile");
        assert!(error.message.contains("requires a checked scalar function"), "{error}");

        // A proof-mode narrowing conversion depends on a proof the Stage 0
        // profile never admits.
        let package = mutate(temp.path(), "proof-mode", &|row| {
            fn switch_to_proof(value: &mut Value) {
                match value {
                    Value::Object(fields) => {
                        if fields.get("kind").and_then(Value::as_str) == Some("integer_conversion")
                        {
                            fields.insert("mode".into(), json!("proof"));
                        }
                        fields.values_mut().for_each(switch_to_proof);
                    }
                    Value::Array(items) => items.iter_mut().for_each(switch_to_proof),
                    _ => {}
                }
            }
            switch_to_proof(&mut row["canonical_body"]);
        });
        let error = emit_rust(&package.unwrap()).unwrap_err();
        assert_eq!(error.code, "UnsupportedProfile");
        assert!(
            error.message.contains("does not support proof-dependent lowering"),
            "{error}"
        );

        // A foreign declaration is the canonical foreign envelope (U-FN-1):
        // like every C import row it stays outside the Stage 0 library.
        let package = mutate(temp.path(), "foreign", &|row| {
            row["canonical_body"] = json!({
                "encoding_version": 1,
                "foreign": {
                    "library": "libc", "type": "shared_library_only",
                    "symbol": "llmlang_c_stage0_absent", "callingConvention": "C",
                },
            });
        });
        let error = emit_rust(&package.unwrap()).unwrap_err();
        assert_eq!(error.code, "UnsupportedProfile");
        assert!(error.message.contains("foreign declarations"), "{error}");

        // Replace a conversion with a canonical package-call reference
        // to an undeclared package. Both graph admission and the independent
        // Stage 0 profile check must reject it.
        let package = mutate(temp.path(), "package-call", &|row| {
            fn splice_package_call(value: &mut Value) {
                if value.get("kind").and_then(Value::as_str) == Some("integer_conversion") {
                    *value = json!({
                        "kind": "package_call",
                        "reference": {
                            "package_slot": "provider",
                            "qualified_interface": "provider.i",
                            "required_interface_hash": "ab".repeat(32),
                            "required_contract_hash": "cd".repeat(32),
                            "function_signature_hash": "ef".repeat(32),
                        },
                        "signature": {"parameters": [], "result": "i32"},
                        "arguments": [],
                    });
                    return;
                }
                match value {
                    Value::Object(fields) => fields.values_mut().for_each(splice_package_call),
                    Value::Array(items) => items.iter_mut().for_each(splice_package_call),
                    _ => {}
                }
            }
            splice_package_call(&mut row["canonical_body"]);
        });
        let error = package.unwrap_err();
        assert_eq!(error.code, "ValidationFailed", "{error}");
    }

    #[test]
    fn rejects_a_unified_library_with_package_import_slots() {
        let state = crate::tests::private_state_directory();
        let mut server = Server::open_with_store(state.path(), StateStore::Memory).unwrap();
        let (provider_staged, provider) = unified_commit(
            &mut server,
            "stage0_slot_provider",
            json!([
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "value", "signature": "() -> I32",
                 "canonical_body": "{ return 7i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "() -> I32", "id": "api", "name": "stage0_slot_provider.value",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "api"},
                 "implementation": {"local": "value"}, "expected_implementation": null},
            ]),
        );
        let _ = provider_staged;
        let hash = provider["version_hash"].as_str().unwrap();
        let (_staged, committed) = unified_commit(
            &mut server,
            "stage0_slot_library",
            json!([
                {"op": "put_import", "library": "stage0_slot_provider",
                 "type": "native_package", "version": hash},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "local", "signature": "() -> I32",
                 "canonical_body": "{ return 1i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "() -> I32", "id": "api", "name": "stage0_slot_library.local",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "api"},
                 "implementation": {"local": "local"}, "expected_implementation": null},
            ]),
        );
        let package = PathBuf::from(committed["package_path"].as_str().unwrap());
        let error = emit_rust(&package).unwrap_err();
        assert_eq!(error.code, "UnsupportedProfile");
        assert!(
            error.message.contains("requires a bundle for unified package dependencies"),
            "{error}"
        );
    }

    /// Publish one minimal unified provider package for the bundle fixtures.
    fn unified_provider(server: &mut Server, name: &str, body: &str) -> (String, String) {
        let (_staged, committed) = unified_commit(
            server,
            name,
            json!([
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "value", "signature": "(value: I32) -> I32",
                 "canonical_body": body, "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "(value: I32) -> I32", "id": "api", "name": format!("{name}.value"),
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "api"},
                 "implementation": {"local": "value"}, "expected_implementation": null},
            ]),
        );
        (
            crate::unified_key(name),
            committed["version_hash"].as_str().unwrap().to_owned(),
        )
    }

    fn bundle_fixture(bundle: &Path, package: &Path, name: &str, snapshot: &str) {
        let destination = bundle.join(name);
        fs::create_dir_all(&destination).unwrap();
        for entry in fs::read_dir(package).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), destination.join(entry.file_name())).unwrap();
        }
        let (program, key) = Server::load_snapshot(&destination).unwrap();
        assert_eq!(program.name, name);
        assert_eq!(key, snapshot);
    }

    #[test]
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn emits_and_runs_a_unified_profile_executable_bundle() {
        let temp = tempfile::tempdir().unwrap();
        let state = crate::tests::private_state_directory();
        let mut server = Server::open_with_store(state.path(), StateStore::Memory).unwrap();
        let (builtin_snapshot, builtin_hash) =
            unified_provider(&mut server, "builtin", "{ return value; }");
        let (stdlib_snapshot, stdlib_hash) =
            unified_provider(&mut server, "stdlib", "{ return value + 1i32; }");
        let (_staged, committed) = unified_commit(
            &mut server,
            "unified_stage0_exe",
            json!([
                {"op": "put_import", "library": "builtin", "type": "native_package",
                 "version": builtin_hash},
                {"op": "put_import", "library": "stdlib", "type": "native_package",
                 "version": stdlib_hash},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": "{ return 7i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "() -> ExitStatus", "id": "entry", "name": "unified_stage0_exe.main",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"},
                 "implementation": {"local": "main"}, "expected_implementation": null},
            ]),
        );
        let executable = PathBuf::from(committed["package_path"].as_str().unwrap());

        // A bundle missing one slot provider fails closed with the
        // resolver's exact-pin diagnostic.
        let bundle = temp.path().join("bundle");
        fs::create_dir_all(&bundle).unwrap();
        bundle_fixture(&bundle, &executable, "unified_stage0_exe",
            &crate::unified_key("unified_stage0_exe"));
        bundle_fixture(&bundle,
            &server.package_path(&server.state.snapshots[&builtin_snapshot]).unwrap(),
            "builtin", &builtin_snapshot);
        let mut index = json!({
            "profile": HOSTED_PROFILE,
            "package": {"path":"unified_stage0_exe", "package_name":"unified_stage0_exe",
                "version_hash": committed["version_hash"], "imports":committed["imports"]},
            "dependencies": [{"path":"builtin", "package_name":"builtin",
                "version_hash":builtin_hash,"imports":{}}],
        });
        let file = bundle.join(UNIFIED_BUNDLE);
        crate::write_object(&file, &index).unwrap();
        let error = emit_rust(&bundle).unwrap_err();
        assert_eq!(error.code, "MissingDependency", "{error}");

        // A second stdlib publication carries a different VersionHash, so a
        // bundle that supplies it instead of the pinned provider refuses.
        let other_state = crate::tests::private_state_directory();
        let mut other = Server::open(other_state.path()).unwrap();
        let (second_snapshot, second_hash) =
            unified_provider(&mut other, "stdlib", "{ return value + 2i32; }");
        assert_ne!(second_hash, stdlib_hash);
        bundle_fixture(&bundle,
            &other.package_path(&other.state.snapshots[&second_snapshot]).unwrap(),
            "stdlib", &second_snapshot);
        index["dependencies"].as_array_mut().unwrap().push(json!({
            "path":"stdlib", "package_name":"stdlib", "version_hash":second_hash,"imports":{},
        }));
        crate::write_object(&file, &index).unwrap();
        let error = emit_rust(&bundle).unwrap_err();
        assert_eq!(error.code, "MissingDependency", "{error}");

        // The exact pinned providers complete the bundle: Stage 0 resolves
        // the IMPORTS slots through the production resolver and emits the
        // hosted executable, which exits with the body's status.
        bundle_fixture(&bundle,
            &server.package_path(&server.state.snapshots[&stdlib_snapshot]).unwrap(),
            "stdlib", &stdlib_snapshot);
        assert!(emit_rust(&bundle).unwrap_err().message.contains("publication pin mismatch"));
        index["dependencies"][1]["version_hash"] = json!(stdlib_hash);
        let mut bad_pins = index.clone();
        bad_pins["package"]["imports"] = json!({});
        crate::write_object(&file, &bad_pins).unwrap();
        assert!(emit_rust(&bundle).unwrap_err().message.contains("publication pin mismatch"));
        crate::write_object(&file, &index).unwrap();
        let source = emit_rust(&bundle).unwrap();
        assert_eq!(source, emit_rust(&bundle).unwrap());
        compile_and_run(temp.path(), &source, 7);
    }
}
