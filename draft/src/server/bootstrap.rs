//! ADR-016 Stage 0 profile for emitting Rust from a canonical SPG package.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::{native, scalar_source, validation, Program, Result, Server, ServerError, StateStore};

fn unsupported(message: impl Into<String>) -> ServerError {
    ServerError::new("UnsupportedProfile", message)
}

fn check_profile(program: &Program) -> Result<()> {
    if program.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return Err(unsupported("Stage 0 requires language edition 2.5.8.1.1"));
    }
    if !program.manifest.dependencies.is_empty() {
        return Err(unsupported("Stage 0 requires a dependency-free package"));
    }
    let package = program.package();
    for table in [
        "constants",
        "exports",
        "structures",
        "structure_bindings",
        "structure_layouts",
        "structure_types",
    ] {
        if !package.tables[table].is_empty() {
            return Err(unsupported(format!("Stage 0 does not support {table}")));
        }
    }
    if program.selection.entry_point.is_some()
        || package.tables["interfaces"].values().any(|row| {
            row["name"]
                .as_str()
                .is_some_and(|name| name.rsplit('.').next() == Some("main"))
        })
    {
        return Err(unsupported("Stage 0 emits scalar libraries"));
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

/// Validate one SPG snapshot and return its Rust library translation unit.
///
/// The profile targets Linux x86-64 and uses the existing native symbol
/// convention. This does not invoke a target compiler or publish an artifact.
pub fn emit_rust(package_dir: &Path) -> Result<String> {
    let (program, _) = Server::load_snapshot(package_dir)?;
    check_profile(&program)?;
    let state = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let server = Server::open_with_store(state.path(), StateStore::Memory)?;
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
