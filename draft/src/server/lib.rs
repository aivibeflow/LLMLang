//! Local, single-principal LLMLang package authoring service.

mod boogie_lower;
mod boogie_process;
mod boogie_report;
mod boogie_verify;
mod boolean_certificates;
mod bootstrap_scalar;
pub use bootstrap_scalar::emit_bootstrap_scalar;
mod cache_stats;
mod c_abi;
mod c_string_proof;
mod contract_frontend;
mod bitcast;
mod builtin;
mod callable_source;
mod changes;
mod concurrency_checks;
mod concurrency_execution;
mod concurrency_verification;
mod f80_literal;
mod float_verification;
mod filter_proof;
mod floating_body;
mod floating_native;
mod floating_predicate;
mod floating_terms;
mod generic_arithmetic;
mod graph_validation;
mod inspection;
pub mod bootstrap;
mod parameter_discovery;
mod native;
mod native_record;
mod native_exact_body;
#[cfg(test)]
mod exact_import_tests;
#[cfg(test)]
mod float_oracle;
#[cfg(test)]
mod float_channels_tests;
mod native_region;
mod native_constant;
mod native_resource;
mod native_methods;
mod migration;
mod obligations;
mod primitive_contracts;
mod proof_certificates;
mod proof_derivations;
mod proof_platform;
mod provider_admission;
mod proof_receipts;
mod process_contract;
mod publication;
mod run_timing;
mod scalar_backend;
mod scalar_frontend;
mod scalar_replay;
mod scalar_source;
mod sequence_proof;
mod unified_source;
mod unified_native;
mod errno_framing_proof;
mod suffix_proof;
mod pointer_origin;
mod syscall_contracts;
mod read_prefix;
mod record_result;
mod record_source;
mod upgrade;
mod verification_report;
mod state_solver;
mod state_storage;
mod state_verification;
mod verification_runs;
mod z3_solver;

use builtin::{atomic, errno, host_thread, PACKAGE as BUILTIN};
pub use state_storage::StateStore;
use state_storage::Storage;
use changes::Selection;
use fs2::FileExt;
use llmlang_spg::{Graph, LoadOptions, Manifest, Package, Rows, SaveOptions, Tables};
use llmlang_spg::semantic_identity::FunctionIndex;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

const VERSIONS: &[&str] = llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS;
const ARCHIVED_BUILTIN_0_3_1: &str =
    "88afae0820d984e60858742199ebbc02ed427fd5005d69639e66f19b808a234d";
const ARCHIVED_BUILTIN_0_3_4: &str =
    "ecc764dcc9e266786ef6141c1821dd307a4a5dec5390085e80e4143e4f3449c6";
const ARCHIVED_CRC32C_IMPL: &str =
    "2ad23b5cda3d5ad22af5069609ddde9af9e603583ef52f4f30492aad6086dde0";
const ARCHIVED_EXTRQ_IMPL: &str =
    "a4c388660d3ba4a200bd974b527a4bbaf4ffefee801bd0a78a3875862d4811cf";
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
    #[serde(serialize_with = "serialize_program_tables", deserialize_with = "program_tables")]
    tables: Tables,
    /// Explicit unified-profile registration (specification section 2.4,
    /// plan item 024). Only creating a unified-profile workspace sets it;
    /// the flag is never inferred from the manifest members or the table
    /// set, and it is omitted from serialized state while false so every
    /// historical snapshot identity and journal stay byte-identical.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    unified: bool,
}

fn program_tables<'de, D: serde::Deserializer<'de>>(input: D) -> std::result::Result<Tables, D::Error> {
    let mut tables = Tables::deserialize(input)?;
    tables.entry("constants".into()).or_default();
    tables.entry("exports".into()).or_default();
    Ok(tables)
}

fn serialize_program_tables<S: serde::Serializer>(tables: &Tables, output: S) -> std::result::Result<S::Ok, S::Error> {
    // Preserve existing snapshot and journal identities for optional empty tables.
    output.collect_map(tables.iter().filter(|(table, rows)| {
        !matches!(table.as_str(), "constants" | "exports") || !rows.is_empty()
    }))
}

impl Program {
    fn is_archived_builtin_with_retired_simd(&self) -> Result<bool> {
        let expected = match (self.name.as_str(), self.selection.binding_version.as_deref()) {
            (BUILTIN, Some("0.3.1")) => ARCHIVED_BUILTIN_0_3_1,
            (BUILTIN, Some("0.3.4")) => ARCHIVED_BUILTIN_0_3_4,
            _ => return Ok(false),
        };
        Ok(snapshot_id(self)? == expected)
    }

    fn package(&self) -> Package {
        let package = Package::with_tables(self.manifest.clone(), self.tables.clone());
        // The explicit registration rides the program; the unified package
        // carries the closed 17-table set, so an unregistered historical
        // package never gains unified tables here (plan item 024).
        if self.unified {
            package.as_unified_profile().expect("registered unified tables")
        } else {
            package
        }
    }

    fn native_export(&self, hash: &str) -> Option<&Value> {
        self.tables["exports"].values().find(|row| row["interface_hash"] == hash)
            .map(|row| &row["declaration"])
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

struct RevisionVerification {
    response: Value,
    portable: Option<provider_admission::PortableAttempt>,
}

impl RevisionVerification {
    fn record(self, server: &Server, program: &mut Program) -> Result<Value> {
        let Self { mut response, portable } = self;
        if let Some(attempt) = portable {
            match verification_runs::record_portable(server, program, attempt) {
                Ok(recorded) => {
                    response["report"] = recorded["report"].clone();
                    response["run_ids"] = recorded["run_ids"].clone();
                }
                Err(error) => {
                    let report = &mut response["report"];
                    report["ok"] = json!(false);
                    report["message"] = json!(error.message);
                    report["report"]["conditional_status"] = report["report"]["status"].clone();
                    report["report"]["status"] = json!("REJECTED");
                    return Err(error.with_verification(response));
                }
            }
        } else {
            verification_runs::record(server, program, &mut response)?;
        }
        Ok(response)
    }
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
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PackageMetadata {
    name: String,
    selection: Selection,
    snapshot_id: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct PendingCommit {
    state: State,
    snapshot_id: String,
}

struct VerificationPlan {
    request: Value,
    generic_projection: generic_arithmetic::Projection,
    no_behavioral_obligations: Vec<String>,
    unsupported: Vec<Value>,
    primitive_boundaries: Vec<Value>,
    syscall_boundaries: Vec<Value>,
    syscall_checks: Vec<Value>,
    sequence_checks: Vec<Value>,
    pointer_origin_checks: Vec<Value>,
    no_solver_jobs: bool,
    platform_premises: Vec<proof_platform::Premise>,
}

pub struct Server {
    root: PathBuf,
    state_solver: std::sync::Mutex<Option<z3_solver::Solver>>,
    verification_plans: proof_derivations::Derivations<VerificationPlan>,
    call_projections: proof_derivations::Derivations<Rows>,
    scalar_projections: proof_derivations::Derivations<scalar_backend::Projection>,
    boogie_queries: proof_derivations::Derivations<boogie_lower::Chunk>,
    imported_cleanup_proofs: proof_derivations::Derivations<native::provider_cleanup::ProviderProof>,
    public_float_queries: proof_derivations::Derivations<Value>,
    state_compositions: proof_derivations::Derivations<Value>,
    principal_uid: u32,
    state: State,
    /// Plan item 067: the publication serialization gate. The resolve-to-
    /// store section of a publication — the catalog collision checks, the
    /// reuse decision, the staged write, the atomic no-replace rename and
    /// the state persist — is atomic: no two publications interleave inside
    /// it, so no snapshot is lost, no partial publication is observable and
    /// a user version label is decided by exactly one publication at a
    /// time. The request loop already serializes whole calls and the state
    /// directory lock excludes other processes; this mutex keeps the
    /// invariant local to the publication section itself, so a publication
    /// stays correct against any concurrent entry into `commit` or
    /// `import`. Idempotent request receipts stay outside the gate. The
    /// mutex lives behind an Arc so a held guard borrows the Arc instead of
    /// the server, keeping the guarded `&mut self` section compilable.
    publication: std::sync::Arc<std::sync::Mutex<()>>,
    /// Derived, rebuildable BodyHash → Set<ImplHash> duplicate index over the
    /// committed snapshot catalog (ADR-074). The index is never persisted:
    /// it is rebuilt when a state opens and kept current by commit and
    /// import for unified-profile programs.
    body_index: FunctionIndex,
    /// Plan item 065 (ADR-022 replay leg): the retained resolution receipts
    /// of unified dependency resolutions, keyed by the resolution root's
    /// Snapshot ID. Each receipt maps one reached import slot — the caller
    /// snapshot ID plus the declared library — to the exact selected
    /// snapshot at resolution time, so a later resolution of the same
    /// content replays the recorded selection. The store is derived server
    /// memory and is never persisted: persisted build and verification
    /// receipts are plan item 054+ work, so a server restart replays fresh
    /// until the next resolution of a committed context records a receipt
    /// again. A receipt is recorded only for a committed resolution root,
    /// so authoring candidates and direct resolver calls always resolve
    /// fresh and an ambiguity that arises after one resolution keeps
    /// surfacing for new content (022: an unpinned future request follows
    /// the ambiguity rule).
    resolution_receipts:
        std::sync::Mutex<BTreeMap<String, BTreeMap<(String, String), String>>>,
    workspace_prefix: Option<String>,
    storage: Storage,
    _lock: StateDirectoryLock,
}

struct StateDirectoryLock(File);

impl Drop for StateDirectoryLock {
    fn drop(&mut self) {
        // A concurrent subprocess can retain the file description until exec.
        let _ = FileExt::unlock(&self.0);
    }
}

impl Server {
    /// Convert a private, disposable offline copy of a state directory from
    /// `format` to the current format after the old server has released it.
    ///
    /// The copy must contain no pending commit. Like `open`, migration takes
    /// the exclusive directory lock and requires owner-only permissions, then
    /// rewrites the copied catalog and managed packages in place. The result
    /// is the JSON map from old to new snapshot IDs.
    pub fn migrate(state_dir: &Path, format: u8) -> Result<Value> {
        if !state_dir.is_dir()
            || state_dir.join("pending.json").try_exists()?
            || state_dir.join("pending-package").try_exists()?
        {
            return Err(conflict("state must be an offline copy with no pending commit"));
        }
        let mut server = Self::open_state(state_dir, StateStore::Json)?;
        let migrated = upgrade::migrate(&mut server, format)?;
        server.body_index = Self::rebuild_body_index(&server.state.snapshots)?;
        Ok(migrated)
    }

    /// Convert a private, disposable offline copy of a state directory to the
    /// unified profile (the ADR-073/074/075 migration algorithm, plan items
    /// 109 and 110): the dependency family of `manifest.dependencies` to exact
    /// `IMPORTS.native_package` rows under the old-to-new version mapping,
    /// and the historical native imports to the linkage policies their
    /// evidence states — V17 `imports` rows through the proven system linkage
    /// and V15 inline `c_import` rows through the lossless materialization —
    /// with the historical package names, labels and snapshot identities
    /// preserved. The copy must contain no pending commit; like `migrate`,
    /// the conversion takes the exclusive directory lock, requires
    /// owner-only permissions and the JSON store (RF-01 to RF-03), and
    /// refuses a state an earlier format migration has not reached (RF-05).
    /// An interrupted run is replayed from its journal first; a journal that
    /// cannot be replayed refuses the run (RF-04) and every other open
    /// refuses a directory that still carries one (AT-11). The optional
    /// evidence document carries the proven linkage of `system_library`
    /// providers (EV-1 to EV-6) and the optional scope names `(package,
    /// label)` pairs whose dependency closure converts (SC-1 to SC-3).
    /// A refusal anywhere aborts the run with nothing written; a completed
    /// run publishes the unified snapshots additively beside the untouched
    /// historical ones and writes the old-to-new mapping.
    pub fn migrate_unified_copy(
        state_dir: &Path,
        evidence: Option<&Value>,
        scope: Option<&[(String, String)]>,
    ) -> Result<Value> {
        if !state_dir.is_dir()
            || state_dir.join("pending.json").try_exists()?
            || state_dir.join("pending-package").try_exists()?
        {
            return Err(conflict("state must be an offline copy with no pending commit"));
        }
        // RF-04: an interrupted run is replayed before the state opens.
        migration::replay_journal(state_dir)?;
        // RF-02: the JSON store only.
        if state_dir.join("state.sqlite3").try_exists()? {
            return Err(invalid("state migration requires the json state store"));
        }
        let mut server = Self::open_state(state_dir, StateStore::Json)?;
        // RF-05: a state an earlier format migration has not reached refuses
        // with the message of the state check.
        check_current_state(&server.state)?;
        migration::run(&mut server, evidence, scope)
    }

    /// Open an in-memory server in an owner-private working directory.
    pub fn open(state_dir: &Path) -> Result<Self> {
        Self::open_with_store(state_dir, StateStore::default())
    }

    /// Open a state store, taking an exclusive lock on its working directory
    /// and recovering any interrupted commit before returning.
    pub fn open_with_store(state_dir: &Path, store: StateStore) -> Result<Self> {
        let mut server = Self::open_state(state_dir, store)?;
        check_current_state(&server.state)?;
        server.recover()?;
        Ok(server)
    }

    fn open_state(state_dir: &Path, store: StateStore) -> Result<Self> {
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
        lock.try_lock_exclusive()
            .map_err(|_| conflict("state directory is already in use"))?;
        let lock = StateDirectoryLock(lock);
        // AT-11 of the unified migration algorithm: a directory that still
        // carries a migration journal is not opened; re-running the migration
        // command replays the journal first.
        if root.join(migration::JOURNAL_FILE).try_exists()? {
            return Err(conflict("state directory carries an unfinished migration journal"));
        }
        let storage = Storage::open(&root, store)?;
        let workspace_prefix = if store == StateStore::Memory {
            // A stale client must never address a new workspace after restart.
            let mut random = [0; 16];
            getrandom::getrandom(&mut random)
                .map_err(|error| ServerError::new("IoError", error.to_string()))?;
            Some(format!("workspace-{:032x}", u128::from_be_bytes(random)))
        } else {
            None
        };
        fs::create_dir_all(root.join("packages"))?;
        fs::create_dir_all(root.join("artifacts"))?;
        let state = storage.state()?;
        let body_index = Self::rebuild_body_index(&state.snapshots)?;
        let server = Self {
            state,
            publication: std::sync::Arc::new(std::sync::Mutex::new(())),
            body_index,
            resolution_receipts: std::sync::Mutex::new(BTreeMap::new()),
            workspace_prefix,
            storage,
            root,
            state_solver: std::sync::Mutex::new(None),
            verification_plans: Default::default(),
            call_projections: Default::default(),
            scalar_projections: Default::default(),
            boogie_queries: Default::default(),
            imported_cleanup_proofs: Default::default(),
            public_float_queries: Default::default(),
            state_compositions: Default::default(),
            principal_uid: metadata.uid(),
            _lock: lock,
        };
        check_state_layout(&server.state)?;
        Ok(server)
    }

    pub fn call(&mut self, tool: &str, args: Value) -> Result<Value> {
        if self.storage.has_pending()? {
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
                let package = if args.unified {
                    package.as_unified_profile().map_err(validation)?
                } else {
                    package
                };
                let program = Program {
                    name: args.name,
                    selection: Selection::default(),
                    manifest: package.manifest,
                    tables: package.tables,
                    unified: args.unified,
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
            "inspect_spg" => self.inspect_spg(args),
            "find_functions_by_parameter_types" => self.find_functions_by_parameter_types(args),
            "apply_change_set" => self.apply(serde_json::from_value(args)?),
            "verify_workspace" => {
                let args: RevisionInput = serde_json::from_value(args)?;
                let verification = self.verify_revision(&args)?;
                cache_stats::journal("verify_workspace", &verification.response["cache_stats"]);
                let mut next = self.state.clone();
                let workspace = next.workspaces.get_mut(&args.workspace_id).unwrap();
                let result = verification.record(self, &mut workspace.program)?;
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
        let program = next
            .snapshots
            .get(id)
            .ok_or_else(|| missing("unknown snapshot"))?
            .clone();
        next.sequence = next
            .sequence
            .checked_add(1)
            .ok_or_else(|| conflict("workspace ID exhausted"))?;
        let prefix = self.workspace_prefix.as_deref().unwrap_or("workspace");
        let workspace_id = format!("{prefix}-{}", next.sequence);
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
        let request = run_timing::measure("mcp-stage", "apply_change_set/hash request", || {
            hash(&(args.expected_revision, &args.operations))
        })?;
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
        let (mut workspace, mut package) = run_timing::measure(
            "mcp-stage", "apply_change_set/clone candidate", || -> Result<_> {
                let workspace = self.checked_workspace(&revision)?.clone();
                let package = workspace.program.package();
                Ok((workspace, package))
            },
        )?;
        let previously_staged: BTreeSet<String> = package
            .tables
            .get("functions")
            .map(|rows| rows.keys().cloned().collect())
            .unwrap_or_default();
        let changes = run_timing::measure("mcp-stage", "apply_change_set/apply operations", || {
            changes::apply(
                &mut package,
                &mut workspace.program.selection,
                args.operations.clone(),
                |manifest| {
                    Ok(self.dependencies_for_manifest(manifest)?.into_values()
                        .map(|program| &program.tables).collect())
                },
            )
        })?;
        workspace.program.manifest = package.manifest;
        workspace.program.tables = package.tables;
        run_timing::measure("mcp-stage", "apply_change_set/validate edited program", || {
            self.validate_edit(&mut workspace.program)
        })?;
        let diagnostics = run_timing::measure(
            "mcp-stage", "apply_change_set/staged duplicate discovery", || {
                Self::staged_duplicate_diagnostics(
                    &self.body_index, &self.state.snapshots, &workspace.program,
                    &previously_staged,
                )
            },
        )?;
        workspace.revision = workspace
            .revision
            .checked_add(1)
            .ok_or_else(|| conflict("revision exhausted"))?;
        let mut result = view(id, &workspace);
        result["identities"] = json!(changes.identities);
        result["affected_functions"] = json!(changes.affected_functions);
        result["diagnostics"] = json!(diagnostics);
        workspace.requests.insert(
            args.idempotency_key,
            Receipt {
                digest: request,
                principal_uid: self.principal_uid,
                operations: args.operations,
                result: result.clone(),
            },
        );
        let next = run_timing::measure("mcp-stage", "apply_change_set/stage state", || -> Result<_> {
            let mut next = self.state.clone();
            next.workspaces.insert(id.clone(), workspace);
            Ok(next)
        })?;
        run_timing::measure("mcp-stage", "apply_change_set/persist state", || self.store(next))?;
        Ok(result)
    }

    fn authorize_call_membership(&self, program: &Program, combined: &Package) -> Result<()> {
        let dependencies = self.dependency_packages(program)?;
        let authorized = graph_validation::AuthorizedGraph {
            local: program,
            dependencies: &dependencies,
            combine: &|owner| self.combined_package(owner),
        };
        graph_validation::validate_call_membership(&authorized, combined)
    }

    fn validate_edit(&self, program: &mut Program) -> Result<()> {
        let combined = self.combined_package(program)?;
        // Membership precedes obligation derivation: an unauthorized pin is
        // rejected before the resolved-call obligations are generated.
        self.authorize_call_membership(program, &combined)?;
        let rows = self.call_rows(program, &combined)?;
        let mut candidate = program.package();
        obligations::replace(&mut candidate, rows);
        program.tables = candidate.tables;
        self.validate(program)?;
        Ok(())
    }

    fn dependency<'a>(&'a self, name: &str, version: &str) -> Result<(&'a String, &'a Program)> {
        self.state
            .snapshots
            .iter()
            .find(|(_, candidate)| {
                candidate.name == name && candidate.selection.binding_version.as_deref() == Some(version)
            })
            .ok_or_else(|| {
                ServerError::new("MissingDependency", format!("unavailable {name} at {version}"))
            })
    }

    fn dependency_packages<'a>(
        &'a self,
        program: &Program,
    ) -> Result<BTreeMap<String, &'a Program>> {
        if program.unified {
            return self.resolve_unified_dependencies(program);
        }
        self.dependencies_for_manifest(&program.manifest)
    }

    /// ADR-073 production resolver for the exact package slots of a unified
    /// candidate (plan items 040 and 041). The candidate and every selected
    /// provider resolve their OWN `native_package` IMPORTS slots against the
    /// publication catalog to a fixed point, so each package resolves its
    /// imports in its own context: a provider with a slot whose library name
    /// equals a caller slot selects its own pinned version and never the
    /// caller's selection, so package scopes stay isolated during transitive
    /// resolution. Every declared slot must resolve to one authorized
    /// snapshot under the exact snapshot resolution policy (022): a
    /// `version` pin selects the snapshot whose binding VersionHash equals
    /// the pin exactly, and without a pin a single authorized snapshot under
    /// the package is taken. Zero candidates report `MissingDependency` and
    /// more than one is ambiguous with the candidates reported in sorted
    /// snapshot ID order; a failed post-selection check never triggers
    /// another search. The selected snapshot rechecks the ADR-061 edition
    /// compatibility against the importing package after selection (C-4):
    /// equal editions and equal registry digests, no substitution of a
    /// different version for a missing selected one. A historical snapshot
    /// never resolves a unified slot (C-5): a provider is reachable only
    /// after migration. Authorization is catalog membership: the server
    /// state carries only published or imported snapshots, so an
    /// unpublished workspace candidate is never selected. A slot that
    /// resolves back to a snapshot on the current resolution chain closes a
    /// package dependency cycle and fails closed with a deterministic
    /// diagnostic: ADR-073 requires cycle diagnostics consistent with the
    /// existing graph rules without legalizing package import cycles, and
    /// the permitted-cycle classification stays with plan item 046, so the
    /// resolver rejects every cycle it can observe. Re-encounters of an
    /// already fully resolved snapshot off the current chain are shared
    /// dependencies, not cycles, and are not traversed twice. The result is
    /// keyed by snapshot ID exactly like `dependencies_for_manifest`, so it
    /// feeds the same combined package, authorized-graph call-membership
    /// admission, native catalogs and publication projection; the historical
    /// label resolver is untouched.
    ///
    /// Plan item 065 (ADR-022 replay leg): the retained receipt of this
    /// exact root content binds every reached slot to the previously
    /// recorded selection — the root identity is the receipt's caller and
    /// resolved-context association. Missing, mismatched or unavailable
    /// recorded content fails the replay with its own diagnostic instead of
    /// triggering another snapshot search. A successful resolution retains
    /// its slot selections as the root's receipt for the next replay when
    /// the root is a committed catalog snapshot: build and verification
    /// resolutions of a committed context record the exact selected
    /// snapshots per reached slot (022), while authoring candidates and
    /// direct resolver calls always resolve fresh and record nothing, so an
    /// ambiguity that arises after one resolution keeps surfacing for new
    /// content.
    fn resolve_unified_dependencies<'a>(
        &'a self,
        program: &Program,
    ) -> Result<BTreeMap<String, &'a Program>> {
        let mut dependencies = BTreeMap::new();
        if !program.unified {
            return Ok(dependencies);
        }
        let root_id = snapshot_id(program)?;
        let receipt = self.resolution_receipts
            .lock()
            .expect("resolution receipt lock")
            .get(&root_id)
            .cloned();
        let mut record = BTreeMap::new();
        let mut resolved: BTreeSet<String> = BTreeSet::new();
        let mut chain: Vec<String> = Vec::new();
        let mut chain_ids: BTreeSet<String> = BTreeSet::new();
        self.resolve_unified_scope(
            program, &root_id, receipt.as_ref(), &mut record,
            &mut dependencies, &mut resolved, &mut chain, &mut chain_ids,
        )?;
        if self.state.snapshots.contains_key(&root_id) {
            self.resolution_receipts
                .lock()
                .expect("resolution receipt lock")
                .insert(root_id, record);
        }
        Ok(dependencies)
    }

    /// Resolve one package scope of the transitive unified dependency
    /// resolution (plan item 041): `current` resolves its own IMPORTS slots
    /// in its own context and every selected provider is resolved
    /// recursively with the same rule. `current_id` is the caller's snapshot
    /// identity (the root identity for the root scope, the catalog key for
    /// every provider), `receipt` is the retained receipt of the resolution
    /// root, `record` collects the slot selections for the receipt this
    /// resolution retains, `chain` carries the human-readable resolution
    /// chain for the cycle diagnostic, `chain_ids` the snapshot IDs
    /// currently on it, and `resolved` every snapshot already fully
    /// expanded, so a diamond re-encounter is not mistaken for a cycle.
    fn resolve_unified_scope<'a, 'n>(
        &'a self,
        current: &'n Program,
        current_id: &str,
        receipt: Option<&BTreeMap<(String, String), String>>,
        record: &mut BTreeMap<(String, String), String>,
        dependencies: &mut BTreeMap<String, &'a Program>,
        resolved: &mut BTreeSet<String>,
        chain: &mut Vec<String>,
        chain_ids: &mut BTreeSet<String>,
    ) -> Result<()> {
        chain.push(format!("package {}", current.name));
        let scope = chain.len();
        let imports = llmlang_spg::unified_imports::from_rows(&current.tables["imports"], false)
            .map_err(validation)?;
        for row in imports.iter()
            .filter(|row| row.kind == llmlang_spg::unified_imports::ImportType::NativePackage)
        {
            let importer = chain.last().expect("resolution chain").clone();
            // Catalog candidates in ascending snapshot ID order: the state
            // map iterates sorted. An entry without exactly one
            // self-verifying VERSIONS row carries no VersionHash and is no
            // publication under any (package, VersionHash) pair — the empty
            // workspace-base placeholder — so it is never a candidate; every
            // committed and imported snapshot carries the validated row.
            // Plan item 065 (ADR-022 replay leg): a retained receipt entry
            // for this caller and slot resolves ONLY the recorded snapshot
            // with its own rechecks and diagnostics; the fresh enumeration
            // below never runs as a replay fallback. A slot without a
            // recorded entry resolves fresh.
            let slot_key = (current_id.to_owned(), row.library.clone());
            let selected: (&String, &Program) = if let Some(recorded) =
                receipt.and_then(|stored| stored.get(&slot_key))
            {
                (recorded, self.replay_recorded_snapshot(
                    recorded, row, current, &importer)?)
            } else {
                let mut candidates: Vec<(&String, &Program)> = Vec::new();
                for (id, snapshot) in &self.state.snapshots {
                    if !snapshot.unified || snapshot.name != row.library {
                        continue;
                    }
                    let Ok(version_hash) = Self::unified_version_hash(snapshot) else { continue };
                    if row.version.as_deref().is_none_or(|pin| pin == version_hash) {
                        candidates.push((id, snapshot));
                    }
                }
                match candidates.as_slice() {
                    [] => {
                        let pin = row.version.as_deref()
                            .map(|pin| format!(" at {pin}"))
                            .unwrap_or_default();
                        return Err(ServerError::new(
                            "MissingDependency",
                            format!(
                                "unavailable unified package {}{pin} required by {importer}",
                                row.library,
                            ),
                        ));
                    }
                    [(id, snapshot)] => (*id, *snapshot),
                    _ => {
                        let candidates = candidates.iter().map(|(id, _)| id.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        return Err(validation(format!(
                            "ambiguous unified package import {}: candidate snapshots {candidates} required by {importer}",
                            row.library,
                        )));
                    }
                }
            };
            let (id, snapshot) = selected;
            record.insert(slot_key, id.clone());
            if snapshot.manifest.language_version != current.manifest.language_version
                || snapshot.manifest.language_component_registry_digest
                    != current.manifest.language_component_registry_digest
            {
                return Err(ServerError::new(
                    "UnsupportedProfile",
                    format!(
                        "dependency language version differs: {importer} requires {}",
                        current.manifest.language_version,
                    ),
                ));
            }
            let display = format!("package {} at {id}", snapshot.name);
            if chain_ids.contains(id) {
                let chain = chain.join(" -> ");
                return Err(validation(format!(
                    "unified dependency cycle: {chain} -> {display}"
                )));
            }
            if !resolved.insert(id.clone()) {
                // Shared dependency off the current chain: already
                // fully expanded, never traversed twice.
                continue;
            }
            dependencies.insert(id.clone(), snapshot);
            chain_ids.insert(id.clone());
            chain.push(display);
            self.resolve_unified_scope(
                snapshot, id, receipt, record, dependencies, resolved, chain, chain_ids,
            )?;
            chain.truncate(scope);
            chain_ids.remove(id);
        }
        chain.truncate(scope - 1);
        Ok(())
    }

    /// Plan item 065 (ADR-022 replay leg): recheck the recorded snapshot of
    /// one import slot against the caller's current request before the
    /// recorded selection is reused. The recorded snapshot must be available
    /// in the catalog (visibility), be a unified publication that owns the
    /// requested package (ownership), carry the package VersionHash (a
    /// non-publication never replays) equal to the pinned version when the
    /// slot pins one (version) and satisfy the caller's edition (profile).
    /// Any failure rejects the replay with its own diagnostic — the fresh
    /// candidate enumeration never runs as a fallback.
    fn replay_recorded_snapshot<'a>(
        &'a self,
        recorded: &str,
        row: &llmlang_spg::unified_imports::Import,
        current: &Program,
        importer: &str,
    ) -> Result<&'a Program> {
        let library = &row.library;
        let unavailable = |detail: String| {
            ServerError::new(
                "MissingDependency",
                format!("unified replay of {library} required by {importer} failed: {detail}"),
            )
        };
        let mismatch = |detail: String| {
            validation(format!(
                "unified replay of {library} required by {importer} failed: {detail}"
            ))
        };
        let Some(snapshot) = self.state.snapshots.get(recorded) else {
            return Err(unavailable(format!(
                "recorded snapshot {recorded} is no longer in the catalog",
            )));
        };
        if !snapshot.unified {
            return Err(mismatch(format!(
                "recorded snapshot {recorded} is not a unified package",
            )));
        }
        if snapshot.name != *library {
            return Err(mismatch(format!(
                "recorded snapshot {recorded} is package {}",
                snapshot.name,
            )));
        }
        let version_hash = Self::unified_version_hash(snapshot).ok();
        let Some(version_hash) = version_hash else {
            return Err(mismatch(format!(
                "recorded snapshot {recorded} carries no package version",
            )));
        };
        if row.version.as_deref().is_some_and(|pin| pin != version_hash) {
            return Err(mismatch(format!(
                "recorded snapshot {recorded} does not carry the pinned version {}",
                row.version.as_deref().unwrap_or_default(),
            )));
        }
        if snapshot.manifest.language_version != current.manifest.language_version
            || snapshot.manifest.language_component_registry_digest
                != current.manifest.language_component_registry_digest
        {
            return Err(ServerError::new(
                "UnsupportedProfile",
                format!(
                    "unified replay of {library} required by {importer} failed: recorded snapshot {recorded} requires language version {}",
                    snapshot.manifest.language_version,
                ),
            ));
        }
        Ok(snapshot)
    }

    fn dependencies_for_manifest(
        &self,
        manifest: &Manifest,
    ) -> Result<BTreeMap<String, &Program>> {
        let mut dependencies = BTreeMap::new();
        let mut queue: Vec<_> = manifest.dependencies.iter().collect();
        while let Some((name, pin)) = queue.pop() {
            let (id, dependency) = self.dependency(name, pin)?;
            if dependencies.contains_key(id) {
                continue;
            }
            let same_edition = dependency.manifest.language_version == manifest.language_version
                && dependency.manifest.language_component_registry_digest
                    == manifest.language_component_registry_digest;
            let registered_system_package = matches!(
                (name.as_str(), pin.as_str(), id.as_str()),
                ("builtin", "0.3.1", ARCHIVED_BUILTIN_0_3_1)
                    | ("linux.syscalls", "v6.12-2", "ea3ff6587897e4688f9ca4ed397bdcbb8ded83bc959711704b39c7044fc2d363")
                    | ("builtin", "0.3.4", ARCHIVED_BUILTIN_0_3_4)
                    | ("linux.syscalls", "v6.12-5", "25ae0cdbd6c0f51d68de22230ef98190da311dae7fa3c646368cb7719094304e")
                    | ("builtin", "0.3.5", "09113840a7cbe79e84c6dc9b8f5cca2739f75073adbafe1155e7d9d8da368078")
                    | ("linux.syscalls", "v6.12-6", "710de09750836598064226976fb3b3bdc50248c5651629eb7fdca986ba37779e")
            );
            if !same_edition && !(registered_system_package
                && llmlang_spg::supports_legacy_system_dependency(manifest, &dependency.manifest, name, pin))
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
            if dependency.manifest.language_version != package.manifest.language_version {
                package.link_legacy_system_signatures(
                    &dependency.manifest, &dependency.name,
                    dependency.selection.binding_version.as_deref().expect("selected dependency version"),
                    &dependency.tables,
                ).map_err(validation)?;
            }
            for (table, rows) in &dependency.tables {
                // Catalog selections are package-local. Dependencies supply pinned objects.
                if matches!(
                    table.as_str(),
                    "versions" | "bindings" | "exports" | "structure_bindings" | "verification_runs"
                ) {
                    continue;
                }
                for (key, row) in rows {
                    let stored = package
                        .tables
                        .entry(table.clone())
                        .or_default()
                        .entry(key.clone())
                        .or_insert_with(|| row.clone());
                    if stored == row {
                        continue;
                    }
                    // Keep the first package's request and review metadata for equivalent contracts.
                    if table == "contracts"
                        && stored["contract_kind"] == row["contract_kind"]
                        && stored["state_signature"] == row["state_signature"]
                    {
                        continue;
                    }
                    if table == "functions"
                        && llmlang_spg::same_imported_function(stored, row).map_err(validation)?
                    {
                        if stored.get("c_import").is_some() && row.get("c_import").is_none() {
                            *stored = row.clone();
                        }
                        continue;
                    }
                    return Err(conflict(format!("conflicting dependency row {table}/{key}")));
                }
            }
        }
        if program.tables["functions"].values().any(|row| {
            row["function_signature_hash"].as_str().is_some_and(|hash| package.is_legacy_signature(hash))
        }) {
            return Err(validation("local function signature uses a dependency language edition"));
        }
        Ok(package)
    }

    fn validate(&self, program: &Program) -> Result<Package> {
        if program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION
            && program.selection.entry_point.is_some()
        {
            return Err(ServerError::new("UnsupportedProfile", "exact layout functions require the adopting entry-point model"));
        }
        let package = self.combined_package(program)?;
        self.authorize_call_membership(program, &package)?;
        changes::check_identities(&program.package(), &program.selection)?;
        self.validate_native(program, &package)?;
        self.validate_sources(program, &package)?;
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
        self.backend("validate", program, &package, None)?;
        Ok(package)
    }

    fn check_entry_point(program: &Program) -> Result<()> {
        if let Some(entry) = &program.selection.entry_point {
            let function = program.tables["functions"].get(entry)
                .ok_or_else(|| validation("entry point must select a local implementation"))?;
            let signature = program.package().function_signature(function).map_err(validation)?;
            if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
                || signature.typed["safety"] == "unsafe"
            {
                return Err(validation("entry point requires an ordinary synchronous signature without an explicit unsafe requirement"));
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

    /// The content-addressed VersionHash of a unified program: the key of its
    /// exactly one self-verifying VERSIONS row (U-VER-1). The binding version
    /// of a unified program is this content-addressed hash, and the authoring
    /// label only selects the workspace. Several rows cannot be resolved by
    /// any selection policy, so they fail closed instead of guessing the
    /// newest one.
    fn unified_version_hash(program: &Program) -> Result<&str> {
        let mut rows = program.tables["versions"].values();
        let hash = rows.next().and_then(|row| row["version_hash"].as_str())
            .ok_or_else(|| validation("selected binding version is absent from the package"))?;
        if rows.next().is_some() {
            return Err(validation("ambiguous binding version"));
        }
        Ok(hash)
    }

    fn native_catalog(program: &Program) -> Result<native::Catalog> {
        // Plan item 068: a unified program keys its stamped bindings by the
        // content-addressed VersionHash, so no binding-version label is
        // required — the binding metadata discloses the VersionHash as the
        // binding version (the binding version of a unified program IS the
        // content-addressed hash). The historical path still selects the
        // version by its manual label.
        let (version, version_hash) = if program.unified {
            let version_hash = Self::unified_version_hash(program)?.to_owned();
            (version_hash.clone(), version_hash)
        } else {
            let Some(version) = program.selection.binding_version.as_deref() else {
                return Ok(native::Catalog::new());
            };
            let mut versions = program.tables["versions"]
                .values()
                .filter(|row| row["version"] == version);
            let version_hash = versions
                .next()
                .and_then(|row| row["version_hash"].as_str())
                .ok_or_else(|| validation("selected binding version is absent from the package"))?;
            if versions.next().is_some() {
                return Err(validation("ambiguous binding version"));
            }
            (version.to_owned(), version_hash.to_owned())
        };
        let mut catalog = native::Catalog::new();
        let version_key = version_hash.as_str();
        for binding in program.tables["bindings"]
            .values()
            .filter(|row| row["version_hash"] == version_key)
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
            let associated = native::associated_structure(
                &program.manifest.language_version, &program.name, name,
            ).is_some();
            let name = match name.rsplit_once('.') {
                Some((namespace, _))
                    if namespace == program.name
                        || associated
                        || (program.name == "stdlib" && namespace == "stdlib.io") =>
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
                        associated,
                        version: version.clone(),
                        pin: native::InterfacePin {
                            name: name.into(),
                            version_hash: version_hash.clone(),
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
        let mut bindings = native::CallBindings::default();
        for candidate in std::iter::once(program).chain(dependencies.values().copied()) {
            bindings.syscall_contracts.insert(
                &candidate.tables["functions"], &candidate.tables["contract_rules"],
            )?;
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
                bindings.interfaces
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
        let mut atomic_wrappers = BTreeMap::new();
        let mut thread_wrappers = BTreeMap::new();
        for (implementation, function) in &local.tables["functions"] {
            c_abi::import_declaration(package, function)?;
            errno::primitive(package, function, native::LINUX_X86_64)?;
            if let Some(wrapper) = atomic::primitive(package, function, native::LINUX_X86_64)? {
                atomic_wrappers.insert(implementation.as_str(), wrapper.name);
            }
            if let Some(wrapper) = host_thread::primitive(package, function, native::LINUX_X86_64)? {
                thread_wrappers.insert(implementation.as_str(), wrapper.name);
            }
        }
        if matches!(local.manifest.language_version.as_str(),
            llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION | llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION)
        {
            for structure in local.tables["structures"].values() {
                let name = structure["canonical_declaration"]["name"].as_str().unwrap();
                if name.rsplit_once('.').map(|(owner, _)| owner) != Some(program.name.as_str()) {
                    return Err(validation("structure declaration must belong to the package namespace"));
                }
            }
        }
        if let Some(constants) = local.tables.get("constants") {
            llmlang_spg::constant::validate_names(constants.values()).map_err(validation)?;
            for constant in constants.values() {
                let name = constant["name"].as_str().expect("validated constant name");
                if name.rsplit_once('.').map(|(owner, _)| owner) != Some(program.name.as_str()) {
                    return Err(validation("constant declaration must belong to the package namespace"));
                }
            }
        }
        if program.unified {
            // The unified VERSIONS row is self-verifying: the VersionHash
            // re-derivation over the carried selected manifest ran at the
            // shared record validation point, and the stamped-table
            // equality is the check_identities unified branch (U-VER-1 to
            // U-VER-5). There is no historical binding hash.
        } else {
            for (version, row) in &local.tables["versions"] {
                if row["binding_hash"] != changes::binding_identity(&local, version)? {
                    return Err(validation("invalid version binding hash"));
                }
            }
        }
        let mut kinds = BTreeMap::new();
        let main = format!("{}.main", program.name);
        for binding in local.tables["bindings"].values() {
            let implementation = binding["impl_hash"].as_str().unwrap();
            let function = if local.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION {
                local.tables["functions"].get(implementation)
                    .ok_or_else(|| validation("exact-layout function bindings require a local implementation"))?
            } else {
                &package.tables["functions"][implementation]
            };
            if ((binding["arch"] == "" && function["arch"] == "")
                || (binding["os"] == "" && function["os"] == ""))
                && native::requires_platform(&program.name, function)?
            {
                return Err(validation(
                    "platform-specific native implementation requires both an architecture and an OS",
                ));
            }
            let interface_hash = binding["interface_hash"].as_str().unwrap();
            let interface = &local.tables["interfaces"][interface_hash];
            let name = interface["name"].as_str().unwrap();
            let short_name = name.strip_prefix("builtin.").unwrap_or(name);
            let imported_wrapper = if local.tables["functions"].contains_key(implementation) {
                None
            } else {
                atomic::primitive(package, function, native::LINUX_X86_64)?.map(|wrapper| wrapper.name)
            };
            let atomic_wrapper = atomic_wrappers.get(implementation).or(imported_wrapper.as_ref()).map(String::as_str);
            let atomic_interface = program.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                && program.name == BUILTIN && short_name.starts_with("atomic_");
            if (atomic_wrapper.is_some() || atomic_interface)
                && (program.name != BUILTIN || atomic_wrapper != Some(short_name))
            {
                return Err(validation("atomic interfaces require the exact matching builtin wrapper"));
            }
            let thread_wrapper = if local.tables["functions"].contains_key(implementation) {
                thread_wrappers.get(implementation).copied()
            } else {
                host_thread::primitive(package, function, native::LINUX_X86_64)?.map(|wrapper| wrapper.name)
            };
            let thread_interface = program.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                && program.name == BUILTIN && host_thread::interface_name(short_name);
            if (thread_wrapper.is_some() || thread_interface)
                && (program.name != BUILTIN || thread_wrapper != Some(short_name))
            {
                return Err(validation("thread interfaces require the exact matching builtin wrapper"));
            }
            let libc_wrapper = errno::primitive(package, function, native::LINUX_X86_64)?;
            let libc_interface = package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                && program.name == BUILTIN && short_name.starts_with("libc_");
            if (libc_wrapper.is_some() || libc_interface)
                && (program.name != BUILTIN || libc_wrapper.map(|wrapper| wrapper.name()) != Some(short_name))
            {
                return Err(validation("libc interfaces require the exact matching builtin wrapper"));
            }
            let is_main = name == "main" || name == main;
            if is_main && llmlang_spg::is_c_import(function) {
                return Err(validation("ordinary main cannot be a C import"));
            }
            if let Some(export) = program.native_export(interface_hash) {
                if is_main {
                    return Err(validation("ordinary main cannot be a C export"));
                }
                if native::implicit_resource_cleanup(package, function)? {
                    return Err(validation("resource cleanup cannot be a C export"));
                }
                c_abi::check_provider(package, function, export)?;
            }
            let signature = package.function_signature(function).map_err(validation)?;
            let associated_shape = if let Some(structure) = native::associated_structure(
                &program.manifest.language_version, &program.name, name,
            ) {
                let version = binding["version_hash"].as_str().unwrap();
                let scope = llmlang_spg::target_scope(binding).map_err(validation)?;
                let selected = llmlang_spg::structure::select_target(scope, |arch, os| {
                    let mut key = format!("{version}:{structure}");
                    if !arch.is_empty() || !os.is_empty() {
                        key.push_str(&format!(":{arch}:{os}"));
                    }
                    Ok(local.tables["structure_bindings"].get(&key))
                }).map_err(validation)?
                    .and_then(|binding| binding["struct_impl_hash"].as_str())
                    .ok_or_else(|| validation(format!("associated operation {name} requires a selected structure")))?;
                let parameters = signature.typed["parameters"].as_array().expect("canonical parameters");
                let receiver = parameters.first().filter(|parameter| parameter["name"] == "self")
                    .and_then(|parameter| llmlang_spg::structure::receiver_type(&parameter["type"]))
                    .ok_or_else(|| validation(format!("associated operation {name} requires a first self parameter")))?;
                if receiver.0 != selected {
                    return Err(validation(format!("associated operation {name} requires the selected structure revision for self")));
                }
                Some((
                    receiver.1,
                    parameters.iter().skip(1).map(|parameter| parameter["type"].clone()).collect::<Vec<_>>(),
                    signature.typed["result"].clone(),
                ))
            } else {
                None
            };
            let kind = signature.callable_kind();
            let unsafe_call = native::requires_unsafe_call(
                &package.manifest.language_version, &signature.typed, function,
            );
            if is_main
                && (kind != llmlang_spg::CallableKind::Synchronous
                    || signature.typed["safety"] == "unsafe")
            {
                return Err(validation("main requires an ordinary synchronous signature without an explicit unsafe requirement"));
            }
            let shape = (kind, signature.is_movable_fiber(), unsafe_call, associated_shape);
            if kinds.insert((binding["version_hash"].as_str().unwrap(), interface_hash), shape.clone())
                .is_some_and(|previous| previous != shape)
            {
                return Err(validation("target bindings for one interface must preserve callable kind, unsafe requirements and associated operation types"));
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
        Ok(self.native_output_for(
            program, package, target, false, RuntimeProfile::Auto, None,
            #[cfg(test)]
            None,
        )?.0)
    }

    fn native_owners(&self, program: &Program, package: &Package) -> Result<BTreeMap<String, Option<String>>> {
        let mut owners = BTreeMap::new();
        if !package.tables["structures"].is_empty() {
            let dependencies = self.dependency_packages(program)?;
            for candidate in std::iter::once(program).chain(dependencies.values().copied()) {
                for implementation in candidate.tables["functions"].keys() {
                    let owner = owners.entry(implementation.clone()).or_insert_with(|| Some(candidate.name.clone()));
                    if owner.as_deref() != Some(&candidate.name) {
                        *owner = None;
                    }
                }
            }
        }
        Ok(owners)
    }

    #[cfg(test)]
    fn bind_private_movable_handoff(
        &self,
        target: native::Target<'_>,
        request: native::movable_handoff::Request<'_>,
    ) -> Result<native::CheckedMovableLaunch> {
        if target != native::LINUX_X86_64 {
            return Err(validation("private movable handoff requires Linux x86-64"));
        }
        let program = self.state.snapshots.get(&request.expected.snapshot)
            .ok_or_else(|| validation("private movable handoff snapshot is not published or imported"))?;
        let snapshot = snapshot_id(program)?;
        if snapshot != request.expected.snapshot {
            return Err(validation("private movable handoff snapshot pin mismatch"));
        }
        let mut package = self.validate(program)?;
        let (output, _) = self.native_output_for(
            program, &mut package, target, false, RuntimeProfile::Auto, None, None,
        )?;
        let exports = Self::native_catalog(program)?;
        let launcher = exports.get(request.launcher_export)
            .ok_or_else(|| validation("private movable handoff launcher export is absent"))?;
        let bindings = self.native_catalogs(program)?;
        native::bind_checked_movable_launch(&package, output, &bindings, launcher, snapshot, target, request)
    }

    fn native_output_for(
        &self,
        program: &Program,
        package: &mut Package,
        target: native::Target<'_>,
        c_shared: bool,
        runtime_profile: RuntimeProfile,
        pinned_heavy_loop: Option<native::PinnedHeavyLoop<'_>>,
        #[cfg(test)] pinned_probe: Option<native::PinnedProbe<'_>>,
    ) -> Result<(native::Output, Option<String>)> {
        #[cfg(test)]
        if pinned_probe.is_some() && (c_shared || runtime_profile == RuntimeProfile::Independent) {
            return Err(validation("pinned probe requires hosted native lowering"));
        }
        if c_shared && runtime_profile == RuntimeProfile::Independent {
            return Err(ServerError::new(
                "UnsupportedProfile",
                "independent Linux runtime profile requires a native executable",
            ));
        }
        let mut exports = BTreeMap::new();
        let mut declarations = BTreeMap::new();
        let mut missing = None;
        let main = format!("{}.main", program.name);
        for (name, binding) in Self::native_catalog(program)? {
            let declaration = if c_shared {
                let Some(export) = program.native_export(&binding.pin.interface_hash) else { continue };
                Some(llmlang_spg::CExport::from_value(&package.manifest, export).map_err(validation)?)
            } else {
                None
            };
            match binding.select(target, &package.tables["functions"]) {
                Ok((_, implementation)) => {
                    if let Some(declaration) = declaration {
                        declarations.insert(name.clone(), declaration);
                    }
                    exports.insert(name, implementation.into());
                }
                Err(error) if !c_shared && error.code == "MissingImplementation" && name != main => {
                    missing.get_or_insert(error);
                }
                Err(error) => return Err(error),
            }
        }
        if exports.is_empty() {
            if c_shared {
                return Err(invalid("package has no selected C exports"));
            }
            if let Some(error) = missing {
                return Err(error);
            }
        }
        if program.is_archived_builtin_with_retired_simd()? {
            return Err(ServerError::new(
                "MissingImplementation",
                "archived builtin exports retired SIMD providers",
            ));
        }
        let owners = self.native_owners(program, package)?;
        let bindings = self.native_catalogs(program)?;
        let mut output = native::lower(
            &program.name,
            package,
            &exports,
            &bindings,
            &owners,
            target,
            pinned_heavy_loop,
            Some(&self.root),
            #[cfg(test)]
            pinned_probe,
        )?;
        if runtime_profile == RuntimeProfile::Independent {
            output.require_independent_runtime()?;
        }
        // Keep the selected call graph in the build's transient SPG.
        let rows = obligations::rows(package, &output.calls)?;
        obligations::replace(package, rows);
        self.check_graph(package)?;
        let emitted = output
            .calls
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        let mut managed_requirements = BTreeSet::new();
        for &hash in &emitted {
            if native_region::static_admission(package, &package.tables["functions"][hash])?.is_some() {
                managed_requirements.insert(hash);
            }
        }
        let mut total_requirements = BTreeSet::new();
        for hash in &emitted {
            let row = &package.tables["functions"][&hash[..]];
            let total = if unified_source::is_unified_row(package, row) {
                unified_source::is_total_row(package, row)?
            } else {
                scalar_source::is_total_source(package, row)
            };
            if total {
                total_requirements.insert(*hash);
            }
        }
        let generic_requirements = generic_arithmetic::providers(package, &emitted)?;
        let current_errno_contracts = pointer_origin::current_errno_contracts(package);
        let current_errno_requirements = emitted.iter().copied().filter(|hash| {
            let contract = &package.tables["functions"][*hash]["provided_contract_hash"];
            contract.as_str().is_some_and(|hash| current_errno_contracts.contains(hash))
        }).collect::<BTreeSet<_>>();
        let buffer_requirements = sequence_proof::buffer_proof_requirements(package, &emitted);
        let integral_admission = float_verification::integral_admission(package, &output.calls)?;
        let requires_proof = || -> Result<bool> {
            for hash in output.calls.keys() {
                let row = &package.tables["functions"][hash];
                let body = if unified_source::is_unified_row(package, row) {
                    unified_source::scalar_ir(package, row)?
                } else {
                    scalar_source::body(package, row)?.into_owned()
                };
                if scalar_source::requires_narrowing_proof(&body) {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        let needs_existing_proofs = output.requires_state_verification
            || !managed_requirements.is_empty() || !total_requirements.is_empty()
            || !generic_requirements.is_empty() || requires_proof()?;
        let scoped_proof_roots = current_errno_requirements.iter().copied()
            .chain(buffer_requirements.iter().map(|(implementation, _)| *implementation))
            .chain(integral_admission.roots())
            .collect::<BTreeSet<_>>();
        if needs_existing_proofs || !scoped_proof_roots.is_empty() {
            let roots = if needs_existing_proofs { &emitted } else { &scoped_proof_roots };
            let cleanup = native::cleanup_verification::Emission::for_target(
                target, &output, &bindings, &owners,
            );
            let report = self.backend_with_native_cleanup("verify", program, package, Some(roots), cleanup)?;
            let missing_state_evidence = output.requires_state_verification
                && ["state_construction_checks", "state_mutation_checks"].iter().all(|section| {
                    !report["report"][*section].as_array().is_some_and(|checks| !checks.is_empty())
                });
            let missing_managed_evidence = managed_requirements.iter().any(|implementation| {
                !report["report"]["managed_region_checks"].as_array().is_some_and(|checks| checks.iter().any(|check| {
                    check["implementation_hash"] == *implementation && check["status"] == "VERIFIED"
                }))
            });
            let missing_total_evidence = total_requirements.iter().any(|implementation| {
                let report = &report["report"];
                !report["checks"].as_array().is_some_and(|checks| checks.iter().any(|check| {
                    check["body"] == "verified" && check["function"].as_str().is_some_and(|name| {
                        report["identities"][name]["implementation_hash"] == *implementation
                    })
                }))
            });
            let missing_generic_evidence = generic_requirements.iter().any(|implementation| {
                !report["report"]["generic_arithmetic_checks"].as_array().is_some_and(|checks| checks.iter().any(|check| {
                    check["kind"] == "body_conformance" && check["status"] == "VERIFIED"
                        && check["implementation_hash"] == *implementation
                }))
            });
            let missing_errno_evidence = current_errno_requirements.iter().any(|implementation| {
                !report["report"]["pointer_origin_checks"].as_array().is_some_and(|checks| checks.iter().any(|check| {
                    check["implementation_hash"] == *implementation && check["status"] == "VERIFIED"
                        && check["kind"] == "body_conformance"
                }))
            });
            let missing_buffer_evidence = buffer_requirements.iter().any(|(implementation, rule)| {
                !report["report"]["sequence_checks"].as_array().is_some_and(|checks| checks.iter().any(|check| {
                    check["kind"] == "body_conformance" && check["status"] == "VERIFIED"
                        && check["implementation_hash"] == *implementation && check["rule_hash"] == *rule
                }))
            });
            if missing_state_evidence || missing_managed_evidence || missing_generic_evidence
                || missing_total_evidence || missing_buffer_evidence || missing_errno_evidence
                || !integral_admission.verified(&report["report"]) || report["ok"] != true || !matches!(
                report["report"]["status"].as_str(),
                Some("VERIFIED" | "PARTIALLY_VERIFIED")
            ) {
                let failures = verification_report::failures(package, &report["report"])?;
                let message = if !managed_requirements.is_empty() {
                    "managed publication requires a proof before compilation"
                } else if output.requires_state_verification {
                    "record state requires a proof before compilation"
                } else if !total_requirements.is_empty() {
                    "a total scalar body requires a proof before compilation"
                } else if !generic_requirements.is_empty() {
                    "generic arithmetic requires a proof for every fixed integer type before compilation"
                } else if !current_errno_requirements.is_empty() {
                    "current errno access requires a proof before compilation"
                } else if !buffer_requirements.is_empty() {
                    "buffer construction requires a proof before compilation"
                } else {
                    "numeric narrowing requires a proof before compilation"
                };
                return Err(ServerError::new(
                    "VerificationFailed",
                    message,
                )
                .with_verification(json!({"report": report, "failures": failures})));
            }
        }
        let header = if c_shared {
            Some(c_abi::wrap(package, &exports, &declarations, &mut output)?)
        } else {
            None
        };
        Ok((output, header))
    }

    fn validate_sources(&self, program: &Program, package: &Package) -> Result<()> {
        let actual: BTreeMap<_, _> = program.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| row["kind"] == "call_compatibility")
            .map(|(key, row)| (key.clone(), row.clone()))
            .collect();
        if self.call_rows(program, package)? != actual {
            return Err(validation(
                "call obligations disagree with the resolved source",
            ));
        }
        Ok(())
    }

    fn call_rows(&self, program: &Program, package: &Package) -> Result<BTreeMap<String, Value>> {
        let key = self.generator_inputs("llmlang-resolved-calls-input/v1", program, None, None)?;
        let rows = self.call_projections.get_or_generate(key, || {
            run_timing::measure("generator", "resolved call obligations", || self.derive_call_rows(program, package))
        })?;
        Ok((*rows).clone())
    }

    fn derive_call_rows(&self, program: &Program, package: &Package) -> Result<Rows> {
        if program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION {
            return self.exact_call_rows(program, package);
        }
        let catalogs = self.native_catalogs(program)?;
        let (mut calls, package_calls) = obligations::from_ir(&program.package())?;
        for call in calls.values().flatten() {
            if let Some(callee) = package.tables["functions"].get(&call.callee_impl_hash) {
                native::check_direct_target(callee)?;
                let signature = package.function_signature(callee).map_err(validation)?;
                if native::generic_arithmetic(package, callee, &signature.typed).is_some() {
                    return Err(validation("generic checked arithmetic calls require a package binding"));
                }
                if native::requires_unsafe_call(&package.manifest.language_version, &signature.typed, callee) {
                    return Err(validation("calls to unsafe functions require an unsafe block"));
                }
                if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous {
                    return Err(validation("checked scalar calls require a synchronous function"));
                }
                if primitive_contracts::operation(callee, native::LINUX_X86_64)?.is_some() {
                    return Err(validation("source builtins require an interface binding"));
                }
            }
        }
        for (implementation, row) in &program.tables["functions"] {
            let signature = package.function_signature(row).map_err(validation)?;
            let contract = row["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing provided contract"))?;
            if let Some(import) = package.c_import(row).map_err(validation)? {
                if changes::foreign_identity(&signature.typed, import, contract, row.get("c_import").is_some())? != *implementation {
                    return Err(validation("C import implementation identity mismatch"));
                }
                continue;
            }
            // Unified-profile rows: the canonical AST is the only body, so
            // the row identity re-derives through the shared semantic
            // function validation (BodyHash over the envelope bytes and
            // ImplHash over signature, body, provided contract and scope).
            // The call pins already came from the AST through the same
            // converter the compiler consumes. The foreign declaration
            // envelope is a unified row of the same identity rules.
            if unified_source::is_unified_row(package, row)
                || unified_source::is_foreign_row(package, row)
            {
                llmlang_spg::semantic_identity::SemanticFunction::from_row(implementation, row)
                    .map_err(validation)?;
                continue;
            }
            let source = &row["canonical_body"];
            // ADR-073 package-call bodies: identity is the authored source
            // identity and the calls stay provider-unresolved, so no native
            // resolution and no call compatibility obligations apply yet.
            // The caller set is the classification `obligations::from_ir`
            // derived once from the lowered local view (program.package()),
            // never from the merged graph.
            if package_calls.contains_key(implementation) {
                let authored = changes::function_identity(
                    &signature.typed, source, contract,
                    llmlang_spg::target_scope(row).map_err(validation)?,
                )?;
                if authored != *implementation {
                    return Err(validation("function source identity mismatch"));
                }
                continue;
            }
            let authored = changes::function_identity(
                &signature.typed, source, contract, llmlang_spg::target_scope(row).map_err(validation)?,
            )?;
            if scalar_source::supported_signature(package, row) {
                if authored != *implementation {
                    return Err(validation("function source identity mismatch"));
                }
            } else {
                let linked = native::implementation_identity(
                    &program.name,
                    package,
                    row,
                    &catalogs.interfaces[implementation],
                )?;
                if authored != *implementation && linked != *implementation {
                    return Err(validation("function source or interface identity mismatch"));
                }
                calls.insert(
                    implementation.clone(),
                    native::resolved_calls(
                        &program.name,
                        package,
                        row,
                        &catalogs,
                    )?,
                );
            }
        }
        obligations::rows(package, &calls)
    }

    fn exact_call_rows(&self, program: &Program, package: &Package) -> Result<BTreeMap<String, Value>> {
        use llmlang_spg::CallableKind;

        let mut linked = package.clone();
        linked.manifest.dependencies.clear();
        let graph = Graph::from_package(&linked).map_err(validation)?;
        let bindings = self.native_catalogs(program)?;
        let mut calls = BTreeMap::new();
        let mut guarded_results = BTreeSet::new();
        for (implementation, row) in &program.tables["functions"] {
            let signature = package.function_signature(row).map_err(validation)?;
            let target = llmlang_spg::target_scope(row).map_err(validation)?;
            if target != native::LINUX_X86_64 || signature.callable_kind() != CallableKind::Synchronous
                || signature.typed["safety"] == "unsafe" || signature.typed.get("type_parameters").is_some()
                || signature.typed["parameters"].as_array().expect("canonical parameters")
                    .iter().any(|parameter| parameter["name"] == "self")
            {
                return Err(validation("exact field operations require a regular synchronous Linux x86-64 function"));
            }
            let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing provided contract"))?;
            let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing exact-layout function source"))?;
            if changes::function_identity(&signature.typed, &row["canonical_body"], contract, target)? != *implementation {
                return Err(validation("function source identity mismatch"));
            }
            if program.tables["bindings"].values().any(|binding| binding["impl_hash"] == *implementation) {
                let block = syn::parse_str(source).map_err(validation)?;
                if native_exact_body::private_observer(&graph, package, &signature.typed, &block)?.is_some() {
                    return Err(validation("exact state observers require a private implementation"));
                }
            }
            if native_region::lower_exact_static(package, &graph, row)?.is_some() {
                guarded_results.insert(implementation.as_str());
                continue;
            }
            if package.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == contract) {
                return Err(validation("exact-layout function proof rules require a supported body"));
            }
            if native_region::lower_exact_runtime(package, &graph, row, true)?.is_some() {
                continue;
            }
            let catalog = bindings.interfaces.get(implementation)
                .ok_or_else(|| validation("missing exact-layout interface catalog"))?;
            let (_, resolved) = native_exact_body::lower(&graph, package, catalog, &signature.typed, source, true)?;
            if resolved.iter().any(|call| call.binding.is_none() && !program.tables["functions"].contains_key(&call.callee_impl_hash)) {
                return Err(validation("exact state observation requires a local private implementation"));
            }
            if !resolved.is_empty() {
                calls.insert(implementation.clone(), resolved);
            }
        }
        let mut roots = Vec::new();
        for binding in program.tables["bindings"].values().filter(|row| row["arch"] == "x86_64" && row["os"] == "linux") {
            let implementation = binding["impl_hash"].as_str().expect("admitted implementation");
            let interface = binding["interface_hash"].as_str().expect("admitted interface");
            let interface = &program.tables["interfaces"][interface];
            let public = &interface["public_contract_hash"];
            if !guarded_results.contains(implementation)
                && package.tables["contract_rules"].values().any(|rule| &rule["contract_hash"] == public)
            {
                return Err(validation("exact-layout interface proof rules require a supported body"));
            }
            let name = interface["name"].as_str().expect("admitted interface name");
            roots.push((name, implementation));
        }
        native_exact_body::check_reachable_layouts(&graph, package, &bindings, roots)?;
        obligations::rows(package, &calls)
    }

    fn generator_inputs(
        &self, domain: &str, program: &Program, roots: Option<&BTreeSet<&str>>,
        call_rows: Option<&Rows>,
    ) -> Result<String> {
        // Keep pinned snapshot provenance for routes whose dependencies cannot
        // yet be projected narrowly. Run history cannot affect the generator.
        let dependencies = self.dependency_packages(program)?;
        let tables = program.tables.iter().filter(|(table, _)| {
            !matches!(table.as_str(), "verification_runs" | "verification_obligations")
        }).collect::<BTreeMap<_, _>>();
        let calls = call_rows.map(|rows| rows.values()
            .filter(|row| row["kind"] == "call_compatibility").collect::<Vec<_>>());
        hash(&(domain, &program.name, &program.manifest, &program.selection, roots,
            tables, calls, dependencies.keys().collect::<Vec<_>>()))
    }

    fn backend(
        &self,
        action: &str,
        program: &Program,
        package: &Package,
        roots: Option<&BTreeSet<&str>>,
    ) -> Result<Value> {
        self.backend_with_native_cleanup(action, program, package, roots, None)
    }

    fn backend_with_native_cleanup(
        &self,
        action: &str,
        program: &Program,
        package: &Package,
        roots: Option<&BTreeSet<&str>>,
        cleanup: Option<native::cleanup_verification::Emission<'_>>,
    ) -> Result<Value> {
        let stats = (action == "verify" && !cache_stats::active() && cache_stats::journal_enabled())
            .then(cache_stats::Scope::start);
        let (domain, step) = if action == "verify" {
            ("llmlang-backend-obligation-input/v1", "workspace obligations")
        } else {
            ("llmlang-backend-validation-input/v1", "workspace validation obligations")
        };
        let key = self.generator_inputs(domain, program, roots, Some(&package.tables["verification_obligations"]))?;
        let plan = self.verification_plans.get_or_generate(key.clone(), || {
            run_timing::measure("generator", step, || self.prepare_backend(action, program, package, roots))
        })?;
        let history_program = (action == "verify" && roots.is_none()).then_some(program);
        let provider = if history_program.is_some() {
            self.prove_own_cleanup_provider(program, package, &plan.unsupported, &key, None)?
        } else {
            None
        };
        let imported_call = if history_program.is_some() && provider.is_none() {
            self.prove_imported_cleanup_call(program, package, &plan.unsupported)?
        } else {
            None
        };
        // The cached plan is target-independent. Only this scoped check can
        // consume the emitted proof, and the cached refusal stays intact.
        let unsupported = match (cleanup, roots) {
            (Some(emission), Some(roots)) if action == "verify" && plan.unsupported.iter()
                .any(|row| row["kind"] == "structure_cleanup") =>
            {
                match verification_runs::server_digest() {
                    Ok(verifier) => emission.remaining(package, roots, &plan.unsupported, verifier, &key),
                    Err(_) => plan.unsupported.iter().collect(),
                }
            }
            _ => plan.unsupported.iter().filter(|row| {
                provider.as_ref().is_none_or(|proof| !proof.covers(row))
                    && imported_call.as_ref().is_none_or(|proof| !proof.covers(row))
            }).collect(),
        };
        let result = self.check_plan(action, &plan, package, history_program, &unsupported)
            .map(|mut reply| {
                if let Some(proof) = provider {
                    proof.attach(&mut reply);
                }
                if let Some(proof) = imported_call {
                    proof.attach(&mut reply);
                }
                reply
            });
        if let Some(stats) = stats {
            let evidence = result.as_ref().ok().map_or(&Value::Null, |row| &row["report"]);
            cache_stats::journal("build_verification", &stats.report(evidence));
        }
        result
    }

    fn prepare_backend(
        &self,
        action: &str,
        program: &Program,
        package: &Package,
        roots: Option<&BTreeSet<&str>>,
    ) -> Result<VerificationPlan> {
        let version_hash = program.tables["versions"]
            .values()
            .find(|row| row["version"].as_str() == program.selection.binding_version.as_deref())
            .and_then(|row| row["version_hash"].as_str());
        let mut edges = BTreeMap::<&str, Vec<&str>>::new();
        let mut call_pins = BTreeMap::<&str, state_verification::CallPins<'_>>::new();
        for row in package.tables["verification_obligations"].values() {
            if row["kind"] == "call_compatibility" {
                if let (Some(caller), Some(callee)) = (
                    row["caller_impl_hash"].as_str(),
                    row["callee_impl_hash"].as_str(),
                ) {
                    edges.entry(caller).or_default().push(callee);
                    if let Some(required) = row["caller_required_contract_hash"].as_str() {
                        call_pins.entry(caller).or_default().insert((callee, required));
                    }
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
        let generic_providers = generic_arithmetic::providers(package, &checked)?;
        let mut floating_jobs = Vec::new();
        let mut portable_scalar_bodies = BTreeMap::new();
        let mut state_compatibility_jobs = Vec::new();
        let mut state_composition = Value::Null;
        let mut state_construction_jobs = Vec::new();
        let mut record_result_jobs = Vec::new();
        let mut state_mutation_jobs = Vec::new();
        let mut managed_region_jobs = Vec::new();
        let mut concurrency_jobs = Vec::new();
        let mut sequence_checks = Vec::new();
        let mut pointer_origin_checks = Vec::new();
        let mut unsupported = Vec::new();
        let mut no_behavioral_obligations = Vec::new();
        let mut boundaries = primitive_contracts::Boundaries::default();
        let mut syscalls = syscall_contracts::Boundaries::default();
        let mut syscall_checks = Vec::new();
        let mut no_solver_jobs = false;
        let mut platform_premises = Vec::new();
        if action == "validate" {
            let current_errno_contracts = pointer_origin::current_errno_contracts(package);
            for (&hash, checks) in &obligations {
                if let Some(signature) =
                    float_verification::signature(package, &package.tables["functions"][hash])
                {
                    for check in checks
                        .iter()
                        .filter(|check| float_verification::handles(check))
                        .filter(|check| !check["contract_hash"].as_str().is_some_and(|contract|
                            current_errno_contracts.contains(contract)))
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
            }
        }
        if action == "verify" {
            let catalogs = self.native_catalogs(program)?;
            boundaries =
                primitive_contracts::resolve(package, &checked, &edges, native::LINUX_X86_64)?;
            unsupported.append(&mut boundaries.missing);
            let dependencies = self.dependency_packages(program)?;
            let wrappers = std::iter::once(program)
                .chain(dependencies.values().copied())
                .flat_map(|owner| {
                    owner.tables["functions"].iter().filter_map(|(id, function)| {
                        native::is_syscall_wrapper(&owner.name, function).then_some(id.as_str())
                    })
                })
                .collect();
            syscalls = syscall_contracts::resolve(package, &checked, &wrappers, &boundaries, &catalogs.syscall_contracts)?;
            unsupported.append(&mut syscalls.missing);
            let mut rules_by_contract = BTreeMap::<&str, Vec<&Value>>::new();
            for rule in package.tables["contract_rules"].values() {
                if let Some(id) = rule["contract_hash"].as_str() {
                    rules_by_contract.entry(id).or_default().push(rule);
                }
            }
            let mut prefix_proofs = BTreeMap::new();
            for (&implementation, checks) in &obligations {
                let rules = checks.iter().filter_map(|check| {
                    rules_by_contract.get(check["contract_hash"].as_str()?)
                }).flatten();
                let mut has_prefix_rule = false;
                if !rules.into_iter().all(|rule| {
                    let prefix = rule["kind"] == "ensures"
                        && rule["predicate"] == syscall_contracts::READ_PREFIX;
                    has_prefix_rule |= prefix;
                    prefix
                }) || !has_prefix_rule {
                    continue;
                }
                use llmlang_spg::structure::ResourceProfile;
                let premise = syscalls.read_prefix_assumption(implementation)
                    .map(|boundary| (
                        ResourceProfile::LinuxFileDescriptor, "syscall_contract_hash", boundary,
                        proof_platform::Fact::LinuxX86_64Syscall,
                    ))
                    .or_else(|| boundaries.rows.iter().find(|boundary| {
                        boundary["status"] == "ASSUMED"
                            && boundary["target"] == json!({"arch": "aarch64", "os": "macos"})
                            && boundary["primitive"] == "c_import"
                            && boundary["primitive_contract"]["declaration"]["effect"] == "read_prefix"
                            && syscall_contracts::records_call_from(boundary, implementation)
                    }).map(|boundary| (
                        ResourceProfile::DarwinFileDescriptor, "primitive_contract_hash", boundary,
                        proof_platform::Fact::MacosAarch64DescriptorRead,
                    )));
                let Some((profile, premise_kind, native_read, fact)) = premise else { continue };
                if !catalogs.interfaces.get(implementation).is_some_and(|catalog| {
                    native::slice_len_is_intrinsic(&package.manifest.language_version, catalog)
                }) {
                    continue;
                }
                let callees = &edges[implementation];
                let read_id = native_read["implementation_hash"].as_str().expect("read boundary identity");
                let row = &package.tables["functions"][implementation];
                let foreign_calls = if profile == ResourceProfile::DarwinFileDescriptor {
                    native::proof_call_names(&program.name, package, row, &catalogs)?
                } else {
                    BTreeMap::new()
                };
                let read_name = foreign_calls.iter().find_map(|(name, (id, _))| {
                    (id == read_id).then_some(name.as_str())
                });
                let direct_darwin = profile == ResourceProfile::DarwinFileDescriptor
                    && native_read["primitive_contract"]["declaration"]["linkage"] == "system_library";
                if !callees.contains(&read_id) || callees.len() != if direct_darwin { 2 } else { 1 } {
                    continue;
                }
                let (errno_name, errno_boundary) = if direct_darwin {
                    let errno = *callees.iter().find(|&&id| id != read_id).expect("other callee");
                    if !read_prefix::darwin_errno_accessor(package, &package.tables["functions"][errno])? {
                        continue;
                    }
                    let Some(name) = foreign_calls.iter().find_map(|(name, (id, _))| {
                        (id == errno).then_some(name.as_str())
                    }) else { continue };
                    let Some(boundary) = boundaries.rows.iter().find(|boundary| {
                        boundary["primitive"] == "c_import" && boundary["status"] == "ASSUMED"
                            && boundary["implementation_hash"] == errno
                            && syscall_contracts::records_call_from(boundary, implementation)
                    }) else { continue };
                    (Some(name), Some(boundary))
                } else {
                    (None, None)
                };
                let foreign_read = read_name.map(|symbol| read_prefix::DarwinRead { symbol, errno: errno_name });
                if let Some(proof) = read_prefix::check(package, row, profile, foreign_read)? {
                    prefix_proofs.insert(implementation, (proof, premise_kind, native_read, errno_boundary, fact));
                }
            }
            let mut state_checks = BTreeSet::new();
            let state_declarations = llmlang_spg::state_contract::supports_declarations(&program.manifest.language_version);
            if roots.is_none() && state_declarations {
                for (hash, row) in &program.tables["contracts"] {
                    if let Some(signature) = row.get("state_signature") {
                        let rules = rules_by_contract.get(hash.as_str()).into_iter()
                            .flatten().filter(|rule| rule["kind"] == "invariant")
                            .collect::<Vec<_>>();
                        if !rules.is_empty() {
                            state_compatibility_jobs.push(json!({
                                "contract_hash": hash, "signature": signature, "rules": rules,
                            }));
                        }
                    }
                }
                let composed: Vec<_> = program.tables["structures"].iter()
                    .filter(|(_, row)| {
                        let declaration = &row["canonical_declaration"];
                        declaration["parents"].as_array().is_some_and(|parents| !parents.is_empty())
                            || declaration["fields"].as_array().is_some_and(|fields| {
                                fields.iter().any(|field| field["type"].get("struct_impl_hash").is_some())
                            })
                    })
                    .map(|(hash, _)| hash)
                    .collect();
                if !composed.is_empty() {
                    let contracts: BTreeMap<_, _> = package.tables["structures"].iter()
                        .filter_map(|(structure, row)| {
                            let contract = row["contract_hash"].as_str()?;
                            let signature = &package.tables["contracts"][contract]["state_signature"];
                            if signature["compatibility"] != "static" {
                                return None;
                            }
                            let rules = rules_by_contract.get(contract)?.iter()
                                .filter(|rule| rule["kind"] == "invariant")
                                .collect::<Vec<_>>();
                            (!rules.is_empty()).then(|| (structure, json!({
                                "contract_hash": contract, "rules": rules,
                            })))
                        })
                        .collect();
                    if !contracts.is_empty() {
                        state_composition = json!({"roots": composed, "contracts": contracts});
                    }
                }
            }
            for &hash in &checked {
                let row = &package.tables["functions"][hash];
                let Some((domain, revision)) = native_region::static_admission(package, row)? else {
                    continue;
                };
                state_checks.insert(hash);
                let rules = rules_by_contract.get(domain.as_str()).map_or(&[][..], Vec::as_slice);
                if let Some(job) = native_region::static_update_job(package, hash, row, &domain, &revision, rules) {
                    managed_region_jobs.push(job);
                } else {
                    let declaration = if program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION {
                        let layout = package.tables["structure_types"][&revision]["layout_hash"].as_str()
                            .ok_or_else(|| validation("missing managed region layout"))?;
                        package.tables["structure_layouts"][layout]["struct_impl_hash"].as_str()
                            .ok_or_else(|| validation("missing managed region declaration"))?
                    } else {
                        &revision
                    };
                    unsupported.push(json!({
                        "kind": "managed_region_update", "implementation_hash": hash,
                        "struct_impl_hash": declaration, "contract_hash": domain,
                        "reason": "static managed publication requires the exact literal update profile and native state solver",
                    }));
                }
            }
            if program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION
                && !checked.is_empty() && package.tables["structures"].values().any(|row| row.get("contract_hash").is_some())
            {
                let mut linked = package.clone();
                linked.manifest.dependencies.clear();
                let graph = Graph::from_package(&linked).map_err(validation)?;
                for &hash in &checked {
                    let row = &package.tables["functions"][hash];
                    let signature = package.function_signature(row).map_err(validation)?;
                    let Some(block) = row["canonical_body"].as_str().and_then(|source| syn::parse_str(source).ok())
                    else { continue };
                    let construction = if signature.typed["result"].get("type_hash").is_some() {
                        state_verification::exact_construction(&graph, package, &signature.typed, &block)?
                    } else {
                        native_exact_body::closed_observation(&graph, package, &signature.typed, &block)?
                            .map(|observation| observation.construction)
                    };
                    if let Some(construction) = construction {
                        state_construction_jobs.extend(construction.jobs(hash));
                        state_checks.insert(hash);
                    }
                }
            }
            if program.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
                // A behavioral proof can depend on cleanup in its callees.
                let mut cleanup_scope = BTreeSet::new();
                let mut pending = obligations.keys().copied().collect::<Vec<_>>();
                while let Some(hash) = pending.pop() {
                    if cleanup_scope.insert(hash) {
                        pending.extend(edges.get(hash).into_iter().flatten().copied());
                    }
                }
                let mut modeled = Vec::new();
                let mut modeled_calls = BTreeMap::<&str, BTreeSet<(String, String)>>::new();
                for &hash in &checked {
                    let checks = verification_report::structure_checks(
                        package, hash, &rules_by_contract,
                    )?;
                    if (cleanup_scope.contains(hash) && !prefix_proofs.contains_key(hash)) || !checks.is_empty() {
                        let row = &package.tables["functions"][hash];
                        let signature = package.function_signature(row).map_err(validation)?;
                        let mut records = native_record::Reachable::default();
                        records.add_signature(&signature.typed);
                        if let Some(source) = row["canonical_body"].as_str() {
                            records.add_source(source)?;
                        }
                        for structure in records.cleanup_records(package)? {
                            state_checks.insert(hash);
                            unsupported.push(json!({
                                "kind": "structure_cleanup",
                                "implementation_hash": hash,
                                "struct_impl_hash": structure,
                                "reason": "the verifier cannot model implicit structure cleanup",
                            }));
                        }
                    }
                    if !checks.is_empty() {
                        state_checks.insert(hash);
                        if let Some(jobs) = state_verification::composed_construction(
                            package, hash, &checks, &rules_by_contract,
                        )? {
                            state_construction_jobs.extend(jobs);
                            modeled.push((hash, checks));
                            continue;
                        }
                        let composed = match state_verification::composed_observation(
                            package, hash, &checks, &rules_by_contract, call_pins.get(hash),
                        )? {
                            Some(job) => Some(job),
                            None => state_verification::composed_mutation(
                                package, hash, &checks, &rules_by_contract, call_pins.get(hash),
                            )?,
                        };
                        if let Some(job) = composed {
                            let mutation = &job["composed_mutation"];
                            let calls = mutation.get("observe").or_else(|| mutation.get("exclusive_call"))
                                .into_iter().chain(mutation["observations"].as_array().into_iter().flatten());
                            for call in calls {
                                let callee = call["callee_impl_hash"].as_str().expect("exact callee pin");
                                let required = call["required_contract_hash"].as_str().expect("exact contract pin");
                                modeled_calls.entry(hash).or_default().insert((callee.into(), required.into()));
                            }
                            state_mutation_jobs.push(job);
                            modeled.push((hash, checks));
                            continue;
                        }
                        if let Some(body) = state_verification::extract(package, hash, &checks, call_pins.get(hash))? {
                            let structure = &checks[0]["struct_impl_hash"];
                            let contract = checks[0]["contract_hash"].as_str().expect("state contract pin");
                            let mut job = json!({
                                "implementation_hash": hash, "struct_impl_hash": structure,
                                "contract_hash": contract,
                                "signature": package.tables["contracts"][contract]["state_signature"],
                                "rules": rules_by_contract[contract],
                            });
                            match body {
                                state_verification::Body::Construction(construction) => {
                                    job["construction"] = construction;
                                    state_construction_jobs.push(job);
                                }
                                state_verification::Body::Mutation(mutation) => {
                                    for step in mutation["steps"].as_array().into_iter().flatten() {
                                        let Some(call) = step.get("observe").or_else(|| step.get("exclusive_call")) else {
                                            continue;
                                        };
                                        if let (Some(callee), Some(required)) = (
                                            call["callee_impl_hash"].as_str(),
                                            call["required_contract_hash"].as_str(),
                                        ) {
                                            modeled_calls.entry(hash).or_default().insert((callee.into(), required.into()));
                                        }
                                    }
                                    job["mutation"] = mutation;
                                    state_mutation_jobs.push(job);
                                }
                            }
                            modeled.push((hash, checks));
                        } else {
                            unsupported.extend(checks);
                        }
                    }
                }
                // Contracted-state calls can proceed when their exact call sites are modeled.
                for (callee, checks) in modeled {
                    for (&caller, callees) in &edges {
                        if !checked.contains(caller) || !callees.contains(&callee) {
                            continue;
                        }
                        let calls = modeled_calls.get(caller);
                        let mut requirements = call_pins.get(caller).into_iter().flatten()
                            .filter_map(|&(hash, contract)| (hash == callee).then_some(contract)).peekable();
                        let missing: Vec<_> = if requirements.peek().is_none() {
                            vec![None]
                        } else {
                            requirements.filter(|&contract| !calls.is_some_and(|calls| {
                                calls.iter().any(|(hash, required)| hash == callee && required == contract)
                            })).map(Some).collect()
                        };
                        if missing.is_empty() {
                            continue;
                        }
                        state_checks.insert(caller);
                        for required in missing {
                            for check in &checks {
                                let mut check = check.clone();
                                check["implementation_hash"] = json!(caller);
                                check["callee_impl_hash"] = json!(callee);
                                if let Some(contract) = required {
                                    check["required_contract_hash"] = json!(contract);
                                }
                                check["reason"] = json!("the verifier cannot track contracted state across this call");
                                unsupported.push(check);
                            }
                        }
                    }
                }
            }
            for &hash in &checked {
                let row = &package.tables["functions"][hash];
                if let Some(body) = scalar_source::portable_interface_body(&program.name, package, row, &catalogs) {
                    let body = if obligations.contains_key(hash) { Ok(body?) } else { body };
                    portable_scalar_bodies.insert(hash, body);
                }
            }
            let mut proof_scope = BTreeSet::new();
            let mut pending = Vec::new();
            for (&hash, checks) in &obligations {
                if generic_providers.contains(hash) {
                    continue;
                }
                let row = &package.tables["functions"][hash];
                let dependencies = boundaries.dependencies.get(hash);
                if dependencies.is_none() && (portable_scalar_bodies.contains_key(hash)
                    || scalar_source::supported_signature(package, row))
                {
                    pending.push(hash);
                    continue;
                }
                let float_signature = dependencies
                    .is_none_or(|primitives| {
                        primitives.iter().all(|id| boundaries.floating_models.contains_key(id))
                    })
                    .then(|| float_verification::signature(package, row))
                    .flatten();
                for mut check in checks.iter().cloned() {
                    let rules = check["contract_hash"].as_str()
                        .and_then(|id| rules_by_contract.get(id))
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    if let Some((proof, premise_kind, native_read, errno_boundary, fact)) = prefix_proofs.get(hash) {
                        platform_premises.extend(proof_platform::Premise::from_check(hash, &check, *fact));
                        if let Some(rule) = rules.first() {
                            check["implementation_hash"] = json!(hash);
                            check["rule_hash"] = rule["rule_hash"].clone();
                            check["predicate"] = json!(syscall_contracts::READ_PREFIX);
                            check[*premise_kind] = native_read[*premise_kind].clone();
                            if let Some(boundary) = errno_boundary {
                                check["errno_primitive_contract_hash"] = boundary["primitive_contract_hash"].clone();
                            }
                            match proof {
                                read_prefix::Proof::Proved => {
                                    check["status"] = json!("PROVED_UNDER_ASSUMPTION");
                                }
                                read_prefix::Proof::WritesSuffix { value } => {
                                    check["status"] = json!("REJECTED");
                                    check["counterexample"] = json!({
                                        "dst_len": 2, "bytes_read": 1, "index": 1,
                                        "value_before": u8::from(*value == 0), "value_after": value,
                                    });
                                }
                            }
                            syscall_checks.push(check);
                        }
                    } else if let Some(job) = sequence_proof::job(
                        package, hash, &check, rules, &boundaries,
                        catalogs.interfaces.get(hash).map(std::sync::Arc::as_ref),
                    )? {
                        sequence_checks.push(job);
                    } else if let Some(job) = (dependencies.is_none())
                        .then(|| record_result::job(package, hash, &check, rules)).transpose()?.flatten()
                    {
                        record_result_jobs.push(job);
                    } else if let Some(evidence) = pointer_origin::check(package, hash, &check, rules, &boundaries)? {
                        if evidence.get("primitive_assumptions").is_some() {
                            platform_premises.extend(proof_platform::Premise::from_check(
                                hash, &check, proof_platform::Fact::LinuxX86_64ErrnoStorage,
                            ));
                        }
                        pointer_origin_checks.push(evidence);
                    } else if let Some(evidence) = syscalls.check(hash, rules, &check)? {
                        platform_premises.extend(proof_platform::Premise::from_check(
                            hash, &check, proof_platform::Fact::LinuxX86_64Syscall,
                        ));
                        syscall_checks.push(evidence);
                    } else if let Some(job) = catalogs.interfaces.get(hash).and_then(|catalog| {
                        concurrency_verification::job(package, hash, &check, rules, &boundaries, catalog)
                    }) {
                        concurrency_jobs.push(job);
                    } else if let Some(signature) = float_signature
                        .as_ref()
                        .filter(|_| float_verification::handles(&check))
                    {
                        floating_jobs.push(float_verification::job(
                            package,
                            hash,
                            signature.clone(),
                            &check,
                            Some((&program.name, &catalogs, &boundaries.floating_models)),
                        )?);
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
                let row = &package.tables["functions"][hash];
                let body = if unified_source::is_unified_row(package, row) {
                    unified_source::scalar_ir(package, row)?
                } else {
                    scalar_source::body(package, row)?.into_owned()
                };
                let kind = if scalar_source::is_total_source(package, row)
                    || unified_source::is_total_row(package, row).unwrap_or(false)
                {
                    "total_scalar"
                } else if scalar_source::requires_narrowing_proof(&body) {
                    "narrowing_range"
                } else {
                    continue;
                };
                if let Some(primitives) = boundaries.dependencies.get(hash) {
                    unsupported.push(json!({
                        "kind": kind,
                        "implementation_hash": hash,
                        "contract_hash": package.tables["functions"][hash]["provided_contract_hash"],
                        "primitive_implementation_hashes": primitives,
                        "reason": "the integer verifier cannot use native primitive contracts",
                    }));
                } else {
                    pending.push(hash);
                }
            }
            // A proof can also depend on a callee whose own contract has no rules.
            while let Some(hash) = pending.pop() {
                if proof_scope.insert(hash) {
                    pending.extend(edges.get(hash).into_iter().flatten().copied());
                }
            }
            no_behavioral_obligations.extend(checked.iter().copied().filter(|hash| {
                !obligations.contains_key(hash)
                    && !generic_providers.contains(hash)
                    && !proof_scope.contains(hash)
                    && !state_checks.contains(hash)
                    && !boundaries.dependencies.contains_key(hash)
            }));
            checked = proof_scope;
            for (hash, row) in &program.tables["contracts"] {
                // Earlier editions do not admit typed state declarations.
                if roots.is_none()
                    && !state_declarations
                    && row["contract_kind"] != "function"
                    && program.tables["contract_rules"]
                        .values()
                        .any(|rule| rule["contract_hash"] == *hash)
                {
                    unsupported.push(json!({
                        "kind": "state_contract", "contract_hash": hash,
                        "reason": "state contract verification is unavailable",
                    }));
                }
            }
            no_solver_jobs = checked.is_empty() && generic_providers.is_empty() && floating_jobs.is_empty()
                && state_compatibility_jobs.is_empty() && state_composition.is_null()
                && state_construction_jobs.is_empty() && record_result_jobs.is_empty()
                && state_mutation_jobs.is_empty() && managed_region_jobs.is_empty()
                && concurrency_jobs.is_empty();
        }
        let mut tables = package.tables.clone();
        tables
            .get_mut("functions")
            .unwrap()
            .retain(|id, _| checked.contains(id.as_str()));
        for hash in checked {
            let row = &package.tables["functions"][hash];
            // Unified-profile rows lower through the one AST→scalar-IR
            // converter of the unified body path: the verified IR is derived
            // from the same canonical AST the compiler consumes, so the
            // verified AST is the compiled AST (plan item 038).
            let (body, premises) = if unified_source::is_unified_row(package, row) {
                // A unified hosted main has no scalar proof signature; like
                // the historical path, the main row stays out of the scalar
                // program.
                match scalar_source::proof_signature(package, row) {
                    Ok(_) => (unified_source::scalar_ir(package, row)?, Vec::new()),
                    Err(_) => {
                        tables.get_mut("functions").unwrap().remove(hash);
                        continue;
                    }
                }
            } else if let Some(body) = portable_scalar_bodies.remove(hash) {
                (body?, Vec::new())
            } else if scalar_source::supported_signature(package, row) {
                let (body, premises) = scalar_source::proof_body(package, row)?;
                (body.into_owned(), premises)
            } else {
                tables.get_mut("functions").unwrap().remove(hash);
                continue;
            };
            let view = tables.get_mut("functions").unwrap().get_mut(hash).unwrap();
            view["canonical_body"] = body;
            if !premises.is_empty() {
                view["platform_premises"] = json!(premises);
                if action == "verify" {
                    platform_premises.push(proof_platform::Premise {
                        implementation: hash.into(),
                        contract: row["provided_contract_hash"].as_str().expect("provided contract").into(),
                        fact: proof_platform::Fact::LinuxX86_64RecordLayout,
                    });
                }
            }
            if scalar_source::is_total_source(package, row)
                || unified_source::is_total_row(package, row).unwrap_or(false)
            {
                view["scalar_total"] = json!(true);
            }
            view["typed_signature"] = scalar_source::proof_signature(package, row)
                .map_err(validation)?.typed;
            if scalar_source::is_overflow_option(package, row) {
                view["scalar_overflow_option"] = json!(true);
            }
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
                row["kind"] == "call_compatibility" && row["caller_impl_hash"]
                    .as_str()
                    .is_some_and(|id| reachable.contains(id))
            });
        tables.get_mut("verification_runs").unwrap().clear();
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
        let generic_projection = generic_arithmetic::specialize(package, &generic_providers, &mut tables)?;
        tables.retain(|table, _| matches!(table.as_str(),
            "functions" | "interfaces" | "contracts" | "contract_rules" | "bindings"
            | "verification_obligations" | "structures"
        ));
        let request = json!({
            "action": action,
            "package": {"manifest": package.manifest, "tables": tables},
            "entry_impl_hash": entry,
            "version_hash": version_hash,
            "floating_jobs": floating_jobs,
            "state_compatibility_jobs": state_compatibility_jobs,
            "state_composition": state_composition,
            "state_construction_jobs": state_construction_jobs,
            "record_result_jobs": record_result_jobs,
            "state_mutation_jobs": state_mutation_jobs,
            "managed_region_jobs": managed_region_jobs,
            "concurrency_jobs": concurrency_jobs,
        });
        Ok(VerificationPlan {
            request, generic_projection,
            no_behavioral_obligations: no_behavioral_obligations.into_iter().map(str::to_owned).collect(),
            unsupported, primitive_boundaries: boundaries.rows,
            syscall_boundaries: syscalls.rows, syscall_checks, sequence_checks,
            pointer_origin_checks, no_solver_jobs, platform_premises,
        })
    }

    fn check_plan(
        &self, action: &str, plan: &VerificationPlan, package: &Package,
        history_program: Option<&Program>,
        unsupported: &[&Value],
    ) -> Result<Value> {
        let mut platform_refusals = Vec::new();
        for premise in &plan.platform_premises {
            platform_refusals.extend(premise.refusal(package)?);
        }
        if !platform_refusals.is_empty() {
            return Ok(json!({
                "ok": false, "message": "function scope does not admit a required platform premise",
                "report": {"status": "UNSUPPORTED", "checks": [], "unsupported": platform_refusals},
            }));
        }
        let uses_run_history = !plan.sequence_checks.is_empty()
            || plan.request["state_construction_jobs"].as_array().is_some_and(|jobs| !jobs.is_empty());
        let history = history_program.filter(|_| uses_run_history)
            .map(|program| verification_runs::History::open(self, program)).transpose()?;
        let mut sequence_checks = plan.sequence_checks.clone();
        if !sequence_checks.is_empty() {
            self.with_z3_solver(|solver| sequence_proof::solve(
                &mut sequence_checks, solver, &self.root.join("proof-cache"),
                &plan.request["package"]["manifest"], history.as_ref(),
            ))?;
        }
        if plan.no_solver_jobs {
            let mut reply = if unsupported.is_empty() {
                let status = if plan.primitive_boundaries.is_empty() {
                    "NO_OBLIGATIONS"
                } else {
                    "ASSUMPTIONS_RECORDED"
                };
                json!({"ok": true, "report": {"status": status, "checks": [],
                    "no_behavioral_obligations": plan.no_behavioral_obligations,
                    "primitive_boundaries": plan.primitive_boundaries}})
            } else {
                json!({"ok": false, "message": "required obligations are unsupported",
                    "report": {"status": "UNSUPPORTED", "checks": [], "unsupported": unsupported,
                    "no_behavioral_obligations": plan.no_behavioral_obligations,
                    "primitive_boundaries": plan.primitive_boundaries}})
            };
            syscall_contracts::attach(&plan.syscall_boundaries, &mut reply, &plan.syscall_checks);
            sequence_proof::attach(&mut reply, sequence_checks);
            pointer_origin::attach(&mut reply, plan.pointer_origin_checks.clone());
            return Ok(reply);
        }
        let mut request = plan.request.clone();
        if action == "verify" {
            request["proof_cache"] = json!({
                "directory": self.root.join("proof-cache"),
                "server_digest": verification_runs::server_digest()?,
            });
        }
        let solve = |floating_request: Value| {
            if action == "validate" {
                floating_native::run(&floating_request, None, &self.public_float_queries)
            } else {
                self.with_z3_solver(|solver| floating_native::run(&floating_request, Some(solver), &self.public_float_queries))
            }
        };
        let mut reply = match scalar_backend::handle(&request, &self.scalar_projections, &self.boogie_queries, solve, || self.check_state(&request, history.as_ref())) {
            Err(error) if error.code == "ValidationFailed" => json!({
                "ok": false, "code": error.code, "message": error.message,
            }),
            result => result?,
        };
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
            plan.generic_projection.aggregate(&mut reply);
            if reply["ok"] == true && request["concurrency_jobs"].as_array().is_some_and(|jobs| !jobs.is_empty())
                && reply["report"]["concurrency_checks"].as_array().is_none_or(|checks| {
                    checks.len() != request["concurrency_jobs"].as_array().unwrap().len()
                        || checks.iter().any(|check| check["status"] != "VERIFIED")
                })
            {
                return Err(ServerError::new("ToolError", "backend omitted required concurrency proofs"));
            }
            if reply["ok"] == true && request["record_result_jobs"].as_array().is_some_and(|jobs| !jobs.is_empty())
                && reply["report"]["record_result_checks"].as_array().is_none_or(|checks| {
                    checks.len() != request["record_result_jobs"].as_array().unwrap().len()
                        || checks.iter().any(|check| check["status"] != "VERIFIED")
                })
            {
                return Err(ServerError::new("ToolError", "backend omitted required record result proofs"));
            }
            if reply["ok"] == true && request["managed_region_jobs"].as_array().into_iter().flatten().any(|job| {
                !reply["report"]["managed_region_checks"].as_array().is_some_and(|checks| {
                    checks.iter().filter(|check| check["implementation_hash"] == job["implementation_hash"]
                        && check["status"] == "VERIFIED").count()
                    == managed_boundary_count(job)
                })
            }) {
                return Err(ServerError::new("ToolError", "backend omitted required managed publication proofs"));
            }
            reply["report"]["no_behavioral_obligations"] = json!(plan.no_behavioral_obligations);
            if !unsupported.is_empty() {
                reply["report"]["unsupported"] = json!(unsupported);
                if reply["ok"] == true {
                    reply["ok"] = json!(false);
                    reply["report"]["status"] = json!("UNSUPPORTED");
                    reply["message"] = json!("required obligations are unsupported");
                }
            } else if reply["ok"] == true && !plan.primitive_boundaries.is_empty() {
                reply["report"]["status"] = json!("PARTIALLY_VERIFIED");
            }
            reply["report"]["primitive_boundaries"] = json!(plan.primitive_boundaries);
            syscall_contracts::attach(&plan.syscall_boundaries, &mut reply, &plan.syscall_checks);
            sequence_proof::attach(&mut reply, sequence_checks);
            pointer_origin::attach(&mut reply, plan.pointer_origin_checks.clone());
        }
        Ok(reply)
    }

    fn check_state(&self, request: &Value, history: Option<&verification_runs::History<'_>>) -> Result<Value> {
        self.with_z3_solver(|solver| state_solver::evaluate(request, solver, &self.state_compositions, history))
    }

    fn with_z3_solver<T>(&self, operation: impl FnOnce(&mut z3_solver::Solver) -> Result<T>) -> Result<T> {
        let mut state = self.state_solver.lock()
            .map_err(|_| ServerError::new("ToolError", "state solver lock failed"))?;
        if state.as_ref().is_none_or(|solver| solver.stopped() || solver.toolchain_changed()) {
            *state = Some(run_timing::measure("backend-detail", "initialize Z3 solver", z3_solver::Solver::spawn)?);
        }
        let result = operation(state.as_mut().expect("initialized Z3 solver"));
        if result.is_err() {
            *state = None;
        }
        result
    }

    /// Plan item 070 (ADR-073): compare the workspace's previous (base)
    /// snapshot with the candidate workspace and report every added, removed
    /// and changed `native_package` IMPORTS pin. Detection runs through the
    /// existing `llmlang_spg::unified_imports::changed_package_pins`
    /// primitive over the parsed IMPORTS rows; the added/removed/changed
    /// classification is the per-library declared-slot presence check across
    /// the two sides. The primitive reports a library whenever its declared
    /// row or its selected version differs, so every reported library falls
    /// into exactly one bucket: a slot that appears is added (pinned or
    /// still unpinned), a slot that disappears is removed, and a slot
    /// declared on both sides changed its pin state (unpinned -> pinned,
    /// pinned -> unpinned, or one pinned version -> another). A slot absent
    /// from both sides is never reported — its map entries compare equal —
    /// and if that invariant ever broke, the diagnostic reports itself
    /// unavailable instead of guessing a bucket. The result is
    /// diagnostic-only report data beside the publication projection: it
    /// never fails the revision, never enters a publication path and never
    /// changes a wire identity. Historical candidates keep their label paths
    /// and carry no pin diagnostic.
    fn changed_package_pins_diagnostic(
        &self,
        workspace: &Workspace,
        candidate: &Program,
    ) -> Option<Value> {
        if !candidate.unified {
            return None;
        }
        let unavailable = |reason: String| Some(json!({"available": false, "reason": reason}));
        let Some(previous) = self.state.snapshots.get(&workspace.base_snapshot) else {
            return unavailable(
                "the workspace base snapshot is not in the publication catalog".into(),
            );
        };
        if !previous.unified {
            // A unified candidate over a historical base has no IMPORTS
            // comparison; the historical label paths stay unchanged.
            return None;
        }
        let imports = |program: &Program| -> Result<Vec<llmlang_spg::unified_imports::Import>> {
            llmlang_spg::unified_imports::from_rows(&program.tables["imports"], false)
                .map_err(validation)
        };
        let (before, after) = match (imports(previous), imports(candidate)) {
            (Ok(before), Ok(after)) => (before, after),
            (Err(error), _) | (_, Err(error)) => return unavailable(error.message),
        };
        let changed = match llmlang_spg::unified_imports::changed_package_pins(&before, &after) {
            Ok(changed) => changed,
            Err(error) => return unavailable(error.to_string()),
        };
        // One native-package slot per library: `None` is the row's absence,
        // `Some` carries the row's own version (an unpinned row is present
        // without a version), so an added or removed unpinned row is
        // distinguishable from an unchanged absent row.
        let native_slot = |rows: &[llmlang_spg::unified_imports::Import], library: &str| rows
            .iter()
            .find(|row| row.library == library
                && row.kind == llmlang_spg::unified_imports::ImportType::NativePackage)
            .map(|row| row.version.clone());
        let mut added = BTreeSet::new();
        let mut removed = BTreeSet::new();
        let mut changed_pins = BTreeSet::new();
        for library in changed {
            match (native_slot(&before, &library), native_slot(&after, &library)) {
                (None, Some(_)) => { added.insert(library); }
                (Some(_), None) => { removed.insert(library); }
                (Some(_), Some(_)) => { changed_pins.insert(library); }
                (None, None) => return unavailable(format!(
                    "the pins primitive reported {library} without a declared slot on either side",
                )),
            }
        }
        Some(json!({
            "available": true,
            "added": added.into_iter().collect::<Vec<_>>(),
            "removed": removed.into_iter().collect::<Vec<_>>(),
            "changed": changed_pins.into_iter().collect::<Vec<_>>(),
        }))
    }

    fn verify_revision(&self, args: &RevisionInput) -> Result<RevisionVerification> {
        let stats = cache_stats::Scope::start();
        let workspace = self.checked_workspace(args)?;
        let program = &workspace.program;
        let package = self.validate(program)?;
        // Publication closure gate: experimental opt-in only; one shared
        // implementation with the commit gate.
        run_timing::measure("mcp-stage", "verify_revision/publication gate", || {
            publication::check_revision(self, program)
        })?;
        // Diagnostic-only ADR-075 publication projection: reported in the
        // verify response, never written to the wire or any publication path.
        let publication = run_timing::measure(
            "mcp-stage", "verify_revision/publication projection",
            || Ok::<_, ServerError>(publication::diagnostic(self, program)),
        )?;
        // Plan item 070 (ADR-073): diagnostic-only comparison of the previous
        // (base) snapshot and the candidate workspace — the added, removed and
        // changed package import pins are detected automatically through the
        // existing changed_package_pins primitive and reported beside the
        // publication projection. Never on the wire, never a publication path.
        let changed_pins = run_timing::measure(
            "mcp-stage", "verify_revision/changed package pins",
            || Ok::<_, ServerError>(self.changed_package_pins_diagnostic(workspace, program)),
        )?;
        let portable = self.verify_portable_call(program, &package)?;
        let mut report = match &portable {
            Some(attempt) => json!({"report": attempt.caller_report}),
            None => self.backend("verify", program, &package, None)?,
        };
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
        let failures = if portable.is_none() {
            verification_report::failures(&package, &report["report"])?
        } else {
            Vec::new()
        };
        let cache_stats = stats.report(&report["report"]);
        let mut response = json!({
            "cache_stats": cache_stats,
            "workspace_id": args.workspace_id,
            "revision": args.expected_revision,
            "publication_projection": publication,
            "report": report,
            "failures": failures,
        });
        if let Some(pins) = changed_pins {
            response["changed_package_pins"] = pins;
        }
        Ok(RevisionVerification { portable, response })
    }

    fn commit(&mut self, args: RevisionInput) -> Result<Value> {
        let mut workspace = run_timing::measure("mcp-stage", "commit_workspace/clone candidate", || {
            Ok::<_, ServerError>(self.checked_workspace(&args)?.clone())
        })?;
        let program = &workspace.program;
        // Plan item 068: a unified publication is content-addressed — the
        // Snapshot ID and VersionHash are computed from the selection
        // itself, so the binding-version label is optional alias data kept
        // only for the historical resolver and human-readable listings. The
        // historical API keeps the manual label requirement.
        let version = program.selection.binding_version.clone();
        match version.as_deref() {
            Some(label) => safe_name(label)?,
            None if program.unified => {}
            None => return Err(invalid("select a binding version first")),
        }
        let constants_only = program.tables["functions"].is_empty()
            && program.tables.get("constants").is_some_and(|rows| !rows.is_empty());
        let structures_only = program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION
            && !program.tables["structure_bindings"].is_empty();
        if program.tables["bindings"].is_empty() && program.selection.entry_point.is_none()
            && !constants_only && !structures_only
        {
            return Err(validation("package must select an export or entry point"));
        }
        run_timing::measure("mcp-stage", "commit_workspace/check provisional identity", || {
            self.check_binding_version(program, &snapshot_id(program)?)
        })?;
        let verification = run_timing::measure("mcp-stage", "commit_workspace/verify revision", || {
            self.verify_revision(&args)
        })?;
        cache_stats::journal("commit_workspace", &verification.response["cache_stats"]);
        let verification = run_timing::measure("mcp-stage", "commit_workspace/record verification history", || {
            verification.record(self, &mut workspace.program)
        })?;
        workspace.reports.insert(args.expected_revision, verification.clone());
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
            let next = run_timing::measure("mcp-stage", "commit_workspace/stage rejected state", || -> Result<_> {
                let mut next = self.state.clone();
                next.workspaces.insert(args.workspace_id, workspace);
                Ok(next)
            })?;
            run_timing::measure("mcp-stage", "commit_workspace/persist rejected state", || self.store(next))?;
            return Err(ServerError::new(
                "VerificationFailed",
                report["message"]
                    .as_str()
                    .unwrap_or("required verification failed"),
            )
            .with_verification(verification));
        }
        let program = &workspace.program;
        // The publication closure gate runs once more on the current
        // candidate before anything is resolved or written: a candidate that
        // changed after the verify, or whose membership stopped closing,
        // fails here and the commit stays a no-op — the previous committed
        // snapshot remains untouched and nothing is published.
        run_timing::measure("mcp-stage", "commit_workspace/publication gate", || {
            publication::check_revision(self, program)
        })?;
        // Plan item 067: hold the publication gate across the whole
        // resolve-to-store section, so concurrent publications — identical
        // or different selections — never interleave inside it: the
        // collision checks, the reuse decision, the atomic rename and the
        // state persist each observe one catalog generation. The guard is
        // released when the commit returns.
        let publication = std::sync::Arc::clone(&self.publication);
        let _publication = publication.lock().unwrap();
        let (id, path, reused) = run_timing::measure(
            "mcp-stage", "commit_workspace/resolve publication", || -> Result<_> {
                let id = snapshot_id(program)?;
                self.check_binding_version(program, &id)?;
                self.check_version_hash_integrity(program, &id)?;
                let path = self.package_path(program)?;
                if !path.exists() {
                    return Ok((id, path, false));
                }
                // Plan item 064: a unified destination follows the Snapshot
                // ID, so republishing identical content reuses the published
                // package (022: a duplicate Snapshot ID is reused only when
                // the canonical snapshot matches). Any other destination
                // occupant stays a conflict, and a historical destination is
                // never reused.
                if !program.unified {
                    return Err(conflict("package destination already exists"));
                }
                let metadata: PackageMetadata = read_json(&path.join("package.json"))?;
                if metadata.snapshot_id != id {
                    return Err(conflict("package destination already exists"));
                }
                let package = llmlang_spg::load(&path, VERSIONS, LoadOptions::default())
                    .map_err(validation)?;
                if package != program.package() {
                    return Err(validation("published package differs from the candidate"));
                }
                Ok((id, path, true))
            },
        )?;
        // Plan item 068: a unified publication computes its identifiers —
        // the VersionHash is stamped into the VERSIONS row by authoring and
        // re-derived here, so the response can carry it beside the Snapshot
        // ID. A historical publication keeps the manual label as its
        // binding version.
        let version_hash = if program.unified {
            Some(Self::unified_version_hash(program)?.to_owned())
        } else {
            None
        };

        if reused {
            // The published package already holds this exact snapshot: the
            // catalog insert is idempotent, nothing new is written to the
            // package area and no journal is needed because no publication
            // can be interrupted.
            let next = run_timing::measure(
                "mcp-stage", "commit_workspace/stage state", || -> Result<_> {
                    let mut next = self.state.clone();
                    next.snapshots.insert(id.clone(), workspace.program.clone());
                    workspace.committed = Some(id.clone());
                    next.workspaces.insert(args.workspace_id, workspace);
                    Ok(next)
                },
            )?;
            run_timing::measure("mcp-stage", "commit_workspace/persist state", || {
                self.store(next)
            })?;
        } else {
            let staged = self.root.join("pending-package");
            run_timing::measure("mcp-stage", "commit_workspace/write package tables", || {
                llmlang_spg::save(
                    &staged,
                    &program.package(),
                    SaveOptions {
                        write_text_dump: true,
                    },
                )
                .map_err(validation)
            })?;
            let metadata = PackageMetadata {
                name: program.name.clone(),
                selection: program.selection.clone(),
                snapshot_id: id.clone(),
            };
            if let Err(error) = run_timing::measure("mcp-stage", "commit_workspace/write package metadata", || {
                write_atomic(&staged.join("package.json"), &metadata)
            }) {
                fs::remove_dir_all(&staged)?;
                return Err(error);
            }
            let (next, pending) = run_timing::measure(
                "mcp-stage", "commit_workspace/stage state", || -> Result<_> {
                    let mut next = self.state.clone();
                    next.snapshots.insert(id.clone(), workspace.program.clone());
                    workspace.committed = Some(id.clone());
                    next.workspaces.insert(args.workspace_id, workspace);
                    let pending = PendingCommit {
                        state: next.clone(),
                        snapshot_id: id.clone(),
                    };
                    Ok((next, pending))
                },
            )?;
            if let Err(error) = run_timing::measure("mcp-stage", "commit_workspace/write pending journal", || {
                self.storage.save_pending(pending)
            }) {
                fs::remove_dir_all(staged)?;
                return Err(error);
            }
            if let Err(error) = run_timing::measure("mcp-stage", "commit_workspace/publish package", || {
                publish_new(&staged, &path)
            }) {
                self.clear_pending()?;
                return Err(error);
            }
            if let Err(error) = run_timing::measure("mcp-stage", "commit_workspace/persist state", || {
                self.storage.save_state(&next)
            }) {
                // The journal remains available if restoring the previous generation fails.
                fs::rename(&path, &staged)?;
                self.clear_pending()?;
                return Err(error);
            }
            self.state = next;
        }
        if let Some(program) = self.state.snapshots.get(&id) {
            Self::index_unified_program(&mut self.body_index, program)?;
        }
        // A stale journal is safe to replay after state and package publication.
        let _ = self.storage.clear_pending();
        // Plan item 068: the unified response carries both content-addressed
        // identifiers — the Snapshot ID and the VersionHash stamped into the
        // published VERSIONS row — so a client never derives or supplies
        // them manually. The historical response shape is unchanged.
        let mut response = json!({"snapshot_id": id, "version": version, "package_path": path,
            "revision": args.expected_revision, "cache_stats": verification["cache_stats"]});
        if let Some(version_hash) = version_hash {
            response["version_hash"] = json!(version_hash);
        }
        // Plan item 070: the commit response carries the same diagnostic-only
        // changed-pin report the verify response carries, so a publisher sees
        // which import pins changed relative to the workspace base without
        // deriving it from the catalog.
        if let Some(pins) = verification.get("changed_package_pins") {
            response["changed_package_pins"] = pins.clone();
        }
        Ok(response)
    }

    fn package_path(&self, program: &Program) -> Result<PathBuf> {
        safe_name(&program.name)?;
        // Plan item 064: a unified package may carry several snapshots of
        // one binding-version label, so its published destination follows
        // the content-derived Snapshot ID (plan item 063) and a new
        // snapshot never overwrites the historical one (022). Plan item
        // 068: the destination needs no binding-version label at all — the
        // Snapshot ID addresses it. The historical destination stays the
        // label-keyed directory and keeps the manual label requirement.
        if program.unified {
            let id = snapshot_id(program)?;
            return Ok(self.root.join("packages").join(&program.name).join(id));
        }
        let version = program
            .selection
            .binding_version
            .as_deref()
            .ok_or_else(|| invalid("binding version is required"))?;
        safe_name(version)?;
        Ok(self.root.join("packages").join(&program.name).join(version))
    }

    fn check_binding_version(&self, program: &Program, id: &str) -> Result<()> {
        if self.state.snapshots.iter().any(|(old_id, old)| {
            old_id != id
                && old.name == program.name
                && old.selection.binding_version == program.selection.binding_version
                // Plan item 064: two unified snapshots of one package may
                // share a binding-version label. The catalog is keyed by the
                // content-derived Snapshot ID (plan item 063) and unified
                // resolution matches the exact VersionHash (040), not the
                // label. A label stays unique across profiles: the
                // historical label resolver (`dependency`) matches name and
                // label only, so a shared label could redirect a historical
                // consumer to a snapshot of the other profile.
                && !(old.unified && program.unified)
                // The unified migration publishes its snapshots without a
                // label beside the untouched historical ones (SC-4, SB-5).
                // A historical snapshot without a label is the workspace-base
                // placeholder of create_package: no publication, no package
                // directory, and unreachable by the historical label
                // resolver, so the pair can never redirect a resolution.
                && !(program.unified && old.selection.binding_version.is_none())
        }) {
            return Err(conflict(
                "binding version already identifies another snapshot for this package",
            ));
        }
        Ok(())
    }

    /// Plan item 066: the VersionHash collision check at publication and
    /// catalog insertion (022). The content-addressed invariant is that one
    /// `(package, VersionHash)` pair commits to exactly one canonical
    /// selected content: the candidate's claimed selected manifest must be
    /// identical to the manifest of every authorized snapshot already
    /// carrying the same VersionHash for the same package. A difference
    /// under the equal hash is a hash collision or a tampering attempt and
    /// fails closed as an integrity error instead of publishing or reusing
    /// anything. A change of an excluded field never reaches this check:
    /// import pins (U-IMP-6) and the binding-version label (plan item 063)
    /// stay outside the hashed projection, so a candidate that differs only
    /// in them keeps the same VersionHash with the same projection and is a
    /// separate snapshot of one version (plan item 064), never a collision.
    fn check_version_hash_integrity(&self, program: &Program, id: &str) -> Result<()> {
        if !program.unified {
            return Ok(());
        }
        let version_hash = Self::unified_version_hash(program)?;
        let document = &program.tables["versions"][version_hash]["selected_manifest"];
        for (old_id, old) in &self.state.snapshots {
            if !old.unified || old.name != program.name || old_id == id {
                continue;
            }
            let Ok(old_hash) = Self::unified_version_hash(old) else { continue };
            if old_hash != version_hash {
                continue;
            }
            if old.tables["versions"][old_hash]["selected_manifest"] != *document {
                return Err(validation(format!(
                    "VersionHash integrity failure: package {} at {version_hash} already carries \
                     a different canonical selected content in snapshot {old_id}",
                    program.name,
                )));
            }
        }
        Ok(())
    }

    fn load_snapshot(path: &Path) -> Result<(Program, String)> {
        let metadata: PackageMetadata = run_timing::measure("mcp-stage", "import_package/read metadata", || {
            read_json(&path.join("package.json"))
        })?;
        let package = run_timing::measure("mcp-stage", "import_package/load package tables", || {
            llmlang_spg::load(path, VERSIONS, LoadOptions::default()).map_err(validation)
        })?;
        let program = Program {
            unified: package.is_unified_profile(),
            name: metadata.name,
            selection: metadata.selection,
            manifest: package.manifest,
            tables: package.tables,
        };
        let id = run_timing::measure("mcp-stage", "import_package/check snapshot identity", || {
            let id = snapshot_id(&program)?;
            if metadata.snapshot_id != id {
                return Err(validation("package snapshot identity mismatch"));
            }
            Ok(id)
        })?;
        Ok((program, id))
    }

    fn import(&mut self, path: &Path) -> Result<Value> {
        let (program, id) = Self::load_snapshot(path)?;
        self.import_snapshot(program, id)
    }

    fn import_snapshot(&mut self, program: Program, id: String) -> Result<Value> {
        // Plan item 067: the import joins the same publication gate, so a
        // concurrent commit and import never interleave inside their
        // resolve-to-store sections.
        let publication = std::sync::Arc::clone(&self.publication);
        let _publication = publication.lock().unwrap();
        self.package_path(&program)?;
        self.check_binding_version(&program, &id)?;
        // Plan item 066: catalog insertion rechecks the VersionHash
        // collision invariant (022) with the same gate publication uses, so
        // an imported snapshot that collides with an authorized snapshot of
        // the same package under one VersionHash with different canonical
        // selected content fails closed instead of joining the catalog.
        self.check_version_hash_integrity(&program, &id)?;
        run_timing::measure("mcp-stage", "import_package/validate loaded program", || {
            self.validate(&program)
        })?;
        // Plan item 062: an imported unified package reconstructs its
        // claimed SelectedManifest and recomputes the VersionHash over its
        // own publication view, so substituted stamped tuples and content
        // that does not re-project to the claimed manifest fail closed
        // before the snapshot is admitted.
        run_timing::measure("mcp-stage", "import_package/reconstruct published selection", || {
            publication::check_import(self, &program)
        })?;
        let (next, version, versions) = run_timing::measure(
            "mcp-stage", "import_package/stage state", || -> Result<_> {
                let mut next = self.state.clone();
                // Plan item 068: a unified import may carry no
                // binding-version label — the label is optional alias data
                // and the Snapshot ID addresses the package.
                let version = program.selection.binding_version.clone();
                let versions: BTreeSet<_> = next
                    .snapshots
                    .values()
                    .filter(|old| old.name == program.name)
                    .filter_map(|old| old.selection.binding_version.clone())
                    .chain(program.selection.binding_version.clone())
                    .collect();
                next.snapshots.insert(id.clone(), program);
                Ok((next, version, versions))
            },
        )?;
        run_timing::measure("mcp-stage", "import_package/persist state", || self.store(next))?;
        if let Some(program) = self.state.snapshots.get(&id) {
            Self::index_unified_program(&mut self.body_index, program)?;
        }
        Ok(json!({"snapshot_id": id, "version": version, "versions": versions,
            "verification_status": "unchecked"}))
    }

    /// Index one program's FUNCTIONS rows for duplicate discovery (ADR-074).
    /// Only unified-profile programs are indexed: their FUNCTIONS rows are
    /// canonical SemanticFunction records that already passed the strict
    /// semantic record admission, so the identity re-derivation here fails
    /// closed only on an internal invariant violation. An exact
    /// implementation identity inserts idempotently; a conflicting payload
    /// under an existing identity is rejected.
    fn index_unified_program(index: &mut FunctionIndex, program: &Program) -> Result<()> {
        if !program.unified {
            return Ok(());
        }
        for (implementation, row) in &program.tables["functions"] {
            let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(
                implementation, row,
            )
            .map_err(validation)?;
            index.insert(function).map_err(validation)?;
        }
        Ok(())
    }

    /// Duplicate discovery over the staged ChangeSet of one apply (ADR-074,
    /// plan items 093/094). The committed index is cloned and every unified
    /// FUNCTIONS row of the candidate is inserted into the clone, so the
    /// committed catalog and every function staged earlier in the same
    /// workspace are visible as duplicate candidates before the change set
    /// is committed. The pre-existing candidate rows (the base snapshot and
    /// earlier applies of this workspace) are inserted first, then the rows
    /// this apply created are checked against the complete staged view:
    /// warnings are reported only for the created rows, because earlier
    /// rows keep the advisory they received when they were authored. The
    /// clone is dropped on return, so a rejected or discarded change set
    /// never reaches the committed index; the committed index learns the
    /// rows only at commit_workspace. Within the current MVP authorization
    /// every client holds the same bearer-token view (ADR-031), so the
    /// indexed catalog objects and the candidate rows are all visible to
    /// the caller, and the advisory discloses hashes and signature,
    /// contract and scope identifiers only — never a canonical body or
    /// source text (plan item 095). Each candidate is additionally resolved
    /// against the committed catalog (plan item 097): a candidate published
    /// in an accessible unified snapshot names its package, binding version
    /// and interface, and a workspace-local candidate keeps the context
    /// empty.
    fn staged_duplicate_diagnostics(
        committed: &FunctionIndex,
        snapshots: &BTreeMap<String, Program>,
        program: &Program,
        previously_staged: &BTreeSet<String>,
    ) -> Result<Vec<llmlang_spg::semantic_identity::DuplicateWarning>> {
        let mut staged = committed.clone();
        let mut diagnostics = Vec::new();
        if !program.unified {
            return Ok(diagnostics);
        }
        for (implementation, row) in &program.tables["functions"] {
            if !previously_staged.contains(implementation) {
                continue;
            }
            let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(
                implementation, row,
            )
            .map_err(validation)?;
            let _ = staged.insert(function).map_err(validation)?;
        }
        for (implementation, row) in &program.tables["functions"] {
            if previously_staged.contains(implementation) {
                continue;
            }
            let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(
                implementation, row,
            )
            .map_err(validation)?;
            let warning = staged.insert(function).map_err(validation)?;
            diagnostics.extend(warning);
        }
        for warning in &mut diagnostics {
            for candidate in &mut warning.candidates {
                candidate.context =
                    Self::published_candidate_context(snapshots, &candidate.impl_hash);
            }
        }
        Ok(diagnostics)
    }

    /// Resolve the accessible published context of one candidate
    /// implementation (ADR-074, plan item 097): the committed unified
    /// snapshot that carries the ImplHash, reported as its package name,
    /// binding version and the interface name through which a BINDINGS row
    /// publishes the implementation. The snapshot-ID iteration keeps the
    /// reported location deterministic when several published snapshots
    /// carry the same identity. Only names and versions are disclosed —
    /// never a canonical body or contract content (plan item 095); a
    /// candidate absent from the catalog keeps the context empty.
    fn published_candidate_context(
        snapshots: &BTreeMap<String, Program>,
        implementation: &str,
    ) -> Option<llmlang_spg::semantic_identity::DuplicateCandidateContext> {
        for program in snapshots.values() {
            if !program.unified
                || !program.tables["functions"].contains_key(implementation)
            {
                continue;
            }
            // Plan item 068: the disclosed version context is the
            // binding-version label when the snapshot carries one and the
            // content-addressed VersionHash otherwise, so duplicate
            // diagnostics keep naming their candidate for label-less
            // unified publications.
            let version = match program.selection.binding_version.as_deref() {
                Some(label) => label.to_owned(),
                None => Self::unified_version_hash(program).ok()?.to_owned(),
            };
            let interface = program.tables["bindings"].values()
                .find(|row| row["impl_hash"].as_str() == Some(implementation))
                .and_then(|row| row["interface_hash"].as_str())
                .and_then(|hash| program.tables["interfaces"].get(hash))
                .and_then(|row| row["name"].as_str())
                .map(str::to_owned);
            return Some(llmlang_spg::semantic_identity::DuplicateCandidateContext {
                package: program.name.clone(),
                version,
                interface,
            });
        }
        None
    }

    /// Rebuild the derived BodyHash → Set<ImplHash> duplicate index from the
    /// committed snapshots in snapshot-ID order (ADR-074). The index is
    /// derived state and never persisted; the sorted snapshot iteration and
    /// the ImplHash-keyed FUNCTIONS tables make the result independent of the
    /// import and commit order.
    fn rebuild_body_index(snapshots: &BTreeMap<String, Program>) -> Result<FunctionIndex> {
        let mut index = FunctionIndex::default();
        for program in snapshots.values() {
            Self::index_unified_program(&mut index, program)?;
        }
        Ok(index)
    }

    fn build(&self, args: Build) -> Result<Value> {
        let program = self
            .state
            .snapshots
            .get(&args.snapshot_id)
            // Plan item 068: a unified snapshot is addressed by its Snapshot
            // ID and needs no binding-version label; the historical API
            // still requires one.
            .filter(|program| program.unified || program.selection.binding_version.is_some())
            .ok_or_else(|| missing("unknown committed snapshot"))?;
        if program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION
            && program.tables["bindings"].is_empty()
        {
            return Err(ServerError::new("UnsupportedProfile", "exact layout native builds require exact type lowering"));
        }
        let target = match args.target.as_str() {
            "linux-x86_64" => native::LINUX_X86_64,
            "macos-aarch64" => native::MACOS_AARCH64,
            _ => {
                return Err(ServerError::new(
                    "UnsupportedProfile",
                    "expected linux-x86_64 or macos-aarch64",
                ))
            }
        };
        let pinned_heavy_loop = match (
            args.pinned_heavy_loop.as_deref(), args.pinned_heavy_quantum_ns, args.pinned_heavy_policy,
        ) {
            (Some(export), quantum_ns, policy) => Some(native::PinnedHeavyLoop::new(export, quantum_ns, policy)?),
            (None, _, Some(_)) => return Err(validation("pinned_heavy_policy requires pinned_heavy_loop")),
            (None, Some(_), None) => return Err(validation("pinned_heavy_quantum_ns requires pinned_heavy_loop")),
            (None, None, None) => None,
        };
        let c_shared = args.artifact_kind == ArtifactKind::CShared;
        if target == native::MACOS_AARCH64 && (c_shared || args.runtime_profile == RuntimeProfile::Independent) {
            return Err(ServerError::new("UnsupportedProfile", "macos-aarch64 requires a hosted native artifact"));
        }
        if pinned_heavy_loop.is_some()
            && (target != native::LINUX_X86_64 || c_shared || args.runtime_profile == RuntimeProfile::Independent)
        {
            return Err(ServerError::new("UnsupportedProfile", "pinned heavy loop requires a hosted Linux x86-64 executable"));
        }
        let area = tempfile::tempdir_in(self.root.join("artifacts"))?;
        let staged = area.path().join("program");
        let mut package = self.validate(program)?;
        let (output, header) = self.native_output_for(
            program, &mut package, target, c_shared, args.runtime_profile, pinned_heavy_loop,
            #[cfg(test)]
            None,
        )?;
        let runtime = native::compile(&output, &staged, target, c_shared, args.optimize, Some(&self.root))?;
        let (executable, exports) = (output.executable, output.exports);
        if !staged.is_file() {
            return Err(ServerError::new(
                "ToolError",
                "backend did not create the artifact",
            ));
        }
        let optimization = if args.optimize { "-opt" } else { "" };
        let heavy_variant = pinned_heavy_loop.map(|profile| {
            let mut variant = format!("-pinned-heavy-{:x}", Sha256::digest(profile.export.as_bytes()));
            if let Some(policy) = profile.policy {
                variant.push_str(&format!("-policy-{}", policy.name()));
            }
            if let Some(quantum_ns) = profile.quantum_ns()
                .filter(|&quantum| quantum != native::PinnedHeavyLoop::DEFAULT_QUANTUM_NS)
            {
                variant.push_str(&format!("-q{quantum_ns}ns"));
            }
            variant
        }).unwrap_or_default();
        let name = if c_shared {
            format!("libllmlang_{}{optimization}.so", args.snapshot_id)
        } else if executable {
            format!("{}-{}{optimization}{heavy_variant}", args.snapshot_id, args.target)
        } else if target == native::MACOS_AARCH64 {
            format!("libllmlang_{}-macos-aarch64{optimization}.rlib", args.snapshot_id)
        } else {
            format!("libllmlang_{}{optimization}.rlib", args.snapshot_id)
        };
        let artifact = self.root.join("artifacts").join(&name);
        let mut response = json!({"snapshot_id": args.snapshot_id, "target": args.target,
            "artifact": artifact, "exports": exports, "verification_status": "unchecked"});
        // Plan item 065 (ADR-022): the build receipt retains the exact
        // selected snapshots per reached import slot for replay. The exact
        // Snapshot IDs are receipt fields outside VersionHash (022), so the
        // field is derived report data: it never enters the artifact, the
        // wire identity or the VersionHash projection. The production
        // resolver resolves whole-package snapshots independent of the build
        // target — the target selects implementations after resolution — so
        // one receipt per resolved context serves every target.
        if program.unified {
            let root_id = snapshot_id(program)?;
            let receipts = self.resolution_receipts
                .lock()
                .expect("resolution receipt lock");
            if let Some(receipt) = receipts.get(&root_id) {
                response["resolved_dependencies"] = json!(receipt.iter()
                    .map(|((importer, library), selected)| json!({
                        "importer": importer, "library": library,
                        "snapshot_id": selected,
                    }))
                    .collect::<Vec<_>>());
            }
        }
        if !output.imports.is_empty() {
            response["native_imports"] = json!(output.imports);
        }
        // Plan item 054 (ADR-073): the build receipt records the exact
        // resolved native artifacts beside the historical native_imports
        // field: the resolved slot, the actual linkage, the selected artifact
        // identity, its provenance and version and the Function ABI Contract
        // the emitted call was admitted against. The record is derived report
        // data: it never enters the artifact, the wire identity or the
        // VersionHash projection, and the same resolution replays
        // deterministically on every rebuild of the same snapshot.
        if !output.native_resolutions.is_empty() {
            response["native_resolutions"] =
                serde_json::to_value(output.native_resolutions.values().collect::<Vec<_>>())?;
        }
        if let Some(runtime) = runtime {
            let soname = runtime.file_name().and_then(|name| name.to_str())
                .expect("ASCII runtime provider filename");
            let destination = artifact.with_file_name(soname);
            fs::rename(&runtime, &destination)?;
            response["runtime_provider"] = json!({"soname": soname, "artifact": destination});
        }
        if executable && target == native::LINUX_X86_64 {
            let debug = native::split_debug(&staged, &name)?;
            let destination = artifact.with_file_name(debug.file_name().unwrap());
            // Publish the content-addressed companion first so a previous build keeps its debug link.
            fs::rename(debug, &destination)?;
            response["debug_artifact"] = json!(destination);
        }
        if let Some(header) = header {
            let staged_header = area.path().join("library.h");
            let destination = artifact.with_extension("h");
            fs::write(&staged_header, header)?;
            fs::rename(staged_header, &destination)?;
            response["header"] = json!(destination);
        }
        fs::rename(staged, &artifact)?;
        Ok(response)
    }

    fn store(&mut self, state: State) -> Result<()> {
        self.storage.save_state(&state)?;
        self.state = state;
        Ok(())
    }

    fn recover(&mut self) -> Result<()> {
        if let Some(pending) = self.storage.pending()? {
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
                self.body_index = Self::rebuild_body_index(&self.state.snapshots)?;
            }
        }
        self.clear_pending()
    }

    fn clear_pending(&mut self) -> Result<()> {
        let staged = self.root.join("pending-package");
        if staged.exists() {
            fs::remove_dir_all(staged)?;
        }
        self.storage.clear_pending()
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
        let graph = inspection::resolved_graph(&mut package)?;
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

fn is_archived_scalar_simd(row: &Value) -> bool {
    let (body, signature) = match row["impl_hash"].as_str() {
        Some(ARCHIVED_CRC32C_IMPL) => (
            "{ builtin__simd_crc32c_u32(accumulator, word) }",
            "3006b7e26567660547cb943ab368faa15c0491ba7446ed97847e7b87bfeff81c",
        ),
        Some(ARCHIVED_EXTRQ_IMPL) => (
            "{ builtin__simd_extrq_u64(word, index, length) }",
            "a363e02f8a3075cd6fee17d7c8d6f16a52e8223b06be9f6a9d03ec306ef9d302",
        ),
        _ => return false,
    };
    row["canonical_body"] == body
        && row["function_signature_hash"] == signature
        && row["provided_contract_hash"]
            == "728dcba091d9735ac7f90b9f4d8eba2b3bbe7adf4f771d7b5daa220d004765c4"
        && row["arch"] == "x86_64"
        && row["os"] == "linux"
}

fn check_builtin_access(program: &Program) -> Result<()> {
    for row in program.tables["functions"].values() {
        if is_archived_scalar_simd(row) && !program.is_archived_builtin_with_retired_simd()? {
            return Err(validation("retired SIMD provider requires an exact registered builtin archive"));
        }
        let body = &row["canonical_body"];
        let generic = row["function_signature_hash"].as_str()
            .and_then(|id| program.tables["function_signatures"].get(id))
            .and_then(|signature| signature["function_signature_content"].as_str())
            .is_some_and(|signature| signature.starts_with('<'));
        if generic {
            if !matches!(program.name.as_str(), BUILTIN | "stdlib") {
                return Err(validation("generic functions are currently limited to builtin and stdlib"));
            }
            if !body.as_str().is_some_and(builtin::uses_source_primitive) {
                let package = program.package();
                let signature = package.function_signature(row).map_err(validation)?;
                native::validate_generic_signature(&program.manifest.language_version, &signature.typed)?;
            }
        }
        if program.name == BUILTIN {
            continue;
        }
        let builtin = if let Some(source) = body.as_str() {
            builtin::referenced_builtin(source)?
        } else {
            scalar_uses_fail(body).then(|| builtin::FAIL.into())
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
            "server state requires migration to SPG v11",
        ));
    }
    for program in state
        .snapshots
        .values()
        .chain(state.workspaces.values().map(|workspace| &workspace.program))
    {
        verification_runs::check_layout(program)?;
    }
    let versions: BTreeSet<_> = state
        .snapshots
        .values()
        .filter_map(|program| Some((&program.name, program.selection.binding_version.as_ref()?)))
        .collect();
    if state
        .snapshots
        .values()
        .chain(state.workspaces.values().map(|workspace| &workspace.program))
        .flat_map(|program| &program.manifest.dependencies)
        .any(|dependency| !versions.contains(&dependency))
    {
        return Err(ServerError::new(
            "UnsupportedProfile",
            "server state has an unresolved binding version; convert legacy snapshot pins on an offline copy with --migrate-v11-copy",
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
        let ok = if program.unified {
            // The explicit unified registration carries the closed 17-table
            // set (T-1); a historical layout stays historical (R-5).
            llmlang_spg::unified_table_layout(&program.tables)
        } else {
            llmlang_spg::valid_table_layout(&program.tables)
        };
        if !ok {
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
    let mut result = json!({
        "workspace_id": id,
        "base_snapshot": workspace.base_snapshot,
        "revision": workspace.revision,
        "state": if workspace.committed.is_some() { "committed" } else { "open" },
        "snapshot_id": workspace.committed,
        "package": program.name,
        "version": program.selection.binding_version,
        "manifest": program.manifest,
        "exports": exports,
        "entry_point": program.selection.entry_point,
        "resource_uri": format!("llmlang://workspace/{id}"),
    });
    if matches!(program.manifest.language_version.as_str(),
        llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION | llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION)
    {
        result["structure_bindings"] = json!(program.tables["structure_bindings"].values().collect::<Vec<_>>());
    }
    if let Some(constants) = program.tables.get("constants").filter(|rows| !rows.is_empty()) {
        result["constants"] = json!(constants.values().collect::<Vec<_>>());
    }
    result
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
            "package names and binding versions must be safe path components",
        ));
    }
    Ok(())
}

fn managed_boundary_count(job: &Value) -> usize {
    let component_rules = job["components"].as_array().into_iter().flatten()
        .flat_map(|component| component["rules"].as_array().expect("extracted managed component rules"));
    job["rules"].as_array().expect("extracted managed rules").iter()
        .chain(component_rules)
        .map(|rule| 1 + usize::from(rule["kind"] == "invariant"))
        .sum::<usize>()
        + job["arithmetic"].as_array().map_or(0, Vec::len)
}

fn hash(value: &impl Serialize) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

/// The catalog identity of a snapshot (plan item 063). Historical profiles
/// keep the complete-program formula `llmlang-server-snapshot/v1` unchanged
/// (item 021). A unified-profile program is keyed by the unified Snapshot
/// ID (specification section 3.1, proposed framing): the content identity
/// of the complete immutable snapshot, so re-pinning an import version or
/// adding included verification evidence changes the catalog key while the
/// caller's VersionHash stays the same (ADR-073, U-IMP-6).
fn snapshot_id(program: &Program) -> Result<String> {
    if program.unified {
        return llmlang_spg::unified_snapshot_id(
            &program.name, &program.manifest, &program.tables,
        )
        .map_err(validation);
    }
    hash(&("llmlang-server-snapshot/v1", program))
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    // Buffer the JSON deserialization so the parser reads 64 KiB chunks
    // instead of issuing one read syscall per byte through serde_json's
    // IoRead, which otherwise consumes the reader one byte at a time.
    let mut reader = io::BufReader::with_capacity(64 * 1024, File::open(path)?);
    Ok(serde_json::from_reader(&mut reader)?)
}

fn read_optional<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match File::open(path) {
        Ok(input) => {
            let mut reader = io::BufReader::with_capacity(64 * 1024, input);
            Ok(Some(serde_json::from_reader(&mut reader)?))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn write_atomic(path: &Path, value: &impl Serialize) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| invalid("missing parent directory"))?;
    let temp = tempfile::NamedTempFile::new_in(parent)?;
    // Buffer the JSON serialization so each 64 KiB chunk issues one write
    // instead of one write per token. The flush is explicit and its errors
    // propagate, so sync_all and persist only ever see the complete bytes.
    {
        let mut writer = io::BufWriter::with_capacity(64 * 1024, temp.as_file());
        serde_json::to_writer(&mut writer, value)?;
        writer.write_all(b"\n")?;
        writer.flush()?;
    }
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn publish_new(staged: &Path, destination: &Path) -> Result<()> {
    let parent = destination
        .parent()
        .ok_or_else(|| invalid("missing package parent"))?;
    fs::create_dir_all(parent)?;
    match rename_new(staged, destination) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            Err(conflict("package destination already exists"))
        }
        Err(error) => Err(error.into()),
    }
}

#[cfg(target_os = "linux")]
fn rename_new(staged: &Path, destination: &Path) -> io::Result<()> {
    rustix::fs::renameat_with(
        rustix::fs::CWD,
        staged,
        rustix::fs::CWD,
        destination,
        rustix::fs::RenameFlags::NOREPLACE,
    ).map_err(io::Error::from)
}

#[cfg(target_os = "macos")]
fn rename_new(staged: &Path, destination: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};

    let staged = CString::new(staged.as_os_str().as_bytes())?;
    let destination = CString::new(destination.as_os_str().as_bytes())?;
    // Both path pointers are terminated and valid for the synchronous call.
    if unsafe { libc::renamex_np(staged.as_ptr(), destination.as_ptr(), libc::RENAME_EXCL) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    name: String,
    language_version: String,
    /// Explicit unified-profile registration (plan items 023 and 024). The
    /// profile is identified by the manifest language version; the flag
    /// only registers the workspace package as a unified-profile package
    /// with the closed 17-table set. A unified manifest declares no
    /// dependencies (R-1), and unified graph admission and publication
    /// fail closed until their increments admit the missing pieces.
    #[serde(default)]
    unified: bool,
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
    #[serde(default)]
    artifact_kind: ArtifactKind,
    #[serde(default)]
    runtime_profile: RuntimeProfile,
    #[serde(default)]
    optimize: bool,
    #[serde(default)]
    pinned_heavy_loop: Option<String>,
    #[serde(default, deserialize_with = "present_build_option")]
    pinned_heavy_quantum_ns: Option<u64>,
    #[serde(default, deserialize_with = "present_build_option")]
    pinned_heavy_policy: Option<native::PinnedHeavyPolicy>,
}

fn present_build_option<'de, D, T>(deserializer: D) -> std::result::Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[derive(Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ArtifactKind {
    #[default]
    Native,
    CShared,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum RuntimeProfile {
    #[default]
    Auto,
    Independent,
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn private_state_directory() -> tempfile::TempDir {
        tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap()
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn private_pinned_pair_probe_lowers_two_exports_from_a_fresh_import() {
        let source = private_state_directory();
        let mut author = Server::open(source.path()).unwrap();
        let workspace = author.call("create_package", json!({
            "name": "dual_pinned",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let changed = author.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "dual-pinned-source",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "first", "signature": "() -> I64 effects(suspends)",
                 "canonical_body": "{ let mut n: U64 = 128u64; while n > 0u64 { n = n - 1u64; } 19i64 }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_function", "id": "second", "signature": "() -> I64 effects(suspends)",
                 "canonical_body": "{ let mut n: U64 = 192u64; while n > 0u64 { n = n - 1u64; } 19i64 }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "first_export", "name": "dual_pinned.first",
                 "public_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "second_export", "name": "dual_pinned.second",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "first_export"}, "implementation": {"local": "first"},
                 "expected_implementation": null},
                {"op": "bind", "interface": {"local": "second_export"}, "implementation": {"local": "second"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": workspace["workspace_id"], "expected_revision": changed["revision"]});
        let verified = author.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], true, "{verified}");
        let published = author.call("commit_workspace", scope).unwrap();

        let destination = private_state_directory();
        let mut fresh = Server::open(destination.path()).unwrap();
        let imported = fresh.call("import_package", json!({"path": published["package_path"]})).unwrap();
        assert_eq!(imported["snapshot_id"], published["snapshot_id"]);
        let snapshot = imported["snapshot_id"].as_str().unwrap();
        let program = &fresh.state.snapshots[snapshot];
        assert!(program.selection.binding_version.is_some());

        let first = changed["identities"]["first"].as_str().unwrap();
        let second = changed["identities"]["second"].as_str().unwrap();
        assert_ne!(first, second);
        let prepare = |entries| {
            let mut package = fresh.validate(program)?;
            let mut prepared = None;
            fresh.native_output_for(
                program, &mut package, native::LINUX_X86_64, false, RuntimeProfile::Auto, None,
                Some(native::PinnedProbe::Pair(native::PinnedPairProbe { entries, prepared: &mut prepared })),
            )?;
            Ok::<_, ServerError>(prepared.expect("checked pair after native verification"))
        };
        let refusal = prepare([("dual_pinned.first", first), ("dual_pinned.second", first)])
            .err().expect("stale implementation pin must refuse");
        assert!(refusal.message.contains("implementation pin mismatch"), "{refusal}");
        let pair = prepare([("dual_pinned.first", first), ("dual_pinned.second", second)]).unwrap();
        native::execute_experimental_pair(pair);
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn private_movable_launch_runs_imported_provider_across_two_executors() {
        use native::movable_handoff::{Pins, ProviderPin, Request};

        fn publish(server: &mut Server, name: &str, dependencies: &[(&str, &Value)],
            providers: &[(&str, &str, &str)]) -> (Value, Value)
        {
            let workspace = server.call("create_package", json!({
                "name": name, "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            })).unwrap();
            let mut operations = vec![
                json!({"op": "set_version", "version": "1", "expected_version": null}),
                json!({"op": "put_contract", "id": "plain", "rules": []}),
            ];
            for &(name, dependency) in dependencies {
                operations.push(json!({"op": "pin_dependency", "name": name,
                    "version": dependency["version"], "expected_version": null}));
            }
            for &(id, signature, body) in providers {
                let interface = format!("{id}_api");
                operations.extend([
                    json!({"op": "put_function", "id": id, "signature": signature,
                        "canonical_body": body, "provided_contract": {"local": "plain"},
                        "arch": "x86_64", "os": "linux"}),
                    json!({"op": "put_interface", "id": interface, "name": format!("{name}.{id}"),
                        "public_contract": {"local": "plain"}}),
                    json!({"op": "bind", "interface": {"local": interface},
                        "implementation": {"local": id}, "expected_implementation": null,
                        "arch": "x86_64", "os": "linux"}),
                ]);
            }
            let changed = server.call("apply_change_set", json!({
                "workspace_id": workspace["workspace_id"], "expected_revision": 0,
                "idempotency_key": "private-movable-provenance", "operations": operations,
            })).unwrap();
            let scope = json!({"workspace_id": workspace["workspace_id"],
                "expected_revision": changed["revision"]});
            let verified = server.call("verify_workspace", scope.clone()).unwrap();
            assert_eq!(verified["report"]["ok"], true, "{verified}");
            (server.call("commit_workspace", scope).unwrap(), changed["identities"].clone())
        }

        let source = private_state_directory();
        let mut author = Server::open(source.path()).unwrap();
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        let import_catalog = |server: &mut Server, name: &str| {
            server.call("import_package", json!({"path": packages.join(name)})).unwrap()
        };
        import_catalog(&mut author, "builtin");
        import_catalog(&mut author, "syscalls");
        import_catalog(&mut author, "darwin_io");
        let stdlib = import_catalog(&mut author, "stdlib");
        let (builtin, builtin_pins) = publish(&mut author, "builtin", &[], &[
            ("task_fiber_switch_worker", "() -> Bool effects(suspends, movable)",
                "{ builtin__task_fiber_switch_worker() }"),
            ("task_fiber_wait_cancel", "() -> Bool effects(suspends)", "{ builtin__task_fiber_wait_cancel() }"),
            ("task_fiber_cancel_current", "() -> Bool effects(suspends)", "{ builtin__task_fiber_cancel_current() }"),
            ("task_request_movable_fiber_cancel", "(request: MovableFiberCancelRequestRef) -> Bool",
                "{ builtin__task_request_movable_fiber_cancel(request) }"),
            ("task_run_cancellable_movable_fiber_pair_i64",
                "(entry: FiberEntryI64, requester: MovableFiberCancelRequesterI64) -> Option<TaskPairOutcomeI64>",
                "{ builtin__task_run_cancellable_movable_fiber_pair_i64(entry, requester) }"),
        ]);
        let (package, app_pins) = publish(&mut author, "movable_check",
            &[("builtin", &builtin), ("stdlib", &stdlib)], &[
            ("at_depth", "(depth: I64) -> I64 effects(suspends, movable)", r#"{
                if depth == 0i64 {
                    if builtin::task_fiber_switch_worker() && builtin::task_fiber_wait_cancel() {
                        builtin::task_fiber_cancel_current();
                    }
                    return -100i64;
                }
                movable_check::at_depth(depth - 1i64) + depth
            }"#),
            ("entry", "() -> I64 effects(suspends, movable)", r#"{
                match stdlib::io::stdin() {
                    Ok(owner) => movable_check::at_depth(4i64),
                    Err(_) => -101i64,
                }
            }"#),
            ("cancel", "(request: MovableFiberCancelRequestRef) -> I64",
                "{ if builtin::task_request_movable_fiber_cancel(request) { 41i64 } else { -1i64 } }"),
            ("launch", "() -> I64", r#"{
                match builtin::task_run_cancellable_movable_fiber_pair_i64(
                    || movable_check::entry(), |request| movable_check::cancel(request)) {
                    Some(pair) if pair.first == None && pair.second == Some(41i64) => 0i64,
                    _ => 1i64,
                }
            }"#),
        ]);
        let destination = private_state_directory();
        let mut fresh = Server::open(destination.path()).unwrap();
        for name in ["builtin", "syscalls", "darwin_io", "stdlib"] {
            import_catalog(&mut fresh, name);
        }
        for published in [&builtin, &package] {
            let imported = fresh.call("import_package", json!({"path": published["package_path"]})).unwrap();
            assert_eq!(imported["snapshot_id"], published["snapshot_id"]);
        }

        let pin = |identities: &Value, id: &str| ProviderPin {
            implementation: identities[id].as_str().unwrap().into(),
            required_contract: identities["plain"].as_str().unwrap().into(),
            provided_contract: identities["plain"].as_str().unwrap().into(),
        };
        let mut expected = Pins {
            snapshot: package["snapshot_id"].as_str().unwrap().into(),
            target: ("x86_64".into(), "linux".into()),
            launcher: pin(&app_pins, "launch"),
            primitive: pin(&builtin_pins, "task_run_cancellable_movable_fiber_pair_i64"),
            entry: pin(&app_pins, "entry"),
        };
        let bind = |target, expected: &Pins| fresh.bind_private_movable_handoff(target, Request {
            launcher_export: "movable_check.launch", entry_source: "movable_check::entry", expected,
        });
        let error = bind(native::MACOS_AARCH64, &expected).err().expect("foreign target must refuse");
        assert!(error.message.contains("Linux x86-64"), "{error}");
        let checked = bind(native::LINUX_X86_64, &expected).unwrap();
        assert_eq!(checked.pins(), &expected);
        let (launcher, entry) = checked.symbols();
        assert_eq!(*launcher, native::source_symbol(&expected.launcher.implementation));
        assert_eq!(*entry, native::source_symbol(&expected.entry.implementation));
        expected.entry.required_contract = "f".repeat(64);
        let error = bind(native::LINUX_X86_64, &expected).err().expect("stale entry contract must refuse");
        assert!(error.message.contains("entry pin mismatch"), "{error}");
        checked.run_linked_two_executor_test();
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn private_pinned_lifecycle_consumes_emitted_pins_from_a_fresh_import() {
        fn function(
            package: &str, id: &str, name: &str, signature: impl AsRef<str>, body: &str,
        ) -> [Value; 3] {
            let interface = format!("{id}_api");
            [
                json!({"op": "put_function", "id": id, "signature": signature.as_ref(),
                    "canonical_body": body, "provided_contract": {"local": "plain"},
                    "arch": "x86_64", "os": "linux"}),
                json!({"op": "put_interface", "id": interface, "name": format!("{package}.{name}"),
                    "public_contract": {"local": "plain"}}),
                json!({"op": "bind", "interface": {"local": interface},
                    "implementation": {"local": id}, "expected_implementation": null,
                    "arch": "x86_64", "os": "linux"}),
            ]
        }

        fn publish(server: &mut Server, name: &str, members: Vec<Value>) -> (Value, Value) {
            let workspace = server.call("create_package", json!({
                "name": name, "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            })).unwrap();
            let mut operations = vec![
                json!({"op": "set_version", "version": "1", "expected_version": null}),
                json!({"op": "put_contract", "id": "plain", "rules": []}),
            ];
            operations.extend(members);
            let changed = server.call("apply_change_set", json!({
                "workspace_id": workspace["workspace_id"], "expected_revision": 0,
                "idempotency_key": name, "operations": operations,
            })).unwrap();
            let scope = json!({
                "workspace_id": workspace["workspace_id"], "expected_revision": changed["revision"],
            });
            let verified = server.call("verify_workspace", scope.clone()).unwrap();
            assert_eq!(verified["report"]["ok"], true, "{verified}");
            let snapshot = server.call("commit_workspace", scope).unwrap();
            (snapshot, changed["identities"].clone())
        }

        let author_state = private_state_directory();
        let mut author = Server::open(author_state.path()).unwrap();
        let (builtin, _) = publish(&mut author, "builtin", function(
            "builtin", "task_local_with_key_i64", "task_local_with_key_i64",
            "(key: I64, callback: FiberLocalAccessI64) -> Result<I64,FiberLocalError>",
            "{ builtin__task_local_with_key_i64(key, callback) }",
        ).into());
        let mut members = vec![
            json!({"op": "pin_dependency", "name": "builtin", "version": builtin["version"],
                "expected_version": null}),
            json!({"op": "put_constant", "id": "slot", "name": "pinned_frame.SLOT", "type": "I64", "value": "0"}),
            json!({"op": "put_structure", "id": "owner", "name": "pinned_frame.Owner", "parents": [],
                "copy_policy": "forbidden", "fields": [{"name": "restore", "type": "I64"}], "cleanup": "dispose"}),
            json!({"op": "bind_structure", "name": "pinned_frame.Owner",
                "structure": {"local": "owner"}, "expected_structure": null}),
        ];
        members.extend(function("pinned_frame", "dispose", "Owner.dispose",
            r#"safe (self: {"borrow":"exclusive","type":"Structure<pinned_frame.Owner>"}) -> Unit"#,
            "{ let restore = self.restore; builtin::task_local_with_key_i64(
                constant::pinned_frame::SLOT, |slot| { *slot = restore; *slot }); }"));
        members.extend(function("pinned_frame", "countdown", "countdown", "() -> I64 effects(suspends)",
            "{ let mut remaining: U64 = 128u64; while remaining > 0u64 { remaining = remaining - 1u64; } 19i64 }"));
        members.extend(function("pinned_frame", "wrapped", "wrapped", "() -> I64 effects(suspends)",
            "{ if builtin::task_local_with_key_i64(constant::pinned_frame::SLOT, |slot| {
                *slot = 41i64; *slot
            }) != Ok(41i64) { return -1i64; }
               let owner = record::pinned_frame::Owner { restore: 7i64 };
               pinned_frame::countdown() }"));
        let (snapshot, pins) = publish(&mut author, "pinned_frame", members);

        let fresh_state = private_state_directory();
        let mut fresh = Server::open(fresh_state.path()).unwrap();
        for item in [&builtin, &snapshot] {
            let imported = fresh.call("import_package", json!({"path": item["package_path"]})).unwrap();
            assert_eq!(imported["snapshot_id"], item["snapshot_id"]);
        }
        let program = &fresh.state.snapshots[snapshot["snapshot_id"].as_str().unwrap()];
        let pin = |name| pins[name].as_str().unwrap();
        let prepare = |scalar, owner, dispose, key| {
            let mut package = fresh.validate(program)?;
            let mut prepared = None;
            let result = fresh.native_output_for(
                program, &mut package, native::LINUX_X86_64, false, RuntimeProfile::Auto, None,
                Some(native::PinnedProbe::Lifecycle(native::LifecycleProbe {
                    wrapper: ("pinned_frame.wrapped", pin("wrapped")),
                    scalar: ("pinned_frame.countdown", scalar),
                    owner, dispose, key, prepared: &mut prepared,
                })),
            );
            if result.is_err() {
                assert!(prepared.is_none(), "refused plan produced a private executable");
            }
            result?;
            Ok::<_, ServerError>(prepared.expect("verified emitted lifecycle"))
        };
        let [scalar, owner, dispose, slot] = ["countdown", "owner", "dispose", "slot"].map(pin);
        for (scalar, owner, dispose, key, diagnostic) in [
            (pin("wrapped"), owner, dispose, slot, "implementation pin mismatch"),
            (scalar, pin("wrapped"), dispose, slot, "owner has no selected Drop provider"),
            (scalar, owner, scalar, slot, "Drop implementation pin mismatch"),
            (scalar, owner, dispose, owner, "requires the emitted I64 seed pin"),
        ] {
            let error = prepare(scalar, owner, dispose, key).err().expect("mismatched pins must refuse");
            assert!(error.message.contains(diagnostic), "{error}");
        }
        prepare(scalar, owner, dispose, slot).unwrap().run();
    }

    #[test]
    fn import_exact_structure_selection_and_reject_forged_layout() {
        use llmlang_spg::structure::Declaration;
        use llmlang_spg::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};

        let declaration: Declaration = serde_json::from_value(json!({
            "name": "exact_abi.Socket", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "port", "type": "U16"}],
        })).unwrap();
        let row = exact_declaration_row(&declaration, |_| unreachable!("scalar record")).unwrap();
        let structure = row["struct_impl_hash"].as_str().unwrap();
        let target = TargetAbiProfile { abi: "linux-x86_64-sysv".into(), version: 1 };
        let layout = ExactLayout::derive_record(
            structure, &declaration, target.clone(),
            serde_json::from_value(json!({"port": {"byte_order": "net"}})).unwrap(), |_| None,
        ).unwrap();
        let layout_hash = layout.layout_hash();
        let type_hash = layout.type_hash().unwrap();
        let version_hash = changes::version_identity("1").unwrap();
        let binding_key = format!("{version_hash}:{}:{}:{}", declaration.name, target.abi, target.version);
        let mut package = Package::empty(Manifest {
            language_version: llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        for (table, key, value) in [
            ("structures", structure.to_owned(), row.clone()),
            ("structure_layouts", layout_hash.to_owned(), json!(layout)),
            ("structure_types", type_hash.clone(), json!({"type_hash": type_hash, "layout_hash": layout_hash})),
            ("structure_bindings", binding_key.clone(), json!({
                "version_hash": version_hash, "structure_name": declaration.name,
                "target_abi_profile": target, "type_hash": type_hash,
            })),
        ] {
            package.tables.get_mut(table).unwrap().insert(key, value);
        }
        let binding_hash = changes::binding_identity(&package, &version_hash).unwrap();
        package.tables.get_mut("versions").unwrap().insert(version_hash.clone(), json!({
            "version_hash": version_hash, "version": "1", "binding_hash": binding_hash,
        }));
        let mut program = Program {
            name: "exact_abi".into(),
            selection: Selection { binding_version: Some("1".into()), entry_point: None, publication_projection: false },
            manifest: package.manifest,
            tables: package.tables,
            unified: false,
        };
        let source = private_state_directory();
        let save = |program: &Program, name: &str| {
            let path = source.path().join(name);
            llmlang_spg::save(&path, &program.package(), SaveOptions::default()).unwrap();
            let snapshot = snapshot_id(program).unwrap();
            write_atomic(&path.join("package.json"), &PackageMetadata {
                name: program.name.clone(), selection: program.selection.clone(), snapshot_id: snapshot.clone(),
            }).unwrap();
            (path, snapshot)
        };
        let (valid, snapshot) = save(&program, "valid");
        let fresh = private_state_directory();
        let mut server = Server::open(fresh.path()).unwrap();
        let imported = server.call("import_package", json!({"path": valid})).unwrap();
        assert_eq!(imported["snapshot_id"], snapshot);
        let workspace = server.call("open_workspace", json!({"snapshot_id": snapshot})).unwrap();
        assert_eq!(workspace["structure_bindings"][0], program.tables["structure_bindings"][&binding_key]);
        let selected = server.read_resource(&format!("llmlang://snapshot/{snapshot}/object/structure_types/{type_hash}")).unwrap();
        assert_eq!(selected["row"]["layout_hash"], layout_hash);
        assert!(selected["outgoing"].as_array().unwrap().iter().any(|link| {
            link["uri"] == format!("llmlang://snapshot/{snapshot}/object/structure_layouts/{layout_hash}")
        }));
        let refusal = server.call("build_package", json!({"snapshot_id": snapshot, "target": "linux-x86_64"})).unwrap_err();
        assert_eq!(refusal.code, "UnsupportedProfile");

        program.tables.get_mut("structure_layouts").unwrap().get_mut(layout_hash).unwrap()
            ["layout_descriptor"]["size"] = json!(4);
        let (forged, forged_snapshot) = save(&program, "forged");
        let refusal = server.call("import_package", json!({"path": forged})).unwrap_err();
        assert!(refusal.message.contains("layout"), "{refusal}");
        assert!(!server.state.snapshots.contains_key(&forged_snapshot));

        let builtin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/builtin");
        let metadata: PackageMetadata =
            serde_json::from_slice(&fs::read(builtin.join("package.json")).unwrap()).unwrap();
        let imported = server.call("import_package", json!({"path": builtin})).unwrap();
        assert_eq!(imported["version"], json!(metadata.selection.binding_version));
        assert_eq!(imported["snapshot_id"], json!(metadata.snapshot_id));
    }

    #[test]
    fn author_and_publish_exact_type_selection() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "exact_socket", "language_version": llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION,
        })).unwrap();
        let workspace_id = &workspace["workspace_id"];
        let target = json!({"abi": "linux-x86_64-sysv", "version": 1});
        let operations = json!([
            {"op": "set_version", "version": "1", "expected_version": null},
            {"op": "bind_structure_type", "name": "exact_socket.Address", "target_abi_profile": target,
             "chosen_type": {"local": "address_type"}, "expected_type": null},
            {"op": "put_structure_type", "id": "address_type", "layout": {"local": "address_layout"}},
            {"op": "put_structure_layout", "id": "address_layout", "structure": {"local": "address"},
             "target_abi_profile": target, "fields": [
                {"name": "inner", "options": [{"layout_hash": {"local": "inner_layout"}}]},
             ]},
            {"op": "put_structure", "id": "address", "name": "exact_socket.Address", "parents": [],
             "fields": [{"name": "inner", "type": {"struct_impl_hash": {"local": "inner"}}}], "copy_policy": "copyable"},
            {"op": "put_structure_layout", "id": "inner_layout", "structure": {"local": "inner"},
             "target_abi_profile": target, "fields": [{"name": "port", "options": [{"byte_order": "net"}]}]},
            {"op": "put_structure", "id": "inner", "name": "exact_socket.Inner", "parents": [],
             "fields": [{"name": "port", "type": "U16"}], "copy_policy": "copyable"},
        ]);
        let mut duplicate = operations.clone();
        duplicate[5]["fields"][0]["options"].as_array_mut().unwrap().push(json!({"byte_order": "le"}));
        let refusal = server.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": 0, "idempotency_key": "duplicate-order",
            "operations": duplicate,
        })).unwrap_err();
        assert!(refusal.message.contains("duplicate layout option byte_order"), "{refusal}");

        let authored = server.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": 0, "idempotency_key": "select-network",
            "operations": operations,
        })).unwrap();
        let selected = &authored["identities"]["address_type"];
        assert_eq!(&authored["structure_bindings"][0]["type_hash"], selected);
        let scope = json!({"workspace_id": workspace_id, "expected_revision": authored["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], true, "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let fresh = private_state_directory();
        let mut server = Server::open(fresh.path()).unwrap();
        let imported = server.call("import_package", json!({"path": committed["package_path"]})).unwrap();
        assert_eq!(imported["snapshot_id"], committed["snapshot_id"]);
        let workspace = server.call("open_workspace", json!({"snapshot_id": imported["snapshot_id"]})).unwrap();
        assert_eq!(&workspace["structure_bindings"][0]["type_hash"], selected);
        let inner = authored["identities"]["inner_layout"].as_str().unwrap();
        let address = authored["identities"]["address_layout"].as_str().unwrap();
        let snapshot = imported["snapshot_id"].as_str().unwrap();
        let layout = server.read_resource(&format!("llmlang://snapshot/{snapshot}/object/structure_layouts/{address}")).unwrap();
        assert_eq!(layout["row"]["layout_descriptor"]["fields"]["inner"]["layout_hash"], inner);

        let next = server.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0, "idempotency_key": "select-host",
            "operations": [
                {"op": "set_version", "version": "2", "expected_version": "1"},
                {"op": "put_structure_layout", "id": "native_inner", "structure": authored["identities"]["inner"],
                 "target_abi_profile": target},
                {"op": "put_structure_layout", "id": "native_address", "structure": authored["identities"]["address"],
                 "target_abi_profile": target,
                 "fields": [{"name": "inner", "options": [{"layout_hash": {"local": "native_inner"}}]}]},
                {"op": "put_structure_type", "id": "native_type", "layout": {"local": "native_address"}},
                {"op": "bind_structure_type", "name": "exact_socket.Address", "target_abi_profile": target,
                 "chosen_type": {"local": "native_type"}, "expected_type": selected},
            ],
        })).unwrap();
        assert_ne!(&next["structure_bindings"][0]["type_hash"], selected);
        assert_eq!(next["structure_bindings"][0]["type_hash"], next["identities"]["native_type"]);
        let next = server.call("commit_workspace", json!({
            "workspace_id": next["workspace_id"], "expected_revision": next["revision"],
        })).unwrap();
        assert_ne!(next["snapshot_id"], imported["snapshot_id"]);
    }

    fn dependency_consumer(server: &mut Server, dependency: &str, version: &str, body: &str) -> Program {
        let workspace = server.call("create_package", json!({
            "name": "dependency-consumer",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        server.call("apply_change_set", json!({
            "workspace_id": id,
            "expected_revision": 0,
            "idempotency_key": "dependency-consumer",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "pin_dependency", "name": dependency, "version": version, "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": body,
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": "dependency-consumer.main",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        server.state.workspaces.remove(id).unwrap().program
    }

    /// A minimal unified-profile program goes from canonical AST to an
    /// executable result (plan item 037): two functions — a callee and a
    /// hosted main calling it through its exact ImplHash pin — are authored
    /// from braced source, stored as canonical AST envelopes, verified,
    /// committed, built and executed. The stored rows carry no source text
    /// (U-FN-6); the build compiles the exact converter output of the AST.
    #[test]
    fn unified_build_compiles_the_canonical_ast_bodies() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "unified_minimal",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        // The explicit unified registration carries the closed 17-table
        // set (T-1) and stores no source text anywhere in the workspace.
        assert!(llmlang_spg::unified_table_layout(
            &server.state.workspaces[id].program.tables
        ));
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "unified-callee",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "add", "signature": "(a: I32, b: I32) -> I32",
                 "canonical_body": "{ let sum = a + b; return sum; }",
                 "provided_contract": {"local": "plain"}},
            ],
        })).unwrap();
        let add = staged["identities"]["add"].as_str().unwrap().to_owned();
        let plain = staged["identities"]["plain"].as_str().unwrap().to_owned();
        let row = server.state.workspaces[id].program.tables["functions"][&add].clone();
        assert_eq!(row["arch"], json!(""));
        // The stored body is the canonical AST envelope, not source text.
        assert!(row["canonical_body"].is_object());
        assert_eq!(row["canonical_body"]["encoding_version"], json!(1));
        assert_eq!(
            row["body_hash"].as_str().unwrap(),
            llmlang_spg::semantic_identity::body_hash(&row["canonical_body"]).unwrap(),
        );
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "unified-caller",
            "operations": [
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": format!(
                     r#"{{ return call("{add}", "{plain}", 2i32, 3i32); }}"#),
                 "provided_contract": plain},
                {"op": "put_interface", "id": "entry", "name": "unified_minimal.main",
                 "public_contract": plain},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let program = &server.state.workspaces[id].program;
        // The publication stamp: one self-verifying VERSIONS row keyed by
        // the VersionHash of the candidate's own membership closure, with
        // the stamped BINDINGS row carrying that hash (U-VER-1, U-VER-2).
        assert_eq!(program.tables["versions"].len(), 1);
        let (version_hash, version_row) = program.tables["versions"].iter().next().unwrap();
        assert_eq!(version_row["version_hash"], json!(version_hash));
        assert!(version_row.get("version").is_none());
        assert!(version_row["selected_manifest"].is_object());
        let main = program.selection.entry_point.as_deref().expect("entry point");
        assert!(program.tables["bindings"].values().any(|binding| {
            binding["version_hash"] == &**version_hash
                && binding["impl_hash"] == program.tables["functions"][main]["impl_hash"]
        }));

        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let built = server.call("build_package", json!({
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
        })).unwrap();
        let artifact = built["artifact"].as_str().unwrap().to_owned();
        let outcome = std::process::Command::new(&artifact).output().unwrap();
        assert_eq!(outcome.status.code(), Some(5), "{}", outcome.status);
        assert!(outcome.stdout.is_empty());
    }

    /// The verifier derives its scalar view of a unified body from the same
    /// AST→scalar-IR converter the compiler consumes (plan item 038): a
    /// contracted unified function proves its provided contract through the
    /// Boogie obligations generated from that converter output, the caller
    /// proves the callee precondition, and a tampered AST fails the identity
    /// re-derivation before any verification runs, so the verified AST is
    /// the compiled AST.
    #[test]
    #[ignore = "requires Z3"]
    fn unified_verification_derives_obligations_from_the_canonical_ast() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "unified_verified",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "unified-verified-callee",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_contract", "id": "sum", "rules": [
                    {"kind": "requires", "predicate": "a >= 0"},
                    {"kind": "requires", "predicate": "b >= 0"},
                    {"kind": "ensures", "predicate": "result == a + b"},
                    {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
                ]},
                {"op": "put_function", "id": "add", "signature": "(a: I32, b: I32) -> I32",
                 "canonical_body": "{ let sum = a + b; return sum; }",
                 "provided_contract": {"local": "sum"}},
                {"op": "put_contract", "id": "sequence", "rules": [
                    {"kind": "ensures", "predicate": "result == 3"},
                    {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
                ]},
            ],
        })).unwrap();
        let add = staged["identities"]["add"].as_str().unwrap().to_owned();
        let sum = staged["identities"]["sum"].as_str().unwrap().to_owned();
        let plain = staged["identities"]["plain"].as_str().unwrap().to_owned();
        let sequence = staged["identities"]["sequence"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "unified-verified-caller",
            "operations": [
                {"op": "put_function", "id": "double_call", "signature": "() -> I32",
                 "canonical_body": format!(
                     r#"{{ let first = call("{add}", "{sum}", 2i32, 0i32); return call("{add}", "{sum}", first, 1i32); }}"#),
                 "provided_contract": sequence},
            ],
        })).unwrap();
        let helper = staged["identities"]["double_call"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "unified-verified-entry",
            "operations": [
                // The entry point reaches the contracted callee only through
                // the plain caller, whose own exact call pin carries the
                // callee's precondition obligation.
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": format!(r#"{{ return call("{helper}", "{sequence}"); }}"#),
                 "provided_contract": plain},
                {"op": "put_interface", "id": "entry", "name": "unified_verified.main",
                 "public_contract": plain},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(verified["report"]["report"]["status"], json!("VERIFIED"), "{verified}");
        // The callee body conformance and the caller call-compatibility and
        // body-conformance obligations verify through the AST-derived
        // Boogie program; the verifier reports one check per function.
        let checks = verified["report"]["report"]["checks"].as_array().unwrap();
        assert_eq!(checks.len(), 2, "{checks:?}");
        assert_eq!(
            checks.iter().filter(|check| check["body"] == "verified").count(), 2,
            "{checks:?}"
        );
        let verified_functions: BTreeSet<_> = checks.iter()
            .filter(|check| check["body"] == "verified")
            .filter_map(|check| check["function"].as_str())
            .collect();
        assert_eq!(verified_functions.len(), 2, "{checks:?}");

        // Substituting the verified body between verification and
        // compilation is impossible: the tampered AST no longer re-derives
        // the stored ImplHash, so graph admission rejects the candidate
        // before any verification or compilation runs.
        let row = server.state.workspaces[id].program.tables["functions"][&helper].clone();
        let tampered_ast = json!({"encoding_version": 1, "body": {
            "parameters": ["i32"], "result": "i32",
            "statements": [{"kind": "return", "value": {"kind": "integer", "ty": "i32", "value": "0"}}],
        }});
        assert_ne!(row["canonical_body"], tampered_ast);
        server.state.workspaces.get_mut(id).unwrap()
            .program.tables.get_mut("functions").unwrap()
            .get_mut(&helper).unwrap()["canonical_body"] = tampered_ast;
        let refused = server.call("verify_workspace", scope).unwrap_err();
        assert!(
            refused.message.contains("identity mismatch"),
            "{refused}"
        );
    }

    /// The complete vertical path of a minimal unified-profile package with
    /// no external dependencies (plan item 039), through the production
    /// Server API with no isolated test stubs: authoring from source into
    /// canonical AST envelopes, verification whose Boogie obligations are
    /// derived from the same AST the compiler consumes, content-addressed
    /// publication over the closed 17-table set, Graph admission of the
    /// loaded package with the ADR-075 membership closure, import into a
    /// fresh server, native compilation and execution of the artifact.
    #[test]
    #[ignore = "requires Z3"]
    fn unified_vertical_path_runs_a_minimal_package() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "unified_vertical",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "vertical-callee",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_contract", "id": "sum", "rules": [
                    {"kind": "requires", "predicate": "a >= 0"},
                    {"kind": "requires", "predicate": "b >= 0"},
                    {"kind": "ensures", "predicate": "result == a + b"},
                    {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
                ]},
                {"op": "put_contract", "id": "sequence", "rules": [
                    {"kind": "ensures", "predicate": "result == 3"},
                    {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
                ]},
                {"op": "put_function", "id": "add", "signature": "(a: I32, b: I32) -> I32",
                 "canonical_body": "{ let sum = a + b; return sum; }",
                 "provided_contract": {"local": "sum"}},
            ],
        })).unwrap();
        let add = staged["identities"]["add"].as_str().unwrap().to_owned();
        let sum = staged["identities"]["sum"].as_str().unwrap().to_owned();
        let sequence = staged["identities"]["sequence"].as_str().unwrap().to_owned();
        let plain = staged["identities"]["plain"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "vertical-wrapper",
            "operations": [
                {"op": "put_function", "id": "wrap", "signature": "() -> I32",
                 "canonical_body": format!(
                     r#"{{ let first = call("{add}", "{sum}", 2i32, 0i32); return call("{add}", "{sum}", first, 1i32); }}"#),
                 "provided_contract": sequence},
            ],
        })).unwrap();
        let wrap = staged["identities"]["wrap"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "vertical-entry",
            "operations": [
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": format!(r#"{{ return call("{wrap}", "{sequence}"); }}"#),
                 "provided_contract": plain},
                {"op": "put_interface", "id": "entry", "name": "unified_vertical.main",
                 "public_contract": plain},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let main = staged["identities"]["main"].as_str().unwrap().to_owned();

        // Verify: the Boogie obligations are generated from the AST-derived
        // scalar program (plan item 038).
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(verified["report"]["report"]["status"], json!("VERIFIED"), "{verified}");

        // Commit: the content-addressed publication over the closed
        // 17-table set.
        let committed = server.call("commit_workspace", scope).unwrap();
        let path = PathBuf::from(committed["package_path"].as_str().unwrap());
        let package = llmlang_spg::load(&path, VERSIONS, LoadOptions::default()).unwrap();
        assert!(package.is_unified_profile());
        // Graph admission of the loaded package: the semantic call
        // references are the AST call pins (plan item 035), so the closure
        // reaches every implementation from the entry point.
        let graph = llmlang_spg::Graph::from_named_package(&package, Some("unified_vertical"))
            .unwrap();
        let entry = graph.get("functions", &[&main]).unwrap();
        let callees: BTreeSet<_> = entry.call_references()
            .flat_map(|(callee, _)| vec![callee.object().storage_key.clone()])
            .collect();
        assert_eq!(callees, BTreeSet::from([wrap.clone()]), "main reaches wrap");
        let wrapper = graph.get("functions", &[&wrap]).unwrap();
        let wrapper_callees: BTreeSet<_> = wrapper.call_references()
            .flat_map(|(callee, _)| vec![callee.object().storage_key.clone()])
            .collect();
        assert_eq!(wrapper_callees, BTreeSet::from([add.clone()]), "wrap reaches add");
        // The ADR-075 membership closure re-projects the carried manifest
        // over the admitted graph and requires identity (U-VER-5, U-VER-6).
        let version_row = package.tables["versions"].values().next().unwrap();
        let manifest: llmlang_spg::selected_manifest::SelectedManifest =
            serde_json::from_value(version_row["selected_manifest"].clone()).unwrap();
        assert_eq!(manifest.profile, json!(llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION));
        assert_eq!(
            manifest.implementations.iter().collect::<BTreeSet<_>>(),
            BTreeSet::from([&add, &wrap, &main]),
            "the closure selects every reached implementation",
        );
        llmlang_spg::graph_membership::validate_membership_closure(&graph, &manifest).unwrap();

        // Import into a fresh server and build the executable from the
        // canonical AST bodies.
        let fresh = private_state_directory();
        let mut builder = Server::open(fresh.path()).unwrap();
        let imported = builder.call("import_package",
            json!({"path": committed["package_path"]})).unwrap();
        assert_eq!(imported["snapshot_id"], committed["snapshot_id"]);
        let built = builder.call("build_package", json!({
            "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
        })).unwrap();
        let artifact = built["artifact"].as_str().unwrap().to_owned();
        let outcome = std::process::Command::new(&artifact).output().unwrap();
        assert_eq!(outcome.status.code(), Some(3), "{}", outcome.status);
        assert!(outcome.stdout.is_empty());
    }

    /// Publish a minimal unified-profile provider: one constant function
    /// bound to its entry interface. The committed snapshot lands in the
    /// server publication catalog; returns (snapshot ID, VersionHash).
    fn publish_unified_provider(
        server: &mut Server, name: &str, label: &str, result: i64,
    ) -> (String, String) {
        let workspace = server.call("create_package", json!({
            "name": name,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": format!("{name}-{label}-authoring"),
            "operations": [
                {"op": "set_version", "version": label, "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "value", "signature": "() -> I32",
                 "canonical_body": format!("{{ return {result}i32; }}"),
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": format!("{name}.value"),
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "value"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "value"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        let version_hash = server.state.snapshots[&snapshot].tables["versions"]
            .keys().next().unwrap().clone();
        (snapshot, version_hash)
    }

    /// Open a unified consumer workspace with one exact native-package import
    /// slot declared in its IMPORTS table before authoring, so the stamped
    /// publication projection carries the declared slot.
    fn stage_unified_consumer_slot(
        server: &mut Server, name: &str, slot: &str, version: Option<&str>,
    ) -> String {
        let workspace = server.call("create_package", json!({
            "name": name,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let mut row = json!({"library": slot, "type": "native_package"});
        if let Some(version) = version {
            row["version"] = json!(version);
        }
        server.state.workspaces.get_mut(&id).unwrap().program.tables
            .get_mut("imports").unwrap()
            .insert(format!("{slot}:native_package"), row);
        id
    }

    /// Author the minimal body of a unified consumer candidate: one function
    /// bound to its entry interface, no calls. The entry interface belongs to
    /// the candidate's own package namespace. The raw result is returned so
    /// a rejected ChangeSet surfaces its resolver error.
    fn author_unified_consumer(
        server: &mut Server, id: &str, revision: u64, key: &str,
    ) -> Result<Value> {
        let name = server.state.workspaces[id].program.name.clone();
        server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": revision,
            "idempotency_key": key,
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> I32",
                 "canonical_body": "{ return 1i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": format!("{name}.main"),
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        }))
    }

    /// The production unified resolver (plan item 040): an available exact
    /// dependency resolves. A published unified provider is selected by its
    /// exact VersionHash pin among same-name providers, verify and commit
    /// admit the consumer with the resolved provider feeding the authorized
    /// graph, and the ADR-075 publication projection keeps the provider
    /// outside the caller's membership while the declared slot enters it
    /// without its selected version (U-IMP-6). Re-pinning the slot to another
    /// published snapshot of the same package resolves the new selection and
    /// changes the consuming snapshot identity without changing its
    /// VersionHash (ADR-073).
    #[test]
    fn unified_import_slot_resolves_the_published_provider() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (first_id, first_hash) =
            publish_unified_provider(&mut server, "unified_provider", "1", 7);
        let (second_id, second_hash) =
            publish_unified_provider(&mut server, "unified_provider", "2", 8);
        assert_ne!(first_hash, second_hash, "distinct selections carry distinct VersionHashes");
        assert_ne!(first_id, second_id);

        let id = stage_unified_consumer_slot(
            &mut server, "unified_consumer", "unified_provider", Some(&first_hash));
        let staged = author_unified_consumer(&mut server, &id, 0, "unified-consumer").unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let projection = &verified["publication_projection"];
        assert_eq!(projection["available"], json!(true), "{verified}");
        // The caller's own publication view: the provider rows feed the
        // authorized graph but never the caller's membership, and the
        // declared slot is projected without its selected version.
        let implementations = projection["projection"]["implementations"].as_array().unwrap();
        assert_eq!(implementations.len(), 1, "{projection}");
        let provider_value = server.state.snapshots[&first_id].tables["functions"]
            .keys().next().unwrap().clone();
        assert_ne!(implementations[0], json!(provider_value), "{projection}");
        assert_eq!(
            projection["projection"]["imports"],
            json!([{"library": "unified_provider", "type": "native_package"}]),
            "{projection}",
        );

        let committed = server.call("commit_workspace", scope).unwrap();
        let first_snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        let consumer_version = server.state.snapshots[&first_snapshot].tables["versions"]
            .keys().next().unwrap().clone();
        assert_eq!(
            server.state.snapshots[&first_snapshot].tables["imports"]
                ["unified_provider:native_package"]["version"],
            json!(first_hash),
        );

        // Re-pin the same slot to the second published snapshot of the same
        // package: the exact new pin resolves (the first provider cannot
        // satisfy it), the snapshot identity changes and the consumer's
        // VersionHash stays the same (ADR-073, U-IMP-6).
        let reopened = server.call("open_workspace", json!({"snapshot_id": first_snapshot})).unwrap();
        let reopened_id = reopened["workspace_id"].as_str().unwrap().to_owned();
        server.state.workspaces.get_mut(&reopened_id).unwrap().program.tables
            .get_mut("imports").unwrap()
            .insert("unified_provider:native_package".to_owned(),
                json!({"library": "unified_provider", "type": "native_package", "version": second_hash}));
        let staged = server.call("apply_change_set", json!({
            "workspace_id": reopened_id, "expected_revision": reopened["revision"],
            "idempotency_key": "unified-consumer-repin",
            "operations": [
                {"op": "set_version", "version": "2", "expected_version": "1"},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": reopened_id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let second_snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        assert_ne!(second_snapshot, first_snapshot);
        assert_eq!(
            server.state.snapshots[&second_snapshot].tables["versions"]
                .keys().next().unwrap(),
            &consumer_version,
            "re-pinning changes the snapshot identity, not the VersionHash",
        );
        assert_eq!(
            server.state.snapshots[&second_snapshot].tables["imports"]
                ["unified_provider:native_package"]["version"],
            json!(second_hash),
        );
    }

    /// Plan item 063: the unified Snapshot ID (specification section 3.1,
    /// proposed framing) is the catalog key of a unified snapshot. The
    /// committed consumer joins the catalog under the unified formula rather
    /// than the historical complete-program hash; re-pinning its import slot
    /// to another published snapshot of the same package changes the
    /// Snapshot ID while the VersionHash stays the same (the criterion);
    /// included verification evidence changes the identity too (022); the
    /// historical formula and its pinned shipped identities stay unchanged.
    #[test]
    fn unified_snapshot_identity_keys_the_catalog() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (first_id, first_hash) =
            publish_unified_provider(&mut server, "identity_provider", "1", 1);
        let (second_id, second_hash) =
            publish_unified_provider(&mut server, "identity_provider", "2", 2);
        assert_ne!(first_id, second_id);
        assert_ne!(first_hash, second_hash);

        let consumer = stage_unified_consumer_slot(
            &mut server, "identity_consumer", "identity_provider", Some(&first_hash));
        let staged = author_unified_consumer(&mut server, &consumer, 0, "identity-consumer").unwrap();
        let scope = json!({"workspace_id": consumer, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let first_snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        let program = &server.state.snapshots[&first_snapshot];
        assert_eq!(
            first_snapshot,
            llmlang_spg::unified_snapshot_id(
                &program.name, &program.manifest, &program.tables,
            ).unwrap(),
            "the catalog key is the unified Snapshot ID",
        );
        assert_ne!(
            first_snapshot,
            hash(&("llmlang-server-snapshot/v1", program)).unwrap(),
            "the historical complete-program hash is no longer the unified key",
        );

        // Re-pin the slot to the second published snapshot of the same
        // package (the criterion of plan item 063).
        let reopened = server.call("open_workspace", json!({"snapshot_id": first_snapshot})).unwrap();
        let reopened_id = reopened["workspace_id"].as_str().unwrap().to_owned();
        server.state.workspaces.get_mut(&reopened_id).unwrap().program.tables
            .get_mut("imports").unwrap()
            .insert("identity_provider:native_package".to_owned(),
                json!({"library": "identity_provider", "type": "native_package",
                    "version": second_hash}));
        let staged = server.call("apply_change_set", json!({
            "workspace_id": reopened_id, "expected_revision": reopened["revision"],
            "idempotency_key": "identity-consumer-repin",
            "operations": [
                {"op": "set_version", "version": "2", "expected_version": "1"},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": reopened_id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let second_snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        assert_ne!(second_snapshot, first_snapshot);
        assert_eq!(
            server.state.snapshots[&second_snapshot].tables["versions"]
                .keys().next().unwrap(),
            server.state.snapshots[&first_snapshot].tables["versions"]
                .keys().next().unwrap(),
            "re-pinning changes the Snapshot ID, not the VersionHash",
        );

        // An equal version with different included evidence remains a
        // separate snapshot (022): adding a verification run to the
        // committed content changes the identity.
        let mut with_evidence = server.state.snapshots[&second_snapshot].clone();
        with_evidence.tables.get_mut("verification_runs").unwrap()
            .insert("run-extra".to_owned(), json!({
                "run_id": "run-extra", "obligation_hash": "aa".repeat(32),
                "status": "VERIFIED", "toolchain_digest": "bb".repeat(32),
                "checked_at": "2026-12-14T00:00:00Z",
            }));
        assert_ne!(snapshot_id(&with_evidence).unwrap(), second_snapshot);

        // The historical identities stay unchanged: the shipped builtin
        // package imports under its pinned historical Snapshot ID.
        let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let imported = server.import(&draft.join("packages/builtin")).unwrap();
        assert_eq!(
            imported["snapshot_id"],
            json!("d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f"),
        );
    }

    /// Missing, wrong-pinned, ambiguous and edition-incompatible unified
    /// dependencies are rejected fail-closed (plan item 040): the resolver
    /// never substitutes a version for a missing selected one, ambiguity
    /// reports the candidate snapshot IDs in sorted order (022) and the
    /// ADR-061 edition compatibility is rechecked after selection without
    /// another search (C-4). Every rejection is an atomic ChangeSet refusal.
    #[test]
    fn unified_import_slots_fail_closed_on_missing_ambiguous_and_incompatible_providers() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (provider_id, provider_hash) =
            publish_unified_provider(&mut server, "unified_provider", "1", 7);
        let (legacy_id, legacy_hash) =
            publish_unified_provider(&mut server, "unified_legacy", "1", 9);
        let wrong_pin = "ab".repeat(32);

        // Missing package: no catalog snapshot carries the library name.
        let id = stage_unified_consumer_slot(
            &mut server, "unified_consumer", "unified_absent", Some(&provider_hash));
        let error = author_unified_consumer(&mut server, &id, 0, "missing-consumer").unwrap_err();
        assert_eq!(error.code, "MissingDependency", "{error}");

        // Wrong pin: the exact selected version is unavailable and no other
        // snapshot of the same package may substitute for it.
        let id = stage_unified_consumer_slot(
            &mut server, "unified_consumer", "unified_provider", Some(&wrong_pin));
        let error = author_unified_consumer(&mut server, &id, 0, "wrong-pin-consumer").unwrap_err();
        assert_eq!(error.code, "MissingDependency", "{error}");
        assert!(error.message.contains(wrong_pin.as_str()), "{error}");

        // Ambiguity: two authorized snapshots carry the same package name and
        // VersionHash. The rejection lists every candidate snapshot ID in
        // sorted order (022). The second snapshot is an equal version with a
        // different included import pin — pin data is outside the VersionHash
        // projection, so both snapshots keep the same VersionHash while their
        // unified Snapshot IDs differ (022, plan item 063).
        let mut replica = server.state.snapshots[&provider_id].clone();
        replica.tables.get_mut("imports").unwrap()
            .insert("libcrypto:shared_library_only".to_owned(),
                json!({"library": "libcrypto", "type": "shared_library_only",
                    "version": "3.0"}));
        let replica_id = snapshot_id(&replica).unwrap();
        assert_ne!(replica_id, provider_id);
        server.state.snapshots.insert(replica_id.clone(), replica);
        let id = stage_unified_consumer_slot(
            &mut server, "unified_consumer", "unified_provider", Some(&provider_hash));
        let error = author_unified_consumer(&mut server, &id, 0, "ambiguous-consumer").unwrap_err();
        assert_eq!(error.code, "ValidationFailed", "{error}");
        assert!(
            error.message.contains("ambiguous unified package import unified_provider"),
            "{error}",
        );
        let (first, second) = if provider_id < replica_id {
            (&provider_id, &replica_id)
        } else {
            (&replica_id, &provider_id)
        };
        let first_at = error.message.find(first.as_str()).expect("first candidate listed");
        let second_at = error.message.find(second.as_str()).expect("second candidate listed");
        assert!(first_at < second_at, "candidates are listed in sorted order: {error}");

        // Incompatible edition: the only candidate under the exact pin is
        // selected first and then rejected on the ADR-061 edition rule; the
        // resolver never searches for another selection afterwards.
        server.state.snapshots.get_mut(&legacy_id).unwrap()
            .manifest.language_version = llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION.into();
        let id = stage_unified_consumer_slot(
            &mut server, "unified_consumer", "unified_legacy", Some(&legacy_hash));
        let error = author_unified_consumer(&mut server, &id, 0, "edition-consumer").unwrap_err();
        assert_eq!(error.code, "UnsupportedProfile", "{error}");
        assert!(error.message.contains("dependency language version differs"), "{error}");
    }

    /// The unpinned branch of the exact resolution policy (022): a single
    /// authorized snapshot under the package is taken, several candidates are
    /// ambiguous and zero are missing; no implicit fallback to a newest
    /// snapshot and no substitution.
    #[test]
    fn unified_resolver_takes_the_single_unpinned_candidate() {
        fn unpinned_slot_program(server: &mut Server, name: &str, slot: &str) -> Program {
            let workspace = server.call("create_package", json!({
                "name": name,
                "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                "unified": true,
            })).unwrap();
            let id = workspace["workspace_id"].as_str().unwrap().to_owned();
            server.state.workspaces.get_mut(&id).unwrap().program.tables
                .get_mut("imports").unwrap()
                .insert(format!("{slot}:native_package"),
                    json!({"library": slot, "type": "native_package"}));
            server.state.workspaces.remove(&id).unwrap().program
        }

        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (provider_id, _hash) =
            publish_unified_provider(&mut server, "unified_provider", "1", 7);

        let program = unpinned_slot_program(&mut server, "unified_consumer", "unified_provider");
        let resolved = server.resolve_unified_dependencies(&program).unwrap();
        assert_eq!(resolved.len(), 1);
        assert!(resolved.contains_key(&provider_id));

        let missing = unpinned_slot_program(&mut server, "unified_other", "unified_absent");
        let error = match server.resolve_unified_dependencies(&missing) {
            Err(error) => error,
            Ok(_) => panic!("a missing unpinned dependency was accepted"),
        };
        assert_eq!(error.code, "MissingDependency", "{error}");

        // A second authorized snapshot under the same package makes the
        // unpinned request ambiguous. It is an equal version with a
        // different included import pin — a separate snapshot under the same
        // (package, VersionHash) pair (022, plan item 063).
        let mut replica = server.state.snapshots[&provider_id].clone();
        replica.tables.get_mut("imports").unwrap()
            .insert("libcrypto:shared_library_only".to_owned(),
                json!({"library": "libcrypto", "type": "shared_library_only",
                    "version": "3.0"}));
        let replica_id = snapshot_id(&replica).unwrap();
        assert_ne!(replica_id, provider_id);
        server.state.snapshots.insert(replica_id.clone(), replica);
        let error = match server.resolve_unified_dependencies(&program) {
            Err(error) => error,
            Ok(_) => panic!("an ambiguous unpinned dependency was accepted"),
        };
        assert_eq!(error.code, "ValidationFailed", "{error}");
        assert!(
            error.message.contains("ambiguous unified package import unified_provider")
                && error.message.contains(provider_id.as_str())
                && error.message.contains(replica_id.as_str()),
            "{error}",
        );
    }

    /// The unified IMPORTS rows author through the production change-set
    /// surface (plan item 101): the declared slot pins the published
    /// provider's exact VersionHash, verify resolves the slot through the
    /// production resolver against the catalog, and the committed snapshot
    /// carries the pinned IMPORTS row without any internal-file editing.
    #[test]
    fn unified_import_slots_author_through_the_change_set() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (provider_id, provider_hash) =
            publish_unified_provider(&mut server, "unified_provider", "1", 7);

        let workspace = server.call("create_package", json!({
            "name": "unified_consumer",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "unified-import-authoring",
            "operations": [
                {"op": "put_import", "library": "unified_provider",
                 "type": "native_package", "version": provider_hash},
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> I32",
                 "canonical_body": "{ return 1i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": "unified_consumer.main",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"},
                 "implementation": {"local": "main"}, "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let imports = server.state.workspaces[&id].program.tables["imports"].clone();
        assert_eq!(imports.len(), 1, "{imports:?}");
        assert_eq!(
            imports["unified_provider:native_package"],
            json!({"library": "unified_provider", "type": "native_package",
                "version": provider_hash}),
        );

        // The resolver consumes the declared slot at verification: the exact
        // pin selects the published provider and its rows feed the authorized
        // graph while staying outside the caller's membership (U-IMP-6).
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(
            verified["publication_projection"]["projection"]["imports"],
            json!([{"library": "unified_provider", "type": "native_package"}]),
            "{verified}",
        );

        let committed = server.call("commit_workspace", scope).unwrap();
        let snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        assert_ne!(snapshot, provider_id);
        assert_eq!(
            server.state.snapshots[&snapshot].tables["imports"]
                ["unified_provider:native_package"]["version"],
            json!(provider_hash),
        );
    }

    /// An unpinned native_package slot is workspace state until selection
    /// (U-IMP-3): the change set admits it, the resolver takes the single
    /// authorized candidate at verification, and the publication refuses it
    /// until the exact selected version is pinned through the same
    /// put_import operation.
    #[test]
    fn unified_unpinned_slot_pins_before_publication() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (provider_id, provider_hash) =
            publish_unified_provider(&mut server, "unified_provider", "1", 7);

        let workspace = server.call("create_package", json!({
            "name": "unified_consumer",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "unified-unpinned-slot",
            "operations": [
                {"op": "put_import", "library": "unified_provider",
                 "type": "native_package"},
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> I32",
                 "canonical_body": "{ return 1i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": "unified_consumer.main",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"},
                 "implementation": {"local": "main"}, "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        assert_eq!(
            server.state.workspaces[&id].program.tables["imports"]
                ["unified_provider:native_package"],
            json!({"library": "unified_provider", "type": "native_package"}),
        );

        // The resolver resolves the unpinned slot against the single
        // authorized candidate at verification.
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        // The unpinned slot over the empty base is a detected added slot:
        // the classification keys on declared-slot presence, never on the
        // selected version (regression: this comparison used to panic).
        assert_eq!(verified["changed_package_pins"], json!({
            "available": true,
            "added": ["unified_provider"],
            "removed": [],
            "changed": [],
        }), "{verified}");

        // The publication requires the selected version (U-IMP-3): the
        // commit fails closed and nothing is published.
        let error = server.call("commit_workspace", scope.clone()).unwrap_err();
        assert!(
            error.message.contains("published native package import has no selected version"),
            "{error}",
        );
        assert!(
            !server.state.snapshots.values().any(|program| program.name == "unified_consumer"
                && Server::unified_version_hash(program).is_ok()),
            "nothing was published",
        );

        // Pin the exact selected version in place and publish.
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "unified-pin-selected-version",
            "operations": [
                {"op": "put_import", "library": "unified_provider",
                 "type": "native_package", "version": provider_hash},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        // The same base now sees the slot pinned: still an added slot.
        assert_eq!(verified["changed_package_pins"], json!({
            "available": true,
            "added": ["unified_provider"],
            "removed": [],
            "changed": [],
        }), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        assert_ne!(snapshot, provider_id);
    }

    /// A qualified package/interface call authors through the production
    /// change-set surface (plan item 102): the consumer declares the exact
    /// slot through put_import, retains the requirement rows (the interface,
    /// its public contract and the exact signature) beside an anchor
    /// implementation, and the suspending caller's qualified spelling lowers
    /// through the retained catalog into the resolved AST reference. Unknown
    /// spellings and undeclared slots fail closed at authoring; the stored
    /// body keeps the resolved reference — never the spelling (U-FN-6) — and
    /// verify, commit and the save/load round-trip admit it.
    #[test]
    fn unified_qualified_package_call_authors_through_the_change_set() {
        use llmlang_spg::canonical_ast::AstEnvelope;
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (provider_id, provider_hash) =
            publish_unified_provider(&mut server, "unified_provider", "1", 7);

        let workspace = server.call("create_package", json!({
            "name": "unified_consumer",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();

        // The declared slot and the retained requirement rows: the interface
        // and public contract re-derive the provider's exact identities,
        // and the anchor implementation commits the exact signature
        // identity through the interface's public contract.
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "unified-package-call-retained-rows",
            "operations": [
                {"op": "put_import", "library": "unified_provider",
                 "type": "native_package", "version": provider_hash},
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "anchor", "signature": "() -> I32",
                 "canonical_body": "{ return 0i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "requirement",
                 "name": "unified_provider.value", "public_contract": {"local": "plain"}},
            ],
        })).unwrap();
        let program = &server.state.workspaces[&id].program;
        let contract_hash = staged["identities"]["plain"].as_str().unwrap().to_owned();
        let requirement = program.tables["interfaces"].values().next().unwrap().clone();
        assert_eq!(requirement["name"], json!("unified_provider.value"));
        let provider_interface = server.state.snapshots[&provider_id].tables["interfaces"]
            .values().next().unwrap().clone();
        assert_eq!(requirement["interface_hash"], provider_interface["interface_hash"],
            "the retained interface re-derives the provider's exact identity");
        let signature_hash = program.tables["functions"].values()
            .map(|row| row["function_signature_hash"].as_str().unwrap().to_owned())
            .collect::<BTreeSet<_>>();
        assert_eq!(signature_hash.len(), 1);

        // Unknown spellings and undeclared slots fail closed at authoring.
        // Local IDs live inside one change set, so the later operations pin
        // the retained contract by its exact hash.
        let revision = staged["revision"].as_u64().unwrap();
        let error = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": revision,
            "idempotency_key": "unified-package-call-unknown-spelling",
            "operations": [
                {"op": "put_function", "id": "caller",
                 "signature": "() -> I32 effects(suspends)",
                 "canonical_body": "{ return unified_provider::missing(); }",
                 "provided_contract": contract_hash},
            ],
        })).unwrap_err();
        assert!(
            error.message.contains("missing qualified package interface"),
            "{error}",
        );
        let error = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": revision,
            "idempotency_key": "unified-package-call-undeclared-slot",
            "operations": [
                {"op": "put_function", "id": "caller",
                 "signature": "() -> I32 effects(suspends)",
                 "canonical_body": "{ return other_pkg::value(); }",
                 "provided_contract": contract_hash},
            ],
        })).unwrap_err();
        assert!(
            error.message.contains("missing qualified package interface")
                || error.message.contains("does not resolve"),
            "{error}",
        );

        // The resolved call: the qualified spelling lowers through the
        // retained catalog and the stored body is the AST envelope with the
        // exact package-call reference.
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": revision,
            "idempotency_key": "unified-package-call-authoring",
            "operations": [
                {"op": "put_function", "id": "caller",
                 "signature": "() -> I32 effects(suspends)",
                 "canonical_body": "{ return unified_provider::value(); }",
                 "provided_contract": contract_hash},
                {"op": "put_interface", "id": "api", "name": "unified_consumer.caller",
                 "public_contract": contract_hash},
                {"op": "bind", "interface": {"local": "api"},
                 "implementation": {"local": "caller"}, "expected_implementation": null},
            ],
        })).unwrap();
        let caller = staged["identities"]["caller"].as_str().unwrap().to_owned();
        let row = server.state.workspaces[&id].program.tables["functions"][&caller].clone();
        let envelope: AstEnvelope = serde_json::from_value(row["canonical_body"].clone()).unwrap();
        assert!(
            !row["canonical_body"].as_str().is_some(),
            "the unified body is the AST envelope, never the source spelling",
        );
        let statements = envelope.body.statements;
        let llmlang_spg::canonical_ast::Statement::Return {
            value: llmlang_spg::canonical_ast::Expression::PackageCall { reference, .. },
        } = &statements[0] else {
            panic!("expected the resolved package call, got {statements:?}");
        };
        assert_eq!(reference.package_slot, "unified_provider");
        assert_eq!(reference.qualified_interface, "unified_provider.value");
        assert_eq!(reference.required_interface_hash, requirement["interface_hash"]);
        assert_eq!(
            reference.function_signature_hash,
            signature_hash.iter().next().unwrap().as_str(),
        );

        // Verify, commit and the save/load round-trip admit the resolved
        // reference; the suspending caller stays out of the proof program,
        // so the fail-closed proof boundary for package calls is untouched.
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let path = PathBuf::from(committed["package_path"].as_str().unwrap());
        let loaded = llmlang_spg::load(&path, VERSIONS, LoadOptions::default()).map_err(validation).unwrap();
        assert_eq!(
            loaded.tables["functions"][&caller]["canonical_body"],
            row["canonical_body"],
            "the resolved reference survives the save/load round-trip",
        );
    }

    /// A unified foreign declaration authors through the production
    /// change-set surface (plan item 102): the put_function body is the
    /// canonical foreign declaration (the ADR-073 fields with the C calling
    /// convention), it resolves its exact `(library, type)` row in the
    /// candidate's own IMPORTS table, and the stored FUNCTIONS row is the
    /// canonical foreign envelope under the ADR-074 identity. Verify, commit
    /// and the save/load round-trip admit it; referencing declarations fail
    /// closed.
    #[test]
    fn unified_foreign_declaration_authors_through_the_change_set() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "unified_foreign",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();

        // The declaration references a native-library row by (library, type);
        // a missing row or a package slot fails closed (U-FN-10).
        let error = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "unified-foreign-undeclared-row",
            "operations": [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "work", "signature": "() -> I32",
                 "canonical_body": {"foreign": {"library": "support",
                     "type": "shared_library_only", "symbol": "work",
                     "callingConvention": "C"}},
                 "provided_contract": {"local": "plain"}},
            ],
        })).unwrap_err();
        assert!(error.message.contains("missing reachable import"), "{error}");

        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "unified-foreign-authoring",
            "operations": [
                {"op": "put_import", "library": "support",
                 "type": "shared_library_only"},
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "work", "signature": "() -> I32",
                 "arch": "x86_64", "os": "linux",
                 "canonical_body": {"foreign": {"library": "support",
                     "type": "shared_library_only", "symbol": "work",
                     "callingConvention": "C"}},
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": "unified_foreign.work",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"},
                 "implementation": {"local": "work"}, "expected_implementation": null,
                 "arch": "x86_64", "os": "linux"},
            ],
        })).unwrap();
        let work = staged["identities"]["work"].as_str().unwrap().to_owned();
        let row = server.state.workspaces[&id].program.tables["functions"][&work].clone();
        assert_eq!(
            row["canonical_body"],
            json!({"encoding_version": 1, "foreign": {
                "library": "support", "type": "shared_library_only",
                "symbol": "work", "callingConvention": "C"}}),
            "{row:?}",
        );
        llmlang_spg::semantic_identity::SemanticFunction::from_row(&work, &row)
            .map_err(validation).unwrap();

        // A package-slot reference and an unsupported convention fail closed.
        let contract_hash = staged["identities"]["plain"].as_str().unwrap().to_owned();
        let revision = staged["revision"].as_u64().unwrap();
        let error = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": revision,
            "idempotency_key": "unified-foreign-package-slot",
            "operations": [
                {"op": "put_function", "id": "wrong", "signature": "() -> I32",
                 "canonical_body": {"foreign": {"library": "support",
                     "type": "native_package", "symbol": "work",
                     "callingConvention": "C"}},
                 "provided_contract": contract_hash},
            ],
        })).unwrap_err();
        assert!(error.message.contains("requires a native library import"), "{error}");

        // The removal guard: the import row cannot be removed while the
        // declaration references it.
        let error = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": revision,
            "idempotency_key": "unified-foreign-removal-guard",
            "operations": [
                {"op": "remove_import", "library": "support",
                 "type": "shared_library_only"},
            ],
        })).unwrap_err();
        assert!(
            error.message.contains("the foreign declaration of") && error.message.contains(work.as_str()),
            "{error}",
        );

        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let path = PathBuf::from(committed["package_path"].as_str().unwrap());
        let loaded = llmlang_spg::load(&path, VERSIONS, LoadOptions::default()).map_err(validation).unwrap();
        assert_eq!(
            loaded.tables["functions"][&work]["canonical_body"],
            row["canonical_body"],
            "the foreign envelope survives the save/load round-trip",
        );
    }

    /// The unified foreign envelope consumes the recorded foreign contract
    /// rules of its provided contract at admission (U-FN-10, owner decision
    /// of 2026-12-15): the ownership effect and the explicit call ABI are
    /// macOS aarch64 surfaces keyed on the exact binding, the shared-only
    /// slot resolves its macOS linkage as the system SDK whose effect must
    /// match the registry, and the recorded attributes classify with the
    /// 051-052 model over the exact signature. The recorded `open` surface —
    /// the `acquire_descriptor` effect with the `pointerOnly`/`variadicAfter`
    /// call ABI of the shipped darwin_io rules — authors, verifies and
    /// commits; every recorded-surface negative refuses fail-closed like the
    /// historical admission.
    #[test]
    fn unified_foreign_declaration_admits_its_recorded_contract_rules() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "unified_rules",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let rules = json!([
            {"kind": "foreign_effect", "predicate": "acquire_descriptor"},
            {"kind": "foreign_abi", "predicate": {"pointer_only": [0], "variadic_after": 2}},
        ]);
        let declaration = |library: &str, kind: &str, symbol: &str| json!({
            "library": library, "type": kind, "symbol": symbol,
            "callingConvention": "C",
        });
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "unified-rules-declaration",
            "operations": [
                {"op": "put_import", "library": "System", "type": "shared_library_only"},
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "open_surface", "rules": rules},
                {"op": "put_function", "id": "open",
                 "signature": "unsafe (path: ByteSlice, flags: I32, mode: I32) -> I32",
                 "arch": "aarch64", "os": "macos",
                 "canonical_body": {"foreign": declaration("System", "shared_library_only", "open")},
                 "provided_contract": {"local": "open_surface"}},
                {"op": "put_interface", "id": "api", "name": "unified_rules.open",
                 "public_contract": {"local": "open_surface"}},
                {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "open"},
                 "expected_implementation": null, "arch": "aarch64", "os": "macos"},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        assert!(committed["snapshot_id"].is_string(), "{committed}");

        // The negative surfaces, each through the production change-set
        // admission over one ruled declaration.
        let refused = |server: &mut Server, key: &str, name: &str,
                       rules: Value, canonical_body: Value, signature: &str,
                       arch: &str, os: &str, phrase: &str| {
            let workspace = server.call("create_package", json!({
                "name": name,
                "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                "unified": true,
            })).unwrap();
            let id = workspace["workspace_id"].as_str().unwrap().to_owned();
            let error = server.call("apply_change_set", json!({
                "workspace_id": id, "expected_revision": 0,
                "idempotency_key": key,
                "operations": [
                    {"op": "put_import", "library": "System", "type": "shared_library_only"},
                    {"op": "put_contract", "id": "surface", "rules": rules},
                    {"op": "put_function", "id": "foreign", "signature": signature,
                     "arch": arch, "os": os,
                     "canonical_body": canonical_body,
                     "provided_contract": {"local": "surface"}},
                ],
            })).unwrap_err();
            assert!(error.message.contains(phrase), "{error}");
        };
        let envelope = |declaration: Value| json!({"foreign": declaration});
        // An ownership effect off the macOS aarch64 binding refuses.
        refused(&mut server, "unified-rules-effect-linux", "unified_rules_effect_linux",
            json!([{"kind": "foreign_effect", "predicate": "acquire_descriptor"}]),
            envelope(declaration("System", "shared_library_only", "open")),
            "unsafe (path: ByteSlice, flags: I32, mode: I32) -> I32",
            "x86_64", "linux",
            "C import effects require a macOS aarch64 C provider");
        // An explicit call ABI off the macOS aarch64 binding refuses.
        refused(&mut server, "unified-rules-abi-linux", "unified_rules_abi_linux",
            json!([{"kind": "foreign_abi", "predicate": {"pointer_only": [0], "variadic_after": 2}}]),
            envelope(declaration("System", "shared_library_only", "open")),
            "unsafe (path: ByteSlice, flags: I32, mode: I32) -> I32",
            "x86_64", "linux",
            "explicit C call ABI is available on macOS aarch64");
        // A shared-only slot resolves its macOS linkage as the system SDK, so
        // an effect that does not match the registry of its symbol refuses.
        refused(&mut server, "unified-rules-registry", "unified_rules_registry",
            json!([{"kind": "foreign_effect", "predicate": "close_descriptor"}]),
            envelope(declaration("System", "shared_library_only", "open")),
            "unsafe (path: ByteSlice, flags: I32, mode: I32) -> I32",
            "aarch64", "macos",
            "system C import effect does not match its symbol");
        // An unrecognized system effect surface refuses.
        refused(&mut server, "unified-rules-unknown-symbol", "unified_rules_unknown",
            json!([{"kind": "foreign_effect", "predicate": "read_prefix"}]),
            envelope(declaration("System", "shared_library_only", "write")),
            "unsafe (fd: I32, src: \"&[U8]\") -> I64",
            "aarch64", "macos",
            "unrecognized system C import effect");
        // A pointer-only slot that addresses no borrowed scalar slice
        // parameter refuses through the 051-052 attribute validation.
        refused(&mut server, "unified-rules-non-slice", "unified_rules_non_slice",
            json!([{"kind": "foreign_abi", "predicate": {"pointer_only": [0]}}]),
            envelope(declaration("System", "shared_library_only", "stat")),
            "unsafe (fd: I32, command: I32) -> I32",
            "aarch64", "macos",
            "pointer_only requires borrowed scalar slice parameters");
        // A foreign rule on the contract of a non-foreign unified row
        // refuses like the historical profile.
        refused(&mut server, "unified-rules-non-foreign", "unified_rules_non_foreign",
            json!([{"kind": "foreign_effect", "predicate": "acquire_descriptor"}]),
            json!("{ return 1i64; }"),
            "() -> I64",
            "aarch64", "macos",
            "foreign rules require an imported implementation");
    }

    /// Compile one C static-archive fixture with the host toolchain. The
    /// archive defines `symbol` as `int symbol(int value)` computing the
    /// authored body.
    fn static_archive_fixture(root: &Path, name: &str, symbol: &str, body: &str) -> PathBuf {
        let source = root.join(format!("{name}.c"));
        fs::write(&source, format!("int {symbol}(int value) {{ {body} }}\n")).unwrap();
        let object = root.join(format!("{name}.o"));
        let compiled = std::process::Command::new("cc")
            .args(["-std=c17", "-fPIC", "-c"])
            .arg(&source).arg("-o").arg(&object)
            .output().unwrap();
        assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
        let archive = root.join(format!("lib{name}.a"));
        let archived = std::process::Command::new("ar")
            .arg("rcs").arg(&archive).arg(&object)
            .output().unwrap();
        assert!(archived.status.success(), "{}", String::from_utf8_lossy(&archived.stderr));
        archive
    }

    /// Stage one archive under the server state root's native-library
    /// directory of one target: the production discovery location of the
    /// historical archive staging and the unified artifact environment.
    fn install_staged_archive(state: &Path, target: &str, archive: &Path) {
        let directory = state.join("native-libraries").join(target);
        fs::create_dir_all(&directory).unwrap();
        fs::copy(archive, directory.join(archive.file_name().unwrap())).unwrap();
    }

    /// Author, verify and commit one unified package whose exported binding
    /// selects one static-library foreign declaration (the native import
    /// fixture of plan item 053). The declaration is portable, so its exact
    /// `(library, type)` slot resolves per build target; the binding selects
    /// it for the Linux x86-64 target and the C export publishes it. Returns
    /// the committed snapshot ID.
    fn commit_unified_foreign_export_fixture(
        server: &mut Server, name: &str, library: &str, symbol: &str, export_symbol: &str,
    ) -> String {
        let workspace = server.call("create_package", json!({
            "name": name,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": format!("{name}-declaration"),
            "operations": [
                {"op": "put_import", "library": library, "type": "static_library_only"},
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "foreign", "signature": "(value: I32) -> I32",
                 "canonical_body": {"foreign": {"library": library,
                     "type": "static_library_only", "symbol": symbol,
                     "callingConvention": "C"}},
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "api", "name": format!("{name}.foreign"),
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "foreign"},
                 "expected_implementation": null, "arch": "x86_64", "os": "linux"},
                {"op": "put_export", "interface": {"local": "api"},
                 "declaration": {"abi": "linux-x86_64-sysv", "symbol": export_symbol}},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        committed["snapshot_id"].as_str().unwrap().to_owned()
    }

    /// The native lowering of one unified foreign declaration links a real
    /// static archive through the production resolver (plan item 053): the
    /// exact slot resolution (047), the artifact discovery, eligibility
    /// exclusion and linkage selection (048–049) and the deterministic
    /// artifact choice with its machine validation (050) run inside the
    /// build lowering, before the historical C-import emission and staging
    /// machinery links the selected archive unchanged. A missing artifact
    /// fails the resolver before any compilation runs; the historical C
    /// import paths and byte outputs are untouched (the branch is
    /// unified-profile-only). Calling a foreign declaration from a unified
    /// source body stays with the caller-side integration work; the build
    /// reaches the declaration through its binding and C export.
    #[test]
    fn unified_foreign_declaration_links_a_static_archive_through_the_production_resolver() {
        let state = private_state_directory();
        let fixtures = tempfile::tempdir().unwrap();
        let archive = static_archive_fixture(fixtures.path(), "llmlang_vertical_math",
            "llmlang_vertical_double", "return value * 2;");
        let mut server = Server::open(state.path()).unwrap();
        let snapshot = commit_unified_foreign_export_fixture(&mut server, "unified_native",
            "llmlang_vertical_math", "llmlang_vertical_double", "llmlang_c_double");

        // Without the artifact the production resolver refuses the build with
        // its own diagnostic naming the exact slot and target.
        let failure = server.call("build_package", json!({
            "snapshot_id": snapshot, "target": "linux-x86_64", "artifact_kind": "c_shared",
        })).unwrap_err();
        assert_eq!(failure.code, "BuildFailed");
        assert!(failure.message.contains(
            "no eligible native artifact candidate for llmlang_vertical_math:static_library_only on linux-x86_64-sysv"),
            "{failure}");

        // The staged archive resolves through the production chain, links
        // through the historical staging machinery and the artifact computes
        // the foreign function's result.
        install_staged_archive(state.path(), "linux-x86_64", &archive);
        let built = server.call("build_package", json!({
            "snapshot_id": snapshot, "target": "linux-x86_64", "artifact_kind": "c_shared",
        })).unwrap();
        let imports = built["native_imports"].as_object().unwrap();
        assert_eq!(imports.len(), 1, "{built}");
        let import = imports.values().next().unwrap();
        assert_eq!(import["library"], "llmlang_vertical_math", "{built}");
        assert_eq!(import["symbol"], "llmlang_vertical_double", "{built}");
        assert_eq!(import["linkage"], "static_archive", "{built}");
        assert_eq!(import["abi"], "linux-x86_64-sysv", "{built}");
        let header = PathBuf::from(built["header"].as_str().unwrap());
        let library = PathBuf::from(built["artifact"].as_str().unwrap());
        let consumer = fixtures.path().join("consumer.c");
        fs::write(&consumer, format!(
            "#include \"{header_name}\"\n#include <assert.h>\n\nint main(void) {{\n    assert(llmlang_c_double(21) == 42);\n    return 0;\n}}\n",
            header_name = header.file_name().unwrap().to_string_lossy(),
        )).unwrap();
        let binary = fixtures.path().join("unified_foreign_consumer");
        let compiled = std::process::Command::new("cc")
            .arg("-I").arg(header.parent().unwrap())
            .arg(&consumer).arg(&library).arg("-o").arg(&binary)
            .output().unwrap();
        assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
        let outcome = std::process::Command::new(&binary).output().unwrap();
        assert!(outcome.status.success(), "{}", outcome.status);
    }

    /// The build receipt records the exact resolved native artifact and the
    /// resolution replays reproducibly (plan item 054): the receipt carries
    /// the artifact identity, provenance, actual linkage, resolved slot and
    /// the Function ABI Contract beside the historical native_imports field
    /// and the 065 resolved-dependency receipt, and a repeated build of the
    /// same snapshot records the identical fields, so the saved context fully
    /// reproduces the native dependency resolution.
    #[test]
    fn unified_build_receipt_records_the_resolved_native_artifact_reproducibly() {
        let state = private_state_directory();
        let fixtures = tempfile::tempdir().unwrap();
        let archive = static_archive_fixture(fixtures.path(), "llmlang_receipt_math",
            "llmlang_receipt_triple", "return value * 3;");
        let mut server = Server::open(state.path()).unwrap();
        let snapshot = commit_unified_foreign_export_fixture(&mut server, "unified_receipt",
            "llmlang_receipt_math", "llmlang_receipt_triple", "llmlang_c_triple");
        install_staged_archive(state.path(), "linux-x86_64", &archive);
        let args = json!({"snapshot_id": snapshot, "target": "linux-x86_64",
            "artifact_kind": "c_shared"});
        let first = server.call("build_package", args.clone()).unwrap();
        let second = server.call("build_package", args).unwrap();

        // The resolved artifact fields: the exact slot, the actual linkage,
        // the content-hash artifact identity, its provenance and the computed
        // Function ABI Contract of the emitted call.
        let resolutions = first["native_resolutions"].as_array().unwrap();
        assert_eq!(resolutions.len(), 1, "{first}");
        let resolution = &resolutions[0];
        assert_eq!(resolution["library"], "llmlang_receipt_math", "{first}");
        assert_eq!(resolution["type"], "static_library_only", "{first}");
        assert_eq!(resolution["symbol"], "llmlang_receipt_triple", "{first}");
        assert_eq!(resolution["abi"], "linux-x86_64-sysv", "{first}");
        assert_eq!(resolution["linkage"], "static", "{first}");
        assert_eq!(resolution["provenance"], "staged", "{first}");
        let identity = resolution["identity"].as_str().unwrap();
        assert_eq!(identity.len(), 64, "{first}");
        assert!(
            identity.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
            "{first}",
        );
        assert_eq!(resolution["contract"]["target_abi"], "linux-x86_64-sysv", "{first}");
        assert_eq!(resolution["contract"]["calling_convention"], "C", "{first}");
        assert_eq!(resolution["contract"]["data_model"], "LP64", "{first}");
        assert_eq!(resolution["contract"]["parameters"][0]["class"], "integer", "{first}");
        assert_eq!(
            resolution["contract"]["parameters"][0]["placement"]["registers"],
            json!(["rdi"]), "{first}",
        );
        assert_eq!(resolution["contract"]["result"]["placement"]["registers"], json!(["rax"]), "{first}");

        // The resolution replays: the repeated build records the identical
        // resolved artifacts, linkage and dependency fields.
        for field in ["native_imports", "native_resolutions", "resolved_dependencies"] {
            assert_eq!(first[field], second[field], "{field} of {first} vs {second}");
        }
    }

    /// The two-target vertical (plan item 055): one unified package carries
    /// two target bindings of two foreign declarations with different
    /// external dependencies — a staged static archive for Linux x86-64 and
    /// a system SDK provider for macOS aarch64 — and every build resolves
    /// only its own target's declarations through the production resolver
    /// (`build_package`), never through the isolated selection functions.
    /// The Linux build links and runs its own archive without any macOS
    /// backend; the macOS build fails closed with the resolver's
    /// missing-candidate diagnostic for its own required dependency (the
    /// macOS SDK backend is absent on this Linux host), and an artifact
    /// installed for one target never satisfies the other target's slot.
    /// Boundary, recorded honestly: the full two-target rustc compilation
    /// needs both compiler toolchains, so on this Linux host the vertical is
    /// verified to the resolution and linkage level, which is where the
    /// criterion is decided; a full macOS build requires a macOS host
    /// outside this scope.
    #[test]
    fn unified_two_target_vertical_resolves_only_its_own_target_dependencies() {
        let state = private_state_directory();
        let fixtures = tempfile::tempdir().unwrap();
        let archive = static_archive_fixture(fixtures.path(), "llmlang_two_target_math",
            "llmlang_two_target_double", "return value * 2;");
        let mut server = Server::open(state.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "unified_two_target",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "two-target-declarations",
            "operations": [
                {"op": "put_import", "library": "llmlang_two_target_math",
                 "type": "static_library_only"},
                {"op": "put_import", "library": "System", "type": "shared_library_only"},
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": "{ return 1i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_function", "id": "foreign_math", "signature": "(value: I32) -> I32",
                 "canonical_body": {"foreign": {"library": "llmlang_two_target_math",
                     "type": "static_library_only", "symbol": "llmlang_two_target_double",
                     "callingConvention": "C"}},
                 "provided_contract": {"local": "plain"}},
                {"op": "put_function", "id": "foreign_system", "signature": "(value: I32) -> I32",
                 "canonical_body": {"foreign": {"library": "System",
                     "type": "shared_library_only", "symbol": "llmlang_two_target_abs",
                     "callingConvention": "C"}},
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": "unified_two_target.main",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"},
                 "implementation": {"local": "main"}, "expected_implementation": null},
                {"op": "put_interface", "id": "linux_api",
                 "name": "unified_two_target.linux_math", "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "linux_api"},
                 "implementation": {"local": "foreign_math"}, "expected_implementation": null,
                 "arch": "x86_64", "os": "linux"},
                {"op": "put_interface", "id": "macos_api",
                 "name": "unified_two_target.macos_system", "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "macos_api"},
                 "implementation": {"local": "foreign_system"}, "expected_implementation": null,
                 "arch": "aarch64", "os": "macos"},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();

        // The Linux build resolves and links its own static archive and never
        // probes the macOS backend: the missing macOS implementation of the
        // macOS-only binding is not a Linux dependency, so the executable
        // builds and runs.
        install_staged_archive(state.path(), "linux-x86_64", &archive);
        let built = server.call("build_package", json!({
            "snapshot_id": snapshot, "target": "linux-x86_64",
        })).unwrap();
        assert_eq!(built["target"], "linux-x86_64", "{built}");
        let imports = built["native_imports"].as_object().unwrap();
        assert_eq!(imports.len(), 1, "{built}");
        assert_eq!(imports.values().next().unwrap()["library"], "llmlang_two_target_math", "{built}");
        let outcome = std::process::Command::new(built["artifact"].as_str().unwrap()).output().unwrap();
        assert_eq!(outcome.status.code(), Some(1), "{}", outcome.status);

        // The macOS build requires its own System SDK dependency: even with
        // the Linux archive installed, the production resolver refuses the
        // macOS target with its own missing-candidate diagnostic naming the
        // exact slot and the macOS ABI.
        let failure = server.call("build_package", json!({
            "snapshot_id": snapshot, "target": "macos-aarch64",
        })).unwrap_err();
        assert_eq!(failure.code, "BuildFailed");
        assert!(failure.message.contains(
            "no eligible native artifact candidate for System:shared_library_only on macos-aarch64-c"),
            "{failure}");

        // Target isolation: the same archive installed only for the macOS
        // target never satisfies the Linux slot — the Linux build fails with
        // its own missing-candidate diagnostic while a macOS artifact of the
        // same library exists.
        fs::remove_file(
            state.path().join("native-libraries/linux-x86_64/libllmlang_two_target_math.a"),
        ).unwrap();
        install_staged_archive(state.path(), "aarch64-macos", &archive);
        let failure = server.call("build_package", json!({
            "snapshot_id": snapshot, "target": "linux-x86_64",
        })).unwrap_err();
        assert_eq!(failure.code, "BuildFailed");
        assert!(failure.message.contains(
            "no eligible native artifact candidate for llmlang_two_target_math:static_library_only on linux-x86_64-sysv"),
            "{failure}");
    }

    /// Re-publish a committed unified snapshot under its own binding-version
    /// label with the selected import pin of one native-package slot changed
    /// to `new_pin`. The pin data is outside the VersionHash projection
    /// (U-IMP-6), so the new snapshot keeps the `(package, VersionHash)`
    /// pair and changes only the Snapshot ID (022, plan item 063). Returns
    /// the commit response.
    fn republish_with_changed_pin(
        server: &mut Server, snapshot: &str, slot: &str, new_pin: &str, key: &str,
    ) -> Value {
        let reopened = server.call("open_workspace", json!({"snapshot_id": snapshot})).unwrap();
        let workspace_id = reopened["workspace_id"].as_str().unwrap().to_owned();
        let revision = reopened["revision"].as_u64().unwrap();
        let label = server.state.workspaces[&workspace_id].program.selection
            .binding_version.clone().expect("committed binding version");
        server.state.workspaces.get_mut(&workspace_id).unwrap().program.tables
            .get_mut("imports").unwrap()
            .insert(format!("{slot}:native_package"),
                json!({"library": slot, "type": "native_package", "version": new_pin}));
        let staged = server.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": revision,
            "idempotency_key": key,
            "operations": [
                {"op": "set_version", "version": label, "expected_version": label},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": workspace_id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        server.call("commit_workspace", scope).unwrap()
    }

    /// Plan item 064: the publication catalog retains every unified snapshot
    /// of one package version. Re-publishing the committed provider under
    /// its own binding-version label with a changed import pin stores a
    /// second snapshot of the same `(package, VersionHash)` instead of
    /// rejecting the label or overwriting the first snapshot; both snapshots
    /// stay available under their own Snapshot IDs and re-import from their
    /// own published packages; republishing identical content reuses the
    /// published snapshot (022).
    #[test]
    fn unified_publish_retains_every_snapshot_of_one_package_version() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();

        // The provider imports one helper package, so its IMPORTS row
        // carries a selected pin to change; two helper snapshots offer two
        // real pins with different VersionHashes.
        let (helper_one, helper_one_hash) =
            publish_unified_provider(&mut server, "retained_helper", "1", 1);
        let (helper_two, helper_two_hash) =
            publish_unified_provider(&mut server, "retained_helper", "2", 2);
        assert_ne!(helper_one_hash, helper_two_hash);
        let workspace = stage_unified_consumer_slot(
            &mut server, "retained_provider", "retained_helper", Some(&helper_one_hash));
        let staged = author_unified_consumer(&mut server, &workspace, 0, "retained-provider").unwrap();
        let scope = json!({"workspace_id": workspace, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let first_id = committed["snapshot_id"].as_str().unwrap().to_owned();
        let version_hash = server.state.snapshots[&first_id].tables["versions"]
            .keys().next().unwrap().clone();

        // Re-publish under the same binding-version label with the changed
        // import pin: the second snapshot keeps the same
        // (package, VersionHash) and changes the Snapshot ID.
        let committed = republish_with_changed_pin(
            &mut server, &first_id, "retained_helper", &helper_two_hash,
            "retained-provider-repin",
        );
        let second_id = committed["snapshot_id"].as_str().unwrap().to_owned();
        assert_ne!(second_id, first_id);
        assert_eq!(committed["version"], json!("1"), "the binding-version label is retained");
        assert_eq!(
            server.state.snapshots[&second_id].tables["versions"].keys().next().unwrap(),
            &version_hash,
            "both snapshots carry the same (package, VersionHash)",
        );
        assert_eq!(
            server.state.snapshots[&second_id].tables["imports"]
                ["retained_helper:native_package"]["version"],
            json!(helper_two_hash),
        );

        // Both snapshots are retained and available: the catalog holds
        // exactly them, each keeps its own import pin, each opens under its
        // own Snapshot ID and each re-imports from its own published
        // package under the same identity.
        let labeled: Vec<&String> = server.state.snapshots.iter()
            .filter(|(_, program)| program.name == "retained_provider"
                && program.selection.binding_version.as_deref() == Some("1"))
            .map(|(id, _)| id)
            .collect();
        assert_eq!(labeled.len(), 2, "{labeled:?}");
        assert!(labeled.contains(&&first_id) && labeled.contains(&&second_id));
        assert_eq!(
            server.state.snapshots[&first_id].tables["imports"]
                ["retained_helper:native_package"]["version"],
            json!(helper_one_hash),
        );
        assert!(server.call("open_workspace", json!({"snapshot_id": first_id})).is_ok());
        assert!(server.call("open_workspace", json!({"snapshot_id": second_id})).is_ok());
        let first_path = server.package_path(&server.state.snapshots[&first_id]).unwrap();
        let second_path = server.package_path(&server.state.snapshots[&second_id]).unwrap();
        assert_ne!(first_path, second_path, "the second publication never overwrites the first");
        assert!(first_path.is_dir() && second_path.is_dir());
        let mut fresh = Server::open(private_state_directory().path()).unwrap();
        for helper in [&helper_one, &helper_two] {
            let path = server.package_path(&server.state.snapshots[helper]).unwrap();
            let imported = fresh.call("import_package", json!({"path": path})).unwrap();
            assert_eq!(imported["snapshot_id"], json!(helper));
        }
        let imported = fresh.call("import_package", json!({"path": first_path})).unwrap();
        assert_eq!(imported["snapshot_id"], json!(first_id));
        let imported = fresh.call("import_package", json!({"path": second_path})).unwrap();
        assert_eq!(imported["snapshot_id"], json!(second_id));
        assert_eq!(fresh.state.snapshots.len(), 4);

        // Republishing the identical content reuses the published snapshot:
        // the same Snapshot ID comes back and no third snapshot appears.
        let reopened = server.call("open_workspace", json!({"snapshot_id": first_id})).unwrap();
        let recommitted = server.call("commit_workspace", json!({
            "workspace_id": reopened["workspace_id"],
            "expected_revision": reopened["revision"],
        })).unwrap();
        assert_eq!(recommitted["snapshot_id"], json!(first_id));
        let labeled = server.state.snapshots.values()
            .filter(|program| program.name == "retained_provider"
                && program.selection.binding_version.as_deref() == Some("1"))
            .count();
        assert_eq!(labeled, 2, "the identical republish reuses one snapshot");
    }

    /// Plan item 066: the VersionHash collision check at publication. A
    /// catalog snapshot that claims the same `(package, VersionHash)` with
    /// a different canonical selected manifest is an integrity failure
    /// (022): republishing the identical candidate surfaces the integrity
    /// error instead of reusing the published snapshot, and the failed
    /// commit writes nothing. A changed import pin under the same
    /// VersionHash is not a collision — the pin is an excluded field
    /// (U-IMP-6) — and stays a separate snapshot (plan item 064).
    #[test]
    fn unified_publication_fails_closed_on_a_version_hash_collision() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (first_id, _) = publish_unified_provider(&mut server, "collision_provider", "1", 5);
        let version_hash = server.state.snapshots[&first_id].tables["versions"]
            .keys().next().unwrap().clone();

        // Open the workspace on the untampered snapshot before the surgery,
        // so the candidate itself stays the exact published content.
        let reopened = server.call("open_workspace", json!({"snapshot_id": first_id})).unwrap();
        let scope = json!({
            "workspace_id": reopened["workspace_id"], "expected_revision": reopened["revision"],
        });

        // Catalog surgery: a second authorized snapshot joins the catalog
        // claiming the same VersionHash with a different canonical selected
        // manifest. The staged candidate keeps the identical manifest, so
        // only the collision check can tell the two apart.
        let mut replica = server.state.snapshots[&first_id].clone();
        replica.tables.get_mut("versions").unwrap()
            .get_mut(&version_hash).unwrap()
            .get_mut("selected_manifest").unwrap()
            ["constants"] = json!(["ab".repeat(32)]);
        let replica_id = format!("collision-replica-{first_id}");
        server.state.snapshots.insert(replica_id.clone(), replica);
        let before: BTreeSet<_> = server.state.snapshots.keys().cloned().collect();

        let error = match server.call("commit_workspace", scope) {
            Err(error) => error,
            Ok(_) => panic!("a VersionHash collision was published or reused silently"),
        };
        assert_eq!(error.code, "ValidationFailed", "{error}");
        assert!(error.message.contains("VersionHash integrity failure"), "{error}");
        assert!(
            error.message.contains(&replica_id) && error.message.contains(&version_hash),
            "{error}",
        );

        // The failed publication wrote nothing: the catalog keeps exactly
        // the snapshots it held before and the published package is
        // untouched under its own Snapshot ID.
        let after: BTreeSet<_> = server.state.snapshots.keys().cloned().collect();
        assert_eq!(after, before, "{after:?}");
        let metadata: PackageMetadata = read_json(
            &server.package_path(&server.state.snapshots[&first_id]).unwrap()
                .join("package.json"),
        ).unwrap();
        assert_eq!(metadata.snapshot_id, first_id);
    }

    /// Plan item 067: atomic concurrent publication. Concurrent commits of
    /// identical selections all reuse one snapshot and return the same
    /// Snapshot ID; concurrent commits of different selections retain every
    /// snapshot — none lost, none partial — under one shared binding-version
    /// label without a label conflict. The publication gate serializes the
    /// resolve-to-store section of every commit and import, the request loop
    /// serializes whole calls and the state directory lock excludes other
    /// processes, so each publication observes one catalog generation.
    #[test]
    fn concurrent_unified_publications_are_atomic() {
        fn prepare_workspace(
            server: &mut Server, name: &str, label: Option<&str>, result: i64, key: &str,
        ) -> Value {
            let opened = server.call("create_package", json!({
                "name": name,
                "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                "unified": true,
            })).unwrap();
            let id = opened["workspace_id"].as_str().unwrap().to_owned();
            let mut operations = Vec::new();
            if let Some(label) = label {
                operations.push(json!({"op": "set_version", "version": label, "expected_version": null}));
            }
            operations.extend([
                json!({"op": "put_contract", "id": "plain", "rules": []}),
                json!({"op": "put_function", "id": "value", "signature": "() -> I32",
                 "canonical_body": format!("{{ return {result}i32; }}"),
                 "provided_contract": {"local": "plain"}}),
                json!({"op": "put_interface", "id": "entry", "name": format!("{name}.value"),
                 "public_contract": {"local": "plain"}}),
                json!({"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "value"},
                 "expected_implementation": null}),
                json!({"op": "set_entry_point", "implementation": {"local": "value"},
                 "expected_implementation": null}),
            ]);
            let staged = server.call("apply_change_set", json!({
                "workspace_id": id, "expected_revision": 0,
                "idempotency_key": key, "operations": operations,
            })).unwrap();
            json!({"workspace_id": id, "expected_revision": staged["revision"]})
        }

        fn commit_all(
            server: &std::sync::Arc<std::sync::Mutex<Server>>, scopes: Vec<Value>,
        ) -> Vec<Value> {
            std::thread::scope(|threads| scopes.into_iter().map(|scope| {
                let server = std::sync::Arc::clone(server);
                threads.spawn(move || {
                    server.lock().unwrap().call("commit_workspace", scope).unwrap()
                }).join().unwrap()
            }).collect())
        }

        let state = private_state_directory();
        let server = std::sync::Arc::new(std::sync::Mutex::new(
            Server::open(state.path()).unwrap(),
        ));
        let mut scopes = Vec::new();
        for index in 0..4 {
            let mut server = server.lock().unwrap();
            scopes.push(prepare_workspace(
                &mut server, "atomic_same", Some("1"), 42, &format!("atomic-same-{index}"),
            ));
        }
        for index in 0..4 {
            let mut server = server.lock().unwrap();
            scopes.push(prepare_workspace(
                &mut server, "atomic_different", Some("1"), index as i64 + 1,
                &format!("atomic-different-{index}"),
            ));
        }
        let (identical, different) = scopes.split_at(4);

        // Identical selections: every concurrent commit succeeds with the
        // same Snapshot ID and the catalog keeps exactly one snapshot.
        let ids: BTreeSet<String> = commit_all(&server, identical.to_vec()).into_iter()
            .map(|committed| {
                assert_eq!(committed["version"], json!("1"), "{committed}");
                committed["snapshot_id"].as_str().unwrap().to_owned()
            })
            .collect();
        assert_eq!(ids.len(), 1, "{ids:?}");
        {
            let catalog = server.lock().unwrap();
            let retained: Vec<&String> = catalog.state.snapshots.iter()
                .filter(|(_, program)| {
                    program.name == "atomic_same" && !program.tables["versions"].is_empty()
                })
                .map(|(id, _)| id)
                .collect();
            assert_eq!(retained, vec![ids.iter().next().unwrap()], "{retained:?}");
        }

        // Different selections: every concurrent commit retains its own
        // snapshot — no lost update, no partial publication — and the shared
        // binding-version label never conflicts between unified snapshots.
        let different_ids: Vec<String> = commit_all(&server, different.to_vec()).into_iter()
            .map(|committed| committed["snapshot_id"].as_str().unwrap().to_owned())
            .collect();
        let catalog = server.lock().unwrap();
        assert_eq!(different_ids.len(), 4, "{different_ids:?}");
        let distinct: BTreeSet<&String> = different_ids.iter().collect();
        assert_eq!(distinct.len(), 4, "{different_ids:?}");
        for id in &different_ids {
            let program = &catalog.state.snapshots[id];
            assert_eq!(program.selection.binding_version.as_deref(), Some("1"));
            assert!(
                catalog.package_path(program).unwrap().is_dir(),
                "no lost snapshot: {id}",
            );
        }
    }

    /// Plan item 068: the production publication pipeline computes the
    /// identifiers of a unified package automatically. A unified candidate
    /// authors and publishes without any set_version operation or manual
    /// binding version: the commit response carries the content-addressed
    /// Snapshot ID and the VersionHash stamped into the published VERSIONS
    /// row, the optional label stays unset, the published package
    /// re-imports with the same identity and the identical republish
    /// reuses the snapshot. The historical API is unchanged: a historical
    /// candidate still cannot select exports without a manual binding
    /// version.
    #[test]
    fn unified_publication_computes_identifiers_without_a_manual_binding_version() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "auto_identified",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "auto-identified-authoring",
            "operations": [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "value", "signature": "() -> I32",
                 "canonical_body": "{ return 9i32; }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": "auto_identified.value",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "value"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "value"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();

        // The response carries both content-addressed identifiers beside
        // the unset optional label.
        let snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        let version_hash = committed["version_hash"].as_str().unwrap().to_owned();
        assert_eq!(committed["version"], json!(null), "{committed}");
        assert_eq!(
            &server.state.snapshots[&snapshot].tables["versions"][&version_hash]
                ["selected_manifest"].to_string(),
            &server.state.snapshots[&snapshot].tables["versions"].values().next().unwrap()
                ["selected_manifest"].to_string(),
            "the response VersionHash addresses the stamped selected manifest",
        );
        assert_eq!(
            server.state.snapshots[&snapshot].selection.binding_version,
            None,
            "no label was supplied and none is synthesized",
        );

        // The published package re-imports with the same identity and the
        // same unset label, and the identical republish reuses the
        // snapshot without any manual binding version.
        let path = committed["package_path"].as_str().unwrap();
        let mut fresh = Server::open(private_state_directory().path()).unwrap();
        let imported = fresh.call("import_package", json!({"path": path})).unwrap();
        assert_eq!(imported["snapshot_id"], json!(snapshot));
        assert_eq!(imported["version"], json!(null));
        let reopened = server.call("open_workspace", json!({"snapshot_id": snapshot})).unwrap();
        let recommitted = server.call("commit_workspace", json!({
            "workspace_id": reopened["workspace_id"], "expected_revision": reopened["revision"],
        })).unwrap();
        assert_eq!(recommitted["snapshot_id"], json!(snapshot));
        assert_eq!(recommitted["version_hash"], json!(version_hash));

        // The historical API is unchanged: a historical candidate still
        // cannot select exports without a manual binding version.
        let historical = server.call("create_package", json!({
            "name": "auto_identified_historical",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let error = match server.call("apply_change_set", json!({
            "workspace_id": historical["workspace_id"], "expected_revision": 0,
            "idempotency_key": "auto-identified-historical-authoring",
            "operations": [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "value", "signature": "() -> I32",
                 "canonical_body": "{ return 1i32; }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": "auto_identified_historical.value",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "value"},
                 "expected_implementation": null},
            ],
        })) {
            Err(error) => error,
            Ok(_) => panic!("a historical candidate authored exports without a binding version"),
        };
        assert_eq!(error.code, "InvalidArguments", "{error}");
        assert!(
            error.message.contains("set a binding version before"),
            "{error}",
        );
    }

    /// Plan item 064: the 022 policy over a multi-snapshot catalog reached
    /// through the production publish path. A committed consumer re-resolves
    /// its recorded VersionHash pin to the recorded provider snapshot after
    /// another snapshot of the same package is published (the replay leg),
    /// and two snapshots under one `(package, VersionHash)` make a fresh
    /// resolution ambiguous with the candidates reported in sorted Snapshot
    /// ID order — never silently resolved.
    #[test]
    fn unified_resolution_replays_and_surfaces_ambiguity_over_a_multi_snapshot_catalog() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (_helper_one, helper_one_hash) =
            publish_unified_provider(&mut server, "resolution_helper", "1", 1);
        let (_, helper_two_hash) =
            publish_unified_provider(&mut server, "resolution_helper", "2", 2);
        assert_ne!(helper_one_hash, helper_two_hash);
        let workspace = stage_unified_consumer_slot(
            &mut server, "resolution_provider", "resolution_helper", Some(&helper_one_hash));
        let staged = author_unified_consumer(&mut server, &workspace, 0, "resolution-provider").unwrap();
        let scope = json!({"workspace_id": workspace, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let provider_id = committed["snapshot_id"].as_str().unwrap().to_owned();
        let version_hash = server.state.snapshots[&provider_id].tables["versions"]
            .keys().next().unwrap().clone();

        // The consumer commits with the recorded pin.
        let consumer = stage_unified_consumer_slot(
            &mut server, "resolution_consumer", "resolution_provider", Some(&version_hash));
        let staged = author_unified_consumer(&mut server, &consumer, 0, "resolution-consumer").unwrap();
        let scope = json!({"workspace_id": consumer, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let consumer_id = committed["snapshot_id"].as_str().unwrap().to_owned();
        assert_eq!(
            server.state.snapshots[&consumer_id].tables["imports"]
                ["resolution_provider:native_package"]["version"],
            json!(version_hash),
        );

        // Another snapshot of the same package under another VersionHash
        // joins the catalog: the recorded pin still selects exactly the
        // recorded snapshot (022 replay leg) and the identical consumer
        // republish reuses its own snapshot.
        let (other_id, other_hash) =
            publish_unified_provider(&mut server, "resolution_provider", "2", 8);
        assert_ne!(other_id, provider_id);
        assert_ne!(other_hash, version_hash);
        let reopened = server.call("open_workspace", json!({"snapshot_id": consumer_id})).unwrap();
        let scope = json!({
            "workspace_id": reopened["workspace_id"], "expected_revision": reopened["revision"],
        });
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let recommitted = server.call("commit_workspace", scope).unwrap();
        assert_eq!(
            recommitted["snapshot_id"], json!(consumer_id),
            "the recorded pin replays the recorded snapshot",
        );

        // A second snapshot of the SAME VersionHash joins the catalog via
        // the publish path (a changed import pin under the same label): a
        // fresh resolution under the pair is now ambiguous (022), with the
        // candidates reported in sorted Snapshot ID order.
        let committed = republish_with_changed_pin(
            &mut server, &provider_id, "resolution_helper", &helper_two_hash,
            "resolution-provider-replica",
        );
        let replica_id = committed["snapshot_id"].as_str().unwrap().to_owned();
        assert_ne!(replica_id, provider_id);
        assert_eq!(
            server.state.snapshots[&replica_id].tables["versions"].keys().next().unwrap(),
            &version_hash,
            "the replica keeps the same (package, VersionHash)",
        );
        let pinned = stage_unified_consumer_slot(
            &mut server, "resolution_pinned_consumer", "resolution_provider", Some(&version_hash));
        let error = author_unified_consumer(&mut server, &pinned, 0, "pinned-ambiguous").unwrap_err();
        assert!(
            error.message.contains("ambiguous unified package import resolution_provider"),
            "{error}",
        );
        let (first, second) = if provider_id < replica_id {
            (&provider_id, &replica_id)
        } else {
            (&replica_id, &provider_id)
        };
        let first_at = error.message.find(first.as_str()).expect("first candidate listed");
        let second_at = error.message.find(second.as_str()).expect("second candidate listed");
        assert!(first_at < second_at, "candidates are listed in sorted order: {error}");
    }

    /// Plan item 065 (ADR-022 replay leg): the build retains the exact
    /// selected snapshots per reached slot in its receipt, a repeated
    /// resolution of the same content replays the recorded snapshot over a
    /// multi-snapshot catalog instead of failing the fresh ambiguity rule,
    /// and catalog surgery that removes the recorded snapshot or points the
    /// receipt at another package or another language edition fails the
    /// replay with its own diagnostic — the fresh enumeration never runs as
    /// a fallback.
    #[test]
    fn unified_resolution_replays_the_retained_receipt_and_fails_closed_on_missing_or_mismatched_content() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (provider_id, provider_hash) =
            publish_unified_provider(&mut server, "receipt_provider", "1", 7);
        let workspace = stage_unified_consumer_slot(
            &mut server, "receipt_consumer", "receipt_provider", Some(&provider_hash));
        let name = server.state.workspaces[&workspace].program.name.clone();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": workspace, "expected_revision": 0,
            "idempotency_key": "receipt-consumer-authoring",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": "{ return 1i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": format!("{name}.main"),
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": workspace, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let consumer_id = committed["snapshot_id"].as_str().unwrap().to_owned();

        // The first build resolves fresh and retains the exact selected
        // snapshot per reached slot in the build receipt (022).
        let built = server.call("build_package", json!({
            "snapshot_id": consumer_id, "target": "linux-x86_64",
        })).unwrap();
        assert_eq!(built["resolved_dependencies"], json!([
            {"importer": consumer_id, "library": "receipt_provider",
             "snapshot_id": provider_id},
        ]), "{built}");

        // A second snapshot of the same (package, VersionHash) joins the
        // catalog: fresh resolution under the pair is ambiguous (022), so
        // the successful replay of the unchanged consumer resolves by its
        // receipt, never fresh.
        let mut replica = server.state.snapshots[&provider_id].clone();
        replica.tables.get_mut("imports").unwrap()
            .insert("libcrypto:shared_library_only".to_owned(),
                json!({"library": "libcrypto", "type": "shared_library_only",
                    "version": "3.0"}));
        let replica_id = snapshot_id(&replica).unwrap();
        assert_ne!(replica_id, provider_id);
        assert_eq!(
            replica.tables["versions"].keys().next().unwrap(),
            server.state.snapshots[&provider_id].tables["versions"].keys().next().unwrap(),
            "the replica keeps the same (package, VersionHash)",
        );
        server.state.snapshots.insert(replica_id.clone(), replica);
        let probe = stage_unified_consumer_slot(
            &mut server, "receipt_probe", "receipt_provider", Some(&provider_hash));
        let error = author_unified_consumer(&mut server, &probe, 0, "receipt-probe").unwrap_err();
        assert!(
            error.message.contains("ambiguous unified package import receipt_provider"),
            "the multi-snapshot catalog is genuinely ambiguous: {error}",
        );
        let reopened = server.call("open_workspace", json!({"snapshot_id": consumer_id})).unwrap();
        let scope = json!({
            "workspace_id": reopened["workspace_id"], "expected_revision": reopened["revision"],
        });
        let verified = server.call("verify_workspace", scope).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let rebuilt = server.call("build_package", json!({
            "snapshot_id": consumer_id, "target": "linux-x86_64",
        })).unwrap();
        assert_eq!(rebuilt["resolved_dependencies"], json!([
            {"importer": consumer_id, "library": "receipt_provider",
             "snapshot_id": provider_id},
        ]), "{rebuilt}");

        // Catalog surgery removes the recorded snapshot: the replay fails
        // with its missing-content diagnostic — a fresh request would
        // resolve the remaining replica, so any success here would be a
        // forbidden fallback.
        server.state.snapshots.remove(&provider_id).unwrap();
        let reopened = server.call("open_workspace", json!({"snapshot_id": consumer_id})).unwrap();
        let scope = json!({
            "workspace_id": reopened["workspace_id"], "expected_revision": reopened["revision"],
        });
        let error = server.call("verify_workspace", scope).unwrap_err();
        assert_eq!(error.code, "MissingDependency", "{error}");
        assert!(
            error.message.contains("unified replay of receipt_provider required by")
                && error.message.contains(provider_id.as_str())
                && !error.message.contains("ambiguous"),
            "{error}",
        );

        // Receipt surgery points the recorded slot at a snapshot of another
        // package: the ownership recheck fails the replay.
        let (other_id, _) = publish_unified_provider(&mut server, "receipt_other", "1", 3);
        server.resolution_receipts.lock().unwrap()
            .get_mut(&consumer_id).unwrap()
            .insert((consumer_id.clone(), "receipt_provider".to_owned()), other_id.clone());
        let reopened = server.call("open_workspace", json!({"snapshot_id": consumer_id})).unwrap();
        let scope = json!({
            "workspace_id": reopened["workspace_id"], "expected_revision": reopened["revision"],
        });
        let error = server.call("verify_workspace", scope).unwrap_err();
        assert_eq!(error.code, "ValidationFailed", "{error}");
        assert!(
            error.message.contains(&format!("recorded snapshot {other_id} is package receipt_other")),
            "{error}",
        );

        // A recorded snapshot of the same package under another language
        // edition fails the replay profile recheck.
        server.resolution_receipts.lock().unwrap()
            .get_mut(&consumer_id).unwrap()
            .insert((consumer_id.clone(), "receipt_provider".to_owned()), replica_id.clone());
        server.state.snapshots.get_mut(&replica_id).unwrap()
            .manifest.language_version = llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION.into();
        let reopened = server.call("open_workspace", json!({"snapshot_id": consumer_id})).unwrap();
        let scope = json!({
            "workspace_id": reopened["workspace_id"], "expected_revision": reopened["revision"],
        });
        let error = server.call("verify_workspace", scope).unwrap_err();
        assert_eq!(error.code, "UnsupportedProfile", "{error}");
        assert!(
            error.message.contains("unified replay of receipt_provider")
                && error.message.contains(replica_id.as_str()),
            "{error}",
        );
    }

    /// Plan item 070 (ADR-073): the workspace comparison detects every
    /// added, removed and changed `native_package` IMPORTS pin
    /// automatically. The verify response reports the detected slots beside
    /// the publication projection as diagnostic-only report data: a fresh
    /// consumer detects its declared slot as added over the empty base, the
    /// unchanged workspace reports nothing, a re-pinned candidate detects
    /// the changed slot and a candidate without the base's slot detects the
    /// removal. The historical label path carries no pin diagnostic.
    #[test]
    fn unified_verify_detects_added_removed_and_changed_package_pins() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (first_id, first_hash) =
            publish_unified_provider(&mut server, "pins_provider", "1", 7);
        let (second_id, second_hash) =
            publish_unified_provider(&mut server, "pins_provider", "2", 8);
        assert_ne!(first_id, second_id);
        assert_ne!(first_hash, second_hash);

        // A fresh consumer over the empty base detects its declared slot as
        // added.
        let id = stage_unified_consumer_slot(
            &mut server, "pins_consumer", "pins_provider", Some(&first_hash));
        let staged = author_unified_consumer(&mut server, &id, 0, "pins-consumer").unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(verified["changed_package_pins"], json!({
            "available": true,
            "added": ["pins_provider"],
            "removed": [],
            "changed": [],
        }), "{verified}");

        // The committed candidate against itself: no pin changes.
        let committed = server.call("commit_workspace", scope).unwrap();
        let snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        let reopened = server.call("open_workspace", json!({"snapshot_id": snapshot})).unwrap();
        let verified = server.call("verify_workspace", json!({
            "workspace_id": reopened["workspace_id"],
            "expected_revision": reopened["revision"],
        })).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(verified["changed_package_pins"], json!({
            "available": true,
            "added": [],
            "removed": [],
            "changed": [],
        }), "{verified}");

        // Re-pin the slot to the second published snapshot: the changed pin
        // is detected.
        let reopened = server.call("open_workspace", json!({"snapshot_id": snapshot})).unwrap();
        let repinned = reopened["workspace_id"].as_str().unwrap().to_owned();
        server.state.workspaces.get_mut(&repinned).unwrap().program.tables
            .get_mut("imports").unwrap()
            .insert("pins_provider:native_package".to_owned(),
                json!({"library": "pins_provider", "type": "native_package",
                    "version": second_hash}));
        let verified = server.call("verify_workspace", json!({
            "workspace_id": repinned, "expected_revision": reopened["revision"],
        })).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(verified["changed_package_pins"], json!({
            "available": true,
            "added": [],
            "removed": [],
            "changed": ["pins_provider"],
        }), "{verified}");

        // Drop the declared slot: the removal is detected. Dropping a slot
        // changes the publication closure, so the authoring re-stamp
        // (set_version) refreshes the stamped tables over the candidate
        // before the verify.
        let reopened = server.call("open_workspace", json!({"snapshot_id": snapshot})).unwrap();
        let dropped = reopened["workspace_id"].as_str().unwrap().to_owned();
        server.state.workspaces.get_mut(&dropped).unwrap().program.tables
            .get_mut("imports").unwrap()
            .remove("pins_provider:native_package");
        let staged = server.call("apply_change_set", json!({
            "workspace_id": dropped, "expected_revision": reopened["revision"],
            "idempotency_key": "pins-consumer-drop",
            "operations": [
                {"op": "set_version", "version": "2", "expected_version": "1"},
            ],
        })).unwrap();
        let verified = server.call("verify_workspace", json!({
            "workspace_id": dropped, "expected_revision": staged["revision"],
        })).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(verified["changed_package_pins"], json!({
            "available": true,
            "added": [],
            "removed": ["pins_provider"],
            "changed": [],
        }), "{verified}");

        // The historical label path is unchanged: a historical candidate
        // carries no pin diagnostic.
        let workspace = server.call("create_package", json!({
            "name": "pins_historical",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "pins-historical-authoring",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> I32",
                 "canonical_body": "{ return 1i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": "pins_historical.main",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let verified = server.call("verify_workspace", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
        })).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert!(verified.get("changed_package_pins").is_none(), "{verified}");
    }

    /// Plan item 070 with the 022 replay leg (plan item 065): a changed pin
    /// makes the workspace candidate a new resolved context. The retained
    /// receipt is keyed by the root snapshot ID, so the re-pinned candidate
    /// (a different Snapshot ID, plan item 063) resolves fresh — the
    /// recorded provider does not carry the new pin — while the unchanged
    /// base still replays its recorded receipt and reports no pin changes.
    /// The verify and commit diagnostics name the changed pin.
    #[test]
    fn unified_changed_pin_resolves_fresh_and_keeps_the_base_replay() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (provider1_id, first_hash) =
            publish_unified_provider(&mut server, "pins_provider", "1", 7);
        let (provider2_id, second_hash) =
            publish_unified_provider(&mut server, "pins_provider", "2", 8);

        let id = stage_unified_consumer_slot(
            &mut server, "pins_consumer", "pins_provider", Some(&first_hash));
        let name = server.state.workspaces[&id].program.name.clone();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "pins-replay-consumer-authoring",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": "{ return 1i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": format!("{name}.main"),
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let consumer_id = committed["snapshot_id"].as_str().unwrap().to_owned();

        // The build resolves fresh and records the receipt for the committed
        // consumer (022).
        let built = server.call("build_package", json!({
            "snapshot_id": consumer_id, "target": "linux-x86_64",
        })).unwrap();
        assert_eq!(built["resolved_dependencies"], json!([
            {"importer": consumer_id, "library": "pins_provider",
             "snapshot_id": provider1_id},
        ]), "{built}");

        // A replica of the first provider joins the catalog: fresh
        // resolution under the recorded pin is now ambiguous, so the
        // unchanged workspace verifies only through its receipt — and
        // reports no pin changes.
        let mut replica = server.state.snapshots[&provider1_id].clone();
        replica.tables.get_mut("imports").unwrap()
            .insert("libcrypto:shared_library_only".to_owned(),
                json!({"library": "libcrypto", "type": "shared_library_only",
                    "version": "3.0"}));
        let replica_id = snapshot_id(&replica).unwrap();
        assert_ne!(replica_id, provider1_id);
        server.state.snapshots.insert(replica_id, replica);
        let probe = stage_unified_consumer_slot(
            &mut server, "pins_probe", "pins_provider", Some(&first_hash));
        let error = author_unified_consumer(&mut server, &probe, 0, "pins-probe").unwrap_err();
        assert!(
            error.message.contains("ambiguous unified package import pins_provider"),
            "the multi-snapshot catalog is genuinely ambiguous: {error}",
        );
        let reopened = server.call("open_workspace", json!({"snapshot_id": consumer_id})).unwrap();
        let verified = server.call("verify_workspace", json!({
            "workspace_id": reopened["workspace_id"],
            "expected_revision": reopened["revision"],
        })).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(verified["changed_package_pins"], json!({
            "available": true,
            "added": [],
            "removed": [],
            "changed": [],
        }), "{verified}");

        // Re-pinning the slot makes the candidate a new resolved context:
        // the resolution is fresh (the recorded provider does not carry the
        // new pin), the verify diagnostic names the changed pin and the
        // commit response carries it.
        let reopened = server.call("open_workspace", json!({"snapshot_id": consumer_id})).unwrap();
        let repinned = reopened["workspace_id"].as_str().unwrap().to_owned();
        server.state.workspaces.get_mut(&repinned).unwrap().program.tables
            .get_mut("imports").unwrap()
            .insert("pins_provider:native_package".to_owned(),
                json!({"library": "pins_provider", "type": "native_package",
                    "version": second_hash}));
        let scope = json!({
            "workspace_id": repinned, "expected_revision": reopened["revision"],
        });
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(
            verified["changed_package_pins"]["changed"],
            json!(["pins_provider"]),
            "{verified}",
        );
        let committed = server.call("commit_workspace", scope).unwrap();
        assert_eq!(
            committed["changed_package_pins"]["changed"],
            json!(["pins_provider"]),
            "{committed}",
        );
        let republished = committed["snapshot_id"].as_str().unwrap().to_owned();

        // The re-pinned publication resolves fresh: its receipt selects the
        // newly pinned provider snapshot.
        let built = server.call("build_package", json!({
            "snapshot_id": republished, "target": "linux-x86_64",
        })).unwrap();
        assert_eq!(built["resolved_dependencies"], json!([
            {"importer": republished, "library": "pins_provider",
             "snapshot_id": provider2_id},
        ]), "{built}");
    }

    /// Publish a minimal historical-profile provider: one function bound to
    /// its entry interface and entry point under the given binding-version
    /// label. Returns the commit response.
    fn publish_historical_provider(server: &mut Server, name: &str, label: &str, result: i64) -> Value {
        let workspace = server.call("create_package", json!({
            "name": name,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": format!("{name}-{label}-authoring"),
            "operations": [
                {"op": "set_version", "version": label, "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "value", "signature": "() -> I32",
                 "canonical_body": format!("{{ return {result}i32; }}"),
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": format!("{name}.value"),
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "value"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "value"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        server.call("commit_workspace", scope).unwrap()
    }

    /// Plan item 064 keeps the historical publication byte-for-byte: a
    /// historical package still publishes one snapshot per binding-version
    /// label (the label conflict), an identical historical republish still
    /// conflicts on the occupied destination, and the historical package
    /// directory stays `packages/<name>/<label>`.
    #[test]
    fn historical_publication_keeps_the_single_label_snapshot_rule() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let first = publish_historical_provider(&mut server, "legacy_provider", "1", 7);
        let first_id = first["snapshot_id"].as_str().unwrap().to_owned();

        // A changed candidate under the same label keeps the historical
        // binding-version conflict.
        let reopened = server.call("open_workspace", json!({"snapshot_id": first_id})).unwrap();
        let reopened_id = reopened["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": reopened_id, "expected_revision": reopened["revision"],
            "idempotency_key": "legacy-provider-change",
            "operations": [
                {"op": "put_constant", "id": "extra", "name": "legacy_provider.EXTRA",
                 "type": "I32", "value": "8"},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": reopened_id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let error = server.call("commit_workspace", scope).unwrap_err();
        assert!(
            error.message.contains("binding version already identifies another snapshot"),
            "{error}",
        );

        // An identical historical republish still conflicts on the occupied
        // destination instead of silently reusing or rewriting it.
        let reopened = server.call("open_workspace", json!({"snapshot_id": first_id})).unwrap();
        let error = server.call("commit_workspace", json!({
            "workspace_id": reopened["workspace_id"],
            "expected_revision": reopened["revision"],
        })).unwrap_err();
        assert_eq!(error.message, "package destination already exists", "{error}");

        // The historical destination stays the label-keyed directory and the
        // catalog keeps exactly one snapshot under the label.
        let destination = server.package_path(&server.state.snapshots[&first_id]).unwrap();
        assert!(destination.ends_with("legacy_provider/1"), "{destination:?}");
        assert!(destination.is_dir());
        let labeled = server.state.snapshots.values()
            .filter(|program| program.name == "legacy_provider"
                && program.selection.binding_version.as_deref() == Some("1"))
            .count();
        assert_eq!(labeled, 1);
    }

    /// Rewrite one unified workspace function into a body whose single
    /// statement returns one exact package-call reference. The construction
    /// mirrors the production authoring path (`put_unified_function`) with
    /// the retained requirement catalog supplied explicitly, because the
    /// unified authoring surface of this increment does not lower qualified
    /// spellings yet; the identity recomputes through the same
    /// `SemanticFunction` formulas the authoring path uses. Returns the new
    /// implementation identity.
    fn reproject_unified_package_call(
        program: &mut Program, impl_hash: &str,
        reference: llmlang_spg::canonical_ast::PackageCall,
    ) -> String {
        use llmlang_spg::canonical_ast::{
            project_scalar_ir_with_references, AstEnvelope, ScalarCallSignature, ScalarType,
        };
        let ir = json!([["return", {
            "package_call": serde_json::to_value(&reference).unwrap(),
            "arguments": [],
        }]]);
        let catalog = BTreeMap::from([(reference.clone(), ScalarCallSignature {
            parameters: Vec::new(), result: ScalarType::I32,
        })]);
        let body = project_scalar_ir_with_references(
            &[], ScalarType::I32, &ir, &BTreeMap::new(), &catalog, &BTreeMap::new(),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let mut package = program.package();
        let row = package.tables["functions"][impl_hash].clone();
        let signature = row["function_signature_hash"].as_str().unwrap().to_owned();
        let provided = row["provided_contract_hash"].as_str().unwrap().to_owned();
        let function = llmlang_spg::semantic_identity::SemanticFunction::new(
            &signature, ast, &provided, "", "").unwrap();
        let identity = function.impl_hash.clone();
        let functions = package.tables.get_mut("functions").unwrap();
        functions.remove(impl_hash).expect("reprojected function row");
        functions.insert(identity.clone(), function.to_row().unwrap());
        program.tables = package.tables;
        identity
    }

    /// Re-stamp a mutated unified program: the publication stamp recomputes
    /// the VersionHash over the current selection and restamps the BINDINGS
    /// rows with the moved implementation identities.
    fn restamp_unified(program: &mut Program, moved: &BTreeMap<String, String>) {
        let entry = program.selection.entry_point.clone()
            .map(|hash| moved.get(&hash).cloned().unwrap_or(hash));
        let bindings: Vec<(String, String, String, String)> = program.tables["bindings"]
            .values().map(|row| (
                row["interface_hash"].as_str().unwrap().to_owned(),
                row["arch"].as_str().unwrap().to_owned(),
                row["os"].as_str().unwrap().to_owned(),
                moved.get(row["impl_hash"].as_str().unwrap()).cloned()
                    .unwrap_or_else(|| row["impl_hash"].as_str().unwrap().to_owned()),
            )).collect();
        let mut package = program.package();
        changes::stamp_unified_selection(&mut package, entry.as_deref(), bindings).unwrap();
        program.tables = package.tables;
        program.selection.entry_point = entry;
    }

    /// Transitive unified dependency resolution keeps package scopes isolated
    /// (plan item 041): the candidate and every selected provider resolve
    /// their own IMPORTS slots in their own contexts, so the same library
    /// name resolves to two different provider snapshots in two different
    /// scopes and never leaks across them.
    #[test]
    fn unified_transitive_resolution_isolates_package_scopes() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (first_id, first_hash) =
            publish_unified_provider(&mut server, "unified_shared", "1", 1);
        let (second_id, second_hash) =
            publish_unified_provider(&mut server, "unified_shared", "2", 2);
        assert_ne!(first_id, second_id);

        // The middle provider declares its own slot on the shared package,
        // pinned to the second snapshot in its own context.
        let middle = stage_unified_consumer_slot(
            &mut server, "unified_middle", "unified_shared", Some(&second_hash));
        let staged = author_unified_consumer(&mut server, &middle, 0, "unified-middle").unwrap();
        let scope = json!({"workspace_id": middle, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let middle_id = committed["snapshot_id"].as_str().unwrap().to_owned();
        let middle_hash = server.state.snapshots[&middle_id].tables["versions"]
            .keys().next().unwrap().clone();

        // The consumer declares the SAME library name pinned to the FIRST
        // snapshot plus a slot on the middle provider.
        let consumer = stage_unified_consumer_slot(
            &mut server, "unified_consumer", "unified_shared", Some(&first_hash));
        server.state.workspaces.get_mut(&consumer).unwrap().program.tables
            .get_mut("imports").unwrap()
            .insert("unified_middle:native_package".to_owned(),
                json!({"library": "unified_middle", "type": "native_package",
                    "version": middle_hash}));
        let program = server.state.workspaces.remove(&consumer).unwrap().program;
        let resolved = server.resolve_unified_dependencies(&program).unwrap();
        assert_eq!(resolved.len(), 3, "{}", resolved.keys().cloned().collect::<Vec<_>>().join(", "));
        for id in [&first_id, &second_id, &middle_id] {
            assert!(resolved.contains_key(id), "missing snapshot {id}");
        }
    }

    /// A package dependency cycle in the publication catalog fails the
    /// transitive resolution with a deterministic diagnostic (plan item 041
    /// cycle detection; the minimal 046 rejection). ADR-073 requires cycle
    /// diagnostics consistent with the existing graph rules without
    /// legalizing package import cycles, so the resolver rejects every
    /// cycle it can observe. The cycle is built by re-pinning the committed
    /// slot of the middle package to a rebuilt snapshot of the first one
    /// (the selected version is outside the VersionHash projection,
    /// U-IMP-6), so both snapshots stay self-consistent.
    #[test]
    fn unified_dependency_cycle_fails_closed_with_diagnostics() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (base_id, base_hash) =
            publish_unified_provider(&mut server, "cyclic_a", "1", 1);
        let second = stage_unified_consumer_slot(
            &mut server, "cyclic_b", "cyclic_a", Some(&base_hash));
        let staged = author_unified_consumer(&mut server, &second, 0, "cyclic-b").unwrap();
        let scope = json!({"workspace_id": second, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let second_id = committed["snapshot_id"].as_str().unwrap().to_owned();
        let second_hash = server.state.snapshots[&second_id].tables["versions"]
            .keys().next().unwrap().clone();

        // Rebuild the first package as a snapshot that imports the second:
        // the mutated program is re-stamped under its own content identity
        // and joins the catalog beside the original snapshot.
        let mut cyclic = server.state.snapshots[&base_id].clone();
        cyclic.tables.get_mut("imports").unwrap()
            .insert("cyclic_b:native_package".to_owned(),
                json!({"library": "cyclic_b", "type": "native_package",
                    "version": second_hash}));
        restamp_unified(&mut cyclic, &BTreeMap::new());
        let cyclic_id = snapshot_id(&cyclic).unwrap();
        let cyclic_hash = cyclic.tables["versions"].keys().next().unwrap().clone();
        server.state.snapshots.insert(cyclic_id.clone(), cyclic);

        // Re-pin the committed slot of the second package to the rebuilt
        // first snapshot, closing the cycle A -> B -> A.
        server.state.snapshots.get_mut(&second_id).unwrap().tables
            .get_mut("imports").unwrap()
            .get_mut("cyclic_a:native_package").unwrap()["version"] = json!(cyclic_hash);

        let candidate = stage_unified_consumer_slot(
            &mut server, "cyclic_consumer", "cyclic_a", Some(&cyclic_hash));
        let program = server.state.workspaces.remove(&candidate).unwrap().program;
        let error = match server.resolve_unified_dependencies(&program) {
            Err(error) => error,
            Ok(_) => panic!("a package dependency cycle was accepted"),
        };
        assert_eq!(error.code, "ValidationFailed", "{error}");
        assert!(error.message.contains("unified dependency cycle"), "{error}");
        assert!(
            error.message.contains("cyclic_a") && error.message.contains("cyclic_b"),
            "{error}",
        );
    }

    /// Build a unified package whose complete selection was stamped by the
    /// production stamp: the exact structure family, one bound function
    /// providing a contract, its interface, a staged C export and the
    /// self-verifying VERSIONS row with the stamped BINDINGS,
    /// STRUCTURE_BINDINGS and EXPORTS rows. Returns the program and the
    /// identities the assertions use.
    fn stamped_unified_fixture(state: &Path, name: &str) -> (Program, String, String) {
        let mut package = Package::empty(Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        })
        .as_unified_profile()
        .unwrap();
        let declaration: llmlang_spg::structure::Declaration =
            serde_json::from_value(json!({
                "name": format!("{name}.Address"), "parents": [], "copy_policy": "copyable",
                "fields": [{"name": "port", "type": "U16"}],
            }))
            .unwrap();
        let row = llmlang_spg::structure_layout::exact_declaration_row(
            &declaration, |_| unreachable!("scalar record"),
        )
        .unwrap();
        let structure = row["struct_impl_hash"].as_str().unwrap().to_owned();
        let target = llmlang_spg::structure_layout::TargetAbiProfile {
            abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
            version: 1,
        };
        let layout = llmlang_spg::structure_layout::ExactLayout::derive_record(
            &structure,
            &declaration,
            target.clone(),
            serde_json::from_value(json!({"port": {"byte_order": "net"}})).unwrap(),
            |_| None,
        )
        .unwrap();
        let type_hash = layout.type_hash().unwrap().to_owned();
        for (table, key, value) in [
            ("structures", structure.clone(), row),
            ("structure_layouts", layout.layout_hash().to_owned(),
                serde_json::to_value(&layout).unwrap()),
            ("structure_types", type_hash.clone(),
                json!({"type_hash": type_hash, "layout_hash": layout.layout_hash()})),
            ("structure_bindings", declaration.name.clone(), json!({
                "structure_name": declaration.name, "target_abi_profile": target,
                "type_hash": type_hash,
            })),
        ] {
            package.tables.get_mut(table).unwrap().insert(key, value);
        }
        let contract = changes::contract_identity(
            &package.manifest, "function", &Value::Null, std::iter::empty(),
        )
        .unwrap();
        package.tables.get_mut("contracts").unwrap().insert(contract.clone(), json!({
            "contract_hash": contract, "contract_kind": "function",
            "user_request_texts": [], "review_records": [],
        }));
        let interface = changes::interface_identity(&format!("{name}.I"), &contract).unwrap();
        package.tables.get_mut("interfaces").unwrap().insert(interface.clone(), json!({
            "interface_hash": interface, "name": format!("{name}.I"),
            "public_contract_hash": contract,
        }));
        let signature = package
            .stage_function_signature(&json!({"parameters": [], "result": "I64"}))
            .unwrap();
        let function = llmlang_spg::semantic_identity::SemanticFunction::new(
            &signature,
            json!({"encoding_version": 1, "body": {"parameters": [], "result": "i64",
                "statements": [{"kind": "return", "value": {"kind": "i64", "value": 42}}]}}),
            &contract, "", "",
        )
        .unwrap();
        let implementation = function.impl_hash.clone();
        package
            .tables
            .get_mut("functions")
            .unwrap()
            .insert(implementation.clone(), function.to_row().unwrap());
        package.tables.get_mut("exports").unwrap().insert(interface.clone(), json!({
            "interface_hash": interface,
            "declaration": {"abi": llmlang_spg::LINUX_X86_64_C_ABI, "symbol": "llmlang_c_answer"},
        }));
        changes::stamp_unified_selection(
            &mut package, None,
            vec![(interface.clone(), String::new(), String::new(), implementation.clone())],
        )
        .unwrap();
        let program = Program {
            unified: true,
            name: name.to_owned(),
            selection: Selection {
                binding_version: Some("1".into()),
                entry_point: None,
                publication_projection: false,
            },
            manifest: package.manifest,
            tables: package.tables,
        };
        (program, implementation, structure)
    }

    /// Save one variant of the stamped fixture under its own snapshot
    /// identity and import it into a fresh server.
    fn import_variant(
        server: &mut Server, state: &Path, program: &Program, name: &str,
    ) -> Result<Value> {
        let path = state.join(name);
        llmlang_spg::save(&path, &program.package(), SaveOptions::default()).map_err(validation)?;
        write_atomic(
            &path.join("package.json"),
            &PackageMetadata {
                name: program.name.clone(),
                selection: program.selection.clone(),
                snapshot_id: snapshot_id(program)?,
            },
        )?;
        server.call("import_package", json!({"path": path}))
    }

    /// A published unified package reconstructs its claimed SelectedManifest
    /// and recomputes the VersionHash at import (plan item 062): a clean
    /// package imports, and a package whose stamped tables or claimed
    /// manifest no longer re-project to each other is rejected before the
    /// snapshot is admitted.
    #[test]
    fn imported_unified_selection_reconstruction_rejects_tampering() {
        let state = private_state_directory();
        let mut server = Server::open(private_state_directory().path()).unwrap();
        let (program, implementation, _structure) =
            stamped_unified_fixture(state.path(), "stamp_import");
        let imported = import_variant(&mut server, state.path(), &program, "clean").unwrap();
        assert_eq!(imported["snapshot_id"], json!(snapshot_id(&program).unwrap()));
        let snapshot = imported["snapshot_id"].as_str().unwrap().to_owned();
        let stored = &server.state.snapshots[&snapshot];
        let version_hash = stored.tables["versions"].keys().next().unwrap().clone();
        assert_eq!(stored.tables["bindings"].values().next().unwrap()["version_hash"], json!(version_hash));
        assert_eq!(stored.tables["exports"].values().next().unwrap()["version_hash"], json!(version_hash));
        assert_eq!(
            stored.tables["structure_bindings"].values().next().unwrap()["version_hash"],
            json!(version_hash),
        );

        // A substituted binding tuple no longer matches the claimed manifest:
        // the re-derived selection moves the VersionHash away from the stored
        // row and the import fails closed. The row key follows the columns,
        // so the substitution survives the record codec.
        let tamper_binding = |program: &mut Program| {
            let version_hash = program.tables["versions"].keys().next().unwrap().clone();
            let binding_key = program.tables["bindings"].keys().next().unwrap().clone();
            let interface = binding_key
                .strip_prefix(&format!("{version_hash}:"))
                .unwrap()
                .strip_suffix(":").unwrap()
                .to_owned();
            let mut row = program.tables["bindings"][&binding_key].clone();
            row["os"] = json!("linux");
            let bindings = program.tables.get_mut("bindings").unwrap();
            bindings.remove(binding_key.as_str());
            bindings.insert(format!("{version_hash}:{interface}:linux"), row);
        };
        let (mut tampered, _, _) = stamped_unified_fixture(state.path(), "stamp_binding");
        tamper_binding(&mut tampered);
        let error =
            import_variant(&mut server, state.path(), &tampered, "substituted_binding").unwrap_err();
        assert!(error.message.contains("identities"), "{error}");
        assert!(!server.state.snapshots.contains_key(&snapshot_id(&tampered).unwrap()));

        // A substituted export declaration and a dropped structure binding
        // row are rejected the same way.
        let (mut tampered, _, _) = stamped_unified_fixture(state.path(), "stamp_export");
        let export_key = tampered.tables["exports"].keys().next().unwrap().clone();
        tampered.tables.get_mut("exports").unwrap().get_mut(&export_key).unwrap()
            ["declaration"]["symbol"] = json!("llmlang_c_other");
        let error =
            import_variant(&mut server, state.path(), &tampered, "substituted_export").unwrap_err();
        assert!(error.message.contains("identities"), "{error}");

        let (mut tampered, _, _) = stamped_unified_fixture(state.path(), "stamp_structure");
        let structure_key = tampered.tables["structure_bindings"].keys().next().unwrap().clone();
        tampered.tables.get_mut("structure_bindings").unwrap().remove(&structure_key);
        let error =
            import_variant(&mut server, state.path(), &tampered, "dropped_structure").unwrap_err();
        assert!(error.message.contains("identities"), "{error}");

        // A tampered VERSIONS row is rejected before the import path even
        // runs: the self-verifying record decode recomputes the VersionHash
        // from the carried manifest bytes (U-VER-2).
        let (mut tampered, _, _) = stamped_unified_fixture(state.path(), "stamp_hash");
        let version_key = tampered.tables["versions"].keys().next().unwrap().clone();
        let mut row = tampered.tables["versions"][&version_key].clone();
        row["version_hash"] = json!("ab".repeat(32));
        let versions = tampered.tables.get_mut("versions").unwrap();
        versions.remove(version_key.as_str());
        versions.insert("ab".repeat(32), row);
        let path = state.path().join("substituted_hash");
        llmlang_spg::save(&path, &tampered.package(), SaveOptions::default()).unwrap_err();
        let outcome = llmlang_spg::load(&path, VERSIONS, LoadOptions::default());
        assert!(outcome.is_err(), "the substituted version hash must fail the read");
    }

    /// The reconstruction itself (plan item 062, the graph/closure level): a
    /// package whose rows no longer re-project to the claimed manifest — the
    /// claimed manifest still recomputes its own VersionHash, but a row's
    /// semantic content moved under it — fails the closure validation, and
    /// the unmutated claim closes.
    #[test]
    fn imported_selection_closure_rejects_content_that_does_not_reproject() {
        use llmlang_spg::selected_manifest::SelectedManifest;
        let state = private_state_directory();
        let (program, _implementation, _structure) =
            stamped_unified_fixture(state.path(), "closure_import");
        let server = Server::open(state.path()).unwrap();
        publication::check_import(&server, &program).unwrap();

        // The claimed manifest is untouched and self-consistent, but the
        // contract row's request texts moved under it: the re-projection
        // over the admitted graph no longer equals the claim.
        let mut tampered = program.clone();
        let contract = tampered.tables["contracts"].keys().next().unwrap().clone();
        tampered.tables.get_mut("contracts").unwrap().get_mut(&contract).unwrap()
            ["user_request_texts"] = json!(["a moved requirement text"]);
        let error = publication::check_import(&server, &tampered).unwrap_err();
        assert!(
            error.message.contains("does not close over the declared roots"),
            "{error}",
        );

        // A stranger manifest whose own hash is consistent is rejected as
        // well: its version-stamped rows pin the original VersionHash, so
        // the stranger's stamp dangles and admission fails closed.
        let mut stranger = program.clone();
        let (old_key, row) = {
            let versions = &stranger.tables["versions"];
            (versions.keys().next().unwrap().clone(), versions.values().next().unwrap().clone())
        };
        let mut claimed: SelectedManifest =
            serde_json::from_value(row["selected_manifest"].clone()).unwrap();
        claimed.bindings.clear();
        let projection = claimed.projection().unwrap();
        let new_hash = claimed.version_hash().unwrap();
        let versions = stranger.tables.get_mut("versions").unwrap();
        versions.remove(old_key.as_str());
        versions.insert(new_hash.clone(), json!({
            "version_hash": new_hash, "selected_manifest": projection,
        }));
        assert!(publication::check_import(&server, &stranger).is_err());
    }

    /// The multi-target publication fixture (plan items 041-043): the
    /// transitive leaf provider, the middle provider whose bound value
    /// function package-calls the leaf, and a consumer with a portable
    /// binding and a macOS-only binding, each body one exact package call
    /// into the middle provider. The consumer also carries the middle
    /// provider's retained requirement rows (the two bound interfaces, their
    /// public contract and the call signature), which stay members of the
    /// caller's publication (ADR-075) and make the candidate's own
    /// publication graph admit the package-call pins, so the ADR-075
    /// publication projection is computable over it. Returns the mutated
    /// consumer program and the identities the assertions use.
    struct MultiTargetFixture {
        program: Program,
        candidate_key: String,
        middle_key: String,
        leaf_key: String,
        /// The exact import pins of the consumer's slot and the middle
        /// provider's own slot (the rebuilt and the leaf snapshot identity).
        middle_hash: String,
        leaf_hash: String,
        main_impl: String,
        aux_impl: String,
        value_impl: String,
        extra_impl: String,
        leaf_impl: String,
    }

    fn multi_target_fixture(server: &mut Server) -> MultiTargetFixture {
        // The transitive leaf provider Q: one bound function.
        let (leaf_id, leaf_hash) =
            publish_unified_provider(server, "unified_transitive", "1", 9);
        let (leaf_interface, leaf_contract, leaf_signature, leaf_impl) = {
            let leaf = &server.state.snapshots[&leaf_id];
            (
                leaf.tables["interfaces"].keys().next().unwrap().clone(),
                leaf.tables["contracts"].keys().next().unwrap().clone(),
                leaf.tables["function_signatures"].keys().next().unwrap().clone(),
                leaf.tables["functions"].keys().next().unwrap().clone(),
            )
        };

        // The middle provider P with two bound functions: the closure must
        // reach exactly one of them.
        let workspace = server.call("create_package", json!({
            "name": "unified_provider",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let middle = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": middle, "expected_revision": 0,
            "idempotency_key": "unified-two-functions",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "value", "signature": "() -> I32",
                 "canonical_body": "{ return 1i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_function", "id": "extra", "signature": "() -> I32",
                 "canonical_body": "{ return 2i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": "unified_provider.value",
                 "public_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "extra_entry", "name": "unified_provider.extra",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "value"},
                 "expected_implementation": null},
                {"op": "bind", "interface": {"local": "extra_entry"}, "implementation": {"local": "extra"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "value"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let base_value = staged["identities"]["value"].as_str().unwrap().to_owned();
        let extra_impl = staged["identities"]["extra"].as_str().unwrap().to_owned();
        let scope = json!({"workspace_id": middle, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let base_id = committed["snapshot_id"].as_str().unwrap().to_owned();

        // Rebuild the middle snapshot with its own package call into the
        // leaf: the value function's body becomes one exact package call and
        // the caller carries the leaf's retained requirement rows (its
        // interface, contract and signature), which stay members of the
        // caller's publication (ADR-075). The mutated program is re-stamped
        // under its own content identity and joins the catalog beside the
        // original snapshot.
        let (middle_value_interface, middle_extra_interface, middle_contract, middle_signature) = {
            let base = &server.state.snapshots[&base_id];
            let interface = |name: &str| base.tables["interfaces"].iter()
                .find(|(_, row)| row["name"] == json!(name))
                .unwrap().0.clone();
            (
                interface("unified_provider.value"),
                interface("unified_provider.extra"),
                base.tables["contracts"].keys().next().unwrap().clone(),
                base.tables["function_signatures"].keys().next().unwrap().clone(),
            )
        };
        let mut middle_program = server.state.snapshots[&base_id].clone();
        middle_program.tables.get_mut("imports").unwrap()
            .insert("unified_transitive:native_package".to_owned(),
                json!({"library": "unified_transitive", "type": "native_package",
                    "version": leaf_hash}));
        for (table, hash) in [
            ("interfaces", &leaf_interface), ("contracts", &leaf_contract),
            ("function_signatures", &leaf_signature),
        ] {
            let row = server.state.snapshots[&leaf_id].tables[table][hash].clone();
            middle_program.tables.get_mut(table).unwrap().insert(hash.clone(), row);
        }
        let leaf_reference = llmlang_spg::canonical_ast::PackageCall {
            package_slot: "unified_transitive".into(),
            qualified_interface: "unified_transitive.value".into(),
            required_interface_hash: leaf_interface.clone(),
            required_contract_hash: leaf_contract.clone(),
            function_signature_hash: leaf_signature.clone(),
        };
        let new_value = reproject_unified_package_call(&mut middle_program, &base_value, leaf_reference);
        restamp_unified(&mut middle_program,
            &BTreeMap::from([(base_value.clone(), new_value.clone())]));
        let middle_id = snapshot_id(&middle_program).unwrap();
        let middle_hash = middle_program.tables["versions"].keys().next().unwrap().clone();
        server.state.snapshots.insert(middle_id.clone(), middle_program);

        // The consumer: a portable binding for its entry and a macOS-only
        // binding for an auxiliary function, each body one exact package
        // call into the middle provider. The import slot is pinned to the
        // rebuilt middle snapshot.
        let consumer = stage_unified_consumer_slot(
            server, "unified_consumer", "unified_provider", Some(&middle_hash));
        let staged = server.call("apply_change_set", json!({
            "workspace_id": consumer, "expected_revision": 0,
            "idempotency_key": "unified-closure-consumer",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> I32",
                 "canonical_body": "{ return 0i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_function", "id": "aux", "signature": "() -> I32",
                 "canonical_body": "{ return 7i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": "unified_consumer.main",
                 "public_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "aux_entry", "name": "unified_consumer.aux",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
                {"op": "bind", "interface": {"local": "aux_entry"}, "implementation": {"local": "aux"},
                 "arch": "aarch64", "os": "macos", "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let main_impl = staged["identities"]["main"].as_str().unwrap().to_owned();
        let aux_impl = staged["identities"]["aux"].as_str().unwrap().to_owned();
        assert_ne!(main_impl, aux_impl, "distinct bodies carry distinct identities");

        // Rewrite the consumer bodies into their package-call forms and move
        // the binding selection and the entry point to the new identities.
        // The consumer stays an unpublished workspace candidate: the
        // diagnostic is computed over the candidate directly, and the
        // retained requirement rows are not needed because the walk reads
        // the call references from the validated AST envelopes.
        let mut program = server.state.workspaces.remove(&consumer).unwrap().program;
        let reference = |interface: &String| llmlang_spg::canonical_ast::PackageCall {
            package_slot: "unified_provider".into(),
            qualified_interface: "unified_provider.value".into(),
            required_interface_hash: interface.clone(),
            required_contract_hash: middle_contract.clone(),
            function_signature_hash: middle_signature.clone(),
        };
        let value_reference = reference(&middle_value_interface);
        let extra_reference = llmlang_spg::canonical_ast::PackageCall {
            qualified_interface: "unified_provider.extra".into(),
            required_interface_hash: middle_extra_interface.clone(),
            ..value_reference.clone()
        };
        let new_main = reproject_unified_package_call(&mut program, &main_impl, value_reference);
        let new_aux = reproject_unified_package_call(&mut program, &aux_impl, extra_reference);
        let moved = BTreeMap::from([
            (main_impl.clone(), new_main.clone()), (aux_impl.clone(), new_aux.clone()),
        ]);
        for row in program.tables.get_mut("bindings").unwrap().values_mut() {
            if let Some(identity) = moved.get(row["impl_hash"].as_str().unwrap()) {
                row["impl_hash"] = json!(identity);
            }
        }
        program.selection.entry_point = moved
            .get(program.selection.entry_point.as_deref().unwrap()).cloned();

        // The middle provider's retained requirement rows stay members of the
        // caller's publication (ADR-075) and make the candidate's own graph
        // admit the package-call pins, so the publication projection is
        // computable over the consumer.
        for (table, hash) in [
            ("interfaces", &middle_value_interface),
            ("interfaces", &middle_extra_interface),
            ("contracts", &middle_contract),
            ("function_signatures", &middle_signature),
        ] {
            let row = server.state.snapshots[&middle_id].tables[table][hash].clone();
            program.tables.get_mut(table).unwrap().insert(hash.clone(), row);
        }

        MultiTargetFixture {
            candidate_key: "unified_consumer[candidate]".to_owned(),
            middle_key: format!("unified_provider[{middle_id}]"),
            leaf_key: format!("unified_transitive[{leaf_id}]"),
            middle_hash,
            leaf_hash,
            main_impl: new_main,
            aux_impl: new_aux,
            value_impl: new_value,
            extra_impl,
            leaf_impl,
            program,
        }
    }

    /// The target-reachable build closure (plan items 042 and 043, reported
    /// in the diagnostic publication view): the entry point and the BINDINGS
    /// selected for the target seed the walk, package-call references resolve
    /// the slot in the caller's own import context and select the exact
    /// implementation through the existing binding selection before its
    /// dependencies are traversed, and the closure collects only the
    /// implementations and package pins the target actually reaches to a
    /// fixed point — transitively across packages (candidate -> provider ->
    /// transitive provider). A provider function the reached roots never
    /// call stays outside the closure, and a binding bound to another target
    /// contributes nothing to this target's closure.
    #[test]
    fn build_closure_reports_the_target_reachable_implementations() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let fixture = multi_target_fixture(&mut server);

        let report = publication::diagnostic(&server, &fixture.program);
        let closures = &report["build_closures"];
        assert_eq!(closures["available"], json!(true), "{report}");
        let portable = &closures["targets"]["portable"];
        assert_eq!(portable["available"], json!(true), "{report}");
        let implementations = portable["implementations"].as_object().unwrap();
        let candidate_key = &fixture.candidate_key;
        let middle_key = &fixture.middle_key;
        let leaf_key = &fixture.leaf_key;
        assert_eq!(implementations[candidate_key].as_array().unwrap(), &[json!(fixture.main_impl)], "{report}");
        assert_eq!(implementations[middle_key].as_array().unwrap(), &[json!(fixture.value_impl)], "{report}");
        assert_eq!(implementations[leaf_key].as_array().unwrap(), &[json!(fixture.leaf_impl)], "{report}");
        // The middle provider's second function is bound but never reached
        // from the portable roots: the build for this target does not
        // require it.
        assert!(!implementations[middle_key].as_array().unwrap().contains(&json!(fixture.extra_impl)));
        // The reached package slots become exact pins in the caller's own
        // context (plan item 041), converted through the shared helper.
        assert_eq!(
            portable["package_pins"][candidate_key],
            json!({"unified_provider": fixture.middle_hash}),
            "{report}",
        );
        assert_eq!(
            portable["package_pins"][middle_key],
            json!({"unified_transitive": fixture.leaf_hash}),
            "{report}",
        );
        // The macOS-only binding contributes nothing to the portable closure
        // (plan item 042): its dependencies stay out. The macOS closure
        // seeds the auxiliary function and reaches the extra implementation.
        assert!(!implementations[candidate_key].as_array().unwrap().contains(&json!(fixture.aux_impl)));
        let macos = &closures["targets"]["aarch64-macos"];
        assert_eq!(macos["available"], json!(true), "{report}");
        let macos_implementations = macos["implementations"].as_object().unwrap();
        let macos_candidate = macos_implementations[candidate_key].as_array().unwrap();
        assert!(
            macos_candidate.contains(&json!(fixture.main_impl))
                && macos_candidate.contains(&json!(fixture.aux_impl)),
            "{macos}",
        );
        assert!(
            macos_implementations[middle_key].as_array().unwrap().contains(&json!(fixture.extra_impl)),
            "{macos}",
        );
        assert!(
            macos_implementations[leaf_key].as_array().unwrap().contains(&json!(fixture.leaf_impl)),
            "{macos}",
        );
    }

    /// Plan item 057: the publication projection is the full multi-target
    /// selection — the union across all supported targets, not a single
    /// build's closure. The macOS-only auxiliary binding contributes its
    /// members, the projection contains every candidate implementation each
    /// per-target build closure reaches, and recomputing the projection is
    /// idempotent.
    #[test]
    fn publication_projection_covers_the_union_of_the_target_build_closures() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let fixture = multi_target_fixture(&mut server);

        let report = publication::diagnostic(&server, &fixture.program);
        assert_eq!(report["available"], json!(true), "{report}");
        let implementations = report["projection"]["implementations"].as_array().unwrap();
        assert_eq!(implementations.len(), 2, "{report}");
        let members: BTreeSet<&str> = implementations.iter()
            .map(|value| value.as_str().unwrap()).collect();
        // Union completeness: the portable binding selects main and the
        // macOS-only binding selects aux; both are members of the
        // publication.
        assert!(members.contains(fixture.main_impl.as_str()), "{report}");
        assert!(members.contains(fixture.aux_impl.as_str()), "{report}");
        // The retained requirement rows of the package calls stay members of
        // the caller's publication (ADR-075).
        assert_eq!(report["projection"]["interfaces"].as_array().unwrap().len(), 4, "{report}");
        // Consistency: every candidate implementation each per-target build
        // closure reaches is a member of the union projection.
        let closures = &report["build_closures"]["targets"];
        for target in ["portable", "aarch64-macos"] {
            let reached = closures[target]["implementations"][&fixture.candidate_key]
                .as_array().unwrap();
            assert!(!reached.is_empty(), "{report}");
            for implementation in reached {
                assert!(
                    members.contains(implementation.as_str().unwrap()),
                    "the {target} closure member {implementation} is not a member: {report}",
                );
            }
        }
        // The portable build closure alone misses the macOS-only member: the
        // publication is not a single build's closure.
        let portable = closures["portable"]["implementations"][&fixture.candidate_key]
            .as_array().unwrap();
        assert!(!portable.contains(&json!(fixture.aux_impl)), "{report}");
        // Idempotency: recomputing the projection reports the identical
        // digest and projection.
        let again = publication::diagnostic(&server, &fixture.program);
        assert_eq!(report["version_hash"], again["version_hash"], "{report}");
        assert_eq!(report["projection"], again["projection"]);
    }

    /// The target-reachable build closure (plan items 042 and 043, reported
    /// in the diagnostic publication view): the entry point and the BINDINGS
    /// selected for the target seed the walk, package-call references resolve
    /// the slot in the caller's own import context and select the exact
    /// implementation through the existing binding selection before its
    /// dependencies are traversed, and the closure collects only the
    /// implementations and package pins the target actually reaches to a
    /// fixed point — transitively across packages. A provider function the
    /// reached roots never call stays outside the closure, and a binding
    /// bound to another target contributes nothing to this target's closure.
    #[test]
    fn native_build_resolves_the_same_caller_for_each_platform() {
        let directory = private_state_directory();
        let server_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let draft = server_dir.join("../..");
        let mut server = Server::open(directory.path()).unwrap();
        server.import(&draft.join("packages/builtin")).unwrap();
        let imported = server.import(&draft.join("packages/libm")).unwrap();
        let libm_id = imported["snapshot_id"].as_str().unwrap();
        let program = dependency_consumer(
            &mut server, "libm", imported["version"].as_str().unwrap(),
            "{ let _ = libm::abs_f64(4.0); 0 }",
        );
        let libm = server.state.snapshots.get_mut(libm_id).unwrap();
        let catalog = Server::native_catalog(libm).unwrap();
        let absolute_value = &catalog["libm.abs_f64"];
        let portable = absolute_value.implementations[""][""].clone();
        let mut function = libm.tables["functions"][&portable].clone();
        function["canonical_body"] = json!("{ let magnitude = value; if magnitude < 0.0 { -magnitude } else { magnitude } }");
        let exact =
            native::implementation_identity("libm", &libm.package(), &function, &catalog)
                .unwrap();
        function["impl_hash"] = json!(exact);
        libm
            .tables
            .get_mut("functions")
            .unwrap()
            .insert(exact.clone(), function);
        let portable_key = format!("{}:{}::", absolute_value.pin.version_hash, absolute_value.pin.interface_hash);
        let mut binding = libm.tables["bindings"][&portable_key].clone();
        binding["arch"] = json!(native::LINUX_X86_64.0);
        binding["os"] = json!(native::LINUX_X86_64.1);
        binding["impl_hash"] = json!(exact);
        libm.tables.get_mut("bindings").unwrap().insert(
            format!(
                "{}:{}:x86_64:linux",
                absolute_value.pin.version_hash, absolute_value.pin.interface_hash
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
        assert!(selected.source.contains("let magnitude = value"));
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
        assert!(!selected.source.contains("let magnitude = value"));
        assert_ne!(exact_rows, package.tables["verification_obligations"]);

        server
            .state
            .snapshots
            .get_mut(libm_id)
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
            .contains("has no binding for (aarch64, linux)"));
    }

    /// Importing the production syscalls and libm catalogs into a fresh server
    /// runs the full admission gate over bodies with qualified calls
    /// (`builtin::syscall`, `libm::...`) and provider rows with non-scalar
    /// anchor signatures. The gate must classify package-call callers from
    /// each candidate's own package view, so the merged requirement catalog
    /// never rejects the import.
    #[test]
    fn imports_syscalls_and_libm_catalogs_into_a_fresh_server() {
        let directory = private_state_directory();
        let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut server = Server::open(directory.path()).unwrap();
        server.import(&draft.join("packages/builtin")).unwrap();
        for name in ["syscalls", "libm"] {
            let imported = server.import(&draft.join("packages").join(name)).unwrap();
            assert_eq!(imported["verification_status"], json!("unchecked"));
        }
    }

    #[test]
    fn rejects_unregistered_legacy_system_snapshot_with_matching_name_and_version() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let legacy = Package::empty(Manifest {
            language_version: llmlang_spg::SIMD_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let claimed = Program {
            name: "builtin".into(),
            selection: Selection { binding_version: Some("0.3.1".into()), entry_point: None, publication_projection: false },
            manifest: legacy.manifest.clone(),
            tables: legacy.tables,
            unified: false,
        };
        server.state.snapshots.insert(snapshot_id(&claimed).unwrap(), claimed);

        let mut consumer = legacy.manifest;
        consumer.dependencies.insert("builtin".into(), "0.3.1".into());
        assert_eq!(server.dependencies_for_manifest(&consumer).unwrap().len(), 1);
        consumer.language_version = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into();
        let Err(error) = server.dependencies_for_manifest(&consumer) else {
            panic!("an unregistered system snapshot was accepted across editions");
        };
        assert_eq!(error.code, "UnsupportedProfile");
    }

    #[test]
    fn resolves_dependencies_by_binding_version_and_migrates_legacy_pins_offline() {
        let directory = private_state_directory();
        let server_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let draft = server_dir.join("../..");
        let mut server = Server::open(directory.path()).unwrap();
        let builtin = server.import(&draft.join("packages/builtin")).unwrap();
        let builtin_id = builtin["snapshot_id"].as_str().unwrap();
        let version = builtin["version"].as_str().unwrap();
        assert_eq!(server.dependency("builtin", version).unwrap().0, builtin_id);
        for (name, pin) in [("builtin", builtin_id), ("different", version)] {
            let error = server.dependency(name, pin).err().unwrap();
            assert_eq!(error.code, "MissingDependency");
        }

        let mut legacy = dependency_consumer(&mut server, "builtin", version, "{ 0 }");
        let expected_functions = legacy.tables["functions"].clone();
        let expected_version = legacy.selection.binding_version.clone();
        legacy.manifest.dependencies.insert("builtin".into(), builtin_id.into());
        let legacy_id = snapshot_id(&legacy).unwrap();
        server.state.snapshots.insert(legacy_id.clone(), legacy);
        write_atomic(&directory.path().join("state.json"), &server.state).unwrap();
        drop(server);

        let error = Server::open_with_store(directory.path(), StateStore::Json).err().unwrap();
        assert_eq!(error.code, "UnsupportedProfile");
        let migrated = Server::migrate(directory.path(), 11).unwrap();
        let migrated_id = migrated["snapshot_ids"][&legacy_id].as_str().unwrap();
        assert_ne!(migrated_id, legacy_id);
        let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
        let program = &reopened.state.snapshots[migrated_id];
        assert_eq!(program.selection.binding_version, expected_version);
        assert_eq!(program.manifest.dependencies["builtin"], version);
        assert_eq!(program.tables["functions"], expected_functions);
        assert!(program.tables["verification_runs"].is_empty());
        assert!(reopened.validate(program).is_ok());
    }

    #[test]
    fn rejects_unproved_current_errno_import_at_build() {
        let author_dir = private_state_directory();
        let mut author = Server::open(author_dir.path()).unwrap();
        let workspace = author.call("create_package", json!({
            "name": "unproved_errno", "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        author.call("apply_change_set", json!({
            "workspace_id": id,
            "expected_revision": 0,
            "idempotency_key": "unchecked-errno",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "reads", "rules": [
                    {"kind": "ensures", "predicate": "reads_current_errno()"}
                ]},
                {"op": "put_function", "id": "fake_read", "signature": "safe () -> I32",
                 "canonical_body": "{ unsafe { 0i32 } }", "provided_contract": {"local": "reads"}},
                {"op": "put_interface", "id": "api", "name": "errno_get",
                 "public_contract": {"local": "reads"}},
                {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "fake_read"},
                 "expected_implementation": null},
            ],
        })).unwrap();

        let program = &author.state.workspaces[id].program;
        let snapshot = snapshot_id(program).unwrap();
        let path = author_dir.path().join("unchecked");
        llmlang_spg::save(&path, &program.package(), SaveOptions::default()).unwrap();
        write_atomic(&path.join("package.json"), &PackageMetadata {
            name: program.name.clone(),
            selection: program.selection.clone(),
            snapshot_id: snapshot.clone(),
        }).unwrap();

        let build_dir = private_state_directory();
        let mut fresh = Server::open(build_dir.path()).unwrap();
        let imported = fresh.call("import_package", json!({"path": path})).unwrap();
        assert_eq!(imported["verification_status"], "unchecked");
        let failure = fresh.call("build_package", json!({
            "snapshot_id": snapshot, "target": "linux-x86_64",
        })).unwrap_err();
        assert_eq!(failure.code, "VerificationFailed");
        assert_eq!(failure.message, "current errno access requires a proof before compilation");
        assert!(fs::read_dir(build_dir.path().join("artifacts")).unwrap().next().is_none());
    }

    #[test]
    fn rejects_unproved_total_scalar_import_at_build() {
        let author_dir = private_state_directory();
        let mut author = Server::open(author_dir.path()).unwrap();
        let workspace = author.call("create_package", json!({
            "name": "total",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        author.call("apply_change_set", json!({
            "workspace_id": id,
            "expected_revision": 0,
            "idempotency_key": "unchecked-total",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "add_one", "signature": "(value: I64) -> I64",
                 "canonical_body": "{ total_scalar({ return value + 1; }) }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "api", "name": "total.add_one",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "add_one"},
                 "expected_implementation": null},
            ],
        })).unwrap();

        // Materialize the exact graph without a successful publication or proof receipt.
        let program = &author.state.workspaces[id].program;
        let snapshot = snapshot_id(program).unwrap();
        let path = author_dir.path().join("unchecked");
        llmlang_spg::save(&path, &program.package(), SaveOptions::default()).unwrap();
        write_atomic(&path.join("package.json"), &PackageMetadata {
            name: program.name.clone(),
            selection: program.selection.clone(),
            snapshot_id: snapshot.clone(),
        }).unwrap();

        let build_dir = private_state_directory();
        let mut fresh = Server::open(build_dir.path()).unwrap();
        let loaded = fresh.call("import_package", json!({"path": path})).unwrap();
        assert_eq!(loaded["verification_status"], "unchecked");
        let failure = fresh.call("build_package", json!({
            "snapshot_id": snapshot, "target": "linux-x86_64",
        })).unwrap_err();
        assert_eq!(failure.code, "VerificationFailed");
        let report = &failure.verification.unwrap()["report"]["report"];
        assert_eq!(report["status"], "REJECTED", "{report}");
        assert!(fs::read_dir(build_dir.path().join("artifacts")).unwrap().next().is_none());
    }

    #[test]
    fn rejects_unproved_generic_arithmetic_import_at_build() {
        let author_dir = private_state_directory();
        let mut author = Server::open(author_dir.path()).unwrap();
        let workspace = author.call("create_package", json!({
            "name": "stdlib",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        author.call("apply_change_set", json!({
            "workspace_id": id,
            "expected_revision": 0,
            "idempotency_key": "unchecked-generic",
            "operations": [
                {"op": "set_version", "version": "unchecked-generic", "expected_version": null},
                {"op": "put_contract", "id": "addition", "rules": [
                    {"kind": "ensures", "predicate": "result == value + other"},
                    {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
                    {"kind": "error_guard", "error_label": "ArithmeticOverflow",
                     "predicate": "value + other < integer_min or value + other > integer_max"},
                ]},
                {"op": "put_function", "id": "wrong",
                 "signature": "<T>(value: FixedInteger<T>, other: T) -> Option<T>",
                 "canonical_body": "{ return try_arithmetic(value - other); }",
                 "provided_contract": {"local": "addition"}},
                {"op": "put_interface", "id": "api", "name": "stdlib.checked_add",
                 "public_contract": {"local": "addition"}},
                {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "wrong"},
                 "expected_implementation": null},
            ],
        })).unwrap();

        // An imported graph is structurally valid independently of its proof status.
        let program = &author.state.workspaces[id].program;
        let snapshot = snapshot_id(program).unwrap();
        let path = author_dir.path().join("unchecked");
        llmlang_spg::save(&path, &program.package(), SaveOptions::default()).unwrap();
        write_atomic(&path.join("package.json"), &PackageMetadata {
            name: program.name.clone(), selection: program.selection.clone(),
            snapshot_id: snapshot.clone(),
        }).unwrap();

        let build_dir = private_state_directory();
        let mut fresh = Server::open(build_dir.path()).unwrap();
        let loaded = fresh.call("import_package", json!({"path": path})).unwrap();
        assert_eq!(loaded["verification_status"], "unchecked");
        let failure = fresh.call("build_package", json!({
            "snapshot_id": snapshot, "target": "linux-x86_64",
        })).unwrap_err();
        assert_eq!(failure.code, "VerificationFailed");
        let report = &failure.verification.unwrap()["report"]["report"];
        assert_eq!(report["status"], "REJECTED", "{report}");
        let wrong = report["generic_arithmetic_checks"].as_array().unwrap().iter()
            .find(|check| check["kind"] == "body_conformance").unwrap();
        let cases = wrong["specializations"].as_array().unwrap();
        assert_eq!(cases.len(), 8);
        assert!(cases.iter().all(|case| case["status"] == "REJECTED"), "{wrong}");
        assert!(fs::read_dir(build_dir.path().join("artifacts")).unwrap().next().is_none());
    }

    /// Author `operations` in a fresh server and lower the reachable
    /// closure for Linux x86-64 the way `build_package` does before its
    /// proof gate: the native translation unit handed to rustc.
    fn lowered_translation_unit(name: &str, unified: bool, operations: Value) -> String {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": name,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": unified,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        server.call("apply_change_set", json!({
            "workspace_id": id,
            "expected_revision": 0,
            "idempotency_key": "lowering",
            "operations": operations,
        })).unwrap();
        let program = &server.state.workspaces[id].program;
        let mut package = server.validate(program).unwrap();
        let exports = Server::native_catalog(program).unwrap().into_iter()
            .map(|(name, binding)| {
                let (_, implementation) = binding
                    .select(native::LINUX_X86_64, &package.tables["functions"])
                    .unwrap();
                (name, implementation.to_owned())
            })
            .collect::<BTreeMap<_, _>>();
        let owners = server.native_owners(program, &package).unwrap();
        let bindings = server.native_catalogs(program).unwrap();
        native::lower(
            &program.name, &package, &exports, &bindings, &owners, native::LINUX_X86_64, None, None, None,
        ).unwrap().source
    }

    fn exported_function(name: &str, signature: &str, body: &str) -> Value {
        json!([
            {"op": "set_version", "version": "1", "expected_version": null},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "exported", "signature": signature,
             "canonical_body": body, "provided_contract": {"local": "plain"}},
            {"op": "put_interface", "id": "api", "name": format!("{name}.exported"),
             "public_contract": {"local": "plain"}},
            {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "exported"},
             "expected_implementation": null},
        ])
    }

    /// The result type spelled by the one `llmlang_source_` function item.
    fn lowered_result_type(source: &str) -> &str {
        let start = source.find("fn llmlang_source_").expect("a lowered function item");
        let signature = start + source[start..].find(" {").expect("the item body");
        source[start..signature].rsplit("->").next().unwrap().trim()
    }

    /// `lower_body` compiles every scalar-profile body inside the
    /// checked-error closure. A total and an overflow-option body unwrap
    /// that closure, so they name `LlmlangError` although their own result
    /// type stays unwrapped, and the translation unit must declare the error
    /// type as soon as one such body is reachable even when the package has
    /// no ordinary checked body (Required CI runs 49191400396 and
    /// 49199801729 failed `check_total_scalar` with rustc E0412/E0433).
    #[test]
    fn native_lowering_declares_the_error_type_for_unwrapping_scalar_bodies() {
        for (name, signature, body, result) in [
            ("total", "(value: I64) -> I64", "{ total_scalar({ return value + 1; }) }", "i64"),
            ("option", "(value: I64) -> Option<I64>",
                "{ return try_arithmetic(value + 1); }", "Option < i64 >"),
        ] {
            let source = lowered_translation_unit(name, false,
                exported_function(name, signature, body));
            assert!(source.contains("Result < _ , LlmlangError >"),
                "{name}: the body runs inside the checked-error closure\n{source}");
            assert_eq!(lowered_result_type(&source), result,
                "{name}: an unwrapping body keeps its plain result type\n{source}");
            assert!(source.contains("pub enum LlmlangError"),
                "{name}: the error type is used but not declared\n{source}");
        }
    }

    /// A unified body compiles through the same checked-error channel. An
    /// ordinary unified body returns the error to its caller and the hosted
    /// `ExitStatus` main unwraps the closure, so each names `LlmlangError`;
    /// a package whose only unified body is the main must still declare the
    /// error type.
    #[test]
    fn native_lowering_declares_the_error_type_for_unified_bodies() {
        let ordinary = lowered_translation_unit("unified_sum", true,
            exported_function("unified_sum", "(a: I32, b: I32) -> I32", "{ return a + b; }"));
        assert!(ordinary.contains("Result < I32 , LlmlangError >"), "{ordinary}");
        assert!(ordinary.contains("pub enum LlmlangError"), "{ordinary}");

        let hosted = lowered_translation_unit("unified_entry", true, json!([
            {"op": "set_version", "version": "1", "expected_version": null},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
             "canonical_body": "{ return 3i32; }", "provided_contract": {"local": "plain"}},
            {"op": "put_interface", "id": "entry", "name": "unified_entry.main",
             "public_contract": {"local": "plain"}},
            {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
             "expected_implementation": null},
            {"op": "set_entry_point", "implementation": {"local": "main"},
             "expected_implementation": null},
        ]));
        assert!(hosted.contains("{ (| | -> Result < _ , LlmlangError >"), "{hosted}");
        assert!(hosted.contains("pub enum LlmlangError"),
            "the unified hosted main names the error type but it is not declared\n{hosted}");
    }

    #[test]
    fn checks_native_builtin_access_at_import_and_build() {
        let directory = private_state_directory();
        let server_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut server = Server::open(directory.path()).unwrap();
        let package = llmlang_spg::load(
            &server_dir.join("../../packages/builtin"),
            VERSIONS,
            LoadOptions::default(),
        )
        .unwrap();
        let legacy = Program {
            name: "stdlib".into(),
            selection: Selection {
                binding_version: Some("0.3.0".into()),
                entry_point: None,
                publication_projection: false,
            },
            manifest: package.manifest.clone(),
            tables: package.tables.clone(),
            unified: false,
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
                || error.message == "generic functions are currently limited to builtin and stdlib"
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
        builtin.manifest.dependencies.insert("stdlib".into(), "0.3.0".into());
        let dependency_error = server.combined_package(&builtin).unwrap_err();
        assert_eq!(dependency_error.code, error.code);
        assert_eq!(dependency_error.message, error.message);
    }

    #[test]
    fn json_recovers_published_package_after_interruption() {
        check_published_package_recovery(StateStore::Json);
    }

    #[test]
    fn sqlite_recovers_published_package_after_interruption() {
        check_published_package_recovery(StateStore::Sqlite);
    }

    fn check_published_package_recovery(kind: StateStore) {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), kind).unwrap();

        let builtin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/builtin");
        let package = llmlang_spg::load(&builtin, VERSIONS, LoadOptions::default()).unwrap();
        let program = Program {
            name: "recovery".into(),
            selection: Selection {
                binding_version: Some("1".into()),
                entry_point: None,
                publication_projection: false,
            },
            manifest: package.manifest.clone(),
            tables: package.tables.clone(),
            unified: false,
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
        server
            .storage
            .save_pending(PendingCommit {
                state: successor,
                snapshot_id: id.clone(),
            })
            .unwrap();
        publish_new(&staged, &destination).unwrap();
        // The extra descriptor models what a concurrent fork retains until exec.
        let inherited_lock = server._lock.0.try_clone().unwrap();
        let Err(error) = Server::open_with_store(directory.path(), kind) else {
            panic!("a live server must retain its state lock");
        };
        assert_eq!(error.code, "Conflict");
        drop(server);

        let server = Server::open_with_store(directory.path(), kind).unwrap();
        drop(inherited_lock);
        assert!(server.state.snapshots.contains_key(&id));
        assert!(destination.is_dir());
        assert!(!server.storage.has_pending().unwrap());
    }

    #[test]
    fn rejects_shared_state_directory() {
        let directory = tempfile::tempdir().unwrap();
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o755)).unwrap();
        let error = Server::open(directory.path()).err().unwrap();
        assert_eq!(error.code, "AccessDenied");
    }

    /// Publish a unified-profile package that binds one constant function
    /// per result to its own entry interface (no entry point, no calls, so
    /// verification carries no obligations). The commit indexes the
    /// functions in the server body index (plan items 091/092).
    fn publish_unified_functions(
        server: &mut Server, name: &str, label: &str, results: &[i64],
    ) -> Value {
        let workspace = server.call("create_package", json!({
            "name": name,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        let mut operations = vec![
            json!({"op": "set_version", "version": label, "expected_version": null}),
            json!({"op": "put_contract", "id": "plain", "rules": []}),
        ];
        for (index, result) in results.iter().enumerate() {
            operations.push(json!({
                "op": "put_function", "id": format!("value{index}"),
                "signature": "() -> I32",
                "canonical_body": format!("{{ return {result}i32; }}"),
                "provided_contract": {"local": "plain"},
            }));
            operations.push(json!({
                "op": "put_interface", "id": format!("entry{index}"),
                "name": format!("{name}.value{index}"),
                "public_contract": {"local": "plain"},
            }));
            operations.push(json!({
                "op": "bind", "interface": {"local": format!("entry{index}")},
                "implementation": {"local": format!("value{index}")},
                "expected_implementation": null,
            }));
        }
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": format!("{name}-{label}-authoring"),
            "operations": operations,
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        server.call("commit_workspace", scope).unwrap()
    }

    /// Assert that every FUNCTIONS row of one snapshot is the single index
    /// candidate of its own BodyHash (ADR-074 BodyHash → Set<ImplHash>).
    fn assert_snapshot_indexed(server: &Server, snapshot: &str) {
        let program = &server.state.snapshots[snapshot];
        assert!(program.unified, "{snapshot} must be a unified snapshot");
        let rows = &program.tables["functions"];
        assert!(!rows.is_empty(), "{snapshot} must carry functions");
        for (implementation, row) in rows {
            let body = row["body_hash"].as_str().unwrap();
            assert_eq!(
                server.body_index.candidates(body).collect::<Vec<_>>(),
                vec![implementation.as_str()],
                "body {body} must index exactly {implementation}",
            );
        }
    }

    /// Plan item 091: the body index is built from the actual catalog.
    /// Historical packages stay unindexed; committed and imported unified
    /// FUNCTIONS rows land in the index exactly once, and the import path
    /// reproduces the commit path's index.
    #[test]
    fn body_index_tracks_only_unified_functions() {
        let source = private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        server.call("import_package", json!({"path": packages.join("builtin")})).unwrap();
        assert_eq!(
            server.body_index,
            llmlang_spg::semantic_identity::FunctionIndex::default(),
            "historical catalog packages are not indexed",
        );

        let committed = publish_unified_functions(&mut server, "unified_index_track", "1", &[3, 5]);
        let snapshot = committed["snapshot_id"].as_str().unwrap();
        assert_snapshot_indexed(&server, snapshot);

        let destination = private_state_directory();
        let mut fresh = Server::open(destination.path()).unwrap();
        let imported = fresh.call("import_package", json!({"path": committed["package_path"]})).unwrap();
        assert_eq!(imported["snapshot_id"], committed["snapshot_id"]);
        assert_snapshot_indexed(&fresh, snapshot);
        assert_eq!(fresh.body_index, server.body_index);
    }

    /// Plan item 092: the rebuilt index is identical to the pre-restart
    /// index after a full reopen of the persisted state.
    #[test]
    fn body_index_rebuilds_identically_after_reopen() {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
        let committed = publish_unified_functions(&mut server, "unified_index_reopen", "1", &[7, 8]);
        let snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        assert_snapshot_indexed(&server, &snapshot);
        let expected = server.body_index.clone();
        drop(server);

        let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
        assert_eq!(reopened.body_index, expected);
        assert_snapshot_indexed(&reopened, &snapshot);
    }

    /// Plan item 092: rebuilding over the committed snapshots is independent
    /// of the import and commit order, so two servers that imported the same
    /// packages in opposite orders hold equal indexes.
    #[test]
    fn body_index_rebuild_is_independent_of_import_order() {
        let author_directory = private_state_directory();
        let mut author = Server::open(author_directory.path()).unwrap();
        let first = publish_unified_functions(&mut author, "unified_order_first", "1", &[7]);
        let second = publish_unified_functions(&mut author, "unified_order_second", "1", &[9]);
        let committed = author.body_index.clone();

        let left_directory = private_state_directory();
        let mut left = Server::open(left_directory.path()).unwrap();
        let right_directory = private_state_directory();
        let mut right = Server::open(right_directory.path()).unwrap();
        left.call("import_package", json!({"path": first["package_path"]})).unwrap();
        left.call("import_package", json!({"path": second["package_path"]})).unwrap();
        right.call("import_package", json!({"path": second["package_path"]})).unwrap();
        right.call("import_package", json!({"path": first["package_path"]})).unwrap();
        assert_eq!(left.body_index, right.body_index);
        assert_eq!(left.body_index, committed);
    }

    /// Stage two functions with the same BodyHash and different ImplHashes
    /// — the same signature, body and contract under the portable and the
    /// Linux x86-64 target scopes (ADR-074) — together with one export per
    /// function, and return the apply response (plan items 093-095).
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn stage_same_body_functions(server: &mut Server, name: &str, key: &str) -> Value {
        let workspace = server.call("create_package", json!({
            "name": name,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": key,
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "first", "signature": "() -> I32",
                 "canonical_body": "{ return 42i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_function", "id": "second", "signature": "() -> I32",
                 "canonical_body": "{ return 42i32; }", "provided_contract": {"local": "plain"},
                 "arch": "x86_64", "os": "linux"},
                {"op": "put_interface", "id": "first_entry",
                 "name": format!("{name}.first"), "public_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "second_entry",
                 "name": format!("{name}.second"), "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "first_entry"},
                 "implementation": {"local": "first"}, "expected_implementation": null},
                {"op": "bind", "interface": {"local": "second_entry"},
                 "implementation": {"local": "second"}, "expected_implementation": null,
                 "arch": "x86_64", "os": "linux"},
            ],
        })).unwrap()
    }

    /// Plan items 093/094: duplicate discovery runs over the staged
    /// ChangeSet before commit. Two functions staged by one apply with the
    /// same BodyHash and different ImplHashes produce one non-blocking
    /// advisory in the apply response while the committed index stays
    /// untouched; a rejected change set leaves the index unchanged; the
    /// commit inserts both staged rows into the committed index.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn body_index_staged_change_set_duplicates() {
        let source = private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let staged = stage_same_body_functions(&mut server, "unified_staged_duplicates",
            "staged-duplicates-authoring");
        let first = staged["identities"]["first"].as_str().unwrap().to_owned();
        let second = staged["identities"]["second"].as_str().unwrap().to_owned();
        assert_ne!(first, second, "target scopes must produce distinct implementations");
        let diagnostics = staged["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{staged}");
        assert_eq!(diagnostics[0]["code"], "DuplicateFunctionBody");
        assert_eq!(diagnostics[0]["severity"], "warning");
        let candidates = diagnostics[0]["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1, "{diagnostics:?}");
        assert!(
            candidates[0]["impl_hash"].as_str().unwrap() == first
                || candidates[0]["impl_hash"].as_str().unwrap() == second,
            "{diagnostics:?}",
        );
        assert_eq!(candidates[0]["exact_identity"], json!(false));
        assert_eq!(candidates[0]["compatibility"], "not_checked");
        // The candidates are workspace-local staged rows, not published
        // catalog rows, so the plan item 097 context stays empty.
        assert!(
            !candidates[0].as_object().unwrap().contains_key("context"),
            "{diagnostics:?}",
        );
        assert_eq!(
            server.body_index,
            llmlang_spg::semantic_identity::FunctionIndex::default(),
            "staging must leave the committed index untouched",
        );

        // A rejected change set leaves the committed index untouched.
        let id = staged["workspace_id"].as_str().unwrap();
        assert!(server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "staged-duplicates-rejected",
            "operations": [
                {"op": "put_function", "id": "refused", "signature": "() -> I32",
                 "canonical_body": "{ return total_scalar; }",
                 "provided_contract": {"local": "plain"}},
            ],
        })).is_err());
        assert_eq!(
            server.body_index,
            llmlang_spg::semantic_identity::FunctionIndex::default(),
            "a rejected change set must leave the committed index untouched",
        );

        // The advisory is non-blocking: verification and commit proceed,
        // and the committed snapshot's rows enter the committed index.
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let snapshot = committed["snapshot_id"].as_str().unwrap();
        let program = &server.state.snapshots[snapshot];
        assert_eq!(program.tables["functions"].len(), 2);
        let body = program.tables["functions"][&first]["body_hash"].as_str().unwrap();
        assert_eq!(
            server.body_index.candidates(body).collect::<Vec<_>>(),
            {
                let mut implementations = vec![first.as_str(), second.as_str()];
                implementations.sort();
                implementations
            },
        );
    }

    /// Plan item 095: the duplicate advisory discloses hashes and
    /// signature, contract and scope identifiers only — never the canonical
    /// body or the authored source text.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn body_index_diagnostics_disclose_no_function_bodies() {
        let source = private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let staged = stage_same_body_functions(&mut server, "unified_diagnostic_isolation",
            "diagnostic-isolation-authoring");
        let diagnostics = staged["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{staged}");
        let disclosure = serde_json::to_string(&staged["diagnostics"]).unwrap();
        assert!(!disclosure.contains("canonical_body"), "{disclosure}");
        assert!(!disclosure.contains("return 42i32"), "{disclosure}");
        assert!(!disclosure.contains("statements"), "{disclosure}");
        let warning = diagnostics[0].as_object().unwrap();
        assert_eq!(warning.len(), 5, "{warning:?}");
        for field in ["body_hash", "candidates", "code", "recommendation", "severity"] {
            assert!(warning.contains_key(field), "{warning:?}");
        }
        let candidate = diagnostics[0]["candidates"][0].as_object().unwrap();
        assert_eq!(candidate.len(), 7, "{candidate:?}");
        for field in ["arch", "compatibility", "exact_identity", "function_signature_hash",
            "impl_hash", "os", "provided_contract_hash"]
        {
            assert!(candidate.contains_key(field), "{candidate:?}");
        }
    }

    /// Plan item 097: a duplicate of a function published in an accessible
    /// catalog package names that package, its binding version and the
    /// interface through which the candidate is published, so the agent can
    /// locate and evaluate the existing implementation; the advisory still
    /// discloses no bodies.
    #[test]
    fn body_index_diagnostics_carry_published_context() {
        let source = private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let published = publish_unified_functions(&mut server, "unified_dupctx_published", "1", &[42]);
        let snapshot = published["snapshot_id"].as_str().unwrap().to_owned();
        let program = &server.state.snapshots[&snapshot];
        assert_eq!(program.tables["functions"].len(), 1, "the published package must carry one function");
        let identity = program.tables["functions"].keys().next().unwrap().to_owned();

        // Authoring the identical signature, body, contract and target scope
        // in a fresh workspace re-derives the published ImplHash and must
        // report the published candidate with its accessible context.
        let workspace = server.call("create_package", json!({
            "name": "unified_dupctx_follower",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "dupctx-authoring",
            "operations": [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "twin", "signature": "() -> I32",
                 "canonical_body": "{ return 42i32; }", "provided_contract": {"local": "plain"}},
            ],
        })).unwrap();
        assert_eq!(staged["identities"]["twin"].as_str().unwrap(), identity, "{staged}");
        let diagnostics = staged["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{staged}");
        assert_eq!(diagnostics[0]["code"], "DuplicateFunctionBody");
        let candidates = diagnostics[0]["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1, "{diagnostics:?}");
        assert_eq!(candidates[0]["impl_hash"].as_str().unwrap(), identity);
        assert_eq!(candidates[0]["exact_identity"], json!(true));
        assert_eq!(candidates[0]["context"], json!({
            "package": "unified_dupctx_published",
            "version": "1",
            "interface": "unified_dupctx_published.value0",
        }));
        let disclosure = serde_json::to_string(&diagnostics).unwrap();
        assert!(!disclosure.contains("canonical_body"), "{disclosure}");
        assert!(!disclosure.contains("return 42i32"), "{disclosure}");
        assert!(!disclosure.contains("statements"), "{disclosure}");
    }

    /// Plan item 096: re-putting an identical function returns the existing
    /// identity without staging a second row, and a conflicting payload
    /// under an existing identity fails the change set closed.
    #[test]
    fn body_index_reput_identical_function_is_idempotent() {
        let source = private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "unified_reput_idempotent",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let first = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "reput-authoring",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "only", "signature": "() -> I32",
                 "canonical_body": "{ return 7i32; }", "provided_contract": {"local": "plain"}},
            ],
        })).unwrap();
        let identity = first["identities"]["only"].as_str().unwrap().to_owned();
        assert_eq!(first["diagnostics"].as_array().unwrap().len(), 0, "{first}");

        // Re-putting the identical function returns the existing identity
        // and keeps exactly one FUNCTIONS row. The contract is re-staged
        // per apply namespace and lands on the identical existing row.
        let replay = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": first["revision"],
            "idempotency_key": "reput-identical",
            "operations": [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "twin", "signature": "() -> I32",
                 "canonical_body": "{ return 7i32; }", "provided_contract": {"local": "plain"}},
            ],
        })).unwrap();
        assert_eq!(replay["identities"]["twin"].as_str().unwrap(), identity, "{replay}");
        assert_eq!(replay["diagnostics"].as_array().unwrap().len(), 0, "{replay}");
        let functions = &server.state.workspaces[&id].program.tables["functions"];
        assert_eq!(functions.len(), 1, "{functions:?}");
        assert!(functions.contains_key(&identity));

        // A conflicting payload under the same immutable identity fails the
        // change set closed (simulated identity collision).
        let workspace_program = server.state.workspaces.get_mut(&id).unwrap();
        let row = workspace_program.program.tables
            .get_mut("functions").unwrap()
            .get_mut(&identity).unwrap();
        row["canonical_body"]["body"]["statements"][0]["value"]["value"] = json!(8);
        let conflict = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": replay["revision"],
            "idempotency_key": "reput-conflict",
            "operations": [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "twin", "signature": "() -> I32",
                 "canonical_body": "{ return 7i32; }", "provided_contract": {"local": "plain"}},
            ],
        })).err().expect("the conflicting payload must refuse");
        assert!(
            conflict.message.contains("conflicting immutable implementation"),
            "{conflict}",
        );
    }

    /// Plan item 099 (ADR-074): the put_function authoring path delivers
    /// the duplicate advisory through the MCP apply_change_set response.
    /// The warning is non-blocking — no waiver and no automatic
    /// substitution — so the agent receives the recommendation and can
    /// still create an admissible duplicate with a separate ImplHash, an
    /// identical re-put stays idempotent with empty diagnostics, and the
    /// workspace verifies and commits.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn body_index_mcp_put_function_duplicate_is_non_blocking() {
        let source = private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "unified_mcp_put_warning",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let first = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "mcp-put-original",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "original", "signature": "() -> I32",
                 "canonical_body": "{ return 42i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "original_entry",
                 "name": "unified_mcp_put_warning.original", "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "original_entry"},
                 "implementation": {"local": "original"}, "expected_implementation": null},
            ],
        })).unwrap();
        assert_eq!(first["diagnostics"].as_array().unwrap().len(), 0, "{first}");
        let original = first["identities"]["original"].as_str().unwrap().to_owned();

        // A body-duplicate put_function reaches the agent as a warning in
        // the apply response while the duplicate keeps a separate ImplHash.
        let duplicate = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": first["revision"],
            "idempotency_key": "mcp-put-duplicate",
            "operations": [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "twin", "signature": "() -> I32",
                 "canonical_body": "{ return 42i32; }", "provided_contract": {"local": "plain"},
                 "arch": "x86_64", "os": "linux"},
                {"op": "put_interface", "id": "twin_entry",
                 "name": "unified_mcp_put_warning.twin", "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "twin_entry"},
                 "implementation": {"local": "twin"}, "expected_implementation": null,
                 "arch": "x86_64", "os": "linux"},
            ],
        })).unwrap();
        let twin = duplicate["identities"]["twin"].as_str().unwrap().to_owned();
        assert_ne!(twin, original, "the duplicate must keep its own ImplHash");
        let diagnostics = duplicate["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{duplicate}");
        assert_eq!(diagnostics[0]["code"], "DuplicateFunctionBody");
        assert_eq!(diagnostics[0]["severity"], "warning");
        let candidates = diagnostics[0]["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1, "{diagnostics:?}");
        assert_eq!(candidates[0]["impl_hash"], json!(original));
        assert_eq!(candidates[0]["compatibility"], "not_checked");
        assert_eq!(candidates[0]["exact_identity"], json!(false));
        let disclosure = serde_json::to_string(&diagnostics).unwrap();
        assert!(!disclosure.contains("equivalent"), "{disclosure}");

        // Re-putting the identical body returns the existing immutable
        // identity and emits no diagnostics.
        let replay = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": duplicate["revision"],
            "idempotency_key": "mcp-put-identical",
            "operations": [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "original_reput", "signature": "() -> I32",
                 "canonical_body": "{ return 42i32; }", "provided_contract": {"local": "plain"}},
            ],
        })).unwrap();
        assert_eq!(
            replay["identities"]["original_reput"].as_str().unwrap(),
            original,
            "{replay}",
        );
        assert_eq!(replay["diagnostics"].as_array().unwrap().len(), 0, "{replay}");

        // The advisory never blocks: the admissible duplicate with its own
        // ImplHash verifies and commits alongside the original.
        let scope = json!({"workspace_id": id, "expected_revision": replay["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let program = &server.state.snapshots[committed["snapshot_id"].as_str().unwrap()];
        assert_eq!(program.tables["functions"].len(), 2);
        assert!(program.tables["functions"].contains_key(&original));
        assert!(program.tables["functions"].contains_key(&twin));
    }

    /// Commit one portable unified function under the given provided
    /// contract and return the committed snapshot ID with the function's
    /// immutable identity and BodyHash (plan item 100: duplicate discovery
    /// over the committed catalog).
    fn commit_one_portable_function(
        server: &mut Server, name: &str, key: &str, contract: &str, rules: Value,
    ) -> (String, String, String) {
        let workspace = server.call("create_package", json!({
            "name": name,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": key,
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": contract, "rules": rules},
                {"op": "put_function", "id": "original", "signature": "() -> I32",
                 "canonical_body": "{ return 42i32; }",
                 "provided_contract": {"local": contract}},
                {"op": "put_interface", "id": "original_entry",
                 "name": format!("{name}.original"),
                 "public_contract": {"local": contract}},
                {"op": "bind", "interface": {"local": "original_entry"},
                 "implementation": {"local": "original"}, "expected_implementation": null},
            ],
        })).unwrap();
        assert_eq!(staged["diagnostics"].as_array().unwrap().len(), 0, "{staged}");
        let identity = staged["identities"]["original"].as_str().unwrap().to_owned();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        let body = server.state.snapshots[&snapshot].tables["functions"][&identity]
            ["body_hash"].as_str().unwrap().to_owned();
        (snapshot, identity, body)
    }

    /// Plan item 100: duplicate discovery over the committed catalog. A
    /// Linux x86-64 variant of an already committed portable function finds
    /// the committed row as its only candidate, the advisory stays
    /// non-blocking and makes no equivalence claim (not_checked, ADR-074),
    /// and the commit admits both implementations: two snapshots whose rows
    /// share one BodyHash and keep distinct ImplHashes under one committed
    /// index entry.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn body_index_scoped_duplicate_against_committed_catalog() {
        let source = private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let (original_snapshot, original, body) = commit_one_portable_function(
            &mut server, "unified_scope_original", "scope-committed-original",
            "plain", json!([]),
        );
        assert_eq!(
            server.state.snapshots[&original_snapshot].tables["functions"].len(), 1,
        );

        // The scoped variant stages in a fresh package: the committed
        // portable row is the candidate and the advisory discloses the
        // candidate's declared scope without a reuse claim.
        let workspace = server.call("create_package", json!({
            "name": "unified_scope_twin",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "scope-committed-twin",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "twin", "signature": "() -> I32",
                 "canonical_body": "{ return 42i32; }",
                 "provided_contract": {"local": "plain"},
                 "arch": "x86_64", "os": "linux"},
                {"op": "put_interface", "id": "twin_entry",
                 "name": "unified_scope_twin.twin", "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "twin_entry"},
                 "implementation": {"local": "twin"}, "expected_implementation": null,
                 "arch": "x86_64", "os": "linux"},
            ],
        })).unwrap();
        let twin = staged["identities"]["twin"].as_str().unwrap().to_owned();
        assert_ne!(twin, original, "target scopes must produce distinct implementations");
        let diagnostics = staged["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{staged}");
        assert_eq!(diagnostics[0]["code"], "DuplicateFunctionBody");
        assert_eq!(diagnostics[0]["severity"], "warning");
        let candidates = diagnostics[0]["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1, "{diagnostics:?}");
        assert_eq!(candidates[0]["impl_hash"], json!(original));
        assert_eq!(candidates[0]["exact_identity"], json!(false));
        assert_eq!(candidates[0]["compatibility"], "not_checked");
        assert_eq!(candidates[0]["arch"], json!(""));
        assert_eq!(candidates[0]["os"], json!(""));

        // The advisory is non-blocking: the scoped duplicate verifies and
        // commits, and both implementations share one BodyHash under the
        // committed index while each snapshot keeps its own row.
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let twin_snapshot = committed["snapshot_id"].as_str().unwrap();
        let twin_body = server.state.snapshots[twin_snapshot].tables["functions"][&twin]
            ["body_hash"].as_str().unwrap();
        assert_eq!(twin_body, body, "the variants must share one BodyHash");
        assert_eq!(
            server.state.snapshots[&original_snapshot].tables["functions"].len(), 1,
        );
        let mut implementations = vec![original.as_str(), twin.as_str()];
        implementations.sort();
        assert_eq!(
            server.body_index.candidates(&body).collect::<Vec<_>>(),
            implementations,
            "the committed index must hold both implementations",
        );
    }

    /// Plan item 100: a differing provided contract rules the candidate out.
    /// A fresh package stages a function with the same BodyHash under
    /// another contract; the advisory reports the fact of the two immutable
    /// identities (incompatible) and the authoring is never substituted by
    /// the candidate (ADR-074). Committing the contract-differing pair
    /// additionally requires the contract proof gate, which stays with the
    /// verification suites and outside the duplicate-discovery scope.
    #[test]
    fn body_index_contract_mismatch_candidate_is_incompatible() {
        let source = private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let (original_snapshot, original, body) = commit_one_portable_function(
            &mut server, "unified_contract_original", "contract-committed-original",
            "plain", json!([]),
        );
        let plain = server.state.snapshots[&original_snapshot].tables["functions"]
            [&original]["provided_contract_hash"].as_str().unwrap().to_owned();

        let workspace = server.call("create_package", json!({
            "name": "unified_contract_twin",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "contract-committed-twin",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "strict", "rules": [
                    {"kind": "ensures", "predicate": "result == 42"},
                ]},
                {"op": "put_function", "id": "twin", "signature": "() -> I32",
                 "canonical_body": "{ return 42i32; }",
                 "provided_contract": {"local": "strict"}},
                {"op": "put_interface", "id": "twin_entry",
                 "name": "unified_contract_twin.twin",
                 "public_contract": {"local": "strict"}},
                {"op": "bind", "interface": {"local": "twin_entry"},
                 "implementation": {"local": "twin"}, "expected_implementation": null},
            ],
        })).unwrap();
        let twin = staged["identities"]["twin"].as_str().unwrap().to_owned();
        let strict = staged["identities"]["strict"].as_str().unwrap().to_owned();
        assert_ne!(strict, plain, "the contracts must keep distinct identities");
        assert_ne!(twin, original, "the contract difference must change the ImplHash");
        let diagnostics = staged["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{staged}");
        assert_eq!(diagnostics[0]["code"], "DuplicateFunctionBody");
        assert_eq!(diagnostics[0]["severity"], "warning");
        let candidates = diagnostics[0]["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1, "{diagnostics:?}");
        assert_eq!(candidates[0]["impl_hash"], json!(original));
        assert_eq!(candidates[0]["provided_contract_hash"], json!(plain));
        assert_eq!(candidates[0]["exact_identity"], json!(false));
        assert_eq!(candidates[0]["compatibility"], "incompatible");

        // The advisory never substitutes the candidate: the twin keeps its
        // own identity, its own provided contract and its own workspace row,
        // and both rows share the proposed BodyHash.
        let twin_row = &server.state.workspaces[id].program.tables["functions"][&twin];
        assert_eq!(twin_row["provided_contract_hash"], json!(strict));
        assert_eq!(twin_row["body_hash"], json!(body));
    }

    /// Plan item 100: persistence drives discovery and idempotent reuse.
    /// After a full reopen the rebuilt committed index powers duplicate
    /// discovery before any commit: an identical put_function in a fresh
    /// package returns the committed immutable identity with the proven
    /// exact-identity advisory, and the commit keeps exactly one physical
    /// object (ADR-074).
    #[test]
    fn body_index_exact_reput_after_reopen_reuses_committed_identity() {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
        let (_snapshot, identity, body) = commit_one_portable_function(
            &mut server, "unified_reput_reopen", "reput-reopen-original", "plain", json!([]),
        );
        drop(server);

        let mut reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
        assert_eq!(
            reopened.body_index.candidates(&body).collect::<Vec<_>>(),
            vec![identity.as_str()],
            "the rebuilt index must drive discovery after the reopen",
        );

        // The identical function stages in a fresh package: the committed
        // identity is reused and the advisory reports the exact proven match.
        let workspace = reopened.call("create_package", json!({
            "name": "unified_reput_reopen_twin",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        let staged = reopened.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "reput-reopen-twin",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "twin", "signature": "() -> I32",
                 "canonical_body": "{ return 42i32; }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "twin_entry",
                 "name": "unified_reput_reopen_twin.twin",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "twin_entry"},
                 "implementation": {"local": "twin"}, "expected_implementation": null},
            ],
        })).unwrap();
        assert_eq!(staged["identities"]["twin"], json!(identity), "{staged}");
        let diagnostics = staged["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{staged}");
        assert_eq!(diagnostics[0]["code"], "DuplicateFunctionBody");
        let candidates = diagnostics[0]["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1, "{diagnostics:?}");
        assert_eq!(candidates[0]["impl_hash"], json!(identity));
        assert_eq!(candidates[0]["exact_identity"], json!(true));
        assert_eq!(candidates[0]["compatibility"], "proven");

        // The commit keeps exactly one physical object under the identity.
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = reopened.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = reopened.call("commit_workspace", scope).unwrap();
        let twin_snapshot = committed["snapshot_id"].as_str().unwrap();
        let functions = &reopened.state.snapshots[twin_snapshot].tables["functions"];
        assert_eq!(functions.len(), 1, "{functions:?}");
        assert!(functions.contains_key(&identity));
        assert_eq!(
            reopened.body_index.candidates(&body).collect::<Vec<_>>(),
            vec![identity.as_str()],
            "the reuse must keep one index entry",
        );
    }

    /// Plan item 100 (with plan item 094): rollback after the duplicates are
    /// committed. A rejected apply — a validation failure, not a duplicate
    /// advisory — rolls the workspace back to its prior staged state, leaves
    /// the committed index and snapshot untouched, and the surviving staged
    /// state still drives duplicate discovery.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn body_index_rejected_apply_rolls_back_to_prior_staged_state() {
        let source = private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let staged = stage_same_body_functions(&mut server, "unified_rollback_committed",
            "rollback-committed-authoring");
        let id = staged["workspace_id"].as_str().unwrap().to_owned();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        assert_eq!(server.state.snapshots[&snapshot].tables["functions"].len(), 2);
        let expected = server.body_index.clone();

        // A second workspace stages one row; the committed catalog is
        // non-empty and staging leaves it untouched.
        let workspace = server.call("create_package", json!({
            "name": "unified_rollback_staged",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let staged_id = workspace["workspace_id"].as_str().unwrap();
        let seeded = server.call("apply_change_set", json!({
            "workspace_id": staged_id, "expected_revision": 0,
            "idempotency_key": "rollback-seed",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "seed", "signature": "() -> I32",
                 "canonical_body": "{ return 3i32; }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "seed_entry",
                 "name": "unified_rollback_staged.seed",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "seed_entry"},
                 "implementation": {"local": "seed"}, "expected_implementation": null},
            ],
        })).unwrap();
        let seed = seeded["identities"]["seed"].as_str().unwrap().to_owned();
        assert_eq!(seeded["diagnostics"].as_array().unwrap().len(), 0, "{seeded}");
        assert_eq!(
            server.body_index, expected,
            "staging must leave the committed index untouched",
        );

        // The rejected apply for an unrelated reason rolls the workspace
        // back to the seeded state and leaves the committed state untouched.
        assert!(server.call("apply_change_set", json!({
            "workspace_id": staged_id, "expected_revision": seeded["revision"],
            "idempotency_key": "rollback-refused",
            "operations": [
                {"op": "put_function", "id": "refused", "signature": "() -> I32",
                 "canonical_body": "{ return total_scalar; }",
                 "provided_contract": {"local": "plain"}},
            ],
        })).is_err());
        assert_eq!(server.body_index, expected);
        assert_eq!(server.state.workspaces[staged_id].revision, 1);
        let program = &server.state.workspaces[staged_id].program;
        assert_eq!(program.tables["functions"].len(), 1, "the seed row must survive");
        assert!(program.tables["functions"].contains_key(&seed));
        assert_eq!(server.state.snapshots[&snapshot].tables["functions"].len(), 2);

        // The surviving staged state still drives duplicate discovery: the
        // same body under another contract finds the staged seed row.
        let retry = server.call("apply_change_set", json!({
            "workspace_id": staged_id, "expected_revision": seeded["revision"],
            "idempotency_key": "rollback-retry",
            "operations": [
                {"op": "put_contract", "id": "strict", "rules": [
                    {"kind": "ensures", "predicate": "result == 3"},
                ]},
                {"op": "put_function", "id": "twin", "signature": "() -> I32",
                 "canonical_body": "{ return 3i32; }",
                 "provided_contract": {"local": "strict"}},
                {"op": "put_interface", "id": "twin_entry",
                 "name": "unified_rollback_staged.twin",
                 "public_contract": {"local": "strict"}},
                {"op": "bind", "interface": {"local": "twin_entry"},
                 "implementation": {"local": "twin"}, "expected_implementation": null},
            ],
        })).unwrap();
        assert_eq!(retry["revision"], json!(2), "{retry}");
        let diagnostics = retry["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{retry}");
        let candidates = diagnostics[0]["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1, "{diagnostics:?}");
        assert_eq!(candidates[0]["impl_hash"], json!(seed));
        assert_eq!(candidates[0]["compatibility"], "incompatible");
        assert_eq!(
            server.body_index, expected,
            "staging must still not touch the committed index",
        );
    }

    /// Plan item 100 (with plan item 095): duplicate discovery is scoped to
    /// the caller's own server state. A second server never sees the first
    /// server's staged candidates — staging into a fresh server emits no
    /// advisory and discloses no first-server identity — while the second
    /// server's own committed row drives its own advisory. The staged rows
    /// of the first server stay uncommitted and undisclosed (ADR-074).
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn body_index_staged_candidates_isolated_between_servers() {
        let first_directory = private_state_directory();
        let mut first = Server::open(first_directory.path()).unwrap();
        let staged = stage_same_body_functions(&mut first, "unified_isolation_a",
            "isolation-a-authoring");
        let first_impls = [
            staged["identities"]["first"].as_str().unwrap().to_owned(),
            staged["identities"]["second"].as_str().unwrap().to_owned(),
        ];
        assert_eq!(staged["diagnostics"].as_array().unwrap().len(), 1, "{staged}");
        assert_eq!(
            first.body_index,
            llmlang_spg::semantic_identity::FunctionIndex::default(),
            "the first server's staged rows must stay uncommitted",
        );

        // A second server holds no knowledge of the first server's staged
        // candidates: its own fresh staging emits no advisory.
        let second_directory = private_state_directory();
        let mut second = Server::open(second_directory.path()).unwrap();
        let workspace = second.call("create_package", json!({
            "name": "unified_isolation_b",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        let own = second.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "isolation-b-original",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "original", "signature": "() -> I32",
                 "canonical_body": "{ return 11i32; }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "original_entry",
                 "name": "unified_isolation_b.original",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "original_entry"},
                 "implementation": {"local": "original"}, "expected_implementation": null},
            ],
        })).unwrap();
        let own_impl = own["identities"]["original"].as_str().unwrap().to_owned();
        assert_eq!(own["diagnostics"].as_array().unwrap().len(), 0, "{own}");
        let disclosure = serde_json::to_string(&own).unwrap();
        assert!(!disclosure.contains(&first_impls[0]), "{disclosure}");
        assert!(!disclosure.contains(&first_impls[1]), "{disclosure}");
        assert_eq!(
            second.body_index,
            llmlang_spg::semantic_identity::FunctionIndex::default(),
        );

        // The second server's own committed row drives its own advisory; the
        // response still names no first-server identity.
        let scope = json!({"workspace_id": id, "expected_revision": own["revision"]});
        let verified = second.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        second.call("commit_workspace", scope).unwrap();
        let twin_workspace = second.call("create_package", json!({
            "name": "unified_isolation_b_twin",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let twin_id = twin_workspace["workspace_id"].as_str().unwrap();
        let twin = second.call("apply_change_set", json!({
            "workspace_id": twin_id, "expected_revision": 0,
            "idempotency_key": "isolation-b-twin",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "strict", "rules": [
                    {"kind": "ensures", "predicate": "result == 11"},
                ]},
                {"op": "put_function", "id": "twin", "signature": "() -> I32",
                 "canonical_body": "{ return 11i32; }",
                 "provided_contract": {"local": "strict"}},
                {"op": "put_interface", "id": "twin_entry",
                 "name": "unified_isolation_b_twin.twin",
                 "public_contract": {"local": "strict"}},
                {"op": "bind", "interface": {"local": "twin_entry"},
                 "implementation": {"local": "twin"}, "expected_implementation": null},
            ],
        })).unwrap();
        let diagnostics = twin["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{twin}");
        assert_eq!(diagnostics[0]["code"], "DuplicateFunctionBody");
        assert_eq!(diagnostics[0]["candidates"][0]["impl_hash"], json!(own_impl));
        assert_eq!(diagnostics[0]["candidates"][0]["compatibility"], "incompatible");
        let disclosure = serde_json::to_string(&twin).unwrap();
        assert!(!disclosure.contains(&first_impls[0]), "{disclosure}");
        assert!(!disclosure.contains(&first_impls[1]), "{disclosure}");
    }

    /// Plan item 106 (ADR-073–075): the end-to-end cycle over the production
    /// MCP surface. A provider package is authored, verified and committed;
    /// the consumer workspace declares its native-package import slot and
    /// authors two contracts and three functions — the entry caller reaches
    /// the scalar callee through the exact call pin, and a target-scoped
    /// twin of the callee repeats its BodyHash under the contracted sum
    /// surface — the unpinned slot verifies through the single authorized
    /// candidate but the publication refuses closed (U-IMP-3) before the
    /// pin, the duplicate apply returns the non-blocking
    /// DuplicateFunctionBody warning naming the workspace candidate under a
    /// separate ImplHash, the pinned candidate verifies VERIFIED with the
    /// publication projection of the declared slot beside the report, the
    /// commit response carries both content-addressed identifiers (the
    /// Snapshot ID and the VersionHash), and the re-imported publications
    /// build and run in a fresh server.
    #[test]
    #[ignore = "requires Z3"]
    fn unified_mcp_cycle_covers_the_full_vertical_path() {
        // Publication phase: the provider itself goes through the production
        // create/apply/verify/commit calls, so the consumer has a real
        // publication to declare and pin.
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let provider_workspace = server.call("create_package", json!({
            "name": "unified_provider",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let provider_workspace_id = provider_workspace["workspace_id"].as_str().unwrap();
        let provider_staged = server.call("apply_change_set", json!({
            "workspace_id": provider_workspace_id, "expected_revision": 0,
            "idempotency_key": "mcp-cycle-provider",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "value", "signature": "() -> I32",
                 "canonical_body": "{ return 7i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "entry", "name": "unified_provider.value",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "value"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "value"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let provider_scope = json!({"workspace_id": provider_workspace_id,
            "expected_revision": provider_staged["revision"]});
        let provider_verified = server.call("verify_workspace", provider_scope.clone()).unwrap();
        assert_eq!(provider_verified["report"]["ok"], json!(true), "{provider_verified}");
        let provider_committed = server.call("commit_workspace", provider_scope).unwrap();
        let provider_snapshot = provider_committed["snapshot_id"].as_str().unwrap().to_owned();
        let provider_hash = provider_committed["version_hash"].as_str().unwrap().to_owned();

        // Workspace creation, import declaration and function creation: the
        // slot starts unpinned, and the callee authors first so the caller
        // can pin it exactly in the next apply.
        let workspace = server.call("create_package", json!({
            "name": "unified_mcp_cycle",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "mcp-cycle-import-and-callee",
            "operations": [
                {"op": "put_import", "library": "unified_provider", "type": "native_package"},
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_contract", "id": "sum", "rules": [
                    {"kind": "requires", "predicate": "a >= 0"},
                    {"kind": "requires", "predicate": "b >= 0"},
                    {"kind": "ensures", "predicate": "result == a + b"},
                    {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
                ]},
                {"op": "put_function", "id": "add", "signature": "(a: I32, b: I32) -> I32",
                 "canonical_body": "{ let sum = a + b; return sum; }",
                 "provided_contract": {"local": "plain"}},
            ],
        })).unwrap();
        let add = staged["identities"]["add"].as_str().unwrap().to_owned();
        let sum = staged["identities"]["sum"].as_str().unwrap().to_owned();
        let plain = staged["identities"]["plain"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "mcp-cycle-caller",
            "operations": [
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": format!(
                     r#"{{ return call("{add}", "{plain}", 2i32, 1i32); }}"#),
                 "provided_contract": plain},
                {"op": "put_interface", "id": "entry", "name": "unified_mcp_cycle.main",
                 "public_contract": plain},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();

        // Fail-closed intermediate check (U-IMP-3): the unpinned slot
        // verifies through the single authorized candidate but the
        // publication refuses it until the selected version is pinned, and
        // nothing is published.
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(verified["changed_package_pins"], json!({
            "available": true,
            "added": ["unified_provider"],
            "removed": [],
            "changed": [],
        }), "{verified}");
        let error = server.call("commit_workspace", scope).unwrap_err();
        assert!(
            error.message.contains("published native package import has no selected version"),
            "{error}",
        );
        assert!(
            !server.state.snapshots.values().any(|program| program.name == "unified_mcp_cycle"
                && Server::unified_version_hash(program).is_ok()),
            "the unpinned publication published nothing",
        );

        // The exact selected version is pinned through the same put_import
        // operation.
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "mcp-cycle-pin",
            "operations": [
                {"op": "put_import", "library": "unified_provider",
                 "type": "native_package", "version": provider_hash},
            ],
        })).unwrap();

        // Duplicate discovery: the target-scoped twin repeats the callee's
        // BodyHash under a different provided contract and a separate
        // ImplHash; the apply response carries the non-blocking warning
        // naming the earlier workspace candidate.
        let duplicate = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "mcp-cycle-duplicate",
            "operations": [
                {"op": "put_function", "id": "twin", "signature": "(a: I32, b: I32) -> I32",
                 "canonical_body": "{ let sum = a + b; return sum; }",
                 "provided_contract": sum,
                 "arch": "x86_64", "os": "linux"},
            ],
        })).unwrap();
        let twin = duplicate["identities"]["twin"].as_str().unwrap().to_owned();
        assert_ne!(twin, add, "the duplicate must keep its own ImplHash");
        let diagnostics = duplicate["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{duplicate}");
        assert_eq!(diagnostics[0]["code"], "DuplicateFunctionBody");
        assert_eq!(diagnostics[0]["severity"], "warning");
        let candidates = diagnostics[0]["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1, "{diagnostics:?}");
        assert_eq!(candidates[0]["impl_hash"], json!(add));
        assert_eq!(candidates[0]["exact_identity"], json!(false));
        // The candidate contracts disagree (plain provided, sum required):
        // the advisory reports the same-body pair as incompatible.
        assert_eq!(candidates[0]["compatibility"], "incompatible");

        // The pinned candidate verifies VERIFIED with the publication
        // projection of the declared slot beside the report.
        let scope = json!({"workspace_id": id, "expected_revision": duplicate["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(verified["report"]["report"]["status"], json!("VERIFIED"), "{verified}");
        assert_eq!(
            verified["publication_projection"]["projection"]["imports"],
            json!([{"library": "unified_provider", "type": "native_package"}]),
            "{verified}",
        );

        // Publication: the commit response carries both content-addressed
        // identifiers, the Snapshot ID and the VersionHash.
        let committed = server.call("commit_workspace", scope).unwrap();
        let consumer_snapshot = committed["snapshot_id"].as_str().unwrap().to_owned();
        assert!(committed["version_hash"].as_str().is_some(), "{committed}");
        assert_ne!(consumer_snapshot, provider_snapshot);

        // Re-import and build in a fresh server: both publications land
        // through import_package and the consumer build resolves the
        // re-imported provider through the pinned slot.
        let fresh_directory = private_state_directory();
        let mut fresh = Server::open(fresh_directory.path()).unwrap();
        let provider_import = fresh.call("import_package",
            json!({"path": provider_committed["package_path"]})).unwrap();
        assert_eq!(provider_import["snapshot_id"], json!(provider_snapshot));
        let consumer_import = fresh.call("import_package",
            json!({"path": committed["package_path"]})).unwrap();
        assert_eq!(consumer_import["snapshot_id"], json!(consumer_snapshot));
        let built = fresh.call("build_package", json!({
            "snapshot_id": consumer_snapshot, "target": "linux-x86_64",
        })).unwrap();
        assert_eq!(built["resolved_dependencies"], json!([
            {"importer": consumer_snapshot, "library": "unified_provider",
             "snapshot_id": provider_snapshot},
        ]), "{built}");
        let artifact = built["artifact"].as_str().unwrap().to_owned();
        let outcome = std::process::Command::new(&artifact).output().unwrap();
        assert_eq!(outcome.status.code(), Some(3), "{}", outcome.status);
        assert!(outcome.stdout.is_empty());
    }
}
