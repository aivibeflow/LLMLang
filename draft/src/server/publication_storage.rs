//! A unified catalog slot names a package. Version and import requirements
//! are checked separately, and recovery compares the actual stored objects.
use super::*;

pub(super) fn unified_key(name: &str) -> String {
    // A name can itself be a valid historical digest.
    format!("unified:{name}")
}

pub(super) fn catalog_key(program: &Program) -> Result<String> {
    if program.unified {
        safe_name(&program.name)?;
        Ok(unified_key(&program.name))
    } else {
        snapshot_id(program)
    }
}

impl Program {
    pub(super) fn same_publication(&self, other: &Self) -> bool {
        self.unified == other.unified
            && self.name == other.name
            && self.manifest == other.manifest
            && self.tables == other.tables
            && self.selection.entry_point == other.selection.entry_point
            && self.selection.publication_projection == other.selection.publication_projection
    }

    pub(super) fn same_stored_program(&self, other: &Self) -> bool {
        self.same_publication(other)
            && self.selection.binding_version == other.selection.binding_version
    }

    pub(super) fn publication_inputs(&self) -> Result<Value> {
        let version = Server::unified_version_hash(self)?;
        let imports: BTreeMap<_, _> = self.tables["imports"]
            .iter()
            .map(|(slot, row)| (slot, &row["version"]))
            .collect();
        Ok(json!({"version_hash": version, "imports": imports}))
    }

    pub(super) fn describe_publication(&self, response: &mut Value) -> Result<()> {
        if self.unified {
            let inputs = self.publication_inputs()?;
            response["package_name"] = json!(self.name);
            response["version_hash"] = inputs["version_hash"].clone();
            response["imports"] = inputs["imports"].clone();
        } else {
            response["snapshot_id"] = json!(snapshot_id(self)?);
        }
        Ok(())
    }
}

