//! Local, single-principal LLMLang package authoring service.

mod changes;
mod dispatch;
mod f80_literal;
mod float_verification;
mod native;
mod obligations;
mod operations;
mod primitive_contracts;
mod process_contract;
mod protocols;
mod records;
mod regions;
mod scalar_source;
mod simd;
mod state_contracts;
mod state_obligations;
mod syscall_contracts;
mod upgrade;
mod verification_report;
mod verification_runs;

use changes::Selection;
use fs2::FileExt;
use llmlang_spg::{Graph, LoadOptions, Manifest, Package, SaveOptions, Tables};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const VERSIONS: &[&str] = llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS;
const BUILTIN: &str = "builtin";
type Result<T> = std::result::Result<T, ServerError>;

#[derive(Debug)]
pub struct ServerError {
    pub code: &'static str,
    pub message: String,
    pub verification: Option<Box<Value>>,
}

impl ServerError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            verification: None,
        }
    }

    fn with_verification(mut self, verification: Value) -> Self {
        self.verification = Some(Box::new(verification));
        self
    }
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ServerError {}

impl From<io::Error> for ServerError {
    fn from(error: io::Error) -> Self {
        Self::new("IoError", error.to_string())
    }
}

impl From<serde_json::Error> for ServerError {
    fn from(error: serde_json::Error) -> Self {
        Self::new("InvalidArguments", error.to_string())
    }
}

fn invalid(message: impl Into<String>) -> ServerError {
    ServerError::new("InvalidArguments", message)
}
fn conflict(message: impl Into<String>) -> ServerError {
    ServerError::new("Conflict", message)
}
fn missing(message: impl Into<String>) -> ServerError {
    ServerError::new("MissingReference", message)
}
fn validation(error: impl fmt::Display) -> ServerError {
    ServerError::new("ValidationFailed", error.to_string())
}

#[derive(Clone, Serialize, Deserialize)]
struct Program {
    name: String,
    selection: Selection,
    manifest: Manifest,
    tables: Tables,
}

impl Program {
    fn package(&self) -> Package {
        Package {
            manifest: self.manifest.clone(),
            tables: self.tables.clone(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Workspace {
    base_snapshot: String,
    revision: u64,
    committed: Option<String>,
    program: Program,
    requests: BTreeMap<String, Receipt>,
    reports: BTreeMap<u64, Value>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Receipt {
    digest: String,
    principal_uid: u32,
    operations: Value,
    result: Value,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct State {
    sequence: u64,
    snapshots: BTreeMap<String, Program>,
    workspaces: BTreeMap<String, Workspace>,
    /// The server's monotonic verification-run clock: every verify that
    /// records runs advances it by one, and the recorded runs carry its
    /// value in `checked_at`. No wall-clock timestamps: package snapshots
    /// must stay deterministic.
    #[serde(default)]
    verification_run_clock: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PackageMetadata {
    name: String,
    selection: Selection,
    snapshot_id: String,
}

#[derive(Serialize, Deserialize)]
struct PendingCommit {
    state: State,
    snapshot_id: String,
}

/// The run-cache plan of one verify: what the cache can serve, what is due,
/// and the material the report merge and run recording need.
#[derive(Default)]
struct CachePlan {
    /// Workspace verification reads and writes the cache; the build path
    /// verifies transiently and never touches it.
    enabled: bool,
    index: verification_runs::ObligationIndex,
    partition: verification_runs::Partition,
    toolchain: Option<String>,
    /// At least one scalar-contour obligation is due.
    scalar_due: bool,
    /// The due state duties: callables whose bodies must be emitted, and
    /// contracts whose compatibility probes must run.
    state_due_functions: BTreeSet<String>,
    state_due_probes: BTreeSet<String>,
    cached_floating: Vec<Value>,
    /// The verifier's stable state aliases and contract modes, for the
    /// cached-entry synthesis.
    aliases: BTreeMap<String, String>,
    modes: BTreeMap<String, String>,
}

pub struct Server {
    root: PathBuf,
    python: String,
    backend: PathBuf,
    principal_uid: u32,
    state: State,
    /// Memoized verifier toolchain digest (see
    /// [`verification_runs`]): probed once per server process.
    toolchain: std::cell::RefCell<Option<String>>,
    _lock: File,
}

impl Server {
    /// Convert a private, disposable copy after the old server has released it.
    pub fn migrate_copy(
        state_dir: &Path,
        python: &str,
        backend: &Path,
        format: u8,
    ) -> Result<Value> {
        if !state_dir.is_dir()
            || state_dir.join("pending.json").try_exists()?
            || state_dir.join("pending-package").try_exists()?
        {
            return Err(conflict(
                "state must be an offline copy with no pending commit",
            ));
        }
        let mut server = Self::open_state(state_dir, python, backend)?;
        upgrade::migrate(&mut server, format)
    }

    pub fn open(state_dir: &Path, python: &str, backend: &Path) -> Result<Self> {
        let mut server = Self::open_state(state_dir, python, backend)?;
        check_current_state(&server.state)?;
        server.recover()?;
        Ok(server)
    }

    fn open_state(state_dir: &Path, python: &str, backend: &Path) -> Result<Self> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(state_dir)?;
        let root = state_dir.canonicalize()?;
        let metadata = fs::metadata(&root)?;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(ServerError::new(
                "AccessDenied",
                "state directory must be private to its owner",
            ));
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(root.join("lock"))?;
        // A concurrent fork pins the lock file's open file description
        // until the child execs: a subprocess started next to this server
        // keeps the parent's fds alive across their descriptor table copy,
        // so one flock attempt can report a conflict the directory does
        // not actually have. Retry briefly before failing closed, so the
        // conflict error keeps meaning a live second server.
        let mut locked = false;
        for wait in [0u64, 1, 2, 5, 10, 20, 50, 100, 200, 200, 500, 500, 500] {
            if wait > 0 {
                std::thread::sleep(std::time::Duration::from_millis(wait));
            }
            if lock.try_lock_exclusive().is_ok() {
                locked = true;
                break;
            }
        }
        if !locked {
            return Err(conflict("state directory is already in use"));
        }
        fs::create_dir_all(root.join("packages"))?;
        fs::create_dir_all(root.join("artifacts"))?;
        let server = Self {
            state: read_optional(&root.join("state.json"))?.unwrap_or_default(),
            root,
            python: python.into(),
            backend: backend.canonicalize()?,
            principal_uid: metadata.uid(),
            toolchain: std::cell::RefCell::new(None),
            _lock: lock,
        };
        check_state_layout(&server.state)?;
        Ok(server)
    }

    pub fn call(&mut self, tool: &str, args: Value) -> Result<Value> {
        if self.root.join("pending.json").try_exists()? {
            self.recover()?;
        }
        match tool {
            "create_package" => {
                let args: Create = serde_json::from_value(args)?;
                safe_name(&args.name)?;
                if !VERSIONS.contains(&args.language_version.as_str()) {
                    return Err(ServerError::new(
                        "UnsupportedProfile",
                        format!("expected LLMLang {}", VERSIONS.join(" or ")),
                    ));
                }
                let package = Package::empty(Manifest {
                    language_version: args.language_version,
                    language_component_registry_digest:
                        llmlang_spg::language_component_registry_digest(),
                    dependencies: BTreeMap::new(),
                });
                let program = Program {
                    name: args.name,
                    selection: Selection::default(),
                    manifest: package.manifest,
                    tables: package.tables,
                };
                let id = snapshot_id(&program)?;
                let mut next = self.state.clone();
                next.snapshots.insert(id.clone(), program);
                self.open_workspace(next, &id)
            }
            "open_workspace" => {
                let args: SnapshotInput = serde_json::from_value(args)?;
                self.open_workspace(self.state.clone(), &args.snapshot_id)
            }
            "inspect_workspace" => {
                let args: WorkspaceInput = serde_json::from_value(args)?;
                Ok(view(
                    &args.workspace_id,
                    self.workspace(&args.workspace_id)?,
                ))
            }
            "apply_change_set" => self.apply(serde_json::from_value(args)?),
            "verify_workspace" => {
                let args: RevisionInput = serde_json::from_value(args)?;
                let (result, runs) = self.verify_revision(&args)?;
                let mut next = self.state.clone();
                if !runs.is_empty() {
                    // The recorded runs carry the next clock value; advance
                    // the server's counter so later verifies stay ordered.
                    next.verification_run_clock = self.state.verification_run_clock + 1;
                }
                let workspace = next.workspaces.get_mut(&args.workspace_id).unwrap();
                {
                    let runs_table = workspace
                        .program
                        .tables
                        .get_mut("verification_runs")
                        .unwrap();
                    for (_, row) in runs {
                        verification_runs::record(runs_table, row);
                    }
                }
                workspace.reports.insert(args.expected_revision, result.clone());
                self.store(next)?;
                Ok(result)
            }
            "commit_workspace" => self.commit(serde_json::from_value(args)?),
            "import_package" => {
                let args: Import = serde_json::from_value(args)?;
                self.import(Path::new(&args.path))
            }
            "build_package" => self.build(serde_json::from_value(args)?),
            _ => Err(invalid("unknown tool")),
        }
    }

    fn workspace(&self, id: &str) -> Result<&Workspace> {
        self.state
            .workspaces
            .get(id)
            .ok_or_else(|| missing("unknown workspace"))
    }

    fn checked_workspace(&self, args: &RevisionInput) -> Result<&Workspace> {
        let workspace = self.workspace(&args.workspace_id)?;
        if workspace.revision != args.expected_revision {
            return Err(ServerError::new(
                "StaleRevision",
                format!("current revision is {}", workspace.revision),
            ));
        }
        if workspace.committed.is_some() {
            return Err(conflict("workspace already committed"));
        }
        Ok(workspace)
    }

    fn open_workspace(&mut self, mut next: State, id: &str) -> Result<Value> {
        let mut program = next
            .snapshots
            .get(id)
            .ok_or_else(|| missing("unknown snapshot"))?
            .clone();
        // Normalize the working copy: re-derive the obligation rows over
        // the combined closure (a snapshot may predate the scalar evidence
        // rows) and drop runs for inactive obligations.
        self.validate_edit(&mut program)?;
        next.sequence = next
            .sequence
            .checked_add(1)
            .ok_or_else(|| conflict("workspace ID exhausted"))?;
        let workspace_id = format!("workspace-{}", next.sequence);
        let workspace = Workspace {
            base_snapshot: id.into(),
            revision: 0,
            committed: None,
            program,
            requests: BTreeMap::new(),
            reports: BTreeMap::new(),
        };
        let result = view(&workspace_id, &workspace);
        next.workspaces.insert(workspace_id, workspace);
        self.store(next)?;
        Ok(result)
    }

    fn apply(&mut self, args: ChangeInput) -> Result<Value> {
        if args.idempotency_key.is_empty() {
            return Err(invalid("idempotency_key is empty"));
        }
        let request = hash(&(args.expected_revision, &args.operations))?;
        let revision = RevisionInput {
            workspace_id: args.workspace_id,
            expected_revision: args.expected_revision,
            run_process_cases: false,
        };
        let id = &revision.workspace_id;
        if let Some(receipt) = self.workspace(id)?.requests.get(&args.idempotency_key) {
            return if receipt.digest == request {
                Ok(receipt.result.clone())
            } else {
                Err(conflict(
                    "idempotency key already used for a different request",
                ))
            };
        }
        let mut workspace = self.checked_workspace(&revision)?.clone();
        let mut package = workspace.program.package();
        let changes = changes::apply(
            &mut package,
            &mut workspace.program.selection,
            args.operations.clone(),
        )?;
        workspace.program.manifest = package.manifest;
        workspace.program.tables = package.tables;
        self.validate_edit(&mut workspace.program)?;
        workspace.revision = workspace
            .revision
            .checked_add(1)
            .ok_or_else(|| conflict("revision exhausted"))?;
        let mut result = view(id, &workspace);
        result["identities"] = json!(changes.identities);
        result["affected_functions"] = json!(changes.affected_functions);
        workspace.requests.insert(
            args.idempotency_key,
            Receipt {
                digest: request,
                principal_uid: self.principal_uid,
                operations: args.operations,
                result: result.clone(),
            },
        );
        let mut next = self.state.clone();
        next.workspaces.insert(id.clone(), workspace);
        self.store(next)?;
        Ok(result)
    }

    fn validate_edit(&self, program: &mut Program) -> Result<()> {
        let combined = self.combined_package(program)?;
        let rows = self.call_rows(program, &combined)?;
        let mut candidate = program.package();
        obligations::replace(&mut candidate, rows);
        program.tables = candidate.tables;
        self.validate(program)?;
        Ok(())
    }

    /// The declared owner of every structure revision in the combined
    /// closure: the local program wins, then each dependency in pin order.
    /// The owner decides `field_access: owner` enforcement, so exact pins and
    /// imported dumps grant no additional access.
    fn structure_owners(&self, program: &Program) -> Result<BTreeMap<String, String>> {
        let mut owners = BTreeMap::new();
        for dependency in self.dependency_packages(program)?.values() {
            for hash in dependency.tables["structures"].keys() {
                owners
                    .entry(hash.clone())
                    .or_insert_with(|| dependency.name.clone());
            }
        }
        for hash in program.tables["structures"].keys() {
            owners.insert(hash.clone(), program.name.clone());
        }
        Ok(owners)
    }

    /// The resolved structure surface of one program over its closure.
    fn structure_context(
        &self,
        program: &Program,
        package: &Package,
    ) -> Result<records::StructureContext> {
        if !llmlang_spg::supports_structures(&program.manifest.language_version) {
            return Ok(records::StructureContext::default());
        }
        let version_hash = program.tables["versions"]
            .values()
            .find(|row| row["version"].as_str() == program.selection.version.as_deref())
            .and_then(|row| row["version_hash"].as_str())
            .map(str::to_owned);
        let owners = self.structure_owners(program)?;
        records::structure_context(version_hash.as_deref(), package, &owners)
    }

    fn dependency<'a>(&'a self, name: &str, pin: &str) -> Result<(&'a String, &'a Program)> {
        self.state
            .snapshots
            .get_key_value(pin)
            .filter(|(_, candidate)| {
                candidate.name == name && candidate.selection.version.is_some()
            })
            .or_else(|| {
                self.state.snapshots.iter().find(|(_, candidate)| {
                    candidate.name == name && candidate.selection.version.as_deref() == Some(pin)
                })
            })
            .ok_or_else(|| {
                ServerError::new("MissingDependency", format!("unavailable {name} at {pin}"))
            })
    }

    fn dependency_packages<'a>(
        &'a self,
        program: &Program,
    ) -> Result<BTreeMap<String, &'a Program>> {
        let mut dependencies = BTreeMap::new();
        let mut queue: Vec<_> = program.manifest.dependencies.iter().collect();
        while let Some((name, pin)) = queue.pop() {
            let (id, dependency) = self.dependency(name, pin)?;
            if dependencies.contains_key(id) {
                continue;
            }
            if dependency.manifest.language_version != program.manifest.language_version
                || dependency.manifest.language_component_registry_digest
                    != program.manifest.language_component_registry_digest
            {
                return Err(ServerError::new(
                    "UnsupportedProfile",
                    "dependency language version differs",
                ));
            }
            queue.extend(dependency.manifest.dependencies.iter());
            dependencies.insert(id.clone(), dependency);
        }
        Ok(dependencies)
    }

    fn combined_package(&self, program: &Program) -> Result<Package> {
        // Check the owner of each function while package rows are still separate.
        check_builtin_access(program)?;
        let mut package = program.package();
        for dependency in self.dependency_packages(program)?.values() {
            check_builtin_access(dependency)?;
            for (table, rows) in &dependency.tables {
                // Catalog selections are package-local. Dependencies supply pinned objects.
                if matches!(
                    table.as_str(),
                    "versions" | "bindings" | "structure_bindings" | "verification_runs"
                ) {
                    continue;
                }
                for (key, row) in rows {
                    let stored = package
                        .tables
                        .get_mut(table)
                        .unwrap()
                        .entry(key.clone())
                        .or_insert_with(|| row.clone());
                    // Contracts share behavior identity across packages. Keep the
                    // first package's request and review metadata in the combined view.
                    if stored != row
                        && !(table == "contracts"
                            && stored["contract_kind"] == row["contract_kind"]
                            && stored["state_signature"] == row["state_signature"])
                    {
                        return Err(conflict(format!(
                            "conflicting dependency row {table}/{key}"
                        )));
                    }
                }
            }
        }
        Ok(package)
    }

    fn validate(&self, program: &Program) -> Result<Package> {
        let package = self.combined_package(program)?;
        changes::check_identities(&program.package(), &program.selection)?;
        self.validate_native(program, &package)?;
        self.validate_sources(program, &package)?;
        if llmlang_spg::supports_structures(&program.manifest.language_version) {
            let context = self.structure_context(program, &package)?;
            records::check_functions(
                &context,
                &program.name,
                &program.tables,
                &package,
                &self.native_catalogs(program)?,
            )?;
            records::check_layouts(&package, &context)?;
        }
        let conversion_contracts: BTreeSet<_> = package.tables["contract_rules"]
            .values()
            .filter(|rule| rule["kind"] == "conversion_check")
            .filter_map(|rule| rule["contract_hash"].as_str())
            .collect();
        for function in program.tables["functions"].values() {
            if function["provided_contract_hash"]
                .as_str()
                .is_some_and(|hash| conversion_contracts.contains(hash))
                && !scalar_source::supported_signature(&package, function)
            {
                return Err(validation(
                    "conversion_check requires a scalar function signature",
                ));
            }
        }
        process_contract::cases(program, &package)?;
        let (_, _) = self.backend("validate", program, &package, None)?;
        Ok(package)
    }

    fn check_entry_point(program: &Program) -> Result<()> {
        if let Some(entry) = &program.selection.entry_point {
            if !program.tables["functions"].contains_key(entry) {
                return Err(validation("entry point must select a local implementation"));
            }
        }
        Ok(())
    }

    fn check_graph(&self, package: &Package) -> Result<()> {
        let mut combined = package.clone();
        combined.manifest.dependencies.clear();
        Graph::from_package(&combined).map_err(validation)?;
        Ok(())
    }

    fn native_catalog(program: &Program) -> Result<native::Catalog> {
        let Some(version) = program.selection.version.as_deref() else {
            return Ok(native::Catalog::new());
        };
        let mut versions = program.tables["versions"]
            .values()
            .filter(|row| row["version"] == version);
        let version_hash = versions
            .next()
            .and_then(|row| row["version_hash"].as_str())
            .ok_or_else(|| validation("selected version is absent from the package"))?;
        if versions.next().is_some() {
            return Err(validation("ambiguous package version"));
        }
        let mut catalog = native::Catalog::new();
        for binding in program.tables["bindings"]
            .values()
            .filter(|row| row["version_hash"] == version_hash)
        {
            let interface_hash = binding["interface_hash"]
                .as_str()
                .ok_or_else(|| validation("missing interface identity"))?;
            let arch = binding["arch"]
                .as_str()
                .ok_or_else(|| validation("missing or invalid binding arch"))?;
            let os = binding["os"]
                .as_str()
                .ok_or_else(|| validation("missing or invalid binding os"))?;
            if !llmlang_spg::valid_binding_target(arch, os) {
                return Err(validation("unregistered binding architecture or OS target"));
            }
            let implementation = binding["impl_hash"]
                .as_str()
                .ok_or_else(|| validation("missing implementation identity"))?;
            let interface = program.tables["interfaces"]
                .get(interface_hash)
                .ok_or_else(|| validation("missing local interface"))?;
            let name = interface["name"]
                .as_str()
                .ok_or_else(|| validation("missing interface name"))?;
            let contract = interface["public_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing public contract pin"))?;
            // The interface namespace is the package name, possibly with
            // further structure segments: the associated-operation convention
            // `<package>.<local-structure-name>.<operation>` (ADR-054 C04)
            // publishes operations under `probe.Pair.sum` from package probe.
            let name = match name.rsplit_once('.') {
                Some((namespace, _))
                    if namespace == program.name
                        || namespace.starts_with(&format!("{}.", program.name)) =>
                {
                    name.to_owned()
                }
                Some(_) => return Err(validation("export must belong to the package namespace")),
                None => format!("{}.{name}", program.name),
            };
            let entry =
                catalog
                    .entry(name.to_owned())
                    .or_insert_with(|| native::InterfaceBinding {
                        version: version.into(),
                        pin: native::InterfacePin {
                            name: name.into(),
                            version_hash: version_hash.into(),
                            interface_hash: interface_hash.into(),
                            required_contract_hash: contract.into(),
                        },
                        implementations: BTreeMap::new(),
                    });
            if entry.pin.interface_hash != interface_hash
                || entry
                    .implementations
                    .entry(arch.into())
                    .or_default()
                    .insert(os.into(), implementation.into())
                    .is_some()
            {
                return Err(validation("ambiguous public binding"));
            }
        }
        Ok(catalog)
    }

    fn native_catalogs(&self, program: &Program) -> Result<native::CallBindings> {
        let dependencies = self.dependency_packages(program)?;
        let mut bindings = BTreeMap::new();
        for candidate in std::iter::once(program).chain(dependencies.values().copied()) {
            let mut catalog = Self::native_catalog(candidate)?;
            for (name, version) in &candidate.manifest.dependencies {
                let (_, dependency) = self.dependency(name, version)?;
                for (name, binding) in Self::native_catalog(dependency)? {
                    if catalog.insert(name, binding).is_some() {
                        return Err(validation("ambiguous native dependency interface"));
                    }
                }
            }
            let catalog = std::sync::Arc::new(catalog);
            for implementation in candidate.tables["functions"].keys() {
                bindings
                    .entry(implementation.clone())
                    .or_insert_with(|| catalog.clone());
            }
        }
        Ok(bindings)
    }

    fn validate_native(&self, program: &Program, package: &Package) -> Result<()> {
        self.check_graph(package)?;
        Self::check_entry_point(program)?;
        let local = program.package();
        for (version, row) in &local.tables["versions"] {
            if row["binding_hash"] != changes::binding_identity(&local, version)? {
                return Err(validation("invalid version binding hash"));
            }
        }
        for binding in local.tables["bindings"].values() {
            let function = &package.tables["functions"][binding["impl_hash"].as_str().unwrap()];
            if ((binding["arch"] == "" && function["arch"] == "")
                || (binding["os"] == "" && function["os"] == ""))
                && native::requires_platform(&program.name, function)?
            {
                return Err(validation(
                    "platform-specific native implementation requires both an architecture and an OS",
                ));
            }
        }
        Ok(())
    }

    fn native_output(
        &self,
        program: &Program,
        package: &mut Package,
        target: native::Target<'_>,
    ) -> Result<native::Output> {
        let mut exports = BTreeMap::new();
        let mut missing = None;
        let main = format!("{}.main", program.name);
        for (name, binding) in Self::native_catalog(program)? {
            match binding.select(target, &package.tables["functions"]) {
                Ok((_, implementation)) => { exports.insert(name, implementation.into()); }
                Err(error) if error.code == "MissingImplementation" && name != main => {
                    missing.get_or_insert(error);
                }
                Err(error) => return Err(error),
            }
        }
        if exports.is_empty() {
            if let Some(error) = missing {
                return Err(error);
            }
        }
        let context = self.structure_context(program, package)?;
        let mut output = native::lower(
            &program.name,
            package,
            &exports,
            &self.native_catalogs(program)?,
            target,
            Some(&context),
        )?;
        // Derive and stage the target layout of every reachable structure
        // with the c representation (ADR-021); the descriptor travels with
        // the build result for independent conformance checks.
        let layouts = records::stage_layouts(package, &context, &output.structures, target)?;
        output.structure_layouts = json!(layouts);
        // Keep the selected call graph in the build's transient SPG.
        let rows = obligations::rows(package, &output.calls)?;
        obligations::replace(package, rows);
        self.check_graph(package)?;
        let emitted = output
            .calls
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        let requires_proof = || -> Result<bool> {
            for (hash, calls) in &output.calls {
                let body = scalar_source::body(package, &package.tables["functions"][hash])?;
                if scalar_source::requires_narrowing_proof(&body) {
                    return Ok(true);
                }
                for call in calls {
                    if native::proof_only_float_conversion(
                        &package.tables["functions"][&call.callee_impl_hash],
                    )? {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        };
        if requires_proof()? {
            let (report, _) = self.backend("verify", program, package, Some(&emitted))?;
            if !matches!(
                report["report"]["status"].as_str(),
                Some("VERIFIED" | "PARTIALLY_VERIFIED")
            ) {
                let failures = verification_report::failures(package, &report["report"])?;
                return Err(ServerError::new(
                    "VerificationFailed",
                    "numeric narrowing requires a proof before compilation",
                )
                .with_verification(json!({"report": report, "failures": failures})));
            }
        }
        Ok(output)
    }

    /// The scalar evidence kinds a snapshot may predate (they were added
    /// with the verification run cache): stored tables may omit them, and
    /// [`Server::open_workspace`] re-derives them for every working copy.
    fn is_evidence_kind(kind: &str) -> bool {
        matches!(kind, "body_conformance" | "public_refinement")
    }

    fn validate_sources(&self, program: &Program, package: &Package) -> Result<()> {
        let derived = self.call_rows(program, package)?;
        let actual: BTreeMap<_, _> = program.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| {
                matches!(
                    row["kind"].as_str(),
                    Some("call_compatibility")
                        | Some("body_conformance")
                        | Some("public_refinement")
                        | Some(state_obligations::OBLIGATION_KIND)
                )
            })
            .map(|(key, row)| (key.clone(), row.clone()))
            .collect();
        // The stored rows must never disagree with the resolved source:
        // every stored row must exist in the derivation verbatim, and the
        // derivation may only add scalar evidence rows (a snapshot that
        // predates them; the working copy re-derives them on open).
        for (key, row) in &actual {
            if derived.get(key) != Some(row) {
                return Err(validation(
                    "verification obligations disagree with the resolved source",
                ));
            }
        }
        if derived
            .iter()
            .any(|(key, row)| !actual.contains_key(key) && !Self::is_evidence_kind(row["kind"].as_str().unwrap_or_default()))
        {
            return Err(validation(
                "verification obligations disagree with the resolved source",
            ));
        }
        Ok(())
    }

    /// The derived obligation rows of one program over the combined closure:
    /// call-compatibility rows from the resolved calls, and state-contract
    /// rows from the state footprints (C05).
    fn call_rows(&self, program: &Program, package: &Package) -> Result<BTreeMap<String, Value>> {
        let catalogs = self.native_catalogs(program)?;
        let context = self.structure_context(program, package)?;
        let mut calls = obligations::from_ir(&program.package())?;
        for call in calls.values().flatten() {
            if let Some(callee) = package.tables["functions"].get(&call.callee_impl_hash) {
                native::check_direct_target(callee)?;
                if primitive_contracts::operation(package, callee, native::LINUX_X86_64)?.is_some() {
                    return Err(validation("source builtins require an interface binding"));
                }
            }
        }
        for (implementation, row) in &program.tables["functions"] {
            let signature = package.function_signature(row).map_err(validation)?;
            let contract = row["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing provided contract"))?;
            let source = &row["canonical_body"];
            let authored = changes::function_identity(
                &signature.typed, source, contract, llmlang_spg::target_scope(row).map_err(validation)?,
            )?;
            if scalar_source::supported_signature(package, row) {
                if authored != *implementation {
                    return Err(validation("function source identity mismatch"));
                }
            } else {
                // The linked identity re-derives the implementation from its
                // interface pins; it only arbitrates when the authored source
                // identity disagrees with the row, which never happens for
                // functions authored through the Change Set.
                if authored != *implementation {
                    let linked = native::implementation_identity(
                        &program.name,
                        package,
                        row,
                        &catalogs[implementation],
                    )?;
                    if linked != *implementation {
                        return Err(validation("function source or interface identity mismatch"));
                    }
                }
                let (mut resolved, dispatch) = native::resolved_calls(
                    &program.name,
                    package,
                    row,
                    &catalogs,
                    Some(&context),
                )?;
                // C10: the candidate call obligations of every dynamic slot
                // call. Each reachable exact provider of the protocol —
                // every staged implementation over the same receiver
                // revision — carries its own existing call-compatibility
                // obligation, scoped by the protocol, slot, implementation
                // identity, and required slot contract in the verification
                // context. Rebinding a provider changes its implementation
                // identity and invalidates exactly that provider's
                // evidence; the selected provider is always among the
                // candidates.
                for call in &dispatch {
                    for (candidate_impl, provider) in
                        dispatch::candidate_providers(package, call)?
                    {
                        resolved.insert(obligations::ResolvedCall {
                            callee_impl_hash: provider,
                            required_contract_hash: call.required_contract_hash.clone(),
                            binding: None,
                            // The scoping identity is the candidate's own
                            // implementation identity: the evidence of one
                            // candidate provider is invalidatable without
                            // touching the others.
                            dispatch: Some(dispatch::DispatchContext {
                                protocol_hash: call.protocol_hash.clone(),
                                protocol_impl_hash: candidate_impl,
                                struct_impl_hash: call.struct_impl_hash.clone(),
                                slot: call.slot.clone(),
                            }),
                        });
                    }
                }
                calls.insert(implementation.clone(), resolved);
            }
        }
        let mut rows = obligations::rows(package, &calls)?;
        rows.extend(obligations::evidence_rows(&program.package(), package)?);
        let state = state_obligations::derive(&program.tables, package, &context, &catalogs)?;
        rows.extend(state.rows);
        Ok(rows)
    }

    /// The verifier toolchain digest, probed once per server process. A
    /// cached run is eligible only under the current digest, so a
    /// toolchain upgrade invalidates all prior evidence (fail-closed: an
    /// unavailable toolchain yields no digest and no cache reuse).
    fn toolchain_digest(&self) -> Result<String> {
        if let Some(digest) = self.toolchain.borrow().as_ref() {
            return Ok(digest.clone());
        }
        let reply = self.run_backend(&json!({"action": "toolchain"}))?;
        if reply["ok"] != true {
            return Err(ServerError::new(
                "ToolError",
                reply["message"].as_str().unwrap_or("the verifier toolchain is unavailable"),
            ));
        }
        let digest = reply["toolchain_digest"]
            .as_str()
            .ok_or_else(|| ServerError::new("ToolError", "the backend reported no toolchain digest"))?
            .to_owned();
        *self.toolchain.borrow_mut() = Some(digest.clone());
        Ok(digest)
    }

    fn run_backend(&self, request: &Value) -> Result<Value> {
        let input = serde_json::to_vec(request)?;
        let mut child = Command::new(&self.python)
            .arg(&self.backend)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let write = child.stdin.take().unwrap().write_all(&input);
        let output = child.wait_with_output()?;
        write?;
        if !output.status.success() {
            return Err(ServerError::new(
                "ToolError",
                String::from_utf8_lossy(&output.stderr).trim(),
            ));
        }
        serde_json::from_slice(&output.stdout)
            .map_err(|error| ServerError::new("ToolError", error.to_string()))
    }

    fn backend(
        &self,
        action: &str,
        program: &Program,
        package: &Package,
        roots: Option<&BTreeSet<&str>>,
    ) -> Result<(Value, BTreeMap<String, Value>)> {
        let version_hash = program.tables["versions"]
            .values()
            .find(|row| row["version"].as_str() == program.selection.version.as_deref())
            .and_then(|row| row["version_hash"].as_str());
        let mut edges = BTreeMap::<&str, Vec<&str>>::new();
        for row in package.tables["verification_obligations"].values() {
            if row["kind"] == "call_compatibility" {
                if let (Some(caller), Some(callee)) = (
                    row["caller_impl_hash"].as_str(),
                    row["callee_impl_hash"].as_str(),
                ) {
                    edges.entry(caller).or_default().push(callee);
                }
            }
        }
        let mut pending: Vec<_> = if let Some(roots) = roots {
            roots.iter().copied().collect()
        } else {
            program.tables["functions"]
                .keys()
                .map(String::as_str)
                .chain(
                    program.tables["bindings"]
                        .values()
                        .filter_map(|row| row["impl_hash"].as_str()),
                )
                .collect()
        };
        let mut checked = BTreeSet::new();
        while let Some(hash) = pending.pop() {
            if checked.insert(hash) {
                pending.extend(edges.get(hash).into_iter().flatten().copied());
            }
        }
        let reachable = checked.clone();
        let obligations = verification_report::behavioral_checks(package, &checked);
        let mut floating_jobs = Vec::new();
        let mut unsupported = Vec::new();
        let mut no_behavioral_obligations = Vec::new();
        let mut state_program = Value::Null;
        // Borrowed by the proof scope until the request is built; the
        // verify branch always assigns it.
        #[allow(unused_assignments)]
        let mut state = state_obligations::Derived::default();
        let mut boundaries = primitive_contracts::Boundaries::default();
        let mut syscalls = syscall_contracts::Boundaries::default();
        let mut syscall_checks = Vec::new();
        let mut cache = CachePlan::default();
        if action == "validate" {
            for (&hash, checks) in &obligations {
                if let Some(signature) =
                    float_verification::signature(package, &package.tables["functions"][hash])
                {
                    for check in checks
                        .iter()
                        .filter(|check| float_verification::handles(check))
                    {
                        floating_jobs.push(float_verification::job(
                            package,
                            hash,
                            signature.clone(),
                            check,
                            None,
                        )?);
                    }
                }
                // C09: the protocol refinement duties surface at validation
                // too, so an unsupported refinement profile is named before
                // publication.
                if protocols::is_provider(package, hash) {
                    for check in checks.iter().filter(|check| {
                        check["kind"] == "public_refinement"
                            && check["contract_hash"].as_str()
                                != package.tables["functions"][hash]["provided_contract_hash"].as_str()
                    }) {
                        if let Err(error) = protocols::refinement_job(
                            package,
                            hash,
                            check["contract_hash"].as_str().unwrap_or_default(),
                        ) {
                            return Err(ServerError::new(
                                "UnsupportedProfile",
                                format!(
                                    "protocol slot refinement for {hash}: {}",
                                    error.message
                                ),
                            ));
                        }
                    }
                }
            }
        }
        if action == "verify" {
            let catalogs = self.native_catalogs(program)?;
            // C05: derive the state program (footprints, due rules, and the
            // verifier's lowering) for this revision. Unsupported required
            // state proofs join the unsupported list and block publication.
            let context = self.structure_context(program, package)?;
            state = state_obligations::derive(
                &program.tables,
                package,
                &context,
                &catalogs,
            )?;
            boundaries =
                primitive_contracts::resolve(package, &checked, &edges, native::LINUX_X86_64)?;
            unsupported.append(&mut boundaries.missing);
            // C07: the managed-region runtime primitives carry documented
            // ASSUMED contracts in the report (ADR-040 style); they add no
            // proof dependencies, because the state route verifies the
            // managed update without the mutex.
            boundaries.rows.extend(regions::boundaries(package, &checked)?);
            let dependencies = self.dependency_packages(program)?;
            let wrappers = std::iter::once(program)
                .chain(dependencies.values().copied())
                .flat_map(|owner| {
                    owner.tables["functions"].iter().filter_map(|(id, function)| {
                        native::is_syscall_wrapper(&owner.name, function).then_some(id.as_str())
                    })
                })
                .collect();
            syscalls = syscall_contracts::resolve(package, &checked, &wrappers, &boundaries)?;
            unsupported.append(&mut syscalls.missing);

            // The run-cache partition. Workspace verification reads and
            // writes the cache; the build path (roots) verifies
            // transiently and never touches it. The toolchain digest is
            // probed whenever the revision carries obligations: cache
            // validity and fresh run rows are both pinned to it.
            cache.enabled = roots.is_none();
            cache.index = verification_runs::ObligationIndex::build(&program.tables);
            if cache.enabled && !cache.index.rows.is_empty() {
                let toolchain = self.toolchain_digest()?;
                cache.partition = verification_runs::partition(
                    &cache.index,
                    &program.tables["verification_runs"],
                    &toolchain,
                );
                cache.toolchain = Some(toolchain);
            }
            let index = &cache.index;
            let partition = &cache.partition;
            let due_kind = |obligation_hash: &str| -> String {
                index
                    .rows
                    .get(obligation_hash)
                    .and_then(|row| row["kind"].as_str())
                    .unwrap_or_default()
                    .to_owned()
            };
            let state_row =
                |obligation_hash: &str| due_kind(obligation_hash) == state_obligations::OBLIGATION_KIND;
            // A scalar-kind row of a state-scope callable is discharged by
            // the state contour (provided conformance rides the state
            // body), so it gates the state batch, never the scalar batch.
            cache.scalar_due = partition.due.iter().any(|obligation_hash| {
                let row = &index.rows[obligation_hash.as_str()];
                let caller_in_state_scope = state
                    .scope
                    .contains(row["caller_impl_hash"].as_str().unwrap_or_default());
                verification_runs::SCALAR_ROW_KINDS
                    .contains(&row["kind"].as_str().unwrap_or_default())
                    && !caller_in_state_scope
            });
            let mut state_due_functions = BTreeSet::new();
            let mut state_due_probes = BTreeSet::new();
            for obligation_hash in &partition.due {
                if !state_row(obligation_hash) {
                    continue;
                }
                let row = &index.rows[obligation_hash.as_str()];
                if let Some(caller) = row["caller_impl_hash"].as_str() {
                    state_due_functions.insert(caller.to_owned());
                }
                if let Some(contract) = row["public_contract_hash"].as_str() {
                    state_due_probes.insert(contract.to_owned());
                }
            }
            // C10/C09: dispatch callers and slot providers are always due.
            // Dispatch bodies carry the dispatch-site precondition asserts
            // of the slot contracts, and provider bodies prove their
            // provided contracts over the concrete receiver revision; the
            // state contour proves them on every verify, so cached runs
            // never stand in for these proofs.
            for caller in &state.always_due {
                state_due_functions.insert(caller.clone());
            }
            // A contract that would carry a compatibility probe but has no
            // obligation rows at all (no callable writes its revision)
            // always re-runs its probe: fail-closed.
            for contract in state.program["contracts"].as_array().into_iter().flatten() {
                let probe_due = contract["compatibility"].as_str() != Some("disabled")
                    && contract["rules"]
                        .as_array()
                        .is_some_and(|rules| rules.iter().any(|rule| rule["kind"] == "invariant"));
                if !probe_due {
                    continue;
                }
                let Some(hash) = contract["contract_hash"].as_str() else {
                    continue;
                };
                if !index.state_by_contract.contains_key(hash) {
                    state_due_probes.insert(hash.to_owned());
                }
            }
            cache.aliases = state
                .scope
                .iter()
                .enumerate()
                .map(|(position, impl_hash)| (impl_hash.clone(), format!("state_{position}")))
                .collect();
            cache.modes = state
                .program["contracts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|contract| {
                    Some((
                        contract["contract_hash"].as_str()?.to_owned(),
                        contract["compatibility"].as_str()?.to_owned(),
                    ))
                })
                .collect();
            let mut rules_by_contract = BTreeMap::<&str, Vec<&Value>>::new();
            for rule in package.tables["contract_rules"].values() {
                if let Some(id) = rule["contract_hash"].as_str() {
                    rules_by_contract.entry(id).or_default().push(rule);
                }
            }
            let check_row = |check: &Value, hash: &str| -> Option<String> {
                let kind = check["kind"].as_str()?;
                let contract = check["contract_hash"].as_str().unwrap_or_default();
                match kind {
                    "body_conformance" => index.body.get(hash).cloned(),
                    "public_refinement" => index
                        .refinement
                        .get(&(hash.to_owned(), contract.to_owned()))
                        .cloned(),
                    "callee_precondition" => index
                        .edge
                        .get(&(
                            hash.to_owned(),
                            check["callee_impl_hash"].as_str().unwrap_or_default().to_owned(),
                            contract.to_owned(),
                        ))
                        .cloned(),
                    "call_refinement" => index
                        .refinement
                        .get(&(hash.to_owned(), contract.to_owned()))
                        .cloned(),
                    _ => None,
                }
            };
            let mut proof_scope = BTreeSet::new();
            let mut pending = Vec::new();
            for (&hash, checks) in &obligations {
                let row = &package.tables["functions"][hash];
                let dependencies = boundaries.dependencies.get(hash);
                if dependencies.is_none() && scalar_source::supported_signature(package, row) {
                    // The scalar Boogie batch is contour-granular: it runs
                    // only when some scalar obligation is due.
                    if !cache.enabled || cache.scalar_due {
                        pending.push(hash);
                    }
                    continue;
                }
                let float_signature = dependencies
                    .is_none_or(|primitives| {
                        primitives.iter().all(|id| boundaries.floating_models.contains_key(id))
                    })
                    .then(|| float_verification::signature(package, row))
                    .flatten();
                for mut check in checks.iter().cloned() {
                    // The state verifier proves the provided contract
                    // conformance of a state-scope callable, and the public
                    // refinement of a binding whose public contract equals
                    // the provided one; any other check stays unsupported.
                    let kind = check["kind"].as_str().unwrap_or_default();
                    if state.scope.contains(hash) {
                        if kind == "body_conformance" {
                            continue;
                        }
                        if kind == "public_refinement" {
                            let provided = row["provided_contract_hash"]
                                .as_str()
                                .unwrap_or_default();
                            if check["contract_hash"].as_str() == Some(provided) {
                                continue;
                            }
                        }
                    }
                    // C09/C10: a protocol provider's slot-contract
                    // refinement rides the floating route over the provider
                    // signature's scalar projection; the substituted
                    // receiver revision is the implementation's own, whose
                    // state duties the C05 route proves separately. The
                    // obligation's cached run answers the check without a
                    // solver round trip; a rebound provider changes the
                    // implementation identity, so its keys are due and its
                    // evidence re-runs fresh.
                    if kind == "public_refinement" && protocols::is_provider(package, hash) {
                        let contract = check["contract_hash"].as_str().unwrap_or_default();
                        let obligation = index
                            .refinement
                            .get(&(hash.to_owned(), contract.to_owned()))
                            .cloned();
                        if let Some(run) = obligation
                            .as_deref()
                            .and_then(|obligation| partition.cached.get(obligation))
                        {
                            // The cached entry mirrors the fresh job shape:
                            // the implementation hash names the provider the
                            // evidence belongs to.
                            let mut entry = check.clone();
                            entry["implementation_hash"] = json!(hash);
                            cache
                                .cached_floating
                                .push(verification_runs::cached_floating_entry(&entry, run));
                            continue;
                        }
                        match protocols::refinement_job(package, hash, contract) {
                            Ok(job) => {
                                floating_jobs.push(job);
                                continue;
                            }
                            Err(error) => {
                                check["implementation_hash"] = json!(hash);
                                check["reason"] = json!(error.message);
                                unsupported.push(check);
                                continue;
                            }
                        }
                    }
                    // C10: a dynamic slot call's caller-side precondition is
                    // proved at the dispatch site by the state verifier (the
                    // slot contract's requires clause is asserted with the
                    // call's argument values). The scalar contour never
                    // walks the record body, so a state-scope caller's
                    // dispatch preconditions are answered there and are not
                    // unsupported here.
                    if check["dispatch"] == json!(true)
                        && kind == "callee_precondition"
                        && state.scope.contains(hash)
                    {
                        continue;
                    }
                    let rules = check["contract_hash"].as_str()
                        .and_then(|id| rules_by_contract.get(id))
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    if let Some(evidence) = syscalls.check(hash, rules, &check)? {
                        syscall_checks.push(evidence);
                    } else if let Some(signature) = float_signature
                        .as_ref()
                        .filter(|_| float_verification::handles(&check))
                    {
                        // Floating jobs are independent, so caching is per
                        // check: a check whose obligation is cached is
                        // answered from the cache.
                        let obligation = check_row(&check, hash);
                        let cached_run = obligation
                            .as_deref()
                            .and_then(|obligation| partition.cached.get(obligation));
                        if let Some(run) = cached_run {
                            cache
                                .cached_floating
                                .push(verification_runs::cached_floating_entry(&check, run));
                        } else {
                            floating_jobs.push(float_verification::job(
                                package,
                                hash,
                                signature.clone(),
                                &check,
                                Some((&program.name, &catalogs, &boundaries.floating_models)),
                            )?);
                        }
                    } else {
                        check["implementation_hash"] = json!(hash);
                        if let Some(primitives) = dependencies {
                            check["primitive_implementation_hashes"] = json!(primitives);
                            check["reason"] = json!(
                                "the verifier has no applicable model for the reachable native primitives"
                            );
                        } else {
                            check["reason"] = json!(
                                "the verifier has no model for this callable signature and body"
                            );
                        }
                        unsupported.push(check);
                    }
                }
            }
            for &hash in &checked {
                let body = scalar_source::body(package, &package.tables["functions"][hash])?;
                if scalar_source::requires_narrowing_proof(&body) {
                    if let Some(primitives) = boundaries.dependencies.get(hash) {
                        unsupported.push(json!({
                            "kind": "narrowing_range",
                            "implementation_hash": hash,
                            "contract_hash": package.tables["functions"][hash]["provided_contract_hash"],
                            "primitive_implementation_hashes": primitives,
                            "reason": "the integer verifier cannot use native primitive contracts",
                        }));
                    } else if !cache.enabled || cache.scalar_due {
                        pending.push(hash);
                    }
                }
            }
            // A proof can also depend on a callee whose own contract has no rules.
            while let Some(hash) = pending.pop() {
                if proof_scope.insert(hash) {
                    pending.extend(edges.get(hash).into_iter().flatten().copied());
                }
            }
            // State proofs join the scope: their procedures must reach the
            // verifier, and a callable with state duties is never "without
            // behavioral obligations".
            unsupported.extend(state.unsupported.iter().cloned());
            proof_scope.extend(state.scope.iter().map(String::as_str));
            no_behavioral_obligations.extend(checked.iter().copied().filter(|hash| {
                !obligations.contains_key(hash)
                    && !proof_scope.contains(hash)
                    && !boundaries.dependencies.contains_key(hash)
            }));
            checked = proof_scope;
            let state_active = !state.is_empty();
            let state_due =
                !state_due_functions.is_empty() || !state_due_probes.is_empty();
            cache.state_due_functions = state_due_functions;
            cache.state_due_probes = state_due_probes;
            if cache.enabled
                && !partition.cached.is_empty()
                && !cache.scalar_due
                && !state_due
                && unsupported.is_empty()
                && floating_jobs.is_empty()
            {
                // Everything the revision owes is served from the cache:
                // no verifier run at all. Unsupported state proofs would
                // have joined `unsupported` and force a fresh run; probe
                // contracts without obligation rows stay due above.
                let (cached_functions, cached_probes) = verification_runs::cached_state_entries(
                    partition,
                    index,
                    &cache.aliases,
                    &cache.modes,
                );
                let mut reply = json!({
                    "ok": true,
                    "report": {
                        "status": "VERIFIED",
                        "checks": verification_runs::cached_scalar_checks(
                            &cache.partition,
                            &cache.index,
                        ),
                        "state_checks": {
                            "status": "VERIFIED",
                            "checks": [],
                            "functions": cached_functions,
                            "compatibility": cached_probes,
                        },
                        "no_behavioral_obligations": no_behavioral_obligations,
                        "primitive_boundaries": boundaries.rows,
                    },
                });
                syscalls.attach(&mut reply, syscall_checks);
                return Ok((reply, BTreeMap::new()));
            }
            if checked.is_empty() && floating_jobs.is_empty() && !state_active {
                let mut reply = if unsupported.is_empty() {
                    let status = if boundaries.rows.is_empty() {
                        "NO_OBLIGATIONS"
                    } else {
                        "ASSUMPTIONS_RECORDED"
                    };
                    json!({
                        "ok": true,
                        "report": {"status": status, "checks": [],
                                   "no_behavioral_obligations": no_behavioral_obligations,
                                   "primitive_boundaries": boundaries.rows},
                    })
                } else {
                    json!({
                        "ok": false, "message": "required obligations are unsupported",
                        "report": {"status": "UNSUPPORTED", "checks": [], "unsupported": unsupported,
                                   "no_behavioral_obligations": no_behavioral_obligations,
                                   "primitive_boundaries": boundaries.rows},
                    })
                };
                syscalls.attach(&mut reply, syscall_checks);
                return Ok((reply, BTreeMap::new()));
            }
            // The state batch runs only when some state duty is due; its
            // due sets travel with the request so the verifier emits
            // cached callables as spec-only procedures.
            if state_due {
                state_program = state.program.clone();
            }
        }
        let mut tables = package.tables.clone();
        tables
            .get_mut("functions")
            .unwrap()
            .retain(|id, _| checked.contains(id.as_str()));
        for hash in checked {
            let row = &package.tables["functions"][hash];
            if !scalar_source::supported_signature(package, row) {
                tables.get_mut("functions").unwrap().remove(hash);
                continue;
            }
            let view = tables.get_mut("functions").unwrap().get_mut(hash).unwrap();
            view["canonical_body"] = scalar_source::body(package, row)?.into_owned();
            view["typed_signature"] = package
                .function_signature(row)
                .and_then(llmlang_spg::FunctionSignature::into_scalar)
                .map_err(validation)?
                .typed;
        }
        let function_ids: BTreeSet<_> = tables["functions"].keys().cloned().collect();
        tables.get_mut("bindings").unwrap().retain(|_, row| {
            row["impl_hash"]
                .as_str()
                .is_some_and(|id| function_ids.contains(id))
        });
        tables
            .get_mut("verification_obligations")
            .unwrap()
            .retain(|_, row| {
                row["caller_impl_hash"]
                    .as_str()
                    .is_some_and(|id| reachable.contains(id))
            });
        let contracts = tables.get_mut("contracts").unwrap();
        contracts.retain(|_, row| row["contract_kind"] == "function");
        let supported: BTreeSet<_> = contracts.keys().cloned().collect();
        tables.get_mut("contract_rules").unwrap().retain(|_, row| {
            row["kind"] != process_contract::KIND
                && row["contract_hash"]
                    .as_str()
                    .is_some_and(|id| supported.contains(id))
        });
        let entry = program
            .selection
            .entry_point
            .as_deref()
            .filter(|hash| tables["functions"].contains_key(*hash));
        // The scalar Boogie batch is exactly the functions sent with
        // bodies; its dispositions drive the run recording below.
        let scalar_ran = !tables["functions"].is_empty();
        let batched: BTreeSet<String> = tables["functions"].keys().cloned().collect();
        let state_due = if state_program.is_null() {
            Value::Null
        } else {
            json!({
                "functions": cache.state_due_functions,
                "contracts": cache.state_due_probes,
            })
        };
        let request = json!({
            "action": action,
            "package": {"manifest": package.manifest, "tables": tables},
            "entry_impl_hash": entry,
            "version_hash": version_hash,
            "floating_jobs": floating_jobs,
            "state_program": state_program,
            "state_due": state_due,
        });
        let mut reply = self.run_backend(&request)?;
        if reply["ok"] != true && !(action == "verify" && reply["report"].is_object()) {
            let code = match reply["code"].as_str() {
                Some("UnsupportedProfile") => "UnsupportedProfile",
                Some("ToolError") => "ToolError",
                _ if action == "verify" => "VerificationFailed",
                _ => "ValidationFailed",
            };
            return Err(ServerError::new(
                code,
                reply["message"]
                    .as_str()
                    .unwrap_or("scalar backend rejected the request"),
            ));
        }
        if action == "verify" {
            reply["report"]["no_behavioral_obligations"] = json!(no_behavioral_obligations);
            if !unsupported.is_empty() {
                reply["report"]["unsupported"] = json!(unsupported);
                if reply["ok"] == true {
                    reply["ok"] = json!(false);
                    reply["report"]["status"] = json!("UNSUPPORTED");
                    reply["message"] = json!("required obligations are unsupported");
                }
            } else if reply["ok"] == true && !boundaries.rows.is_empty() {
                reply["report"]["status"] = json!("PARTIALLY_VERIFIED");
            }
            reply["report"]["primitive_boundaries"] = json!(boundaries.rows);
            syscalls.attach(&mut reply, syscall_checks);
        }
        if action == "verify" && cache.enabled {
            // Mark the fresh evidence, then fold in what the cache served.
            if let Some(entries) = reply["report"]["checks"].as_array_mut() {
                for entry in entries.iter_mut() {
                    entry["evidence"] = json!("fresh");
                }
                entries.extend(verification_runs::cached_scalar_checks(
                    &cache.partition,
                    &cache.index,
                ));
            }
            let (cached_functions, cached_probes) = verification_runs::cached_state_entries(
                &cache.partition,
                &cache.index,
                &cache.aliases,
                &cache.modes,
            );
            match reply["report"]["state_checks"].as_object_mut() {
                Some(state_checks) => {
                    for key in ["functions", "compatibility"] {
                        if let Some(entries) =
                            state_checks.get_mut(key).and_then(Value::as_array_mut)
                        {
                            for entry in entries.iter_mut() {
                                entry["evidence"] = json!("fresh");
                            }
                        }
                    }
                    state_checks
                        .entry("functions")
                        .or_insert_with(|| json!([]))
                        .as_array_mut()
                        .expect("functions array")
                        .extend(cached_functions);
                    state_checks
                        .entry("compatibility")
                        .or_insert_with(|| json!([]))
                        .as_array_mut()
                        .expect("compatibility array")
                        .extend(cached_probes);
                }
                None => {
                    reply["report"]["state_checks"] = json!({
                        "status": "VERIFIED",
                        "checks": [],
                        "functions": cached_functions,
                        "compatibility": cached_probes,
                    });
                }
            }
            if let Some(entries) = reply["report"]["floating_checks"].as_array_mut() {
                for entry in entries.iter_mut() {
                    entry["evidence"] = json!("fresh");
                }
                entries.extend(cache.cached_floating.iter().cloned());
            } else if !cache.cached_floating.is_empty() {
                reply["report"]["floating_checks"] =
                    json!(cache.cached_floating);
            }
            // Record the runs for the evidence this verification
            // established. Fresh entries never carry a cache marker, so
            // reuse cannot rewrite a run.
            let clock = self.state.verification_run_clock + 1;
            let excluded: BTreeSet<String> = boundaries
                .dependencies
                .keys()
                .map(|hash| (*hash).to_owned())
                .collect();
            let runs = verification_runs::fresh_runs(
                &reply["report"],
                &cache.partition,
                &cache.index,
                scalar_ran,
                &batched,
                &excluded,
                cache.toolchain.as_deref().unwrap_or(""),
                clock,
            )?;
            return Ok((reply, runs));
        }
        Ok((reply, BTreeMap::new()))
    }

    /// Verify one workspace revision and return the merged report together
    /// with the verification runs the verification recorded. The caller
    /// persists the runs into the workspace's program (verify) or the
    /// staged package snapshot (commit), so the evidence cache travels
    /// with the package.
    fn verify_revision(
        &self,
        args: &RevisionInput,
    ) -> Result<(Value, BTreeMap<String, Value>)> {
        let program = &self.checked_workspace(args)?.program;
        let package = self.validate(program)?;
        let (mut report, runs) = self.backend("verify", program, &package, None)?;
        let cases = process_contract::cases(program, &package)?;
        if !cases.is_empty() {
            let selected = &cases[0]["implementation_hash"];
            if let Some(ids) = report["report"]["no_behavioral_obligations"].as_array_mut() {
                ids.retain(|id| id != selected);
            }
            report["report"]["formal_status"] = report["report"]["status"].clone();
            report["report"]["process_target"] = json!("linux-x86_64");
            if args.run_process_cases && report["ok"] == true {
                let results = process_contract::execute(self, program, &package, &cases)?;
                let passed = results.as_array().is_some_and(|rows| {
                    rows.len() == cases.len() && rows.iter().all(|row| row["status"] == "PASSED")
                });
                report["report"]["process_cases"] = results;
                report["report"]["process_status"] =
                    json!(if passed { "PASSED" } else { "FAILED" });
                if !passed {
                    report["ok"] = json!(false);
                    report["report"]["status"] = json!("REJECTED");
                    report["message"] = json!("a process contract case failed");
                } else if report["ok"] == true {
                    report["report"]["status"] = match report["report"]["status"].as_str() {
                        Some("VERIFIED") => json!("VERIFIED_AND_TESTED"),
                        Some("ASSUMPTIONS_RECORDED") => json!("TESTED_WITH_ASSUMPTIONS"),
                        Some("PARTIALLY_VERIFIED") => json!("PARTIALLY_VERIFIED_AND_TESTED"),
                        _ => json!("TESTED"),
                    };
                }
            } else {
                report["report"]["process_cases"] = json!(cases);
                report["report"]["process_status"] = json!("NOT_RUN");
                if report["ok"] == true {
                    report["report"]["status"] = json!("PROCESS_CASES_PENDING");
                    report["ok"] = json!(false);
                    report["message"] =
                        json!("process cases require explicit permission to execute the candidate");
                }
            }
        }
        let failures = verification_report::failures(&package, &report["report"])?;
        Ok((json!({
            "workspace_id": args.workspace_id,
            "revision": args.expected_revision,
            "report": report,
            "failures": failures,
        }), runs))
    }

    fn commit(&mut self, args: RevisionInput) -> Result<Value> {
        let mut workspace = self.checked_workspace(&args)?.clone();
        {
            let program = &workspace.program;
            let version = program
                .selection
                .version
                .as_deref()
                .ok_or_else(|| invalid("select a package version first"))?;
            safe_name(version)?;
            if program.tables["bindings"].is_empty() && program.selection.entry_point.is_none() {
                return Err(validation("package must select an export or entry point"));
            }
            // A provisional identity for the version-conflict check; the
            // final snapshot identity is computed after the verification
            // runs are folded into the program below.
            self.check_version(program, &snapshot_id(program)?)?;
        }
        let (verification, runs) = self.verify_revision(&args)?;
        let report = &verification["report"];
        if report["ok"] != true
            || !matches!(
                report["report"]["status"].as_str(),
                Some(
                    "VERIFIED"
                        | "NO_OBLIGATIONS"
                        | "TESTED"
                        | "VERIFIED_AND_TESTED"
                        | "ASSUMPTIONS_RECORDED"
                        | "PARTIALLY_VERIFIED"
                        | "TESTED_WITH_ASSUMPTIONS"
                        | "PARTIALLY_VERIFIED_AND_TESTED"
                )
            )
        {
            return Err(ServerError::new(
                "VerificationFailed",
                report["message"]
                    .as_str()
                    .unwrap_or("required verification failed"),
            )
            .with_verification(verification));
        }
        self.checked_workspace(&args)?;
        let recorded = !runs.is_empty();
        if recorded {
            let runs_table = workspace
                .program
                .tables
                .get_mut("verification_runs")
                .unwrap();
            for (_, row) in runs {
                verification_runs::record(runs_table, row);
            }
        }
        let program = &workspace.program;
        let id = snapshot_id(program)?;
        self.check_version(program, &id)?;
        let path = self.package_path(program)?;
        if path.exists() {
            return Err(conflict("package destination already exists"));
        }

        let staged = self.root.join("pending-package");
        llmlang_spg::save(
            &staged,
            &program.package(),
            SaveOptions {
                write_text_dump: true,
            },
        )
        .map_err(validation)?;
        let metadata = PackageMetadata {
            name: program.name.clone(),
            selection: program.selection.clone(),
            snapshot_id: id.clone(),
        };
        if let Err(error) = write_atomic(&staged.join("package.json"), &metadata) {
            fs::remove_dir_all(&staged)?;
            return Err(error);
        }
        let mut next = self.state.clone();
        if recorded {
            next.verification_run_clock = self.state.verification_run_clock + 1;
        }
        let revised = next.workspaces.get_mut(&args.workspace_id).unwrap();
        revised.committed = Some(id.clone());
        revised.reports.insert(args.expected_revision, verification);
        next.snapshots.insert(id.clone(), program.clone());
        let pending = PendingCommit {
            state: next.clone(),
            snapshot_id: id.clone(),
        };
        if let Err(error) = write_atomic(&self.root.join("pending.json"), &pending) {
            fs::remove_dir_all(staged)?;
            return Err(error);
        }
        if let Err(error) = publish_new(&staged, &path) {
            self.clear_pending()?;
            return Err(error);
        }
        if let Err(error) = write_atomic(&self.root.join("state.json"), &pending.state) {
            // The journal remains available if restoring the previous generation fails.
            fs::rename(&path, &staged)?;
            self.clear_pending()?;
            return Err(error);
        }
        self.state = next;
        // A stale journal is safe to replay after state and package publication.
        let _ = fs::remove_file(self.root.join("pending.json"));
        Ok(json!({"snapshot_id": id, "package_path": path, "revision": args.expected_revision}))
    }

    fn package_path(&self, program: &Program) -> Result<PathBuf> {
        let version = program
            .selection
            .version
            .as_deref()
            .ok_or_else(|| invalid("package version is required"))?;
        safe_name(&program.name)?;
        safe_name(version)?;
        Ok(self.root.join("packages").join(&program.name).join(version))
    }

    fn check_version(&self, program: &Program, id: &str) -> Result<()> {
        if self.state.snapshots.iter().any(|(old_id, old)| {
            old_id != id
                && old.name == program.name
                && old.selection.version == program.selection.version
        }) {
            return Err(conflict(
                "package version already identifies another snapshot",
            ));
        }
        Ok(())
    }

    fn import(&mut self, path: &Path) -> Result<Value> {
        let metadata: PackageMetadata = read_json(&path.join("package.json"))?;
        let package =
            llmlang_spg::load(path, VERSIONS, LoadOptions::default()).map_err(validation)?;
        let program = Program {
            name: metadata.name,
            selection: metadata.selection,
            manifest: package.manifest,
            tables: package.tables,
        };
        self.package_path(&program)?;
        let id = snapshot_id(&program)?;
        if metadata.snapshot_id != id {
            return Err(validation("package snapshot identity mismatch"));
        }
        // The protocol and implementation identities recompute from the
        // canonical rows, exactly like the structure identities: a forged
        // protocol reference cannot enter through a dump.
        if llmlang_spg::supports_structures(&program.manifest.language_version) {
            for (key, row) in &program.tables["protocols"] {
                let slots: Vec<llmlang_spg::ProtocolSlot> =
                    serde_json::from_value(row["slots"].clone())
                        .map_err(|error| invalid(format!("invalid protocol slots: {error}")))?;
                let name = row["name"].as_str().ok_or_else(|| invalid("protocol row lacks a name"))?;
                let identity = llmlang_spg::protocol_identity(&program.manifest, name, &slots)
                    .map_err(validation)?;
                if &identity != key {
                    return Err(validation("protocol snapshot identity mismatch"));
                }
            }
            for (key, row) in &program.tables["protocol_implementations"] {
                #[derive(Deserialize)]
                struct ProviderPin {
                    slot: String,
                    impl_hash: String,
                }
                let pins: Vec<ProviderPin> = serde_json::from_value(row["providers"].clone())
                    .map_err(|error| invalid(format!("invalid protocol providers: {error}")))?;
                let providers = pins
                    .into_iter()
                    .map(|pin| (pin.slot, pin.impl_hash))
                    .collect::<Vec<_>>();
                let identity = llmlang_spg::protocol_implementation_identity(
                    &program.manifest,
                    row["protocol_hash"].as_str().ok_or_else(|| invalid("protocol implementation row lacks a protocol pin"))?,
                    row["struct_impl_hash"].as_str().ok_or_else(|| invalid("protocol implementation row lacks a receiver pin"))?,
                    &providers,
                )
                .map_err(validation)?;
                if &identity != key {
                    return Err(validation(
                        "protocol implementation snapshot identity mismatch",
                    ));
                }
            }
        }
        self.check_version(&program, &id)?;
        self.validate(&program)?;
        let mut next = self.state.clone();
        let versions: BTreeSet<_> = next
            .snapshots
            .values()
            .filter(|old| old.name == program.name)
            .filter_map(|old| old.selection.version.clone())
            .chain(program.selection.version.clone())
            .collect();
        next.snapshots.insert(id.clone(), program);
        self.store(next)?;
        Ok(json!({"snapshot_id": id, "versions": versions,
            "verification_status": "unchecked"}))
    }

    fn build(&self, args: Build) -> Result<Value> {
        let program = self
            .state
            .snapshots
            .get(&args.snapshot_id)
            .filter(|program| program.selection.version.is_some())
            .ok_or_else(|| missing("unknown committed snapshot"))?;
        let target = match args.target.as_str() {
            "linux-x86_64" => native::LINUX_X86_64,
            _ => {
                return Err(ServerError::new(
                    "UnsupportedProfile",
                    "expected linux-x86_64",
                ))
            }
        };
        let area = tempfile::tempdir_in(self.root.join("artifacts"))?;
        let staged = area.path().join("program");
        let mut package = self.validate(program)?;
        let output = self.native_output(program, &mut package, target)?;
        native::compile(&output, &staged)?;
        let (executable, exports) = (output.executable, output.exports);
        if !staged.is_file() {
            return Err(ServerError::new(
                "ToolError",
                "backend did not create the artifact",
            ));
        }
        let name = if executable {
            format!("{}-{}", args.snapshot_id, args.target)
        } else {
            format!("libllmlang_{}.rlib", args.snapshot_id)
        };
        let artifact = self.root.join("artifacts").join(&name);
        let mut response = json!({"snapshot_id": args.snapshot_id, "target": args.target,
            "artifact": artifact, "exports": exports, "verification_status": "unchecked",
            "structures": output.structure_layouts});
        // C10: the reachable dynamic-dispatch metadata of the artifact —
        // every protocol implementation whose slot providers the build
        // retained, and the dispatch calls that selected them. Hash-only
        // identities; native addresses never appear. An implementation no
        // handle selects is absent from both maps and from the artifact.
        response["protocol_implementations"] = json!(output.protocol_implementations);
        response["dispatch_calls"] = json!(output.dispatch);
        if executable {
            let debug = native::split_debug(&staged, &name)?;
            let destination = artifact.with_file_name(debug.file_name().unwrap());
            // Publish the content-addressed companion first so a previous build keeps its debug link.
            fs::rename(debug, &destination)?;
            response["debug_artifact"] = json!(destination);
        }
        fs::rename(staged, &artifact)?;
        Ok(response)
    }

    fn store(&mut self, state: State) -> Result<()> {
        write_atomic(&self.root.join("state.json"), &state)?;
        self.state = state;
        Ok(())
    }

    fn recover(&mut self) -> Result<()> {
        if let Some(pending) = read_optional::<PendingCommit>(&self.root.join("pending.json"))? {
            check_state_layout(&pending.state)?;
            check_current_state(&pending.state)?;
            let program = pending
                .state
                .snapshots
                .get(&pending.snapshot_id)
                .ok_or_else(|| validation("journal snapshot missing"))?;
            let path = self.package_path(program)?;
            if path.exists() && !self.root.join("pending-package").exists() {
                let metadata: PackageMetadata = read_json(&path.join("package.json"))?;
                if metadata.snapshot_id != pending.snapshot_id {
                    return Err(conflict(
                        "pending package publication conflicts with destination",
                    ));
                }
                let package = llmlang_spg::load(&path, VERSIONS, LoadOptions::default())
                    .map_err(validation)?;
                if package != program.package() {
                    return Err(validation("pending package differs from journal"));
                }
                self.store(pending.state)?;
            }
        }
        self.clear_pending()
    }

    fn clear_pending(&self) -> Result<()> {
        let staged = self.root.join("pending-package");
        if staged.exists() {
            fs::remove_dir_all(staged)?;
        }
        let journal = self.root.join("pending.json");
        if journal.exists() {
            fs::remove_file(journal)?;
        }
        Ok(())
    }

    pub fn read_resource(&self, uri: &str) -> Result<Value> {
        let path = uri
            .strip_prefix("llmlang://")
            .ok_or_else(|| invalid("unsupported resource URI"))?;
        let parts = path
            .split('/')
            .map(decode_segment)
            .collect::<Result<Vec<_>>>()?;
        let segments: Vec<_> = parts.iter().map(String::as_str).collect();
        match segments.as_slice() {
            ["workspace", id] => Ok(view(id, self.workspace(id)?)),
            ["workspace", id, "verification", revision] => {
                let revision = revision.parse().map_err(|_| invalid("invalid revision"))?;
                self.workspace(id)?
                    .reports
                    .get(&revision)
                    .cloned()
                    .ok_or_else(|| missing("verification report is unavailable"))
            }
            ["workspace", id, "object", table, key] => {
                let program = &self.workspace(id)?.program;
                self.object_resource(program, "workspace", id, table, key)
            }
            ["snapshot", id, "object", table, key] => {
                let program = self
                    .state
                    .snapshots
                    .get(*id)
                    .ok_or_else(|| missing("unknown snapshot"))?;
                self.object_resource(program, "snapshot", id, table, key)
            }
            _ => Err(invalid("unsupported resource URI")),
        }
    }

    fn object_resource(
        &self,
        program: &Program,
        scope: &str,
        id: &str,
        table: &str,
        key: &str,
    ) -> Result<Value> {
        let mut package = self.combined_package(program)?;
        let dependencies = std::mem::take(&mut package.manifest.dependencies);
        let graph = Graph::from_package(&package).map_err(validation)?;
        package.manifest.dependencies = dependencies;
        let node = graph
            .objects()
            .find(|node| node.object().table == table && node.object().storage_key == key)
            .ok_or_else(|| missing("unknown object"))?;
        let link_to = |relation: &str, table: &str, key: &str| {
            json!({
                "relation": relation,
                "uri": format!("llmlang://{scope}/{id}/object/{table}/{}", encode_segment(key)),
            })
        };
        let link = |(relation, node): (_, llmlang_spg::Node<'_>)| {
            let object = node.object();
            link_to(&format!("{relation:?}"), object.table, &object.storage_key)
        };
        let mut outgoing = node.outgoing().map(link).collect::<Vec<_>>();
        let mut incoming = node.incoming().map(link).collect::<Vec<_>>();
        if matches!(table, "functions" | "contracts") {
            for row in package.tables["verification_obligations"]
                .values()
                .filter(|row| row["kind"] == "call_compatibility")
            {
                let caller = row["caller_impl_hash"].as_str().unwrap();
                let callee = row["callee_impl_hash"].as_str().unwrap();
                let contract = row["caller_required_contract_hash"].as_str().unwrap();
                if table == "functions" && caller == key {
                    for edge in [
                        link_to("Callee", "functions", callee),
                        link_to("RequiredContract", "contracts", contract),
                    ] {
                        if !outgoing.contains(&edge) {
                            outgoing.push(edge);
                        }
                    }
                }
                if (table == "functions" && callee == key)
                    || (table == "contracts" && contract == key)
                {
                    let relation = if table == "functions" {
                        "Callee"
                    } else {
                        "RequiredContract"
                    };
                    let edge = link_to(relation, "functions", caller);
                    if !incoming.contains(&edge) {
                        incoming.push(edge);
                    }
                }
            }
        }
        Ok(json!({
            "table": table, "key": key, "content_hash": node.object().content_hash,
            "row": package.tables[table][key],
            "outgoing": outgoing,
            "incoming": incoming,
        }))
    }
}

fn check_builtin_access(program: &Program) -> Result<()> {
    for row in program.tables["functions"].values() {
        let body = &row["canonical_body"];
        let generic = row["function_signature_hash"].as_str()
            .and_then(|id| program.tables["function_signatures"].get(id))
            .and_then(|signature| signature["function_signature_content"].as_str())
            .is_some_and(|signature| signature.starts_with('<'));
        if generic && (program.name != BUILTIN || !body.as_str().is_some_and(native::uses_source_primitive)) {
            return Err(validation("generic functions are currently limited to source primitive wrappers in builtin"));
        }
        if program.name == BUILTIN {
            continue;
        }
        let builtin = if let Some(source) = body.as_str() {
            native::referenced_builtin(source)?
        } else {
            scalar_uses_fail(body).then(|| "builtin__fail".into())
        };
        if let Some(builtin) = builtin {
            return Err(validation(format!(
                "{builtin} may only be used in package {BUILTIN} (found in package {})",
                program.name
            )));
        }
    }
    Ok(())
}

fn scalar_uses_fail(node: &Value) -> bool {
    match node {
        Value::Array(items) => {
            // `fail` is the canonical scalar lowering of `builtin__fail`.
            items.first().is_some_and(|tag| tag == "fail") || items.iter().any(scalar_uses_fail)
        }
        Value::Object(fields) => fields.values().any(scalar_uses_fail),
        _ => false,
    }
}

fn check_current_state(state: &State) -> Result<()> {
    let registry = llmlang_spg::language_component_registry_digest();
    if state
        .snapshots
        .values()
        .chain(
            state
                .workspaces
                .values()
                .map(|workspace| &workspace.program),
        )
        .any(|program| {
            !VERSIONS.contains(&program.manifest.language_version.as_str())
                || program.manifest.language_component_registry_digest != registry
                || program.tables["functions"]
                    .values()
                    .any(|row| llmlang_spg::target_scope(row).is_err())
                || program.tables["contracts"]
                    .values()
                    .any(|row| row.get("profile").is_some() || row.get("typed_signature").is_some())
        })
    {
        return Err(ServerError::new(
            "UnsupportedProfile",
            "server state requires migration to SPG v10",
        ));
    }
    Ok(())
}

fn check_state_layout(state: &State) -> Result<()> {
    let programs = state.snapshots.values().chain(
        state
            .workspaces
            .values()
            .map(|workspace| &workspace.program),
    );
    for program in programs {
        // A state predating the C09 protocol tables keeps the published
        // earlier layout; protocol-carrying programs use the current one.
        let keys = program.tables.keys().map(String::as_str);
        let layout = if keys.clone().eq(llmlang_spg::TABLES_V10.iter().copied()) {
            true
        } else {
            keys.eq(llmlang_spg::TABLES)
        };
        if !layout {
            return Err(ServerError::new(
                "UnsupportedProfile",
                "server state uses another package table layout",
            ));
        }
    }
    Ok(())
}

fn view(id: &str, workspace: &Workspace) -> Value {
    let program = &workspace.program;
    let exports: Vec<_> = program.tables["bindings"].values().filter_map(|binding| {
        let interface_hash = binding["interface_hash"].as_str()?;
        let interface = program.tables["interfaces"].get(interface_hash)?;
        Some(json!({"name":interface["name"],"interface_hash":interface_hash,"impl_hash":binding["impl_hash"],"arch":binding["arch"],"os":binding["os"]}))
    }).collect();
    json!({
        "workspace_id": id,
        "base_snapshot": workspace.base_snapshot,
        "revision": workspace.revision,
        "state": if workspace.committed.is_some() { "committed" } else { "open" },
        "snapshot_id": workspace.committed,
        "package": program.name,
        "version": program.selection.version,
        "structures": program.selection.structures,
        "manifest": program.manifest,
        "exports": exports,
        "entry_point": program.selection.entry_point,
        "resource_uri": format!("llmlang://workspace/{id}"),
    })
}

fn decode_segment(segment: &str) -> Result<String> {
    let mut bytes = segment.bytes();
    let mut out = Vec::new();
    while let Some(byte) = bytes.next() {
        if byte != b'%' {
            out.push(byte);
            continue;
        }
        let mut digit = || {
            bytes
                .next()
                .and_then(|b| (b as char).to_digit(16))
                .ok_or_else(|| invalid("bad percent encoding in resource URI"))
        };
        out.push((digit()? * 16 + digit()?) as u8);
    }
    String::from_utf8(out).map_err(|_| invalid("invalid UTF-8 in resource URI"))
}

fn encode_segment(value: &str) -> String {
    let mut result = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            result.push(byte as char);
        } else {
            use std::fmt::Write as _;
            write!(result, "%{byte:02X}").unwrap();
        }
    }
    result
}