impl Server {
    pub(super) fn selection_key(
        &self,
        package_name: Option<&str>,
        snapshot: Option<&str>,
    ) -> Result<String> {
        match (package_name, snapshot) {
            (Some(name), None) => {
                safe_name(name)?;
                self.active_unified(name)?
                    .map(|(key, _)| key.clone())
                    .ok_or_else(|| missing("unknown unified package"))
            }
            (None, Some(id)) => self
                .state
                .snapshots
                .get(id)
                .filter(|program| !program.unified)
                .map(|_| id.to_owned())
                .ok_or_else(|| missing("unknown historical snapshot")),
            _ => Err(invalid(
                "select exactly one package_name or historical snapshot_id",
            )),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UnifiedMetadata {
    pub(super) name: String,
    pub(super) selection: Selection,
}

impl Program {
    pub(super) fn feature_index(&self) -> Result<llmlang_spg::capabilities::FunctionFeatures> {
        let ids = self.tables["functions"].keys().cloned().collect::<Vec<_>>();
        llmlang_spg::capabilities::FunctionFeatures::new(
            self.name.clone(), Server::unified_version_hash(self)?.to_owned(),
            hash(&("adr-076/v1", llmlang_spg::capabilities::NAMES))?,
            dependency_upgrade::effects::projection(self, &ids)?,
        ).map_err(validation)
    }
}

pub(super) fn write_package_metadata(directory: &Path, program: &Program) -> Result<()> {
    if program.unified {
        write_object(&directory.join(llmlang_spg::capabilities::INDEX_FILE), &program.feature_index()?)?;
        write_object(
            &directory.join("package.pb"),
            &UnifiedMetadata {
                name: program.name.clone(),
                selection: program.selection.clone(),
            },
        )
    } else {
        write_atomic(
            &directory.join("package.json"),
            &PackageMetadata {
                name: program.name.clone(),
                selection: program.selection.clone(),
                snapshot_id: snapshot_id(program)?,
            },
        )
    }
}

pub(super) fn encode_object(value: &impl Serialize) -> Result<Vec<u8>> {
    llmlang_spg::encode_object(&serde_json::to_value(value)?).map_err(validation)
}

pub(super) fn decode_object<T: DeserializeOwned + Serialize>(bytes: &[u8]) -> Result<T> {
    let document = llmlang_spg::decode_object(bytes).map_err(validation)?;
    let object = T::deserialize(&document)?;
    // Serde also accepts positional arrays for named fields. Only the
    // named form written by this codec is a valid stored object.
    if serde_json::to_value(&object)? != document {
        return Err(validation("noncanonical Protobuf object"));
    }
    Ok(object)
}

pub(super) fn read_object<T: DeserializeOwned + Serialize>(path: &Path) -> Result<T> {
    let bytes = if path.file_name().is_some_and(|name| name == "package.pb") {
        llmlang_spg::read_metadata(path).map_err(validation)?
    } else {
        fs::read(path)?
    };
    decode_object(&bytes)
}

pub(super) fn write_object(path: &Path, value: &impl Serialize) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| invalid("missing parent directory"))?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    let bytes = encode_object(value)?;
    if path.file_name().is_some_and(|name| name == "package.pb" || name == llmlang_spg::capabilities::INDEX_FILE)
        && bytes.len() > llmlang_spg::MAX_METADATA
    {
        return Err(validation("metadata exceeds byte limit"));
    }
    temp.write_all(&bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|error| error.error)?;
    File::open(parent)?.sync_all()?;
    Ok(())
}

impl Build {
    /// Check the compiler's actual source and the choices that produced it
    /// independently. This data is never used as a key for a publication.
    pub(super) fn build_inputs(
        &self,
        program: &Program,
        dependencies: &Value,
        bindings: Value,
        native: &Value,
        source: &str,
        heavy: Option<native::PinnedHeavyLoop<'_>>,
    ) -> Result<Value> {
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let version = std::process::Command::new(rustc)
            .arg("--version")
            .output()?;
        let compiler = std::str::from_utf8(&version.stdout)
            .unwrap_or_default()
            .trim();
        if !version.status.success() || compiler.is_empty() {
            return Err(ServerError::new(
                "ToolError",
                "cannot determine the Rust compiler version",
            ));
        }
        let root = program.publication_inputs()?;
        Ok(json!({
            "version_hash": root["version_hash"],
            "imports": root["imports"],
            "package_name": program.name,
            "resolved_dependencies": dependencies,
            "bindings": bindings,
            "native_resolutions": native,
            "target": self.target,
            "language_version": program.manifest.language_version,
            "language_component_registry_digest": program.manifest.language_component_registry_digest,
            "rustc": compiler,
            "generated_source_sha256": format!("{:x}", Sha256::digest(source.as_bytes())),
            "artifact_kind": self.artifact_kind,
            "runtime_profile": self.runtime_profile,
            "optimize": self.optimize,
            "pinned_heavy_loop": heavy.map(|profile| profile.export),
            "pinned_heavy_quantum_ns": heavy.and_then(|profile| profile.quantum_ns()),
            "pinned_heavy_policy": heavy.and_then(|profile| profile.policy.map(|policy| policy.name())),
        }))
    }
}

/// Probe the launcher in the same temporary-directory context as the
/// native compiler. Do not canonicalize a rustup shim before executing it.
pub(super) fn linux_c_compiler() -> Result<Value> {
    let scratch = tempfile::tempdir()?;
    let name = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let launcher = if Path::new(&name).is_absolute() {
        PathBuf::from(name)
    } else {
        use std::os::unix::fs::PermissionsExt;
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .map(|dir| scratch.path().join(dir).join(&name))
            .find(|path| path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
            .ok_or_else(|| ServerError::new("ToolError", "cannot locate native Rust compiler"))?
    };
    let probe = |args: &[&str]| -> Result<String> {
        let output = std::process::Command::new(&launcher)
            .current_dir(scratch.path()).args(args).output()?;
        let text = std::str::from_utf8(&output.stdout).unwrap_or_default().trim();
        if !output.status.success() || text.is_empty() {
            return Err(ServerError::new("ToolError", "cannot identify native Rust compiler"));
        }
        Ok(text.into())
    };
    let binary = PathBuf::from(probe(&["--print", "sysroot"])?).join("bin/rustc");
    Ok(json!({
        "version":probe(&["--version"])?,
        "verbose":probe(&["--version","--verbose"])?,
        "launcher_sha256":verification_runs::file_digest(&launcher)?,
        "compiler_sha256":verification_runs::file_digest(&binary)?,
    }))
}