fn safe_name(value: &str) -> Result<()> {
    if value.is_empty()
        || value.len() > 128
        || value == "."
        || value == ".."
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(invalid(
            "package names and versions must be safe path components",
        ));
    }
    Ok(())
}

fn hash(value: &impl Serialize) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

fn snapshot_id(program: &Program) -> Result<String> {
    hash(&("llmlang-server-snapshot/v1", program))
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    Ok(serde_json::from_reader(File::open(path)?)?)
}

fn read_optional<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match File::open(path) {
        Ok(input) => Ok(Some(serde_json::from_reader(input)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn write_atomic(path: &Path, value: &impl Serialize) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| invalid("missing parent directory"))?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(&mut temp, value)?;
    temp.write_all(b"\n")?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn publish_new(staged: &Path, destination: &Path) -> Result<()> {
    let parent = destination
        .parent()
        .ok_or_else(|| invalid("missing package parent"))?;
    fs::create_dir_all(parent)?;
    if let Err(error) = rustix::fs::renameat_with(
        rustix::fs::CWD,
        staged,
        rustix::fs::CWD,
        destination,
        rustix::fs::RenameFlags::NOREPLACE,
    ) {
        if error == rustix::io::Errno::EXIST {
            return Err(conflict("package destination already exists"));
        }
        return Err(io::Error::from(error).into());
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    name: String,
    language_version: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Import {
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapshotInput {
    snapshot_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceInput {
    workspace_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevisionInput {
    workspace_id: String,
    expected_revision: u64,
    #[serde(default)]
    run_process_cases: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeInput {
    workspace_id: String,
    expected_revision: u64,
    idempotency_key: String,
    operations: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Build {
    snapshot_id: String,
    target: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn private_state_directory() -> tempfile::TempDir {
        tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap()
    }

    #[test]
    fn native_build_resolves_the_same_caller_for_each_platform() {
        let directory = private_state_directory();
        let server_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let draft = server_dir.join("../..");
        let mut server =
            Server::open(directory.path(), "python3", &server_dir.join("scalar.py")).unwrap();
        let builtin_id = server.import(&draft.join("packages/builtin")).unwrap()["snapshot_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let hello_id = server
            .import(&draft.join("examples/0001-hello-world"))
            .unwrap()["snapshot_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let program = server.state.snapshots[&hello_id].clone();
        let builtin = server.state.snapshots.get_mut(&builtin_id).unwrap();
        let catalog = Server::native_catalog(builtin).unwrap();
        let write = &catalog["builtin.write"];
        let portable = write.implementations[""][""].clone();
        let mut function = builtin.tables["functions"][&portable].clone();
        function["canonical_body"] = json!("{ builtin__write_utf8(-1, utf8) }");
        let mut builtin_package = builtin.package();
        let signature = llmlang_spg::parse_function_signature(
            &builtin.manifest,
            "(fd: I64, utf8: Utf8) -> IoResult",
        )
        .unwrap();
        function["function_signature_hash"] = json!(builtin_package
            .stage_function_signature(&signature.typed)
            .unwrap());
        builtin.tables = builtin_package.tables;
        let exact =
            native::implementation_identity(BUILTIN, &builtin.package(), &function, &catalog)
                .unwrap();
        function["impl_hash"] = json!(exact);
        builtin
            .tables
            .get_mut("functions")
            .unwrap()
            .insert(exact.clone(), function);
        let portable_key = format!("{}:{}::", write.pin.version_hash, write.pin.interface_hash);
        let mut binding = builtin.tables["bindings"][&portable_key].clone();
        binding["arch"] = json!(native::LINUX_X86_64.0);
        binding["os"] = json!(native::LINUX_X86_64.1);
        binding["impl_hash"] = json!(exact);
        builtin.tables.get_mut("bindings").unwrap().insert(
            format!(
                "{}:{}:x86_64:linux",
                write.pin.version_hash, write.pin.interface_hash
            ),
            binding,
        );

        let caller = program.tables["functions"].keys().next().unwrap();
        let mut package = server.combined_package(&program).unwrap();
        let selected = server
            .native_output(&program, &mut package, native::LINUX_X86_64)
            .unwrap();
        assert_eq!(
            selected.calls[caller].first().unwrap().callee_impl_hash,
            exact
        );
        assert!(selected.source.contains("fd : i64"));
        let exact_rows = package.tables["verification_obligations"].clone();

        let portable_target = ("aarch64", "linux");
        let mut package = server.combined_package(&program).unwrap();
        let selected = server
            .native_output(&program, &mut package, portable_target)
            .unwrap();
        assert_eq!(
            selected.calls[caller].first().unwrap().callee_impl_hash,
            portable
        );
        assert!(selected.source.contains("fd : I32"));
        assert_ne!(exact_rows, package.tables["verification_obligations"]);

        server
            .state
            .snapshots
            .get_mut(&builtin_id)
            .unwrap()
            .tables
            .get_mut("bindings")
            .unwrap()
            .remove(&portable_key);
        let mut package = server.combined_package(&program).unwrap();
        let Err(error) = server.native_output(&program, &mut package, portable_target) else {
            panic!("a missing target binding was accepted");
        };
        assert_eq!(error.code, "MissingImplementation");
        assert!(error
            .message
            .contains("builtin.write at version 0.3.0 has no binding for (aarch64, linux)"));
    }

    #[test]
    fn checks_native_builtin_access_at_import_and_build() {
        let directory = private_state_directory();
        let server_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut server =
            Server::open(directory.path(), "python3", &server_dir.join("scalar.py")).unwrap();
        let package = llmlang_spg::load(
            &server_dir.join("../../packages/builtin"),
            VERSIONS,
            LoadOptions::default(),
        )
        .unwrap();
        let legacy = Program {
            name: "stdlib".into(),
            selection: Selection {
                version: Some("0.3.0".into()),
                entry_point: None,
                structures: BTreeMap::new(),
            },
            manifest: package.manifest.clone(),
            tables: package.tables.clone(),
        };
        let id = snapshot_id(&legacy).unwrap();
        let path = directory.path().join("legacy-package");
        llmlang_spg::save(&path, &package, SaveOptions::default()).unwrap();
        write_atomic(
            &path.join("package.json"),
            &PackageMetadata {
                name: legacy.name.clone(),
                selection: legacy.selection.clone(),
                snapshot_id: id.clone(),
            },
        )
        .unwrap();
        let error = server
            .call("import_package", json!({"path": path}))
            .unwrap_err();
        assert_eq!(error.code, "ValidationFailed");
        assert!(
            (error.message.starts_with("builtin__")
                && error.message.ends_with("(found in package stdlib)"))
                || error.message == "generic functions are currently limited to source primitive wrappers in builtin"
        );
        assert!(!server.state.snapshots.contains_key(&id));

        // Simulate a snapshot persisted before the ownership check was added.
        server.state.snapshots.insert(id.clone(), legacy.clone());
        let build_error = server
            .call(
                "build_package",
                json!({
                    "snapshot_id": id,
                    "target": "linux-x86_64",
                }),
            )
            .unwrap_err();
        assert_eq!(build_error.code, error.code);
        assert_eq!(build_error.message, error.message);
        assert!(fs::read_dir(server.root.join("artifacts"))
            .unwrap()
            .next()
            .is_none());

        let mut builtin = Program {
            name: BUILTIN.into(),
            ..legacy
        };
        assert!(server.combined_package(&builtin).is_ok());
        builtin.manifest.dependencies.insert("stdlib".into(), id);
        let dependency_error = server.combined_package(&builtin).unwrap_err();
        assert_eq!(dependency_error.code, error.code);
        assert_eq!(dependency_error.message, error.message);
    }

    #[test]
    fn recovers_published_package_after_interruption() {
        let directory = private_state_directory();
        let backend = Path::new(env!("CARGO_MANIFEST_DIR")).join("scalar.py");
        let server = Server::open(directory.path(), "python3", &backend).unwrap();

        let package = llmlang_spg::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/builtin"),
            VERSIONS,
            LoadOptions::default(),
        )
        .unwrap();
        let program = Program {
            name: "recovery".into(),
            selection: Selection {
                version: Some("1".into()),
                entry_point: None,
                structures: BTreeMap::new(),
            },
            manifest: package.manifest.clone(),
            tables: package.tables.clone(),
        };
        let id = snapshot_id(&program).unwrap();
        let destination = server.package_path(&program).unwrap();
        let staged = server.root.join("pending-package");
        llmlang_spg::save(&staged, &package, SaveOptions::default()).unwrap();
        write_atomic(
            &staged.join("package.json"),
            &PackageMetadata {
                name: program.name.clone(),
                selection: program.selection.clone(),
                snapshot_id: id.clone(),
            },
        )
        .unwrap();
        let mut successor = server.state.clone();
        successor.snapshots.insert(id.clone(), program);
        write_atomic(
            &server.root.join("pending.json"),
            &PendingCommit {
                state: successor,
                snapshot_id: id.clone(),
            },
        )
        .unwrap();
        publish_new(&staged, &destination).unwrap();
        drop(server);

        let server = Server::open(directory.path(), "python3", &backend).unwrap();
        assert!(server.state.snapshots.contains_key(&id));
        assert!(destination.is_dir());
        assert!(!server.root.join("pending.json").exists());
    }

    #[test]
    fn rejects_shared_state_directory() {
        let directory = tempfile::tempdir().unwrap();
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o755)).unwrap();
        let backend = Path::new(env!("CARGO_MANIFEST_DIR")).join("scalar.py");
        let error = Server::open(directory.path(), "python3", &backend)
            .err()
            .unwrap();
        assert_eq!(error.code, "AccessDenied");
    }

    #[test]
    fn rejects_a_second_server_on_the_same_state_directory() {
        let directory = private_state_directory();
        let backend = Path::new(env!("CARGO_MANIFEST_DIR")).join("scalar.py");
        let first = Server::open(directory.path(), "python3", &backend).unwrap();
        let error = Server::open(directory.path(), "python3", &backend).err().unwrap();
        assert_eq!(error.code, "Conflict");
        assert!(error.message.contains("already in use"), "{}", error.message);
        // The daemon mode relies on the same fail-closed lock being released
        // on drop, so the next server can take over after a clean shutdown.
        drop(first);
        Server::open(directory.path(), "python3", &backend).unwrap();
    }

    /// Whether the verifier toolchain the backend resolves — Boogie and
    /// Z3 on PATH, honoring the BOOGIE/Z3 overrides — is usable. The
    /// probes run the same version commands the backend's toolchain
    /// report runs, so a Boogie app host without the .NET runtime fails
    /// here instead of mid-verification.
    fn verification_toolchain_available() -> bool {
        [("BOOGIE", "boogie", "/version"), ("Z3", "z3", "--version")]
            .into_iter()
            .all(|(variable, fallback, flag)| {
                let executable =
                    std::env::var_os(variable).unwrap_or_else(|| fallback.into());
                Command::new(executable)
                    .arg(flag)
                    .output()
                    .map(|output| output.status.success())
                    .unwrap_or(false)
            })
    }

    #[test]
    fn import_rejects_a_forged_protocol_identity() {
        // The commit below publishes through the verification gate, so it
        // needs the Boogie + Z3 toolchain the backend resolves from PATH.
        // A missing or broken toolchain is an environment property, not a
        // code failure: skip instead of failing here. The acceptance
        // cases for the verification verdicts themselves live in the MCP
        // end-to-end suite, which requires the toolchain outright.
        if !verification_toolchain_available() {
            eprintln!("skipping: the Boogie and Z3 executables are required on PATH");
            return;
        }
        let directory = private_state_directory();
        let server_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut server =
            Server::open(directory.path(), "python3", &server_dir.join("scalar.py")).unwrap();
        // Author a real protocol row through the Change Set surface (the
        // C09 writer batch), then forge its stored identity in the dump.
        let mut declarations = json!({
            "workspace_id": "w", "expected_revision": 0, "idempotency_key": "decl",
            "operations": [
                {"op": "set_version", "version": "1.0.0", "expected_version": null},
                {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
                 "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
                     {"name": "balance", "type": "I64"}]}}], "compatibility": "static"},
                 "rules": [{"kind": "invariant",
                            "predicate": "self.balance >= 0 && self.balance <= 1000000000",
                            "check_boundary": "operation_exit"}]},
                {"op": "put_structure", "id": "account",
                 "declaration": {"name": "deposits.Account",
                                 "fields": [{"name": "balance", "type": "I64"}],
                                 "parents": [], "field_access": "owner",
                                 "copy_policy": "structural"},
                 "contract_hash": {"local": "account_contract"},
                 "representation_requirements": {}},
                {"op": "bind_structure", "name": "deposits.Account",
                 "structure": {"local": "account"}, "expected_structure": null},
            ]
        });
        let workspace = server
            .call("create_package",
                  json!({"name": "deposits", "language_version": "1.5.8.0.0"}))
            .unwrap();
        let workspace_id = workspace["workspace_id"].as_str().unwrap().to_owned();
        declarations["workspace_id"] = json!(workspace_id);
        let applied_declarations = server.call("apply_change_set", declarations).unwrap();
        let account = applied_declarations["identities"]["account"].clone();
        let writers = json!({
            "workspace_id": workspace_id, "expected_revision": 1, "idempotency_key": "writers",
            "operations": [
                {"op": "put_contract", "id": "slot_contract", "rules": [
                    {"kind": "requires", "predicate": "amount >= 0"},
                    {"kind": "requires", "predicate": "amount <= 1000"},
                    {"kind": "ensures", "predicate": "result >= 0"}]},
                {"op": "put_contract", "id": "provider_contract", "rules": [
                    {"kind": "requires", "predicate": "amount >= 0"},
                    {"kind": "requires", "predicate": "amount <= 1000"},
                    {"kind": "ensures", "predicate": "result >= 0"},
                    {"kind": "ensures", "predicate": "result <= 1000000000"}]},
                {"op": "put_function", "id": "provider",
                 "signature": "(self: &mut deposits.Account, amount: I64) -> I64",
                 "canonical_body":
                     "{ if self.balance <= 999999000 { self.balance = self.balance + amount; } self.balance }",
                 "provided_contract": {"local": "provider_contract"}},
                {"op": "put_protocol", "id": "protocol", "name": "deposits.Depositable",
                 "slots": [{"name": "credit",
                            "signature": "(self: {\"self\":\"exclusive\"}, amount: I64) -> I64",
                            "public_contract": {"local": "slot_contract"}}]},
                {"op": "put_protocol_implementation", "id": "impl",
                 "protocol": {"local": "protocol"}, "structure": account,
                 "providers": {"credit": {"local": "provider"}}},
            ]
        });
        let applied = server.call("apply_change_set", writers).unwrap();
        let protocol = applied["identities"]["protocol"].as_str().unwrap().to_owned();
        let exports = json!({
            "workspace_id": workspace_id, "expected_revision": 2,
            "idempotency_key": "exports",
            "operations": [
                {"op": "put_contract", "id": "answer_contract", "rules": [
                    {"kind": "ensures", "predicate": "result == 42"}]},
                {"op": "put_function", "id": "answer", "signature": "() -> I64",
                 "canonical_body": [["return", ["i64", 42]]],
                 "provided_contract": {"local": "answer_contract"}},
                {"op": "put_interface", "id": "public", "name": "deposits.answer",
                 "public_contract": {"local": "answer_contract"}},
                {"op": "bind", "interface": {"local": "public"},
                 "implementation": {"local": "answer"}, "expected_implementation": null},
            ]
        });
        server.call("apply_change_set", exports).unwrap();
        let committed = server
            .call("commit_workspace",
                  json!({"workspace_id": workspace_id, "expected_revision": 3}))
            .unwrap();
        let mut package = llmlang_spg::load(
            Path::new(&committed["package_path"].as_str().unwrap()),
            VERSIONS,
            LoadOptions::default(),
        )
        .unwrap();
        let row = package.tables["protocols"].values().next().unwrap().clone();
        assert_eq!(row["protocol_hash"], json!(protocol));
        // Forge the stored identity: the recomputed identity must disagree.
        let forged_key = format!("sha256:{}", "f".repeat(64));
        package.tables.insert(
            "protocols".into(),
            llmlang_spg::Rows::from([(
                forged_key.clone(),
                json!({
                    "protocol_hash": forged_key,
                    "name": row["name"],
                    "slots": row["slots"].clone(),
                }),
            )]),
        );
        let program = Program {
            name: "deposits".into(),
            selection: Selection {
                version: Some("1.0.0".into()),
                entry_point: None,
                structures: BTreeMap::new(),
            },
            manifest: package.manifest.clone(),
            tables: package.tables.clone(),
        };
        let id = snapshot_id(&program).unwrap();
        let path = directory.path().join("forged-protocol");
        llmlang_spg::save(&path, &package, SaveOptions::default()).unwrap();
        write_atomic(
            &path.join("package.json"),
            &PackageMetadata {
                name: program.name.clone(),
                selection: program.selection.clone(),
                snapshot_id: id,
            },
        )
        .unwrap();
        let error = server
            .call("import_package", json!({"path": path}))
            .unwrap_err();
        assert_eq!(error.code, "ValidationFailed");
        assert!(
            error.message.contains("protocol snapshot identity mismatch")
                || error.message.contains("does not match its protocol identity"),
            "{}",
            error.message
        );
    }
}