//! Local, single-principal LLMLang package authoring service.

mod boogie_lower;
mod boogie_process;
mod boogie_report;
mod boogie_verify;
mod boolean_certificates;
mod sequence_certificates;
mod boolean_requirement;
mod event_inventory;
mod obligation_review;
mod bounded_byte_append;
mod byte_search;
mod typed_native;
mod byte_update;
mod cache_stats;
mod ci_trace;
mod c_abi;
mod c_string_proof;
mod contract_frontend;
pub use contract_frontend::outcome_effect::{self, pure_match};
mod bitcast;
mod builtin;
mod callable_source;
mod changes;
mod completion;
mod completion_protocol;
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
mod guarded_byte_read;
mod token_guard;
mod shared_byte_order;
mod bootstrap_byte_emitter;
mod bootstrap_row_projector;
mod bootstrap_guard_projector;
mod bootstrap_command_lowering;
mod launch_arguments;
mod startup_frame;
mod bootstrap_read_tail;
mod bootstrap_write_tail;
mod bootstrap_stdio_forward;
mod file_buffer;
mod stream_dispatch;
mod file_open_native;
mod file_seek_native;
mod foreign_tail;
mod linear_certificate;
mod frame_helpers;
mod parser_proof;
mod emission_proof;
mod frame_layout;
mod validator_member;
mod layout_size;
mod frame_validator;
mod inspection;
mod live_decode;
mod live_publication;
#[cfg(test)]
mod transaction_tests;
mod parameter_discovery;
mod provider_selection;
mod native;
mod native_record;
mod native_static;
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
mod owner_scope;
mod native_methods;
mod obligations;
pub use obligations::scalar_calls;
mod owned_byte_vec;
mod owned_byte_update;
mod fallible_copy;
mod owned_text;
mod owned_c_string;
mod utf8_transfer;
mod errno_adapter;
mod scoped_emission;
mod scalar_emission;
mod hosted;
mod byte_output;
mod numeric_entry;
mod byte_reservation;
mod owned_cursor;
mod primitive_contracts;
mod proof_certificates;
mod proof_derivations;
mod proof_metrics;
mod proof_platform;
mod provider_admission;
mod dependency_upgrade;
mod proof_receipts;
mod process_contract;
mod publication;
mod publication_storage;
use publication_storage::*;
mod run_timing;
mod function_case;
mod scalar_backend;
mod scalar_frontend;
mod scalar_replay;
mod scalar_source;
mod sequence_proof;
mod unified_source;
mod unified_computation;
mod word_verification;
mod unified_float;
mod unified_simd;
mod application_frames;
mod bounded_transfer;
mod dependent_buffer_source;
mod dependent_syscall;
mod unit_simd_store;
mod unified_native;
mod unified_resolution;
mod bounded_index;
mod errno_framing_proof;
mod suffix_proof;
mod pointer_origin;
mod syscall_contracts;
mod read_prefix;
mod write_all;
mod stdio_entry;
mod write_loop;
mod record_result;
mod record_case;
mod record_values;
mod memory_read;
mod read_exact_return_layout;
mod structural_result;
mod record_call;
mod sum_call;
mod shared_forward;
mod shared_call;
mod iterator_chain;
mod vector_call;
mod vector_requirements;
#[path = "../receipt_fields.rs"]
mod receipt_fields;
mod zip_consumer;
mod owned_event;
mod observation_call;
mod record_mutation;
mod parent_record;
mod decimal_write;
mod decimal_text;
#[cfg(test)]
mod record_source;
mod verification_report;
mod state_solver;
mod state_storage;
mod state_verification;
mod verification_policy;
pub use verification_policy::Policy as VerificationPolicy;
mod verification_runs;
mod z3_solver;

use builtin::{atomic, errno, host_thread};
use llmlang_spg::primitive::{authorized_owner, authority};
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

const VERSIONS: &[&str] = &[llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION];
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

#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Program {
    name: String,
    selection: Selection,
    manifest: Manifest,
    #[serde(serialize_with = "serialize_program_tables", deserialize_with = "program_tables")]
    tables: Tables,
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

fn reviewed_digest(variable: &str) -> String {
    std::env::var(variable).ok().filter(|digest| {
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }).unwrap_or_default()
}

fn check_package_name(name: &str) -> Result<()> {
    if !llmlang_spg::unified_imports::is_ascii_package_name(name) {
        return Err(invalid("package name must contain only printable ASCII characters"));
    }
    if name == "." || name == ".." || name.starts_with(".verilang-") || name.contains(['/', '\\']) {
        return Err(invalid("package name must be a single directory name"));
    }
    Ok(())
}

fn require_profile(unified: bool, edition: &str) -> Result<()> {
    if !unified {
        return Err(ServerError::new("UnsupportedProfile", "only unified packages are supported"));
    }
    if edition != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return Err(ServerError::new("UnsupportedProfile",
            "the unified profile has no adoption decision for this language edition"));
    }
    Ok(())
}

impl Program {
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

#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Workspace {
    #[serde(default, skip_serializing_if = "verification_policy::Settings::is_empty")]
    policies: verification_policy::Settings,
    base_snapshot: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    superseded: bool,
    revision: u64,
    committed: Option<String>,
    program: Program,
    requests: BTreeMap<String, Receipt>,
    reports: BTreeMap<u64, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_certificates: Option<verification_runs::PreviousCertificates>,
}

#[derive(Default)]
struct FileResourceChecks {
    descriptor_transfers: BTreeMap<String, Value>,
    closes: BTreeMap<String, Value>,
    opens: BTreeMap<String, Value>,
    seeks: BTreeMap<String, Value>,
    stdio_forwards: BTreeMap<String, Value>,
}

impl Workspace {
    fn new(id: &str, program: Program, policies: verification_policy::Settings) -> Self {
        Self {
            policies,
            base_snapshot: id.into(),
            superseded: false,
            revision: 0,
            committed: None,
            program,
            requests: BTreeMap::new(),
            reports: BTreeMap::new(),
            previous_certificates: None,
        }
    }

    // Dependency verification can finish even when a process case is still
    // pending or a local proof fails. Its selection is revision-specific.
    fn checked_selection(report: &Value) -> bool {
        report["report"]["ok"] == true || report["dependency_upgrade"]["ok"] == true
    }

    fn verified_selection(&self) -> Option<&Value> {
        self.reports.get(&self.revision).filter(|previous| Self::checked_selection(previous))
    }

    fn record_report(&mut self, report: &Value) {
        // Dependency rejection returns its diagnostics before any ordinary
        // verification runs. Preserve a previously checked selection.
        if report["dependency_upgrade"]["ok"] != false || self.verified_selection().is_none() {
            self.reports.insert(self.revision, report.clone());
        }
    }

    fn check_fresh_selection(&self, current: &Value) -> Result<()> {
        self.check_verified_selection(current)?;
        if current["report"]["ok"] != true && self.reports.get(&self.revision).is_some_and(|previous|
            previous["report"]["ok"] == true && !foreign_tail::selections(previous).is_empty())
        {
            return Err(ServerError::new("VerificationFailed",
                "fresh verification cannot replace a verified foreign selection"));
        }
        Ok(())
    }

    // The live writer and recovery of a switched publication must agree
    // on the exact selection checked for this revision. Recovery compares
    // durable reports, without probing a later artifact environment.
    fn check_verified_selection(&self, current: &Value) -> Result<()> {
        if let Some(previous) = self.reports.get(&self.revision) {
            let checked = Self::checked_selection(previous);
            if checked && previous.get("scheduling_projection") != current.get("scheduling_projection") {
                return Err(ServerError::new("VerificationFailed",
                    "scheduling inputs changed after verification; verify the workspace again"));
            }
            if self.program.unified {
                if previous.get("native_candidate").is_some() && previous["native_candidate"] != current["native_candidate"] {
                    return Err(ServerError::new("VerificationFailed",
                        "native candidate inputs changed after verification; verify the workspace again"));
                }
                // A checked dependency gate also pins native provider bytes,
                // even when the local process cases are still pending.
                if checked && Self::checked_selection(current)
                    && foreign_tail::selections(previous) != foreign_tail::selections(current)
                {
                    return Err(ServerError::new("VerificationFailed",
                        "native provider selection changed after verification; verify the workspace again"));
                }
                if checked && previous["dependency_upgrade"]["providers"]
                    != current["dependency_upgrade"]["providers"]
                {
                    return Err(dependency_upgrade::changed_selection(&self.program, previous, current));
                }
                if checked && previous["dependency_upgrade"]["affected_callers"]
                    != current["dependency_upgrade"]["affected_callers"]
                {
                    return Err(dependency_upgrade::changed_callers(previous, current));
                }
                // A rejected dependency replay has no complete target graph.
                // Preserve its diagnostics and any more specific pin conflict.
                if checked && Self::checked_selection(current)
                    && previous["dependency_upgrade"].get("lifecycle_contexts")
                        != current["dependency_upgrade"].get("lifecycle_contexts")
                {
                    return Err(ServerError::new("VerificationFailed",
                        "lifecycle selection changed after verification. Verify the workspace again"));
                }
                if checked && Self::checked_selection(current)
                    && previous["dependency_upgrade"].get("feature_contexts")
                        != current["dependency_upgrade"].get("feature_contexts")
                {
                    return Err(ServerError::new("VerificationFailed",
                        "feature inputs changed after verification. Verify the workspace again"));
                }
            }
        }
        Ok(())
    }
}

struct RevisionVerification {
    response: Value,
    portable: Option<provider_admission::PortableAttempt>,
}

impl RevisionVerification {
    fn record(self, server: &Server, workspace: &mut Workspace) -> Result<Value> {
        let Self { mut response, portable } = self;
        // Both verify and commit can persist a rejected report. Never let a
        // failed retry erase this revision's last successful foreign selection,
        // even when the caller did not request a native build candidate.
        if response["report"]["ok"] != true
            && workspace.reports.get(&workspace.revision).is_some_and(|previous|
                previous["report"]["ok"] == true && !foreign_tail::selections(previous).is_empty())
        {
            return Err(ServerError::new("VerificationFailed",
                "native provider dependency verification failed").with_verification(response));
        }
        let program = &mut workspace.program;
        if response["dependency_upgrade"]["ok"] == false {
            // No ordinary proof plan ran. Keep the candidate and its
            // verification history intact for the next correction.
            return Ok(response);
        }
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
            // Run history cannot change the provider requirements that
            // were just checked against this revision.
        }
        Ok(response)
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Receipt {
    digest: String,
    principal_uid: u32,
    operations: Value,
    result: Value,
}

#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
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
    #[serde(alias = "snapshot_id")]
    catalog_key: String,
}

struct VerificationPlan {
    request: Value,
    generic_projection: generic_arithmetic::Projection,
    no_behavioral_obligations: Vec<String>,
    managed_observations: Vec<Value>,
    unsupported: Vec<Value>,
    primitive_boundaries: Vec<Value>,
    syscall_boundaries: Vec<Value>,
    syscall_checks: Vec<Value>,
    ordinary_transfers: BTreeMap<String, Value>,
    sequence_checks: Vec<Value>,
    index_subjects: BTreeSet<String>,
    owner_roots: BTreeMap<String, String>,
    pointer_origin_checks: Vec<Value>,
    no_solver_jobs: bool,
    platform_premises: Vec<proof_platform::Premise>,
    layout_sizes: BTreeMap<String, layout_size::CheckedSize>,
}

/// One immutable candidate and its linked view. Carry the projected
/// references only until the obligation generator consumes this input.
struct CallInput<'a> {
    program: &'a Program,
    package: &'a Package,
    local: Package,
    references: obligations::CallReferences,
}

impl<'a> CallInput<'a> {
    /// Project only the owner's bodies. The linked view can contain identical
    /// implementations with different owners and import requirements.
    fn project(program: &'a Program, package: &'a Package) -> Result<Self> {
        let local = program.package();
        let references = if program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION {
            // This edition uses exact_call_rows and its own lowering.
            Default::default()
        } else {
            obligations::from_ir(&local)?
        };
        Ok(Self { program, package, local, references })
    }
}

pub struct Server {
    default_verification_policy: Option<VerificationPolicy>,
    // Scoped to one synchronous dispatch, including nested provider checks.
    active_policies: verification_policy::Settings,
    root: PathBuf,
    packages_dir: PathBuf,
    unavailable_packages: BTreeMap<String, (&'static str, String)>,
    _packages_lock: std::sync::Arc<StateDirectoryLock>,
    // Speculative verification must not mutate the live proof caches.
    cache_root: PathBuf,
    state_solver: std::sync::Mutex<Option<z3_solver::Solver>>,
    live_decodes: live_decode::Cache,
    verification_plans: proof_derivations::Derivations<VerificationPlan>,
    sequence_conditions: proof_derivations::Derivations<String>,
    call_projections: proof_derivations::Derivations<Rows>,
    scalar_projections: proof_derivations::Derivations<scalar_backend::Projection>,
    boogie_queries: proof_derivations::Derivations<boogie_lower::Chunk>,
    imported_cleanup_proofs: proof_derivations::Derivations<native::provider_cleanup::ProviderProof>,
    public_float_queries: proof_derivations::Derivations<Value>,
    record_queries: record_result::Cache,
    state_compositions: proof_derivations::Derivations<Value>,
    principal_uid: u32,
    state: State,
    /// Serialize catalog checks, the directory exchange and the state
    /// write under the same lock for both commit and import.
    publication: std::sync::Arc<std::sync::Mutex<()>>,
    /// Derived, rebuildable BodyHash → Set<ImplHash> duplicate index over the
    /// committed snapshot catalog (ADR-074). The index is never persisted:
    /// it is rebuilt when a state opens and kept current by commit and
    /// import for unified-profile programs.
    body_index: FunctionIndex,
    /// Decoded discovery inputs only. Every lookup rereads the live files.
    discovery_scans: std::sync::Mutex<parameter_discovery::Scans>,
    /// Exact slot selections for committed roots. These derived receipts
    /// are invalidated with the catalog on replacement.
    resolution_receipts:
        std::sync::Mutex<BTreeMap<String, BTreeMap<(String, String), String>>>,
    workspace_prefix: Option<String>,
    storage: Storage,
    _lock: std::sync::Arc<StateDirectoryLock>,
}

struct StateDirectoryLock(File);

impl Drop for StateDirectoryLock {
    fn drop(&mut self) {
        // A concurrent subprocess can retain the file description until exec.
        let _ = FileExt::unlock(&self.0);
    }
}

impl Server {
    /// Set the fallback for incoming import, verify and commit requests.
    pub fn with_default_verification_policy(mut self, policy: VerificationPolicy) -> Self {
        self.default_verification_policy = Some(policy);
        self
    }

    /// Open an in-memory server in an owner-private working directory.
    pub fn open(state_dir: &Path) -> Result<Self> {
        Self::open_with_store(state_dir, StateStore::default())
    }

    /// Open a state store, taking an exclusive lock on its working directory
    /// and recovering any interrupted commit before returning.
    pub fn open_with_store(state_dir: &Path, store: StateStore) -> Result<Self> {
        Self::open_with_packages_dir(state_dir, store, &state_dir.join("packages"))
    }

    /// Open a server on the current unified package directory.
    pub fn open_with_packages_dir(
        state_dir: &Path, store: StateStore, packages_dir: &Path,
    ) -> Result<Self> {
        let server = Self::open_unindexed(state_dir, store, packages_dir)?;
        check_current_state(&server.state)?;
        let mut server = server.index_catalog()?;
        server.recover()?;
        server.discover_packages(None)?;
        server.revalidate_catalog(&server.state)?;
        Ok(server)
    }

    #[cfg(test)]
    fn open_state(state_dir: &Path, store: StateStore) -> Result<Self> {
        Self::open_unindexed(state_dir, store, &state_dir.join("packages"))?.index_catalog()
    }

    // The caller must complete ordinary index construction before exposing
    // a server or recovering a journal. No scoped rows enter this index.
    fn open_unindexed(
        state_dir: &Path, store: StateStore, packages_dir: &Path,
    ) -> Result<Self> {
        store.check_available()?;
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
        // Never recover a publication over a partially replaced catalog.
        for marker in ["migration-journal.json", "migration-journal.pb", "migration-staging"] {
            if root.join(marker).try_exists()? {
                return Err(conflict("state directory contains an unfinished offline conversion"));
            }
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
        let state = storage.state()?;
        check_state_layout(&state)?;
        fs::create_dir_all(packages_dir)?;
        let packages_dir = packages_dir.canonicalize()?;
        let packages_lock = OpenOptions::new()
            .create(true).truncate(false).write(true)
            .open(packages_dir.join(".verilang-lock"))?;
        packages_lock.try_lock_exclusive()
            .map_err(|_| conflict("packages directory is already in use"))?;
        let packages_lock = std::sync::Arc::new(StateDirectoryLock(packages_lock));
        fs::create_dir_all(root.join("artifacts"))?;
        Self::unindexed_catalog(
            root.clone(), root, packages_dir, packages_lock, metadata.uid(), state, storage, workspace_prefix, std::sync::Arc::new(lock),
        )
    }

    fn unindexed_catalog(
        root: PathBuf, cache_root: PathBuf, packages_dir: PathBuf,
        packages_lock: std::sync::Arc<StateDirectoryLock>, principal_uid: u32, state: State, storage: Storage,
        workspace_prefix: Option<String>, lock: std::sync::Arc<StateDirectoryLock>,
    ) -> Result<Self> {
        let server = Self {
            default_verification_policy: None,
            active_policies: Default::default(),
            state,
            publication: std::sync::Arc::new(std::sync::Mutex::new(())),
            body_index: FunctionIndex::default(),
            discovery_scans: Default::default(),
            resolution_receipts: std::sync::Mutex::new(BTreeMap::new()),
            workspace_prefix,
            storage,
            state_solver: std::sync::Mutex::new(None),
            live_decodes: Default::default(),
            verification_plans: Default::default(),
            sequence_conditions: proof_derivations::Derivations::local(&cache_root),
            call_projections: proof_derivations::Derivations::local(&cache_root),
            scalar_projections: proof_derivations::Derivations::local(&cache_root),
            boogie_queries: proof_derivations::Derivations::local(&cache_root),
            imported_cleanup_proofs: Default::default(),
            public_float_queries: Default::default(),
            record_queries: proof_derivations::Derivations::local(&cache_root),
            state_compositions: proof_derivations::Derivations::local(&cache_root),
            cache_root,
            root,
            packages_dir,
            unavailable_packages: BTreeMap::new(),
            _packages_lock: packages_lock,
            principal_uid,
            _lock: lock,
        };
        Ok(server)
    }

    fn index_catalog(mut self) -> Result<Self> {
        self.body_index = Self::rebuild_body_index(&self.state.snapshots)?;
        Ok(self)
    }

    /// Nested proofs resolve imports through the server, including calls
    /// several levels below the importer. Isolate tentative selections and
    /// receipts from the live catalog. Never copy workspace edits.
    fn replacement_catalog(&self, candidate: &Program) -> Result<Self> {
        let mut state = State::default();
        state.snapshots = self.state.snapshots.clone();
        state.activate(&catalog_key(candidate)?, candidate.clone());
        let mut staged = Self::unindexed_catalog(
            self.root.clone(), self.cache_root.clone(), self.packages_dir.clone(),
            self._packages_lock.clone(), self.principal_uid, state, Storage::Memory(None),
            None, self._lock.clone(),
        )?.index_catalog()?;
        staged.active_policies = self.active_policies.clone();
        Ok(staged)
    }

    pub fn call(&mut self, tool: &str, args: Value) -> Result<Value> {
        let call = || run_timing::record_checks(|| self.call_inner(tool, args));
        if tool == "verify_workspace" {
            // Include preflight errors and early returns from fresh verification.
            run_timing::verification("verify_workspace/request", call, |value| value)
        } else {
            call()
        }
    }

    fn call_inner(&mut self, tool: &str, mut args: Value) -> Result<Value> {
        if self.storage.has_pending()? {
            self.recover()?;
        }
        if matches!(tool, "open_workspace" | "inspect_spg" | "build_package" | "find_functions_by_parameter_types"
            | "import_package" | "apply_change_set" | "verify_workspace" | "commit_workspace") {
            let requested = args["package_name"].as_str().or_else(|| args["scope"]["package_name"].as_str());
            if let Some(name) = requested {
                check_package_name(name)?;
            }
            self.discover_packages(requested)?;
        }
        let settings = match tool {
            "create_package" | "open_workspace" => verification_policy::Settings::take(&mut args, true)?,
            "import_package" => verification_policy::Settings::take(&mut args, false)?
                .with_default(self.default_verification_policy),
            "verify_workspace" | "commit_workspace" => args["workspace_id"].as_str()
                .and_then(|id| self.state.workspaces.get(id))
                .map(|w| w.policies.clone()).unwrap_or_default()
                .with_default(self.default_verification_policy),
            _ => Default::default(),
        };
        let previous = std::mem::replace(&mut self.active_policies, settings);
        let result = self.dispatch(tool, args);
        self.active_policies = previous;
        result
    }

    fn dispatch(&mut self, tool: &str, args: Value) -> Result<Value> {
        match tool {
            "create_package" => {
                let args: Create = serde_json::from_value(args)?;
                let language_version = args.language_version
                    .unwrap_or_else(|| llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into());
                require_profile(args.unified.unwrap_or(true), &language_version)?;
                check_package_name(&args.name)?;
                let package = Package::empty(Manifest {
                    language_version,
                    language_component_registry_digest:
                        llmlang_spg::language_component_registry_digest(),
                    dependencies: BTreeMap::new(),
                }).as_unified_profile().map_err(validation)?;
                let program = Program {
                    name: args.name,
                    selection: Selection::default(),
                    manifest: package.manifest,
                    tables: package.tables,
                    unified: true,
                };
                self.start_workspace(self.state.clone(), "", program)
            }
            "open_workspace" => {
                let args: SnapshotInput = serde_json::from_value(args)?;
                let key = self.selection_key(args.package_name.as_deref(), args.snapshot_id.as_deref())?;
                self.open_workspace(self.state.clone(), &key)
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
            "apply_change_set" => {
                if args["operations"].as_array().is_some_and(|ops| ops.iter().any(|op| {
                    matches!(op["op"].as_str(), Some("pin_dependency" | "unpin_dependency"))
                })) {
                    return Err(invalid("use unified import operations for dependencies"));
                }
                self.apply(serde_json::from_value(args)?)
            }
            "verify_workspace" => {
                let mut args = args;
                let review = args.as_object_mut().and_then(|a| a.remove("review_obligations"));
                let requirement = boolean_requirement::Requirement::take(&mut args)?;
                let fresh = verification_runs::Fresh::take(&mut args)?;
                let args: RevisionInput = serde_json::from_value(args)?;
                let verification = run_timing::verification(
                    "verify_workspace/verify revision",
                    || self.verify_revision(&args, "verify_workspace", fresh.as_ref()),
                    |verified| &verified.response,
                )?;
                if let Some(required) = requirement {
                    required.check(&verification.response)?;
                }
                let mut next = self.state.clone();
                let workspace = next.workspaces.get_mut(&args.workspace_id).unwrap();
                let mut result = if let Some(request) = &fresh {
                    if verification.portable.is_some() {
                        return Err(invalid("portable verification has no selectable fresh body proof"));
                    }
                    if !request.skip_update {
                        workspace.check_fresh_selection(&verification.response)?;
                    }
                    run_timing::measure("mcp-stage", "verify_workspace/finish fresh verification", || {
                        request.finish(self, &mut workspace.program, verification.response)
                    })?
                } else {
                    run_timing::measure("mcp-stage", "verify_workspace/record verification history", || {
                        verification.record(self, workspace)
                    })?
                };
                if let Some(profile) = review {
                    self.review_obligations(&args, &workspace.program, &mut result,
                        obligation_review::profile(&profile)?, None)?;
                }
                let publish = fresh.as_ref().is_some_and(|r| !r.skip_update)
                    && workspace.program.unified && workspace.revision == 0 && !workspace.base_snapshot.is_empty();
                if let Some(request) = fresh {
                    if request.skip_update {
                        result["evidence_update"] = json!("skipped");
                        return Ok(result);
                    }
                    if publish {
                        return run_timing::measure("mcp-stage", "verify_workspace/persist fresh", || {
                            self.persist_fresh(&args, workspace, result)
                        });
                    }
                    // An edited candidate (or a historical immutable snapshot)
                    // cannot authorize a write to the published selection.
                    result["evidence_update"] = json!("workspace");
                }
                workspace.record_report(&result);
                run_timing::measure("mcp-stage", "verify_workspace/persist state", || self.store(next))?;
                Ok(result)
            }
            "commit_workspace" => self.commit_with_selection(args),
            "import_package" => {
                let args: Import = serde_json::from_value(args)?;
                let (program, id) = Self::load_snapshot(Path::new(&args.path))?;
                self.import_snapshot_expected(program, id, args.expected_current.as_ref())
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

    fn open_workspace(&mut self, next: State, id: &str) -> Result<Value> {
        let program = next
            .snapshots
            .get(id)
            .ok_or_else(|| missing("unknown snapshot"))?
            .clone();
        self.start_workspace(next, id, program)
    }

    fn start_workspace(&mut self, mut next: State, id: &str, program: Program) -> Result<Value> {
        require_profile(program.unified, &program.manifest.language_version)?;
        if !id.is_empty() {
            self.check_live_snapshot(&program)?;
        }
        next.sequence = next
            .sequence
            .checked_add(1)
            .ok_or_else(|| conflict("workspace ID exhausted"))?;
        let prefix = self.workspace_prefix.as_deref().unwrap_or("workspace");
        let workspace_id = format!("{prefix}-{}", next.sequence);
        let workspace = Workspace::new(id, program, self.active_policies.clone());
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
            native_candidate: None,
            event_inventory: None,
        };
        let id = &revision.workspace_id;
        let current = &self.workspace(id)?.program;
        require_profile(current.unified, &current.manifest.language_version)?;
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
        let changes = run_timing::measure("mcp-stage", "apply_change_set/apply operations", || {
            changes::apply_with_provider_check(
                &workspace.program.name,
                &mut package,
                &mut workspace.program.selection,
                args.operations.clone(),
                |manifest| {
                    Ok(self.dependencies_for_manifest(manifest)?.into_values()
                        .map(|program| &program.tables).collect())
                },
                |imports| self.selected_literal_constants(current, imports),
                |import, reference| {
                    let mut pins = unified_resolution::RequiredPins::default();
                    pins.path.push(current.name.clone());
                    let (_, provider) = pins.select(self, current, import)?
                        .ok_or_else(|| pins.missing.expect("unresolved exact pin"))?;
                    dependent_syscall::resolve_builtin(provider, reference)
                },
                Some((self, current)),
            )
        }).map_err(|error| {
            let error = memory_read::file_frame::with_selection(self, current, error);
            let error = application_frames::with_layout(self, current, &args.operations, error);
            let error = bounded_transfer::with_providers(self, current, &args.operations, error);
            let error = dependent_buffer_source::with_provider_selection(self, current, error);
            let error = native_resource::stdio_shape::with_acquisition_selection(self, current, error);
            let error = native_resource::stdio_shape::with_close_selection(self, current, error);
            startup_frame::with_io_selection(self, current, error)
        })?;
        if package.tables["verification_runs"].is_empty() {
            if let Some(previous) = verification_runs::PreviousCertificates::capture(self, current)? {
                workspace.previous_certificates = Some(previous);
            }
        }
        workspace.program.manifest = package.manifest;
        workspace.program.tables = package.tables;
        if memory_read::entry::transient(&workspace.program) {
            return Err(memory_read::entry::gate(self, &workspace.program, &args.operations));
        }
        run_timing::measure("mcp-stage", "apply_change_set/validate edited program", || {
            self.validate_edit(&mut workspace.program)?;
            self.check_live_inputs(&workspace.program)
        }).map_err(|error| dependency_upgrade::with_verified_selection(self, &workspace, error))?;
        let diagnostics = run_timing::measure(
            "mcp-stage", "apply_change_set/staged duplicate discovery", || {
                Self::staged_duplicate_diagnostics(
                    &self.body_index, &self.state.snapshots, &workspace.program,
                    current, &changes.proposed_functions,
                )
            },
        )?;
        workspace.revision = workspace
            .revision
            .checked_add(1)
            .ok_or_else(|| conflict("revision exhausted"))?;
        let mut result = view(id, &workspace);
        result["identities"] = json!(changes.identities);
        let features = dependency_upgrade::effects::projection(&workspace.program,&changes.proposed_functions)?;
        if !features.is_empty() {
            result["function_features"] = json!(features);
        }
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

    fn authorize_call_membership<'a>(&self, program: &'a Program, combined: &'a Package) -> Result<CallInput<'a>> {
        let dependencies = self.dependency_packages(program)?;
        let authorized = graph_validation::AuthorizedGraph {
            local: program,
            dependencies: &dependencies,
            combine: &|owner| self.combined_package(owner),
        };
        let input = CallInput::project(program, combined)?;
        graph_validation::validate_call_membership(&authorized, &input)?;
        Ok(input)
    }

    fn validate_edit(&self, program: &mut Program) -> Result<()> {
        let combined = self.combined_package(program)?;
        // Membership precedes obligation derivation: an unauthorized pin is
        // rejected before the resolved-call obligations are generated.
        let input = self.authorize_call_membership(program, &combined)?;
        let rows = self.call_rows(input)?;
        obligations::replace(&mut program.tables, std::sync::Arc::unwrap_or_clone(rows));
        self.validate(program)?;
        dependency_upgrade::callbacks::check(self, program)?;
        self.check_linked_publication_outputs(program)?;
        Ok(())
    }

    fn dependency<'a>(&'a self, name: &str, version: &str) -> Result<(&'a String, &'a Program)> {
        self.state
            .snapshots
            .iter()
            .find(|(_, candidate)| {
                !candidate.unified && candidate.name == name
                    && candidate.selection.binding_version.as_deref() == Some(version)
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
            if !same_edition {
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
        self.combine_selected(program, &self.dependency_packages(program)?)
    }

    fn combine_selected(&self, program: &Program, dependencies: &BTreeMap<String, &Program>) -> Result<Package> {
        // Check the owner of each function while package rows are still separate.
        check_builtin_access(program)?;
        let mut package = program.package();
        for dependency in dependencies.values() {
            check_builtin_access(dependency)?;
            if dependency.manifest.language_version != package.manifest.language_version
                || dependency.manifest.language_component_registry_digest != package.manifest.language_component_registry_digest
            {
                return Err(ServerError::new("UnsupportedProfile", "dependency language version differs"));
            }
            if program.unified && dependency.unified {
                package.link_structure_bindings(
                    &dependency.name, Self::unified_version_hash(dependency)?, &dependency.tables["structure_bindings"],
                ).map_err(validation)?;
            }
            for (table, rows) in &dependency.tables {
                // Catalog selections and static storage are package-local.
                // A dependency cannot grant access to its static variables,
                // even by exact hash (ADR-062).
                if matches!(
                    table.as_str(),
                    "versions" | "bindings" | "exports" | "structure_bindings"
                        | "static_variables" | "verification_runs"
                ) {
                    continue;
                }
                for (key, row) in rows {
                    // Case history belongs to the owner's binding graph.
                    // The linked view has no dependency bindings. Derive
                    // obligations from the selected provider and rules.
                    if table == "verification_obligations" && row["kind"] == "function_case" {
                        continue;
                    }
                    if program.unified && table == "imports" {
                        // Only the structural key is shared. Each owner was
                        // admitted separately. Package pins and native version
                        // constraints resolve in the owning closure, including
                        // when two packages declare the same key.
                        package.tables.get_mut("imports").expect("unified imports")
                            .entry(key.clone()).or_insert_with(|| {
                                let mut slot = row.clone();
                                if let Some(fields) = slot.as_object_mut() {
                                    fields.remove("version");
                                }
                                slot
                            });
                        continue;
                    }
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
        Ok(package)
    }

    fn validate(&self, program: &Program) -> Result<Package> {
        self.validate_in(program, None)
    }

    fn validate_in(&self, program: &Program, views: Option<&publication::Views>) -> Result<Package> {
        if memory_read::entry::transient(program) {
            return Err(validation("scoped Result requires checked startup and runtime"));
        }
        if program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION
            && program.selection.entry_point.is_some()
        {
            return Err(ServerError::new("UnsupportedProfile", "exact layout functions require the adopting entry-point model"));
        }
        let package = self.combined_package(program)?;
        let input = run_timing::measure("admission", "call membership", || {
            self.authorize_call_membership(program, &package)
        })?;
        run_timing::measure("admission", "owner identities", || {
            changes::check_identities(&program.name, &input.local, &program.selection)
        })?;
        run_timing::measure("admission", "native validation", || {
            self.validate_native(program, &package, views)
        })?;
        self.validate_sources(input)?;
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
            if let Some(operation) = llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&function["canonical_body"]) {
                let name = operation.diagnostic_name();
                return Err(validation(format!("bootstrap {name} requires an ordinary library binding")));
            }
            let signature = program.package().function_signature(function).map_err(validation)?;
            if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
                || signature.typed["safety"] == "unsafe"
            {
                return Err(validation("entry point requires an ordinary synchronous signature without an explicit unsafe requirement"));
            }
        }
        Ok(())
    }

    fn check_graph(&self, program: &Program, package: &Package, views: Option<&publication::Views>) -> Result<()> {
        // Only the owner's rows can establish its published membership.
        // Validate that claim before resolving the linked build graph.
        if program.unified {
            let owner = publication::owner_graph(self, program, views)?;
            // Local admission also resolves every linked edge. Reuse it only
            // for exactly the same rows. The owner view can drop obligations
            // with external endpoints and their runs, but never adds rows.
            if package.is_unified_profile() && package.manifest == program.manifest
                && owner.objects().count() == package.tables.values().map(Rows::len).sum::<usize>()
                && package.tables == program.tables
            {
                return Ok(());
            }
        }
        let mut combined = package.clone();
        inspection::resolved_graph(&program.name, &mut combined)?;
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
            if !llmlang_spg::valid_function_target(arch, os) {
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
            let associated = native::declared_receiver(program, name).is_some();
            // Unified interfaces already contain their exact qualified name.
            // A namespace separator is part of that identity, including when
            // the name contains no dots. Only legacy exports can be bare.
            let name = if program.unified {
                if !llmlang_spg::unified_imports::slot_prefixes_interface(&program.name, name)
                    .map_err(validation)?
                {
                    return Err(validation("export must belong to the package namespace"));
                }
                name.to_owned()
            } else {
                match name.rsplit_once('.') {
                    Some((namespace, _))
                        if namespace == program.name
                            || associated
                            || namespace.strip_prefix(&program.name).is_some_and(|suffix| suffix.starts_with('.') && suffix[1..].split('.').all(|s| !s.is_empty())) =>
                    {
                        name.to_owned()
                    }
                    Some(_) => return Err(validation("export must belong to the package namespace")),
                    None => format!("{}.{name}", program.name),
                }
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
        self.selected_catalogs(program, &self.dependency_packages(program)?)
    }

    fn selected_catalogs(&self, program: &Program, dependencies: &BTreeMap<String, &Program>) -> Result<native::CallBindings> {
        self.selected_catalogs_for(program, dependencies, |_| true)
    }

    fn selected_catalogs_for(
        &self, program: &Program, dependencies: &BTreeMap<String, &Program>,
        reaches: impl Fn(&str) -> bool,
    ) -> Result<native::CallBindings> {
        let mut bindings = native::CallBindings::default();
        if std::iter::once(program).chain(dependencies.values().copied()).any(|p| !p.tables["structures"].is_empty()) {
            bindings.cleanup_owners = Self::implementation_owners(program, dependencies);
        }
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
            for (implementation,row) in &candidate.tables["functions"] {
                if unified_float::uses_named_calls(row) {
                    unified_float::check_catalog(row, &catalog, &candidate.tables["functions"])?;
                    if unified_float::has_imports(row) && reaches(implementation) {
                        // A proof or target may select only one caller from an
                        // owner with several independently pinned import slots.
                        unified_float::select_imports(
                            candidate, implementation, row, dependencies, &catalog, &mut bindings,
                        )?;
                        continue;
                    }
                }
                if hosted::covers(row) {
                    let imports=llmlang_spg::unified_imports::from_rows(&candidate.tables["imports"],false).map_err(validation)?;
                    let mut local = (*catalog).clone();
                    for reference in hosted::refs(row)? {
                        let raw = llmlang_spg::canonical_ast::hosted::registration(&reference.qualified_interface)
                            .ok_or_else(|| validation("missing hosted registration"))?;
                        let mut providers = dependencies.values().copied()
                            .filter(|p| p.name == reference.package_slot && p.unified);
                        let (Some(provider), None) = (providers.next(), providers.next()) else {
                            return Err(validation("hosted call requires one imported provider"));
                        };
                        unified_source::registered_builtin_selection(
                            provider, &reference, &raw, native::LINUX_X86_64,
                        )?;
                        let mut selected = Self::native_catalog(provider)?;
                        let binding = selected.remove(&reference.qualified_interface)
                            .ok_or_else(||validation("unresolved hosted operation"))?;
                        if !imports.iter().any(|i|i.library == reference.package_slot
                            && i.kind == llmlang_spg::unified_imports::ImportType::NativePackage
                            && i.version.as_ref() == Some(&binding.pin.version_hash))
                            || binding.pin.interface_hash != reference.required_interface_hash
                            || local.insert(reference.qualified_interface, binding).is_some() {
                            return Err(validation("hosted execution requires exact builtin version and interface"));
                        }
                    }
                    bindings.interfaces.insert(implementation.clone(), std::sync::Arc::new(local));
                    continue;
                }
                if let Some(reference) = unified_simd::forward::reference(row) {
                    let provider = dependencies.values().copied().find(|p|p.name == reference.package_slot && p.unified && llmlang_spg::primitive::authorized_owner(&p.name))
                        .ok_or_else(||validation("missing instruction package"))?;
                    let mut selected = Self::native_catalog(provider)?;
                    let binding = selected.remove(&reference.qualified_interface)
                        .ok_or_else(||validation("unresolved instruction"))?;
                    let imported = llmlang_spg::unified_imports::from_rows(&candidate.tables["imports"],false)
                        .map_err(validation)?.into_iter().any(|i|i.library == reference.package_slot
                            && i.kind == llmlang_spg::unified_imports::ImportType::NativePackage
                            && i.version.as_ref() == Some(&binding.pin.version_hash));
                    if !imported || binding.pin.interface_hash != reference.required_interface_hash {
                        return Err(validation("instruction requires exact provider version and interface"));
                    }
                    let mut local = (*catalog).clone();
                    if local.insert(reference.qualified_interface, binding).is_some() {
                        return Err(validation("ambiguous instruction interface"));
                    }
                    bindings.interfaces.insert(implementation.clone(), std::sync::Arc::new(local));
                    continue;
                }
                bindings.interfaces
                    .entry(implementation.clone())
                    .or_insert_with(|| catalog.clone());
            }
        }
        Ok(bindings)
    }

    fn validate_native(&self, program: &Program, package: &Package, views: Option<&publication::Views>) -> Result<()> {
        self.check_graph(program, package, views)?;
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
            for (id, structure) in &local.tables["structures"] {
                let name = structure["canonical_declaration"]["name"].as_str().unwrap();
                if name.rsplit_once('.').map(|(owner, _)| owner) != Some(program.name.as_str())
                    && !stdio_entry::retains_declaration(self, program, "structures", id, name, structure)?
                    && !foreign_tail::retains_record(self, program, id, name, structure)?
                    && !record_call::retain(self, program, id, name, structure)?
                {
                    return Err(validation("structure declaration must belong to the package namespace"));
                }
            }
        }
        if let Some(constants) = local.tables.get("constants") {
            llmlang_spg::constant::validate_names(constants.values()).map_err(validation)?;
            let selected = if program.unified && constants.values().any(|row| changes::external_literal(&program.name, row)) {
                self.selected_literal_constants(program, &local.tables["imports"])?
            } else {
                BTreeMap::new()
            };
            for (id, constant) in constants {
                let name = constant["name"].as_str().expect("validated constant name");
                if program.unified && changes::external_literal(&program.name, constant) {
                    if selected.get(id.as_str()).copied() != Some(constant) {
                        return Err(validation("retained literal differs from the selected provider declaration"));
                    }
                    continue;
                }
                if name.rsplit_once('.').map(|(owner, _)| owner) != Some(program.name.as_str())
                    && !stdio_entry::retains_declaration(self, program, "constants", id, name, constant)?
                    && !structural_result::nominal::retain(self, program, id, name, constant)?
                {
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
            if program.unified {
                syscall_contracts::scalar::check_binding(&program.name, function, interface_hash, binding,
                    program.native_export(interface_hash).is_some())?;
            }
            if foreign_tail::covers(function)
                && (interface["public_contract_hash"] != function["provided_contract_hash"]
                    || llmlang_spg::target_scope(binding).map_err(validation)? != native::LINUX_X86_64)
            {
                return Err(validation("foreign tail requires its exact Linux binding and contract"));
            }
            let descriptor_operation = matches!(function["canonical_body"]["body"]["kind"].as_str(),
                Some("file_acquisition" | "file_close" | "file_open" | "file_seek"))
                || llmlang_spg::canonical_ast::file_transfer::Mode::from_body(&function["canonical_body"]).is_some()
                || llmlang_spg::canonical_ast::file_write_all::FileWriteAll::covers(function);
            if descriptor_operation && (interface["public_contract_hash"] != function["provided_contract_hash"]
                || llmlang_spg::target_scope(binding).map_err(validation)? != native::LINUX_X86_64
                || program.native_export(interface_hash).is_some())
            {
                return Err(validation("descriptor operation requires its exact Linux contract and ordinary binding"));
            }
            if unified_source::SequenceProfile::decode(&function["canonical_body"]).is_some() {
                if interface["public_contract_hash"] != function["provided_contract_hash"]
                    || llmlang_spg::target_scope(binding).map_err(validation)? != ("", "") || program.native_export(interface_hash).is_some() {
                    return Err(validation("sequence provider requires its exact portable binding"));
                }
            }
            if errno_adapter::covers(function) {
                let (op, _) = errno_adapter::Op::decode(&function["canonical_body"]).map_err(validation)?;
                let provided = function["provided_contract_hash"].as_str().ok_or_else(|| validation("missing errno contract"))?;
                errno_adapter::contract(&local, op, provided, llmlang_spg::target_scope(function).map_err(validation)?)?;
                if !llmlang_spg::unified_imports::slot_prefixes_interface(&program.name, name).map_err(validation)?
                    || local.tables["bindings"].values().filter(|row| row["impl_hash"] == implementation).count() != 1
                    || interface["public_contract_hash"] != function["provided_contract_hash"]
                    || llmlang_spg::target_scope(binding).map_err(validation)? != native::LINUX_X86_64
                    || program.native_export(interface_hash).is_some() {
                    return Err(validation("errno operation requires its ordinary Linux binding"));
                }
            }
            if byte_output::Operation::decode(&function["canonical_body"]).is_some() {
                if interface["public_contract_hash"] != function["provided_contract_hash"]
                    || llmlang_spg::target_scope(binding).map_err(validation)? != native::LINUX_X86_64
                    || program.native_export(interface_hash).is_some() {
                    return Err(validation("bounded output requires the exact ordinary Linux binding"));
                }
            }
            if owned_c_string::covers(function)
                && (interface["public_contract_hash"] != function["provided_contract_hash"]
                    || llmlang_spg::target_scope(binding).map_err(validation)? != native::LINUX_X86_64
                    || program.native_export(interface_hash).is_some())
            {
                return Err(validation("checked C-string requires its exact Linux contract and ordinary binding"));
            }
            if memory_read::kind(function).is_some() {
                if interface["public_contract_hash"] != function["provided_contract_hash"]
                    || llmlang_spg::target_scope(binding).map_err(validation)? != native::LINUX_X86_64
                    || program.native_export(interface_hash).is_some() {
                    return Err(validation("memory stream requires its exact ordinary binding"));
                }
            }
            if let Some(operation) = llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&function["canonical_body"]) {
                if !llmlang_spg::unified_imports::slot_prefixes_interface(&program.name, name).map_err(validation)?
                    || local.tables["bindings"].values().filter(|row| row["impl_hash"] == implementation).count() != 1
                    || interface["public_contract_hash"] != function["provided_contract_hash"]
                    || llmlang_spg::target_scope(binding).map_err(validation)? != native::LINUX_X86_64
                    || program.native_export(interface_hash).is_some()
                {
                    let name = operation.diagnostic_name();
                    return Err(validation(format!("bootstrap {name} requires its exact Linux contract and ordinary binding")));
                }
            }
            if matches!(function["canonical_body"]["body"]["kind"].as_str(), Some("stdio_entry" | "literal_write_loop"))
                && (name != main || program.selection.entry_point.as_deref() != Some(implementation)
                    || interface["public_contract_hash"] != function["provided_contract_hash"]
                    || llmlang_spg::target_scope(binding).map_err(validation)? != native::LINUX_X86_64
                    || program.native_export(interface_hash).is_some())
            {
                return Err(validation("hosted stdio requires the exact Linux main binding"));
            }
            let short_name = name.strip_prefix(&program.name).and_then(|s| s.strip_prefix('.')).unwrap_or(name);
            let imported_wrapper = if local.tables["functions"].contains_key(implementation) {
                None
            } else {
                atomic::primitive(package, function, native::LINUX_X86_64)?.map(|wrapper| wrapper.name)
            };
            let atomic_wrapper = atomic_wrappers.get(implementation).or(imported_wrapper.as_ref()).map(String::as_str);
            let atomic_interface = program.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                && authorized_owner(&program.name) && short_name.starts_with("atomic_");
            if (atomic_wrapper.is_some() || atomic_interface)
                && (!authorized_owner(&program.name) || atomic_wrapper != Some(short_name))
            {
                return Err(validation("atomic interfaces require the exact matching builtin wrapper"));
            }
            let thread_wrapper = if local.tables["functions"].contains_key(implementation) {
                thread_wrappers.get(implementation).copied()
            } else {
                host_thread::primitive(package, function, native::LINUX_X86_64)?.map(|wrapper| wrapper.name)
            };
            let thread_interface = program.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                && authorized_owner(&program.name) && host_thread::interface_name(short_name);
            if (thread_wrapper.is_some() || thread_interface)
                && (!authorized_owner(&program.name) || thread_wrapper != Some(short_name))
            {
                return Err(validation("thread interfaces require the exact matching builtin wrapper"));
            }
            let libc_wrapper = errno::primitive(package, function, native::LINUX_X86_64)?;
            let libc_interface = package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                && authorized_owner(&program.name) && short_name.starts_with("libc_");
            if (libc_wrapper.is_some() || libc_interface)
                && (!authorized_owner(&program.name) || libc_wrapper.map(|wrapper| wrapper.name()) != Some(short_name))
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
            // Compare target-independent operation shapes using the public
            // prototype only after checking the full concrete signature.
            let shared = if program.unified
                && interface["function_signature_hash"] != function["function_signature_hash"]
            {
                let scope = llmlang_spg::target_scope(binding).map_err(validation)?;
                llmlang_spg::signature_bindings::check_binding(
                    &local, interface, function, binding["version_hash"].as_str(), scope,
                ).map_err(validation)?;
                Some(local.function_signature(interface).map_err(validation)?)
            } else {
                None
            };
            let associated_shape = if let Some(structure) = native::declared_receiver(program, name) {
                let version = binding["version_hash"].as_str().unwrap();
                let scope = llmlang_spg::target_scope(binding).map_err(validation)?;
                let selected = if function["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::record_mutation::KIND
                    || record_call::covers(function)
                {
                    changes::structure_selections(&local)?.remove(&(structure.into(),scope.0.into(),scope.1.into()))
                        .ok_or_else(||validation("missing selected receiver structure"))?
                } else if function["canonical_body"]["body"]["kind"] == "file_release" {
                    native_resource::stdio_shape::selected_file_layout(&local, version, structure, scope)?
                        .declaration_hash().to_owned()
                } else {
                    llmlang_spg::structure::select_target(scope, |arch, os| {
                        let mut key = format!("{version}:{structure}");
                        if !arch.is_empty() || !os.is_empty() {
                            key.push_str(&format!(":{arch}:{os}"));
                        }
                        Ok(local.tables["structure_bindings"].get(&key))
                    }).map_err(validation)?
                        .and_then(|binding| binding["struct_impl_hash"].as_str())
                        .ok_or_else(|| validation(format!("associated operation {name} requires a selected structure")))?
                        .to_owned()
                };
                let parameters = signature.typed["parameters"].as_array().expect("canonical parameters");
                let receiver = parameters.first().filter(|parameter| parameter["name"] == "self")
                    .and_then(|parameter| llmlang_spg::structure::receiver_type(&parameter["type"]))
                    .ok_or_else(|| validation(format!("associated operation {name} requires a first self parameter")))?;
                if receiver.0 != selected {
                    return Err(validation(format!("associated operation {name} requires the selected structure revision for self")));
                }
                let public = shared.as_ref().unwrap_or(&signature);
                let public_parameters = public.typed["parameters"].as_array().expect("canonical parameters");
                Some((
                    receiver.1,
                    public_parameters.iter().skip(1).map(|parameter| parameter["type"].clone()).collect::<Vec<_>>(),
                    public.typed["result"].clone(),
                ))
            } else {
                if program.unified && signature.typed["parameters"][0]["name"] == "self"
                    && (function["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::record_mutation::KIND
                        || record_call::covers(function))
                {
                    return Err(validation("a record receiver requires a selected associated operation"));
                }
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
        Self::selected_owners(program, package, &self.dependency_packages(program)?)
    }

    fn selected_owners(program: &Program, package: &Package, dependencies: &BTreeMap<String, &Program>) -> Result<BTreeMap<String, Option<String>>> {
        Ok(if package.tables["structures"].is_empty() {
            BTreeMap::new()
        } else {
            Self::implementation_owners(program, dependencies)
        })
    }

    fn implementation_owners(program: &Program, dependencies: &BTreeMap<String, &Program>) -> BTreeMap<String, Option<String>> {
        let mut owners = BTreeMap::new();
        for candidate in std::iter::once(program).chain(dependencies.values().copied()) {
            for implementation in candidate.tables["functions"].keys() {
                let owner = owners.entry(implementation.clone()).or_insert_with(|| Some(candidate.name.clone()));
                if owner.as_deref() != Some(&candidate.name) {
                    *owner = None;
                }
            }
        }
        owners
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
        // Process-contract checks and internal builds must resolve declarations
        // in the same owner scope as build_package, including unpublished roots.
        let dependencies;
        let selected = if program.unified {
            let members = publication::target_members(self, program, target, c_shared)?;
            dependencies = self.selected_providers(&members)?;
            Some((&dependencies, members))
        } else {
            None
        };
        self.native_output_selected(program, package, target, c_shared, runtime_profile, pinned_heavy_loop, selected, None,
            #[cfg(test)]
            pinned_probe,
        )
    }

    /// Require the checked Linux output for each File resource operation owned by a publication.
    fn check_file_resource_output(&self, program: &Program, package: &Package) -> Result<FileResourceChecks> {
        let mut resources = program.tables["functions"].iter()
            .filter(|(_, row)| stream_dispatch::covers(row) || file_buffer::covers(row) || matches!(row["canonical_body"]["body"]["kind"].as_str(),
                Some("file_release" | "file_open" | "file_close" | "file_seek" | "file_acquisition" | "file_read" | "file_write" | "file_write_all" | "stdio_entry" | "literal_write_loop" | "linux_errno_adapter"))
                || llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&row["canonical_body"]).is_some()).peekable();
        if resources.peek().is_none() {
            return Ok(FileResourceChecks::default());
        }
        let (output, _) = self.native_output_for(program, &mut package.clone(), native::LINUX_X86_64, false,
            RuntimeProfile::Auto, None, #[cfg(test)] None)?;
        let mut descriptor_transfers = BTreeMap::new();
        let mut local = None;
        for (implementation, row) in resources {
            let expected = match row["canonical_body"]["body"]["kind"].as_str() {
                Some(llmlang_spg::canonical_ast::dispatch::KIND) => {
                    let (direct, imports) = llmlang_spg::canonical_ast::dispatch::decode(&row["canonical_body"]).map_err(validation)?;
                    direct.len() + imports.len()
                }
                Some("linux_errno_adapter") => errno_adapter::Op::decode(&row["canonical_body"]).map_err(validation)?.1.len(),
                Some("stdio_entry") if row["canonical_body"]["body"]["extra"].is_array() =>
                    2 + row["canonical_body"]["body"]["extra"].as_array().unwrap().len()
                        + row["canonical_body"]["body"]["local"].as_array().map_or(0, Vec::len),
                Some("stdio_entry") if row["canonical_body"]["body"]["join"].is_object() => 3,
                Some("stdio_entry" | llmlang_spg::canonical_ast::file_buffer::KIND) => 2,
                Some("file_open") if output.file_opens.contains_key(implementation) => 4,
                Some("file_open") => return Err(validation("missing checked assembled File open")),
                _ => 1,
            };
            if !output.calls.get(implementation).is_some_and(|calls| calls.len() == expected) {
                return Err(validation("File resource publication requires its checked operation in the Linux output"));
            }
            if row["canonical_body"]["body"]["kind"] == "file_acquisition" {
                // Reconstruct from the owning graph after native assembly checks.
                let plan = native_resource::stdio_shape::replay_acquisition(
                    self, program, local.get_or_insert_with(|| program.package()), implementation, row)?;
                if output.calls.get(implementation) != Some(&BTreeSet::from([plan.call.clone()]))
                    || output.calls.get(&plan.call.callee_impl_hash) != Some(&BTreeSet::from([plan.raw.clone()])) {
                    return Err(validation("descriptor transfer lost its exact emitted fcntl path"));
                }
                let evidence = native_resource::affine::descriptor_transfer::compose(
                    implementation, &plan, &output.file_closes, &output.file_seeks)?;
                descriptor_transfers.insert(implementation.clone(), evidence);
            }
            if row["canonical_body"]["body"]["kind"] == "file_close"
                && !output.file_closes.contains_key(implementation)
            {
                return Err(validation("File close publication requires its checked assembled operation"));
            }
            if row["canonical_body"]["body"]["kind"] == "file_seek"
                && !output.file_seeks.contains_key(implementation)
            {
                return Err(validation("File seek publication requires its checked assembled operation"));
            }
            if llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&row["canonical_body"]).is_some()
                && !output.stdio_forwards.contains_key(implementation)
            {
                return Err(validation("bootstrap stdio acquisition publication requires assembled caller and selected cleanup evidence"));
            }
        }
        Ok(FileResourceChecks { descriptor_transfers, opens: output.file_opens, closes: output.file_closes, seeks: output.file_seeks,
            stdio_forwards: output.stdio_forwards })
    }

    /// Require the jointly checked Linux output before committing or importing a selected size query.
    fn check_layout_size_output(&self, program: &Program, package: &Package) -> Result<()> {
        let sites = program.tables["functions"].iter().filter(|(_, row)| layout_size::covers(row))
            .map(|(id, _)| id).collect::<Vec<_>>();
        if sites.is_empty() {
            return Ok(());
        }
        let target = native::LINUX_X86_64;
        let members = publication::target_members(self, program, target, false)?;
        if !sites.iter().any(|implementation| members.reaches(implementation)) {
            return Ok(());
        }
        let (output, _) = self.native_output_for(program, &mut package.clone(), target, false,
            RuntimeProfile::Auto, None, #[cfg(test)] None)?;
        for implementation in sites.into_iter().filter(|implementation| members.reaches(implementation)) {
            if !output.calls.get(implementation).is_some_and(BTreeSet::is_empty) {
                return Err(validation("layout size publication requires its checked call-free Linux output"));
            }
        }
        Ok(())
    }

    /// Replay the checked compiler functions on the same selected Linux Rust unit.
    fn check_linked_publication_outputs(
        &self, program: &Program,
    ) -> Result<(Rows, Rows, Rows, Rows, Rows)> {
        let functions = &program.tables["functions"];
        let mut validators = functions.iter()
            .filter(|(_, row)| frame_validator::ordinary_covers(row)).map(|(id, _)| id).peekable();
        let mut renderers = functions.iter()
            .filter(|(_, row)| startup_frame::reserved_output::covers(row)).map(|(id, _)| id).peekable();
        let mut frames = functions.iter()
            .filter(|(_, row)| startup_frame::ordinary_output::covers(row)).map(|(id, _)| id).peekable();
        let mut helpers = functions.iter()
            .filter(|(_, row)| startup_frame::project_helper::covers(row)).map(|(id, _)| id).peekable();
        let mut launchers = functions.iter()
            .filter(|(_, row)| startup_frame::ordinary_launcher::covers(row)).map(|(id, _)| id).peekable();
        if launchers.peek().is_none() && validators.peek().is_none() && renderers.peek().is_none() && frames.peek().is_none() && helpers.peek().is_none() {
            return Ok(Default::default());
        }
        let target = native::LINUX_X86_64;
        let members = publication::target_members(self, program, target, false)?;
        let dependencies = self.selected_providers(&members)?;
        let mut package = self.combine_selected(program, &dependencies)?;
        let (output, _) = self.native_output_selected(
            program, &mut package, target, false, RuntimeProfile::Auto, None,
            Some((&dependencies, members)), None, #[cfg(test)] None,
        )?;
        if validators.any(|id| !output.ordinary_validator.subjects.contains_key(id)) {
            return Err(validation("ordinary validator requires checked output in the selected Linux closure"));
        }
        if renderers.any(|id| !output.reserved_renderers.subjects.contains_key(id)) {
            return Err(validation("reserved renderer requires checked output in the selected Linux closure"));
        }
        if frames.any(|id| !output.ordinary_frames.subjects.contains_key(id)) {
            return Err(validation("ordinary run_frame requires checked output in the selected Linux closure"));
        }
        if helpers.any(|id| !output.ordinary_helpers.subjects.contains_key(id)) {
            return Err(validation("project_helper requires checked output in the selected Linux closure"));
        }
        if launchers.any(|id| !output.ordinary_launchers.subjects.contains_key(id)) {
            return Err(validation("ordinary main requires checked output in the selected Linux closure"));
        }
        Ok((output.ordinary_validator.subjects, output.reserved_renderers.subjects,
            output.ordinary_frames.subjects, output.ordinary_helpers.subjects, output.ordinary_launchers.subjects))
    }

    fn selected_providers(&self, members: &publication::ClosureMembers) -> Result<BTreeMap<String, &Program>> {
        let mut dependencies = BTreeMap::new();
        for id in &members.providers {
            let provider = self.state.snapshots.get(id).ok_or_else(|| missing("provider vanished"))?;
            publication::check_revision(self, provider)?;
            dependencies.insert(id.clone(), provider);
        }
        Ok(dependencies)
    }

    fn lowering_catalog(
        &self, program: &Program, package: &Package, target: native::Target<'_>,
        dependencies: &BTreeMap<String, &Program>, members: publication::ClosureMembers,
    ) -> Result<native::CallBindings> {
            let mut catalog = self.selected_catalogs_for(program, dependencies, |id| members.reaches(id))?;
            for owner in std::iter::once(program).chain(dependencies.values().copied()) {
                let mut local = None;
                for (implementation, row) in owner.tables["functions"].iter()
                    .filter(|(id, row)| row["canonical_body"]["body"]["kind"] == "file_release"
                        && members.links.keys().any(|(caller, _)| caller == *id))
                {
                    let local = local.get_or_insert_with(|| owner.package());
                    let Some((replay, Some(release))) = native_resource::stdio_shape::replay_staged(self, owner, local, implementation, row)? else {
                        return Err(validation("native File cleanup requires its checked associated binding"));
                    };
                    native_resource::stdio_shape::check_staged_obligation(local, implementation, &replay)?;
                    if catalog.file_cleanups.insert(implementation.clone(), release).is_some() {
                        return Err(validation("ambiguous native File cleanup owner"));
                    }
                }
            }
            for owner in std::iter::once(program).chain(dependencies.values().copied()) {
                let mut local = None;
                for (implementation, row) in &owner.tables["functions"] {
                    if memory_read::kind(row).is_some() && members.reaches(implementation) {
                        if owner.name != program.name || target != native::LINUX_X86_64 {
                            return Err(validation("memory stream requires its local Linux x86-64 owner"));
                        }
                        memory_read::native_stream::replay(owner, implementation, row)?;
                    }
                    // Imported rows lose their package-local bindings in the linked tables.
                    // Reopen the exact owner before selecting its byte helpers at lowering.
                    if owner.name != program.name && owned_c_string::covers(row) && members.reaches(implementation) {
                        let checked = owned_c_string::checked_row(local.get_or_insert_with(|| owner.package()), row)?;
                        if catalog.imported_byte_constructions.insert(implementation.clone(), checked).is_some() {
                            return Err(validation("ambiguous C-string provider owner"));
                        }
                    }
                    if startup_frame::reserved_output::covers(row) && members.reaches(implementation) {
                        let plan = startup_frame::reserved_output::plan(self, owner, implementation, row)?;
                        if catalog.reserved_renderers.insert(implementation.clone(), plan).is_some() {
                            return Err(validation("ambiguous reserved renderer owner"));
                        }
                    }
                    if llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&row["canonical_body"]).is_some()
                        && members.reaches(implementation)
                    {
                        let plan = bootstrap_stdio_forward::Plan::replay_staged(self, owner, implementation, row)?;
                        if catalog.stdio_forwards.insert(implementation.clone(), plan).is_some() {
                            return Err(validation("ambiguous bootstrap stdio forward owner"));
                        }
                    }
                    if errno_adapter::covers(row) && members.reaches(implementation) {
                        let plan = errno_adapter::derive(self, owner, implementation, row, true)?;
                        if catalog.errno_adapters.insert(implementation.clone(), plan).is_some() {
                            return Err(validation("ambiguous errno adapter"));
                        }
                    }
                    if row["canonical_body"]["body"]["kind"] == "literal_write_loop" && members.reaches(implementation) {
                        let plan = write_loop::replay(self, owner, implementation, row)?;
                        if catalog.literal_writes.insert(implementation.clone(), plan).is_some() {
                            return Err(validation("ambiguous literal write owner"));
                        }
                    }
                    if row["canonical_body"]["body"]["kind"] == "stdio_entry" && members.reaches(implementation) {
                        let plan = stdio_entry::replay(self, owner, implementation, row)?;
                        if catalog.stdio_entries.insert(implementation.clone(), plan).is_some() {
                            return Err(validation("ambiguous hosted stdio entry owner"));
                        }
                    }
                    if llmlang_spg::canonical_ast::file_write_all::FileWriteAll::covers(row)
                        && members.reaches(implementation)
                    {
                        let plan = write_all::replay(self, owner, implementation, row)?;
                        if catalog.file_write_loops.insert(implementation.clone(), plan).is_some() {
                            return Err(validation("ambiguous native File write_all owner"));
                        }
                    }
                    if llmlang_spg::canonical_ast::file_transfer::Mode::from_body(&row["canonical_body"]).is_some()
                        && members.links.keys().any(|(caller, _)| caller == implementation)
                    {
                        let transfer = read_prefix::replay_staged(self, owner, implementation, row)?;
                        if catalog.file_transfers.insert(implementation.clone(), transfer).is_some() {
                            return Err(validation("ambiguous native File transfer owner"));
                        }
                    }
                    if row["canonical_body"]["body"]["kind"] == "file_close" && members.reaches(implementation) {
                        let plan = native_resource::affine::owned_close::replay_staged(self, owner, implementation, row)?;
                        if catalog.file_closes.insert(implementation.clone(), plan).is_some() {
                            return Err(validation("ambiguous native owned close owner"));
                        }
                    }
                    if row["canonical_body"]["body"]["kind"] == "file_open" && members.reaches(implementation) {
                        let plan = file_open_native::derive(self, owner, implementation, row, true)?;
                        if catalog.file_opens.insert(implementation.clone(), plan).is_some() {
                            return Err(validation("ambiguous native File open owner"));
                        }
                    }
                    if row["canonical_body"]["body"]["kind"] == "file_seek" && members.reaches(implementation) {
                        let input = file_seek_native::admission::AdmissionInput::replay_staged(
                            self, owner, implementation, row,
                        )?;
                        if catalog.file_seeks.insert(implementation.clone(), input).is_some() {
                            return Err(validation("ambiguous native File seek owner"));
                        }
                    }
                    if row["canonical_body"]["body"]["kind"] != "file_acquisition"
                        || !members.links.keys().any(|(caller, _)| caller == implementation)
                    {
                        continue;
                    }
                    let acquisition = native_resource::stdio_shape::replay_acquisition(
                        self, owner, local.get_or_insert_with(|| owner.package()), implementation, row,
                    )?;
                    if catalog.file_acquisitions.insert(implementation.clone(), acquisition).is_some() {
                        return Err(validation("ambiguous native File acquisition owner"));
                    }
                }
            }
            catalog.layout_sizes = layout_size::plans(self, program, dependencies,
                package.tables["functions"].iter().filter(|(id, _)| members.reaches(id))
                    .map(|(id, row)| (id.as_str(), row)), target)?;
            catalog.statics = members.static_plan_for(target)?;
            catalog.callbacks = members.callbacks;
            catalog.package_links = members.links;
            catalog.dependent_bindings = members.dependent_bindings;
            catalog.foreign = Some(members.foreign);
            for owner in std::iter::once(program).chain(dependencies.values().copied()) {
                let mut local = None;
                for (id, row) in &owner.tables["functions"] {
                    if !shared_call::covers(row) || !catalog.package_links.keys().any(|(caller, _)| caller == id) {
                        continue;
                    }
                    let site = shared_call::instance(local.get_or_insert_with(|| owner.package()), row)?;
                    let plan = site.plan(id, target, &catalog, dependencies)?;
                    if catalog.shared_operations.insert(id.clone(), plan).is_some() {
                        return Err(validation("ambiguous shared primitive caller"));
                    }
                }
            }
            Ok(catalog)
    }

    fn native_output_selected(
        &self,
        program: &Program,
        package: &mut Package,
        target: native::Target<'_>,
        c_shared: bool,
        runtime_profile: RuntimeProfile,
        pinned_heavy_loop: Option<native::PinnedHeavyLoop<'_>>,
        selected: Option<(&BTreeMap<String, &Program>, publication::ClosureMembers)>,
        expected_native: Option<&Vec<Value>>,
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
        let proof_dependencies = selected.as_ref().map(|(dependencies, _)| *dependencies);
        let (owners, bindings) = if let Some((dependencies, members)) = selected {
            let catalog = self.lowering_catalog(program, package, target, dependencies, members)?;
            (Self::selected_owners(program, package, dependencies)?, catalog)
        } else {
            (self.native_owners(program, package)?, self.native_catalogs(program)?)
        };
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
        scalar_emission::check_output(package, &bindings, proof_dependencies, target, &output)?;
        scoped_emission::check_output(package, &bindings, &output)?;
        output.ordinary_frames = startup_frame::ordinary_output::check_program(
            self, program, package, &bindings, &exports, &output, target,
        )?;
        output.ordinary_helpers = startup_frame::project_helper::check_program(
            program, package, &bindings, &exports, &output, target,
        )?;
        output.ordinary_launchers = startup_frame::ordinary_launcher::check_program(
            self, program, package, &bindings, &output, target,
        )?;
        startup_frame::output_spans::check(self, program, &mut output)?;
        if let Some(expected) = expected_native {
            if !program.unified {
                return Err(invalid("expected_native_resolutions only applies to unified builds"));
            }
            if unified_native::receipt(&output)?.as_array() != Some(expected) {
                return Err(ServerError::new("MissingDependency",
                    "recorded native resolution does not match the selected artifacts or assumptions"));
            }
        }
        if runtime_profile == RuntimeProfile::Independent {
            output.require_independent_runtime()?;
        }
        // Keep the selected call graph in the build's transient SPG.
        let rows = obligations::rows_in(package, &output.calls, |caller, row| {
            proof_dependencies.map(|deps| unified_source::source_owner(program, deps, caller, row))
                .transpose().map(Option::flatten)
        })?;
        obligations::replace(&mut package.tables, rows);
        self.check_graph(program, package, None)?;
        let emitted = output
            .calls
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        let mut managed_requirements = BTreeSet::new();
        for &hash in &emitted {
            if native_region::transaction::matches(&package.tables["functions"][hash])
                || native_region::static_admission(package, &package.tables["functions"][hash])?.is_some() {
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
            errno_adapter::covers(&package.tables["functions"][*hash]) || contract.as_str().is_some_and(|hash| current_errno_contracts.contains(hash))
        }).collect::<BTreeSet<_>>();
        let buffer_requirements = sequence_proof::buffer_proof_requirements(package, &emitted);
        let integral_admission = float_verification::integral_admission(package, &output.calls)?;
        let guarded_floats = emitted.iter().copied().filter(|id| {
            let row = &package.tables["functions"][*id];
            unified_float::source(row).is_some()
                && llmlang_spg::named_function_text::floating::requirements(&row["canonical_body"]).guarded
        }).collect::<BTreeSet<_>>();
        let mut frame_requirements = BTreeSet::new();
        for &id in &emitted {
            if frame_layout::checked_row(package, &package.tables["functions"][id])?.is_some()
                || owned_byte_update::checked_row(package, &package.tables["functions"][id])?.is_some()
                || fallible_copy::checked_row(package, &package.tables["functions"][id])?.is_some()
            {
                frame_requirements.insert(id);
            }
        }
        let array_requirements = emitted.iter().copied().filter(|&hash| {
            let row = &package.tables["functions"][hash];
            unified_source::is_unified_row(package, row)
                && scalar_source::has_array_initializer(&row["canonical_body"]["body"])
                && scalar_source::supported_signature(package, row)
        }).collect::<BTreeSet<_>>();
        let requires_proof = || -> Result<bool> {
            for hash in output.calls.keys() {
                let row = &package.tables["functions"][hash];
                let body = if unified_source::is_unified_row(package, row) {
                    let source = proof_dependencies.map(|dependencies| unified_source::source_owner(program, dependencies, hash, row)).transpose()?.flatten();
                    unified_source::reference_ir(source.as_ref().unwrap_or(package), row)?
                } else {
                    scalar_source::body(package, row)?.into_owned()
                };
                if scalar_source::requires_narrowing_proof(&body) || scalar_source::requires_array_proof(&body) {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        let needs_existing_proofs = output.requires_state_verification
            || !managed_requirements.is_empty() || !total_requirements.is_empty()
            || !generic_requirements.is_empty() || requires_proof()?;
        let streams = emitted.iter().copied().filter(|id|
            memory_read::kind(&package.tables["functions"][*id]).is_some()).collect::<BTreeSet<_>>();
        let scoped_proof_roots = current_errno_requirements.iter().copied()
            .chain(streams.iter().copied())
            .chain(array_requirements.iter().copied())
            .chain(buffer_requirements.iter().map(|(implementation, _)| *implementation))
            .chain(integral_admission.roots())
            .chain(guarded_floats.iter().copied())
            .chain(frame_requirements.iter().copied())
            .chain(bindings.layout_sizes.keys().map(String::as_str))
            .collect::<BTreeSet<_>>();
        if needs_existing_proofs || !scoped_proof_roots.is_empty() {
            let roots = if needs_existing_proofs { &emitted } else { &scoped_proof_roots };
            let cleanup = native::cleanup_verification::Emission::for_target(
                target, &output, &bindings, &owners,
            );
            let context = unified_native::verification_context(&output)?;
            let report = self.backend_with_native_cleanup(
                "verify", program, package, Some(roots), cleanup, proof_dependencies, context.as_ref(),
                target == native::LINUX_X86_64 && !c_shared, None, None,
            )?;
            for &id in &streams {
                memory_read::native_stream::require_proof(package, id, &report["report"])?;
            }
            let missing_state_evidence = output.requires_state_verification
                && ["state_construction_checks", "state_mutation_checks"].iter().all(|section| {
                    !report["report"][*section].as_array().is_some_and(|checks| !checks.is_empty())
                });
            for &id in &managed_requirements {
                let row = &package.tables["functions"][id];
                if native_region::transaction::matches(row) {
                    let (_, context) = native_region::transaction::check(package, row)?;
                    let job = native_region::protocol::job(package, row, &context)?;
                    let mut checks: Vec<_> = report["report"]["managed_region_checks"].as_array().into_iter()
                        .flatten().filter(|r| r["implementation_hash"] == id).cloned().collect();
                    if !state_solver::verified_protocol(&job, &checks) {
                        return Err(ServerError::new("VerificationFailed", "incomplete managed runtime proof"));
                    }
                    for check in &mut checks {
                        check.as_object_mut().unwrap().remove("local_run_proof_key");
                    }
                    output.managed_protocol_checks.insert(id.to_string(), checks);
                }
            }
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
            let missing_errno_evidence = !pointer_origin::native_errno_evidence(
                package, &current_errno_requirements, &bindings, &report["report"],
            )?;
            let missing_layout_evidence = bindings.layout_sizes.values().any(|plan| !plan.verified(&report["report"]));
            let missing_buffer_evidence = byte_update::missing_proof(package, emitted.iter().copied(), &report["report"])?
                || owned_byte_update::missing_proof(package, emitted.iter().copied(), &report["report"])?
                || fallible_copy::missing_proof(package, emitted.iter().copied(), &report["report"])?
                || buffer_requirements.iter().any(|(implementation, rule)| {
                    !report["report"]["sequence_checks"].as_array().is_some_and(|checks| checks.iter().any(|check| {
                        check["kind"] == "body_conformance" && check["status"] == "VERIFIED"
                            && check["implementation_hash"] == *implementation && check["rule_hash"] == *rule
                    }))
                });
            let missing_float_evidence = guarded_floats.iter().any(|id| {
                !report["report"]["floating_checks"].as_array().is_some_and(|checks| checks.iter().any(|check| {
                    check["kind"] == "body_conformance" && check["status"] == "VERIFIED"
                        && check["implementation_hash"] == *id
                        && check["contract_hash"] == package.tables["functions"][*id]["provided_contract_hash"]
                }))
            });
            let missing_array_evidence = array_requirements.iter().any(|&hash| {
                !scalar_source::verified_array_body(
                    &report["report"], hash, &package.tables["functions"][hash]["provided_contract_hash"],
                )
            });
            if missing_array_evidence || missing_state_evidence || missing_managed_evidence || missing_generic_evidence
                || missing_float_evidence
                || missing_total_evidence || missing_buffer_evidence || missing_errno_evidence || missing_layout_evidence
                || !integral_admission.verified(&report["report"]) || report["ok"] != true || !matches!(
                report["report"]["status"].as_str(),
                Some("VERIFIED" | "PARTIALLY_VERIFIED")
            ) {
                let failures = verification_report::failures(package, &report["report"])?;
                // The native output can include many already-proved requirements.
                // Only a missing proof can explain rejection of the assembled output.
                let message = verification_report::native_failure_message(&report, &exports, &[
                    (missing_managed_evidence, "managed publication requires a proof before compilation"),
                    (missing_state_evidence, "record state requires a proof before compilation"),
                    (missing_total_evidence, "a total scalar body requires a proof before compilation"),
                    (missing_array_evidence, "fixed local arrays require verified body and bounds before compilation"),
                    (missing_float_evidence, "guarded float operations require domain and body proofs before compilation"),
                    (missing_layout_evidence, "ordinary layout size requires exact body and public refinement proofs before compilation"),
                    (missing_generic_evidence, "generic arithmetic requires a proof for every fixed integer type before compilation"),
                    (missing_errno_evidence, "current errno access requires a proof before compilation"),
                    (missing_buffer_evidence, "buffer construction requires a proof before compilation"),
                ]);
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

    fn validate_sources(&self, input: CallInput<'_>) -> Result<()> {
        // Both sides are in storage-key order. Compare every key and value
        // without copying either the stored or generated obligation rows.
        let actual = input.program.tables["verification_obligations"].iter()
            .filter(|(_, row)| row["kind"] == "call_compatibility");
        if !self.call_rows(input)?.iter().eq(actual) {
            return Err(validation(
                "call obligations disagree with the resolved source",
            ));
        }
        Ok(())
    }

    fn call_rows(&self, input: CallInput<'_>) -> Result<std::sync::Arc<Rows>> {
        let key = self.generator_inputs("llmlang-resolved-calls-input/v1", input.program, None, None)?;
        self.call_projections.get_or_restore(key, || {
            run_timing::measure("generator", "resolved call obligations", || self.derive_call_rows(input))
        })
    }

    fn derive_call_rows(&self, input: CallInput<'_>) -> Result<Rows> {
        let CallInput { program, package, local, references: (mut calls, package_calls) } = input;
        if program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION {
            return self.exact_call_rows(program, package);
        }
        let catalogs = self.native_catalogs(program)?;
        let dependent: BTreeSet<_> = package_calls.keys().filter(|caller| {
            native::dependent_tail::is_body(&program.tables["functions"][*caller]["canonical_body"])
        }).map(String::as_str).collect();
        if !dependent.is_empty() {
            let target = native::LINUX_X86_64;
            for caller in &dependent {
                let row = &program.tables["functions"][*caller];
                if llmlang_spg::target_scope(row).map_err(validation)? != target {
                    return Err(validation("dependent transfer obligations require exact Linux x86-64 scope"));
                }
            }
            let members = publication::verification_members(self, program, target, &dependent)?;
            let bindings = native::CallBindings {
                package_links: members.links, dependent_bindings: members.dependent_bindings,
                ..Default::default()
            };
            for caller in dependent {
                let row = &program.tables["functions"][caller];
                calls.insert(caller.into(), native::dependent_tail::resolved_calls(package, row, &bindings, target)?);
            }
        }
        // File open resolves its retained Linux C-string provider with the four checked edges below.
        calls.retain(|caller, _| program.tables["functions"][caller]["canonical_body"]["body"]["kind"] != "file_open");
        calls.retain(|caller, _| memory_read::kind(&program.tables["functions"][caller]) != Some(true));
        // Scoped local writer calls have their own selection and replay below.
        // Keep the generic direct-call admission limited to portable implementations.
        calls.retain(|caller, _| !llmlang_spg::canonical_ast::file_write_all::FileWriteAll::covers(
            &program.tables["functions"][caller]));
        let frames: BTreeSet<_> = program.tables["functions"].iter()
            .filter(|(_, row)| stream_dispatch::covers(row) || file_buffer::covers(row) || startup_frame::ordinary_output::covers(row) || startup_frame::project_helper::covers(row) || startup_frame::ordinary_launcher::covers(row))
            .map(|(id, _)| id.as_str()).collect();
        if !frames.is_empty() {
            let target = native::LINUX_X86_64;
            let members = publication::verification_members(self, program, target, &frames)?;
            let bindings = native::CallBindings {
                interfaces: catalogs.interfaces.clone(), package_links: members.links,
                dependent_bindings: members.dependent_bindings, ..Default::default()
            };
            for caller in frames {
                let row = &program.tables["functions"][caller];
                let checked = if stream_dispatch::covers(row) {
                    stream_dispatch::selected_calls(package, row, &bindings, target)?
                } else if file_buffer::covers(row) {
                    file_buffer::selected_calls(package, row, &bindings, target)?
                } else if startup_frame::ordinary_launcher::covers(row) {
                    startup_frame::ordinary_launcher::selected_calls(package, row, &bindings, target)?
                        .into_iter().collect()
                } else if startup_frame::project_helper::covers(row) {
                    startup_frame::project_helper::selected_calls(package, row, &bindings, target)?
                        .into_iter().collect()
                } else {
                    startup_frame::ordinary_output::selected_calls(package, row, &bindings, target)?
                        .into_iter().collect()
                };
                calls.insert(caller.into(), checked);
            }
        }
        for caller in package_calls.keys() {
            if hosted::covers(&program.tables["functions"][caller])
                || unified_float::has_imports(&program.tables["functions"][caller])
                || unified_simd::forward::reference(&program.tables["functions"][caller]).is_some() {
                calls.entry(caller.clone()).or_default();
            }
        }
        for (caller, references) in &mut calls {
            let row = &program.tables["functions"][caller];
            if hosted::covers(row) {
                *references = hosted::selected(&program.name, package, row, &catalogs)?;
            } else if unified_simd::source(row).is_some() {
                *references = unified_simd::selected(&program.name, package, row, &catalogs)?;
            } else if unified_float::uses_named_calls(row) {
                *references = unified_float::selected(&program.name, package, row, &catalogs)?;
            } else if owned_c_string::covers(row) {
                let (calls, _) = owned_c_string::checked_row(package, row)?;
                let catalog = catalogs.interfaces.get(caller)
                    .ok_or_else(|| validation("missing C-string binding catalog"))?;
                *references = owned_c_string::select(package, row, catalog, calls)?.into_iter().collect();
            } else if owned_text::form(row).is_some() {
                let (shape, call, _) = owned_text::checked_row(package, row)?;
                let catalog = catalogs.interfaces.get(caller)
                    .ok_or_else(|| validation("missing UTF-8 ownership binding catalog"))?;
                *references = owned_text::select(package, row, catalog, shape, call)?.into_iter().collect();
            } else if decimal_text::applies(row) {
                let (calls, _) = decimal_text::checked_row(package, row)?;
                let catalog = catalogs.interfaces.get(caller)
                    .ok_or_else(|| validation("missing owned decimal Text binding catalog"))?;
                *references = decimal_text::select(package, row, catalog, calls)?.into_iter().collect();
            } else if let Some(factory) = parent_record::factory(row)? {
                let catalog = catalogs.interfaces.get(caller)
                    .ok_or_else(|| validation("missing parent initializer binding catalog"))?;
                *references = factory.select(package, catalog)?.into_iter().collect();
            } else if structural_result::record_sum::present(row) {
                let catalog = catalogs.interfaces.get(caller)
                    .ok_or_else(|| validation("missing mixed caller binding catalog"))?;
                *references = structural_result::record_sum::select(&local, &program.name, row, catalog)?;
            } else if structural_result::nominal::forwarding(row) {
                *references = structural_result::nominal::select(package, row, &catalogs)?.into_iter().collect();
            } else if record_call::tail(row) {
                let catalog = catalogs.interfaces.get(caller)
                    .ok_or_else(|| validation("missing record caller binding catalog"))?;
                let scope = llmlang_spg::target_scope(row).map_err(validation)?;
                *references = record_call::checked(package, row)?.select(package, catalog, scope)?.into_iter().collect();
            } else if let Some(decimal) = decimal_write::checked_calls(package, row)? {
                let catalog = catalogs.interfaces.get(caller)
                    .ok_or_else(|| validation("missing exact decimal caller binding catalog"))?;
                *references = decimal_write::select_bindings(package, row, catalog, decimal)?.into_iter().collect();
            } else if (row["canonical_body"]["body"]["program"]["record"].is_object()
                && row["canonical_body"]["body"]["kind"] == llmlang_spg::canonical_ast::byte_program::KIND)
                || bootstrap_row_projector::is_row_projector(&program.tables["functions"][caller])?
                || bootstrap_guard_projector::is_dispatch(&program.tables["functions"][caller])?
            {
                let catalog = catalogs.interfaces.get(caller)
                    .ok_or_else(|| validation("missing exact row-projector binding catalog"))?;
                *references = bootstrap_row_projector::select_bindings(package, catalog, std::mem::take(references))?
                    .into_iter().collect();
            } else if !references.is_empty()
                && launch_arguments::checked_row(package, &program.tables["functions"][caller])?
                    .is_some_and(|(_, entry)| entry.frame().is_some())
            {
                let catalog = catalogs.interfaces.get(caller)
                    .ok_or_else(|| validation("missing exact startup frame binding catalog"))?;
                *references = std::mem::take(references).into_iter()
                    .map(|call| launch_arguments::select_frame(package, catalog, call))
                    .collect::<Result<_>>()?;
            }
        }
        for (caller, call) in calls.iter().flat_map(|(id, edges)| edges.iter().map(move |edge| (id, edge))) {
            if let Some(callee) = package.tables["functions"].get(&call.callee_impl_hash) {
                if call.binding.is_none() {
                    let row = &program.tables["functions"][caller];
                    let (arch, os) = llmlang_spg::target_scope(row).map_err(validation)?;
                    if llmlang_spg::source_member(arch, os) {
                        // Reconstruct the exact typed edge, including the local
                        // same-member scanner and both contract identities.
                        let signature = package.function_signature(row).map_err(validation)?;
                        if token_guard::source_scanner_call(package, row)?.as_ref() != Some(call)
                            && !validator_member::calls(package, row)?.is_some_and(|calls| calls.contains(call))
                            && !frame_layout::checked_row(package, row)?.is_some_and(|layout| layout.contains(call))
                            && !bootstrap_byte_emitter::row_calls(package, row, &signature)?
                                .is_some_and(|calls| calls.emitter.direct().contains(call))
                        {
                            return Err(validation("unsupported source direct call"));
                        }
                    } else {
                        native::check_direct_target(callee)?;
                    }
                }
                let signature = package.function_signature(callee).map_err(validation)?;
                if native::generic_arithmetic(package, callee, &signature.typed).is_some() {
                    return Err(validation("generic checked arithmetic calls require a package binding"));
                }
                if native::requires_unsafe_call(&package.manifest.language_version, &signature.typed, callee)
                    && !dependency_upgrade::callbacks::identity_edge(package, caller, call, callee)?
                {
                    return Err(validation("calls to unsafe functions require an unsafe block"));
                }
                if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
                    && !hosted::covers(&program.tables["functions"][caller])
                    && !(call.binding.is_none() && signature.callable_kind() == llmlang_spg::CallableKind::Async
                        && unified_computation::awaits(package, &program.tables["functions"][caller],
                            &call.callee_impl_hash, &call.required_contract_hash)?)
                {
                    return Err(validation("checked scalar calls require a synchronous function or an exact direct await"));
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
                let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(implementation, row)
                    .map_err(validation)?;
                let prototype = llmlang_spg::function_signature_text(&signature.typed).ok();
                if prototype.is_some_and(|prototype| {
                    prototype == llmlang_spg::canonical_ast::guard_projector::DISPATCH_SIGNATURE
                        || prototype == llmlang_spg::canonical_ast::command_rewrite::MULTI_SIGNATURE
                        || prototype == llmlang_spg::named_function_text::ROW_PROJECTOR_SIGNATURE
                }) {
                    if let Some(text) = &function.named_text {
                        if let Some(links) = text.command_links().map_err(validation)? {
                            bootstrap_command_lowering::check_links(
                                &self.dependency_packages(program)?, &links,
                            )?;
                        }
                    }
                }
                if row["canonical_body"]["body"]["kind"] == llmlang_spg::canonical_ast::byte_program::KIND {
                    let catalog = catalogs.interfaces.get(implementation)
                        .ok_or_else(|| validation("missing byte program binding catalog"))?;
                    if !native::slice_len_is_intrinsic(&package.manifest.language_version, catalog) {
                        return Err(validation("byte program requires intrinsic slice length"));
                    }
                }
                if llmlang_spg::canonical_ast::utf8_transfer::signature(&signature) {
                    let catalog = catalogs.interfaces.get(implementation)
                        .ok_or_else(|| validation("missing standalone UTF-8 binding catalog"))?;
                    utf8_transfer::check_intrinsic(package, catalog)?;
                }
                if let Some(op) = byte_output::Operation::decode(&row["canonical_body"]) {
                    let catalog = catalogs.interfaces.get(implementation).ok_or_else(|| validation("missing bounded output catalog"))?;
                    byte_output::intrinsics(package, catalog, op)?;
                }
                if llmlang_spg::named_function_text::owned_cursor::signature(&signature) {
                    let catalog = catalogs.interfaces.get(implementation)
                        .ok_or_else(|| validation("missing byte cursor binding catalog"))?;
                    let op = owned_cursor::check_row(package, row, &signature)?;
                    owned_cursor::check_intrinsics(package, catalog, &op)?;
                }
                if fallible_copy::covers(&signature.typed) {
                    let catalog = catalogs.interfaces.get(implementation)
                        .ok_or_else(|| validation("missing byte copy binding catalog"))?;
                    fallible_copy::check_intrinsics(package, catalog)?;
                }
                if llmlang_spg::named_function_text::byte_reservation_signature(&signature) {
                    let catalog = catalogs.interfaces.get(implementation)
                        .ok_or_else(|| validation("missing fallible byte reservation binding catalog"))?;
                    byte_reservation::check_intrinsic(package, catalog)?;
                }
                if unified_source::is_empty_sequence(row) && !catalogs.interfaces.get(implementation).is_some_and(|catalog| {
                    native::slice_len_is_intrinsic(&package.manifest.language_version, catalog)
                }) {
                    return Err(validation("generic sequence observation requires intrinsic slice length"));
                }
                if unified_source::is_vector_clone(row) {
                    unified_source::vector_clone_call(row, &self.dependency_packages(program)?)?;
                } else if decimal_text::applies(row) {
                    let (_, trap) = decimal_text::checked_row(package, row)?;
                    decimal_text::verify_trap(trap, &self.dependency_packages(program)?)?;
                } else if owned_c_string::covers(row) {
                    let (_, trap) = owned_c_string::checked_row(package, row)?;
                    decimal_text::verify_trap(trap, &self.dependency_packages(program)?)?;
                } else if owned_text::form(row).is_some() {
                    if let Some(trap) = owned_text::checked_row(package, row)?.2 {
                        decimal_text::verify_trap(trap, &self.dependency_packages(program)?)?;
                    }
                }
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
        let mut scoped_records = BTreeMap::<_, BTreeSet<&str>>::new();
        for caller in package_calls.keys() {
            let row = &program.tables["functions"][caller];
            if sum_call::covers(row) || shared_forward::covers(row) || shared_call::covers(row) {
                let scope = llmlang_spg::target_scope(row).map_err(validation)?;
                if !llmlang_spg::valid_binding_target(scope.0, scope.1) {
                    return Err(validation("package calls require a registered native scope"));
                }
                for target in sum_call::targets(scope) {
                    scoped_records.entry(target).or_default().insert(caller);
                }
            } else if record_call::covers(row)
                || row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::nominal::KIND
            {
                scoped_records.entry(native::LINUX_X86_64).or_default().insert(caller);
            } else {
                continue;
            }
            if calls.get(caller).is_some_and(|edges| !edges.is_empty()) {
                return Err(validation("unexpected additional calls in record forward"));
            }
        }
        for (target, records) in scoped_records {
            let members = publication::verification_members(self, program, target, &records)?;
            let providers = if records.iter().any(|id| shared_call::covers(&program.tables["functions"][*id])) {
                self.selected_providers(&members)?
            } else { BTreeMap::new() };
            let bindings = native::CallBindings {
                package_links: members.links, dependent_bindings: members.dependent_bindings, ..Default::default()
            };
            for caller in records {
                let row = &program.tables["functions"][caller];
                let edge = if shared_call::covers(row) {
                    shared_call::instance(&local, row)?.select(caller, target, &bindings, &providers)?
                } else if shared_forward::covers(row) {
                    shared_forward::select(package, row, &bindings, target)?
                } else if structural_result::nominal::external(row)?.is_some() {
                    structural_result::nominal::select(package, row, &bindings)?.pop()
                        .ok_or_else(|| validation("missing selected enum call"))?
                } else {
                    record_call::lower(package, row, &bindings, target)?.call
                };
                // Each target retains its own compatibility edge. Only checked
                // shared leaves can share a replay across distinct implementations.
                let edges = calls.entry(caller.to_owned()).or_default();
                if edges.iter().any(|prior| prior.callee_impl_hash != edge.callee_impl_hash
                    && !(shared_forward::covers(row) && shared_forward::same_leaf(
                        &package.tables["functions"], &prior.callee_impl_hash, &edge.callee_impl_hash,
                    )))
                {
                    return Err(validation("generic package binding varies across the caller scope"));
                }
                if !edges.insert(edge) {
                    return Err(validation("duplicate target in record forward"));
                }
            }
        }
        // These edges are explicitly unsafe and are admitted only by the
        // typed tail checker. Keep the ordinary scalar guard above intact.
        let tails = package_calls.keys().filter(|id| foreign_tail::covers(&program.tables["functions"][*id]))
            .map(String::as_str).collect::<BTreeSet<_>>();
        if !tails.is_empty() {
            let target = native::LINUX_X86_64;
            let members = publication::verification_members(self, program, target, &tails)?;
            let bindings = native::CallBindings {
                package_links: members.links, dependent_bindings: members.dependent_bindings, ..Default::default()
            };
            for caller in tails {
                let (_, edges) = foreign_tail::lower(package, &program.tables["functions"][caller], &bindings, target)?;
                let direct = edges.iter().filter(|edge| edge.binding.is_none()).cloned().collect::<BTreeSet<_>>();
                if calls.insert(caller.into(), edges).unwrap_or_default() != direct {
                    return Err(validation("unexpected additional calls in foreign tail"));
                }
            }
        }
        // Hosted entries bind all call obligations to the checked source
        // and native query below. Do not also emit ordinary scalar edges.
        let mut hosted = BTreeMap::new();
        for caller in package_calls.keys() {
            if program.tables["functions"][caller]["canonical_body"]["body"]["kind"] == "stdio_entry" {
                hosted.insert(caller, calls.remove(caller).unwrap_or_default());
            }
        }
        let mut rows = obligations::rows(package, &calls)?;
        let mut seeks = Vec::new();
        for (implementation, row) in &program.tables["functions"] {
            if let Some(operation) = llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&row["canonical_body"]) {
                let plan = bootstrap_stdio_forward::Plan::derive(self, program, implementation, row)?;
                use llmlang_spg::canonical_ast::bootstrap_stdio_forward::Operation;
                match operation {
                    Operation::Read => { plan.read_proof()?; }
                    Operation::WriteAll => { plan.write_proof()?; }
                    Operation::Stdin | Operation::Stdout => { plan.acquisition_proof()?; }
                }
                let (key, obligation) = plan.obligation(&local.manifest)?;
                if rows.insert(key, obligation).is_some() {
                    return Err(validation("duplicated exact bootstrap stdio caller obligation"));
                }
            }
            if errno_adapter::covers(row) {
                let plan = errno_adapter::derive(self, program, implementation, row, false)?;
                rows.extend(plan.edges);
            }
            if row["canonical_body"]["body"]["kind"] == "literal_write_loop" {
                let plan = write_loop::derive(self, program, implementation, row)?;
                let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing literal write contract"))?;
                let (key, obligation) = plan.obligation(&local, implementation, contract)?;
                rows.insert(key, obligation);
            }
            if row["canonical_body"]["body"]["kind"] == "stdio_entry" {
                let plan = stdio_entry::derive(self, program, implementation, row)?;
                let direct = plan.calls.iter().filter(|edge| edge.binding.is_none()).cloned().collect::<BTreeSet<_>>();
                if hosted.get(implementation) != Some(&direct) {
                    return Err(validation("hosted local calls disagree with the canonical source"));
                }
                let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing hosted stdio contract"))?;
                rows.extend(plan.obligations(&local, implementation, contract)?);
            }
            if let Some(looping) = memory_read::kind(row) {
                memory_read::validate(&program.name, &local, row, &Self::native_catalog(program)?)?;
                if looping {
                    let (key, edge) = memory_read::obligation(&local, implementation, row)?;
                    rows.insert(key, edge);
                }
            }
            if llmlang_spg::canonical_ast::file_write_all::FileWriteAll::covers(row) {
                let plan = write_all::derive(self, program, implementation, row)?;
                let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing File write_all contract"))?;
                let (key, obligation) = plan.obligation(&local, implementation, contract)?;
                rows.insert(key, obligation);
            }
            if llmlang_spg::canonical_ast::file_transfer::Mode::from_body(&row["canonical_body"]).is_some() {
                let transfer = read_prefix::derive(self, program, implementation, row)?;
                let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing File transfer contract"))?;
                let (key, obligation) = transfer.obligation(&local, implementation, contract)?;
                rows.insert(key, obligation);
            }
            if row["canonical_body"]["body"]["kind"] == "file_acquisition" {
                let call = native_resource::stdio_shape::acquisition_call(self, program, &local, implementation, row)?;
                let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing acquisition contract"))?;
                let (key, obligation) = obligations::compatibility_row(&local.manifest, implementation, contract,
                    &call.required_contract_hash, &call)?;
                rows.insert(key, obligation);
            }
            if row["canonical_body"]["body"]["kind"] == "file_close" {
                let candidate = llmlang_spg::semantic_identity::SemanticFunction::from_row(implementation, row)
                    .map_err(validation)?;
                let plan = native_resource::affine::owned_close::derive(self, program, candidate)?;
                let (key, obligation) = plan.obligation()?;
                rows.insert(key, obligation);
            }
            if row["canonical_body"]["body"]["kind"] == "file_seek" {
                seeks.push((implementation, row));
            }
            if row["canonical_body"]["body"]["kind"] == "file_open" {
                let plan = file_open_native::derive(self, program, implementation, row, false)?;
                rows.extend(plan.obligations);
            }
            if let Some((replay, _)) = native_resource::stdio_shape::replay_staged(self, program, &local, implementation, row)? {
                let obligation = &replay["provider"]["call_compatibility"]["row"];
                let id = obligation["obligation_hash"].as_str()
                    .ok_or_else(|| validation("missing staged File release obligation identity"))?;
                rows.insert(id.into(), obligation.clone());
            }
        }
        if !seeks.is_empty() {
            // Edits clear the old call rows before re-derivation. Check seek
            // against an overlay containing the freshly derived cleanup row.
            let mut overlay = program.clone();
            obligations::replace(&mut overlay.tables, rows.clone());
            for (implementation, row) in seeks {
                let input = file_seek_native::admission::AdmissionInput::derive_row(
                    self, &overlay, implementation, row,
                )?;
                let (key, obligation) = input.obligation()?;
                rows.insert(key.to_owned(), obligation.clone());
            }
        }
        Ok(rows)
    }

    fn exact_call_rows(&self, program: &Program, package: &Package) -> Result<BTreeMap<String, Value>> {
        use llmlang_spg::CallableKind;

        let mut linked = package.clone();
        linked.manifest.dependencies.clear();
        let graph = Graph::from_linked_package(&linked, Some(&program.name)).map_err(validation)?;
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
        run_timing::measure("storage", "generator input digest", || {
            Self::selected_generator_inputs(domain, program, roots, call_rows, &dependencies)
        })
    }

    fn selected_generator_inputs(
        domain: &str, program: &Program, roots: Option<&BTreeSet<&str>>,
        call_rows: Option<&Rows>, dependencies: &BTreeMap<String, &Program>,
    ) -> Result<String> {
        let tables = program.tables.iter().filter(|(table, _)| {
            !matches!(table.as_str(), "verification_runs" | "verification_obligations")
        }).collect::<BTreeMap<_, _>>();
        let calls = call_rows.map(|rows| rows.values()
            .filter(|row| row["kind"] == "call_compatibility").collect::<Vec<_>>());
        if program.unified {
            let providers = dependencies.values().map(|provider| {
                Ok((&provider.name, provider.publication_inputs()?))
            }).collect::<Result<BTreeMap<_, _>>>()?;
            return hash(&(domain, &program.name, &program.manifest, &program.selection,
                roots, tables, calls, providers));
        }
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
        self.backend_with_native_cleanup(action, program, package, roots, None, None, None, false, None, None)
    }

    fn backend_with_native_cleanup(
        &self,
        action: &str,
        program: &Program,
        package: &Package,
        roots: Option<&BTreeSet<&str>>,
        cleanup: Option<native::cleanup_verification::Emission<'_>>,
        selected: Option<&BTreeMap<String, &Program>>,
        native_context: Option<&Value>,
        linux_executable: bool,
        fresh: Option<&verification_runs::Fresh>,
        workspace: Option<&Workspace>,
    ) -> Result<Value> {
        let stats = (action == "verify" && !cache_stats::active() && cache_stats::journal_enabled())
            .then(cache_stats::Scope::start);
        let _trace = stats.as_ref().map(|_| ci_trace::Scope::start(None));
        let (domain, step) = if action == "verify" {
            ("llmlang-backend-obligation-input/v1", "workspace obligations")
        } else {
            ("llmlang-backend-validation-input/v1", "workspace validation obligations")
        };
        // A scoped native build has already selected the reachable graph.
        // Re-opening all declared slots here would invalidate target isolation.
        let resolved;
        let dependencies = match selected {
            Some(dependencies) => dependencies,
            None => {
                resolved = self.dependency_packages(program)?;
                &resolved
            }
        };
        let key = Self::selected_generator_inputs(domain, program, roots,
            Some(&package.tables["verification_obligations"]), dependencies)?;
        // The build's proof context is tied to the selected bytes and ABI.
        // Workspace verification and historical inputs retain their original keys.
        let key = match native_context {
            Some(context) => hash(&("llmlang-native-verification-input/v1", key, context))?,
            None => key,
        };
        let regenerate = fresh.is_some() || action == "verify" && !self.active_policies.is_empty();
        let generate = || run_timing::measure("generator", step, || {
            if regenerate {
                self.prepare_with_conditions(action, program, package, roots, dependencies, false,
                    &proof_derivations::Derivations::uncached())
            } else {
                self.prepare_selected_backend(action, program, package, roots, dependencies, false)
            }
        });
        let plan = if regenerate {
            // Regenerate the typed checks even when the candidate is unchanged.
            std::sync::Arc::new(generate()?)
        } else {
            self.verification_plans.get_or_generate(key.clone(), generate)?
        };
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
        // Scoped output proof: retain every native gate. Only offer a proof
        // for a freshly generated owner query, with no foreign context and
        // the exact selected provider projection. No state or verdict reuse.
        let scoped_certificates = if linux_executable && program.unified && native_context.is_none()
            && selected.is_some() && roots.is_some() && action == "verify"
            && !plan.sequence_checks.is_empty()
        {
            let previous = verification_runs::PreviousCertificates::for_output(self, program, dependencies);
            if previous.is_some() || std::iter::once(program).chain(dependencies.values().copied())
                .any(|p| p.tables["verification_runs"].values().any(|r| r.get("certificate").is_some()))
            {
                let mut history = verification_runs::History::selected_output(
                    self, program, dependencies, package, &plan.sequence_checks,
                )?;
                history.previous = previous;
                Some(history)
            } else {
                None
            }
        } else {
            None
        };
        // A target build must never open unrelated catalog slots. Only a local
        // protocol row with this exact selected projection is a reuse candidate.
        let scoped = (action == "verify" && roots.is_some() && plan.request["managed_region_jobs"]
            .as_array().is_some_and(|jobs| jobs.iter().any(|j| j.get("protocol").is_some())))
            .then(|| verification_runs::History::selected(self, program, dependencies)).transpose()?;
        let policy_owner = (action == "verify" && native_context.is_none()
            && selected.is_none() && self.active_policies.selected(program).is_some()).then_some(program);
        let result = self.check_plan_in_context(action, &plan, package, history_program.or(policy_owner).map(|p| (p, fresh, workspace)),
            &unsupported, native_context, scoped_certificates.as_ref(), scoped.as_ref())
            .map(|mut reply| {
                if let Some(context) = native_context {
                    reply["verification_context"] = context.clone();
                }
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
        self.prepare_selected_backend(action, program, package, roots, &self.dependency_packages(program)?, false)
    }

    fn prepare_selected_backend(
        &self,
        action: &str,
        program: &Program,
        package: &Package,
        roots: Option<&BTreeSet<&str>>,
        dependencies: &BTreeMap<String, &Program>,
        prove_provider_roots: bool,
    ) -> Result<VerificationPlan> {
        self.prepare_with_conditions(action, program, package, roots, dependencies, prove_provider_roots,
            &self.sequence_conditions)
    }

    fn prepare_with_conditions(
        &self, action: &str, program: &Program, package: &Package,
        roots: Option<&BTreeSet<&str>>, dependencies: &BTreeMap<String, &Program>,
        prove_provider_roots: bool, conditions_cache: &proof_derivations::Derivations<String>,
    ) -> Result<VerificationPlan> {
        // The named compositions retain the abort requirement. Resolve the
        // selected wrapper in the linked proof view, where its implementation
        // and its admission evidence are available together.
        let mut abort_calls = obligations::CallsByCaller::new();
        let mut source_abort = BTreeMap::new();
        if action == "verify" {
            for (identity, row) in &program.tables["functions"] {
                if roots.is_some_and(|roots| !roots.contains(identity.as_str())) {
                    continue;
                }
                let trap = if unified_source::is_vector_clone(row) {
                    let call = unified_source::vector_clone_call(row, dependencies)?;
                    let (arch, os) = llmlang_spg::target_scope(row).map_err(validation)?;
                    if llmlang_spg::source_member(arch, os) {
                        let requirement = unified_source::vector_clone_trap(row)?;
                        let builtin = dependencies.values().find(|p| p.name == requirement.package_slot)
                            .ok_or_else(|| validation("missing source builtin"))?;
                        source_abort.insert(identity.clone(), dependency_upgrade::source_abort(
                            program, identity, &requirement, builtin, &call.callee_impl_hash, os,
                        )?);
                        None
                    } else {
                        Some(call)
                    }
                } else if decimal_text::applies(row) {
                    let (_, trap) = decimal_text::checked_row(package, row)?;
                    Some(decimal_text::verify_trap(trap, dependencies)?)
                } else if owned_text::form(row).is_some() {
                    owned_text::checked_row(package, row)?.2
                        .map(|trap| decimal_text::verify_trap(trap, dependencies)).transpose()?
                } else if owned_c_string::covers(row) {
                    let (_, trap) = owned_c_string::checked_row(package, row)?;
                    Some(decimal_text::verify_trap(trap, dependencies)?)
                } else {
                    None
                };
                if let Some(trap) = trap {
                    abort_calls.insert(identity.clone(), BTreeSet::from([trap]));
                }
            }
            // Imported C strings also need the abort edge for their overflow
            // branch. Resolve it in the original owner's pinned imports.
            for (hash, row) in &package.tables["functions"] {
                if !owned_c_string::covers(row) || program.tables["functions"].contains_key(hash) {
                    continue;
                }
                let source = unified_source::source_owner(program, dependencies, hash, row)?
                    .ok_or_else(|| validation("missing imported C-string owner"))?;
                let (_, trap) = owned_c_string::checked_row(&source, row)?;
                let owner = dependencies.values().find(|owner| owner.tables["functions"].contains_key(hash))
                    .ok_or_else(|| validation("missing imported C-string program"))?;
                let selected = self.dependency_packages(owner)?;
                let call = decimal_text::verify_trap(trap, &selected)?;
                if !package.tables["functions"].contains_key(&call.callee_impl_hash) {
                    return Err(validation("missing linked C-string trap"));
                }
                abort_calls.insert(hash.clone(), BTreeSet::from([call]));
            }
        }
        let abort_proof_view = if abort_calls.is_empty() {
            None
        } else {
            let mut view = package.clone();
            view.tables.get_mut("verification_obligations").expect("obligation table")
                .extend(obligations::rows(package, &abort_calls)?);
            Some(view)
        };
        let package = abort_proof_view.as_ref().unwrap_or(package);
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
        if program.unified {
            for slot in program.tables["static_variables"].values() {
                let (initializer, _) = llmlang_spg::structure_layout::static_call(
                    slot["canonical_initializer"].as_str().ok_or_else(|| validation("missing static initializer"))?,
                ).map_err(validation)?;
                if !program.tables["functions"].contains_key(initializer) {
                    return Err(validation("missing local static initializer"));
                }
                pending.push(initializer);
            }
        }
        let mut checked = BTreeSet::new();
        while let Some(hash) = pending.pop() {
            if checked.insert(hash) {
                pending.extend(edges.get(hash).into_iter().flatten().copied());
            }
        }
        let reachable = checked.clone();
        let mut managed_region_jobs = Vec::new();
        let mut managed_observations = Vec::new();
        for hash in &checked {
            let row = &package.tables["functions"][*hash];
            if native_region::transaction::matches(row) {
                let context = native_region::transaction::check(package, row)?.1;
                if action == "verify" {
                    managed_region_jobs.push(native_region::protocol::job(package, row, &context)?);
                }
                managed_observations.push(context);
            }
            if native_region::observes(row) {
                managed_observations.push(native_region::observation(package, row)?.1);
            }
        }
        let layout_sizes = layout_size::plans(self, program, dependencies,
            checked.iter().map(|&id| (id, &package.tables["functions"][id])), native::LINUX_X86_64)?;
        let obligations = verification_report::behavioral_checks(package, &checked);
        // Case rules may never disappear into a non-scalar proof route.
        let case_contracts: BTreeSet<_> = package.tables["contract_rules"].values()
            .filter(|rule| rule["kind"] == "function_case")
            .filter_map(|rule| rule["contract_hash"].as_str()).collect();
        let mut case_providers = BTreeSet::new();
        let mut record_providers = BTreeMap::new();
        if !case_contracts.is_empty() {
            for (&provider, checks) in &obligations {
                if checks.iter().any(|c| c["kind"] != "callee_precondition"
                    && c["contract_hash"].as_str().is_some_and(|id| case_contracts.contains(id))) {
                    let row = &package.tables["functions"][provider];
                    let signature = package.function_signature(row).map_err(validation)?.typed;
                    if record_case::covers(&signature) {
                        record_providers.insert(provider, signature);
                    }
                    if !unified_source::is_unified_row(package, row) || native_region::unified(row)
                        || (!record_providers.contains_key(provider) && scalar_source::proof_signature(package, row).is_err()
                            && !structural_result::proof::signature(package, row)?
                                .is_some_and(|s| structural_result::concrete_sum(row, &s))) {
                        return Err(validation("function_case requires a pure scalar, concrete sum or record implementation"));
                    }
                    case_providers.insert(provider);
                }
            }
        }
        let generic_providers = generic_arithmetic::providers(package, &checked)?;
        let mut floating_jobs = Vec::new();
        let mut portable_scalar_bodies = BTreeMap::new();
        let mut state_compatibility_jobs = Vec::new();
        let mut state_composition = Value::Null;
        let mut state_construction_jobs = Vec::new();
        let mut record_result_jobs = Vec::new();
        let mut state_mutation_jobs = Vec::new();
        let mut concurrency_jobs = Vec::new();
        let mut sequence_checks = Vec::new();
        let mut index_subjects = BTreeSet::new();
        let mut owner_roots = BTreeMap::new();
        let mut pointer_origin_checks = Vec::new();
        let mut unsupported = Vec::new();
        let mut no_behavioral_obligations = Vec::new();
        let mut boundaries = primitive_contracts::Boundaries::default();
        let mut syscalls = syscall_contracts::Boundaries::default();
        let mut syscall_checks = Vec::new();
        let mut ordinary_transfers = BTreeMap::new();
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
            let catalogs = self.selected_catalogs_for(program, dependencies, |id| checked.contains(id))?;
            boundaries =
                primitive_contracts::resolve(package, &checked, &edges, native::LINUX_X86_64)?;
            boundaries.source_abort = source_abort;
            unsupported.append(&mut boundaries.missing);
            ordinary_transfers = self.review_scoped_transfers(program, package, &checked, &boundaries.rows)?;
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
                let Some(destination) = read_prefix::destination(rules.copied()) else {
                    continue;
                };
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
                if let Some(proof) = read_prefix::check(package, row, destination, profile, foreign_read)? {
                    let (len, result, index) = read_prefix::SUFFIX_WITNESS;
                    if profile == ResourceProfile::LinuxFileDescriptor
                        && matches!(proof, read_prefix::Proof::WritesSuffix { .. })
                        && !syscalls.read_preserves_byte(read_id, len, result, index)
                    {
                        continue;
                    }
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
                let graph = Graph::from_linked_package(&linked, Some(&program.name)).map_err(validation)?;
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
            let mut checked_file_transfers = BTreeMap::new();
            for &hash in &checked {
                let row = &package.tables["functions"][hash];
                if llmlang_spg::canonical_ast::file_transfer::Mode::from_body(&row["canonical_body"]).is_none() {
                    continue;
                }
                let mut owners = std::iter::once(program).chain(dependencies.values().copied())
                    .filter(|owner| owner.tables["functions"].contains_key(hash));
                let owner = owners.next().ok_or_else(|| validation("missing File transfer proof owner"))?;
                if owners.next().is_some() { return Err(validation("ambiguous File transfer proof owner")); }
                checked_file_transfers.insert(hash, read_prefix::replay_staged(self, owner, hash, row)?);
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
                    // Checked File transfers borrow their receiver for the whole body.
                    // They cannot construct, move or implicitly dispose of that File.
                    if (cleanup_scope.contains(hash) && !prefix_proofs.contains_key(hash)
                        && !checked_file_transfers.contains_key(hash)) || !checks.is_empty()
                    {
                        let row = &package.tables["functions"][hash];
                        let signature = package.function_signature(row).map_err(validation)?;
                        let mut records = native_record::Reachable::default();
                        records.add_signature(&signature.typed);
                        if let Some(source) = row["canonical_body"].as_str() {
                            records.add_source(source)?;
                        }
                        for structure in records.cleanup_records(package)? {
                            if checks.is_empty() && file_buffer::transferred_or_borrowed(
                                self, program, dependencies, &edges, hash, &structure, row,
                            )? { continue; }
                            if let Some(edge) = hosted::frame_release(package, row)? {
                                if parent_record::frame_operations(&edge).any(|op| op["struct_impl_hash"] == structure
                                    && op["callee_impl_hash"].as_str().is_some_and(|id|
                                        checked.contains(id) && obligations.contains_key(id)))
                                    && obligations.contains_key(hash)
                                {
                                    continue;
                                }
                            }
                            // These two projections validate their closed cleanup
                            // obligations below. All other implicit drops stay unsupported.
                            if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parent_record::KIND
                                || (row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::record_mutation::KIND
                                    && signature.typed["parameters"][0]["name"] == "self"
                                    && record_mutation::checked(package, row)?.1["cleanup_provider"] == true)
                            {
                                continue;
                            }
                            let carries = |job: &Value| {
                                let op = &job["transfer_release"]["selected"];
                                op["struct_impl_hash"] == structure
                                    && op["callee_impl_hash"].as_str().is_some_and(|pin| checked.contains(pin))
                            };
                            if record_call::covers(row) && record_call::checked(package, row)?.jobs.iter().any(carries) {
                                continue;
                            }
                            if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::record_mutation::KIND {
                                let (_, job) = record_mutation::checked(package, row)?;
                                if carries(&job) { continue; }
                                if job["selected_cleanups"].as_array().is_some_and(|sequence|
                                    sequence.iter().any(|op| op["struct_impl_hash"] == structure)
                                    && sequence.iter().all(|op| op["callee_impl_hash"].as_str().is_some_and(|pin| checked.contains(pin))))
                                {
                                    continue;
                                }
                            }
                            state_checks.insert(hash);
                            let mut refusal = json!({
                                "kind": "structure_cleanup", "implementation_hash": hash,
                                "struct_impl_hash": structure,
                                "reason": "the verifier cannot model implicit structure cleanup",
                            });
                            if checks.is_empty() && !boundaries.dependencies.contains_key(hash)
                            {
                                if let Some(roles) = obligations.get(hash) {
                                    match owner_scope::plan(package, hash, &structure, roles, &catalogs,
                                        &self.native_owners(program, package)?) {
                                        Some(owner_scope::Plan::Checked(jobs)) => {
                                            sequence_checks.extend(jobs);
                                            owner_roots.insert(hash.to_owned(), structure.clone());
                                            continue;
                                        }
                                        Some(owner_scope::Plan::Counterexample(proof)) => {
                                            refusal["owner_counterexample"] = proof;
                                            refusal["reason"] = json!("a local owner remains live at the inner scope exit");
                                        }
                                        None => {}
                                    }
                                }
                            }
                            unsupported.push(refusal);
                        }
                    }
                    if !checks.is_empty() {
                        state_checks.insert(hash);
                        let row = &package.tables["functions"][hash];
                        // Whole transfers may select, wrap or propagate a
                        // payload but cannot construct or modify a record.
                        // The case proof checks every active invariant.
                        if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::record_sum::KIND
                            && record_providers.contains_key(hash)
                            && checks.iter().all(|check| check["rule_kind"] == "invariant")
                            && llmlang_spg::named_function_text::record_sum::whole_transfer(&row["canonical_body"]).map_err(validation)?
                            && structural_result::checked_row(package, row)?.is_some()
                        {
                            modeled.push((hash, checks));
                            continue;
                        }
                        if let Some(edge) = hosted::frame_release(package, row)? {
                            // No access to a field is expressible in this grammar.
                            // Preserve the input invariant by identity up to the
                            // one transfer or the independently checked release.
                            if !obligations.contains_key(hash) || checks.iter().any(|c|
                                c["rule_kind"] != "invariant" || !parent_record::frame_operations(&edge).any(|op|
                                    c["struct_impl_hash"] == op["struct_impl_hash"] && c["contract_hash"] == op["invariant_contract"]))
                            { return Err(validation("unsupported hosted state obligation")); }
                            let body = &row["canonical_body"]["body"];
                            if body["mode"] == "driver" {
                                let worker = completion::owner_worker(body)?;
                                let catalog = catalogs.interfaces.get(hash).ok_or_else(|| validation("missing frame catalog"))?;
                                let binding = hosted::worker_binding(catalog, worker)?;
                                let (_, id) = binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
                                if !checked.contains(id) || !obligations.contains_key(id) || hosted::frame_release(package, &package.tables["functions"][id])? != Some(edge) {
                                    return Err(validation("missing transferred frame proof"));
                                }
                                modeled_calls.entry(hash).or_default().insert((id.to_owned(), binding.pin.required_contract_hash.clone()));
                            }
                            modeled.push((hash, checks));
                            continue;
                        }
                        if record_call::covers(row) {
                            let call = record_call::checked(package, row)?;
                            if call.jobs.iter().any(|j| j["mutation"]["whole_value"] == true || j.get("immutable_exits").is_some() || j.get("loan_update").is_some())
                                && !checked.contains(call.call.callee_impl_hash.as_str())
                            {
                                return Err(validation("missing whole record provider proof scope"));
                            }
                            modeled_calls.entry(hash).or_default().insert((
                                call.call.callee_impl_hash, call.call.required_contract_hash,
                            ));
                            state_mutation_jobs.extend(call.jobs);
                            modeled.push((hash, checks));
                            continue;
                        }
                        if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parent_record::KIND {
                            let jobs=parent_record::checked(package, row)?.1;
                            for call in parent_record::scalar_calls(row)? {
                                if !checked.contains(call.callee_impl_hash.as_str()) {
                                    return Err(validation("missing projected scalar provider proof scope"));
                                }
                                modeled_calls.entry(hash).or_default().insert((
                                    call.callee_impl_hash,call.required_contract_hash));
                            }
                            if let Some(factory) = parent_record::factory(row)? {
                                if !checked.contains(factory.call.callee_impl_hash.as_str()) {
                                    return Err(validation("missing parent factory proof scope"));
                                }
                                modeled_calls.entry(hash).or_default().insert((
                                    factory.call.callee_impl_hash, factory.call.required_contract_hash,
                                ));
                            }
                            for cleanup in jobs.first().and_then(|j| j["cleanup_sequence"].as_array()).into_iter().flatten() {
                                if !cleanup["callee_impl_hash"].as_str().is_some_and(|pin| checked.contains(pin)) {
                                    return Err(validation("missing selected parent cleanup proof scope"));
                                }
                            }
                            state_construction_jobs.extend(jobs);
                            modeled.push((hash, checks));
                            continue;
                        }
                        if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::record_mutation::KIND {
                            let (_, mut job) = record_mutation::checked(package, row)?;
                            job["implementation_hash"] = json!(hash);
                            state_mutation_jobs.push(job);
                            modeled.push((hash, checks));
                            continue;
                        }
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
                                    // The replayed constructor includes an exact layout type.
                                    // Keep both pins in the state job, report and reuse key.
                                    if let Some(pin) = package.tables["functions"][hash]["named_text"]
                                        ["record_constructor_type_hash"].as_str()
                                    {
                                        let layout = package.tables["structure_types"].get(pin)
                                            .and_then(|row| row["layout_hash"].as_str())
                                            .ok_or_else(|| validation("missing invariant constructor layout"))?;
                                        job["type_hash"] = json!(pin);
                                        job["layout_hash"] = json!(layout);
                                    }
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
            let mut forwarded = BTreeSet::new();
            for (&hash, checks) in &obligations {
                if generic_providers.contains(hash) || owner_roots.contains_key(hash) {
                    continue;
                }
                let row = &package.tables["functions"][hash];
                if shared_forward::covers(row) {
                    sequence_checks.extend(shared_forward::jobs(
                        self, program, dependencies, hash, row, checks, conditions_cache, &boundaries,
                    )?);
                    forwarded.insert(hash);
                    continue;
                }
                if let Some(proof) = errno_adapter::forward::proof(package, row)? {
                    for mut check in checks.iter().cloned() {
                        if check["contract_hash"] != row["provided_contract_hash"]
                            || !matches!(check["kind"].as_str(), Some("body_conformance" | "public_refinement" | "call_refinement")) {
                            unsupported.push(check);
                            continue;
                        }
                        check["implementation_hash"] = json!(hash);
                        check["status"] = json!("PROVED_UNDER_ASSUMPTION");
                        check["predicate"] = proof["predicate"].clone();
                        check["rule_hash"] = proof["rule_hash"].clone();
                        check["public_forward"] = proof.clone();
                        syscall_checks.push(check);
                    }
                    forwarded.insert(hash);
                    continue;
                }
                if program.unified && state_checks.contains(hash)
                    && dependency_upgrade::effects::cleanup::behavioral(self, program, hash, row, checks)?
                {
                    continue;
                }
                if errno_adapter::covers(row) {
                    let mut owners = std::iter::once(program).chain(dependencies.values().copied())
                        .filter(|owner| owner.tables["functions"].contains_key(hash));
                    let owner = owners.next().ok_or_else(|| validation("missing errno proof owner"))?;
                    if owners.next().is_some() { return Err(validation("ambiguous errno proof owner")); }
                    let plan = errno_adapter::derive(self, owner, hash, row, true)?;
                    for mut check in checks.iter().cloned() {
                        if check["contract_hash"] != row["provided_contract_hash"]
                            || !matches!(check["kind"].as_str(), Some("body_conformance" | "public_refinement" | "call_refinement")) {
                            unsupported.push(check);
                            continue;
                        }
                        platform_premises.extend(proof_platform::Premise::from_check(hash, &check, proof_platform::Fact::LinuxX86_64ErrnoStorage));
                        if plan.op.syscall().is_some() {
                            platform_premises.extend(proof_platform::Premise::from_check(hash, &check, proof_platform::Fact::LinuxX86_64Syscall));
                        }
                        plan.annotate(hash, &mut check);
                        pointer_origin_checks.push(errno_adapter::origin(package, row, hash, &plan, &boundaries, check.clone())?);
                        check["status"] = json!("PROVED_UNDER_ASSUMPTION");
                        syscall_checks.push(check);
                    }
                    continue;
                }
                if let Some(read) = checked_file_transfers.get(hash) {
                    for mut check in checks.iter().cloned() {
                        if row["canonical_body"]["body"]["kind"] != "file_read" || check["contract_hash"] != row["provided_contract_hash"] {
                            unsupported.push(check);
                            continue;
                        }
                        platform_premises.extend(proof_platform::Premise::from_check(
                            hash, &check, proof_platform::Fact::LinuxX86_64Syscall));
                        check["implementation_hash"] = json!(hash);
                        check["rule_hash"] = read.evidence["rule_hash"].clone();
                        check["predicate"] = read.predicate.clone();
                        check["status"] = json!("PROVED_UNDER_ASSUMPTION");
                        check["file_read"] = read.evidence.clone();
                        syscall_checks.push(check);
                    }
                    continue;
                }
                if record_providers.contains_key(hash) {
                    // Keep universal record guarantees on the record verifier.
                    // Only concrete cases use the private equality projection.
                    for check in checks {
                        let rules = check["contract_hash"].as_str().and_then(|pin| rules_by_contract.get(pin))
                            .into_iter().flatten().copied().filter(|r| r["kind"] != "function_case").collect::<Vec<_>>();
                        if rules.is_empty() && check["kind"] != "callee_precondition" { continue; }
                        let job = record_result::job(&self.record_queries, package, hash, check, &rules)?
                            .ok_or_else(|| validation("unsupported ordinary contract on record case"))?;
                        record_result_jobs.push(job);
                    }
                    continue;
                }
                let source_owner = unified_source::source_owner(program, dependencies, hash, row)?;
                let dependencies = boundaries.dependencies.get(hash);
                if dependencies.is_none() && (portable_scalar_bodies.contains_key(hash)
                    || structural_result::proof::signature(package, row)?.is_some()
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
                    // The root construction query conjoins the guarded precondition
                    // of each occurrence before using its public postcondition.
                    if check["kind"] == "callee_precondition" && state_construction_jobs.iter().any(|job|
                        job["implementation_hash"] == hash && job["construction"]["component_path"] == json!([])
                        && job["projected_input"]["calls"].as_array().is_some_and(|calls| calls.iter().any(|call|
                            call["callee_impl_hash"] == check["callee_impl_hash"]
                            && call["required_contract_hash"] == check["contract_hash"]
                            && call["rules"].as_array().is_some_and(|rules|rules.iter().any(|rule|rule["post"] == false)))))
                    {
                        continue;
                    }
                    if hosted::covers(row) && row["canonical_body"]["body"]["mode"] != "scope" {
                        let catalog = catalogs.interfaces.get(hash)
                            .ok_or_else(|| validation("missing completion binding catalog"))?;
                        concurrency_jobs.push(completion::job(package, hash, &check, rules, &boundaries, catalog)?);
                    } else if let Some((proof, premise_kind, native_read, errno_boundary, fact)) = prefix_proofs.get(hash) {
                        platform_premises.extend(proof_platform::Premise::from_check(hash, &check, *fact));
                        if let Some(rule) = rules.first() {
                            check["implementation_hash"] = json!(hash);
                            check["rule_hash"] = rule["rule_hash"].clone();
                            check["predicate"] = rule["predicate"].clone();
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
                                    let (len, result, index) = read_prefix::SUFFIX_WITNESS;
                                    check["counterexample"] = json!({
                                        "dst_len": len, "bytes_read": result, "index": index,
                                        "value_before": u8::from(*value == 0), "value_after": value,
                                    });
                                }
                            }
                            syscall_checks.push(check);
                        }
                    } else if let Some(job) = sequence_proof::job(
                        conditions_cache,
                        source_owner.as_ref().unwrap_or(package), hash, &check, rules, &boundaries,
                        catalogs.interfaces.get(hash).map(std::sync::Arc::as_ref),
                    )? {
                        if job.get("index_proof").is_some() {
                            index_subjects.insert(hash.to_owned());
                        }
                        sequence_checks.push(job);
                    } else if let Some(job) = (dependencies.is_none() || record_call::covers(row)
                        || row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parent_record::KIND)
                        .then(|| record_result::job(&self.record_queries, package, hash, &check, rules)).transpose()?.flatten()
                    {
                        record_result_jobs.push(job);
                    } else if let Some(evidence) = pointer_origin::check(package, hash, &check, rules, &catalogs, &boundaries)? {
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
                            if let Some(query) = sequence_proof::typed_index::diagnostic(
                                package, hash, &check, rules,
                                catalogs.interfaces.get(hash).map(std::sync::Arc::as_ref),
                            ) {
                                check["typed_index"] = query;
                            }
                            if let Some(evidence) = bounded_index::check(
                                package, hash, &check, rules,
                                catalogs.interfaces.get(hash).map(std::sync::Arc::as_ref),
                            ) {
                                check["bounded_index"] = evidence;
                            }
                        }
                        unsupported.push(check);
                    }
                }
            }
            for &hash in &checked {
                let row = &package.tables["functions"][hash];
                let body = if unified_source::is_unified_row(package, row) {
                    let source = unified_source::source_owner(program, dependencies, hash, row)?;
                    unified_source::reference_ir(source.as_ref().unwrap_or(package), row)?
                } else {
                    scalar_source::body(package, row)?.into_owned()
                };
                if forwarded.contains(hash) { continue; }
                let kind = if (structural_result::calls::present(row) || structural_result::nominal::external(row)?.is_some()
                    || sum_call::covers(row) && llmlang_spg::named_function_text::sum_call::observer_call(&row["canonical_body"]))
                    && structural_result::proof::signature(package, row)?.is_some() {
                    "sum_call"
                } else if scalar_source::is_total_source(package, row)
                    || unified_source::is_total_row(package, row).unwrap_or(false)
                {
                    "total_scalar"
                } else if unified_source::is_unified_row(package, row)
                    && scalar_source::is_overflow_option(package, row) {
                    "overflow_option"
                } else if unified_source::is_unified_row(package, row)
                    && unified_source::contains_package_call(&body)
                    && scalar_source::supported_signature(package, row)
                {
                    "package_call"
                } else if scalar_source::requires_array_proof(&body) {
                    "array_bounds"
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
            // The dependency gate requires a separate body and public
            // refinement proof even when neither contract carries rules.
            if prove_provider_roots {
                pending.extend(roots.into_iter().flatten().copied());
            }
            pending.extend(record_providers.keys().copied());
            pending.extend(checked.iter().copied().filter(|id| layout_sizes.contains_key(*id)));
            // A proof can also depend on a callee whose own contract has no rules.
            while let Some(hash) = pending.pop() {
                if proof_scope.insert(hash) {
                    pending.extend(edges.get(hash).into_iter().flatten().copied());
                }
            }
            let mut frame_proofs = BTreeSet::new();
            for &hash in &checked {
                let row = &package.tables["functions"][hash];
                if vector_call::covers(row) && !vector_call::forwarding(row)? {
                    frame_proofs.insert(hash);
                    let mut job = json!({"kind":llmlang_spg::named_function_text::vector_call::KIND,
                        "implementation_hash":hash,"contract_hash":row["provided_contract_hash"]});
                    vector_call::proof(package, hash, None, catalogs.interfaces.get(hash).map(std::sync::Arc::as_ref), &mut job)?;
                    sequence_checks.push(job);
                }
                if zip_consumer::covers(row) {
                    frame_proofs.insert(hash);
                    sequence_checks.push(zip_consumer::job(package, hash, row)?);
                }
                if owned_event::covers(row) {
                    frame_proofs.insert(hash);
                    sequence_checks.push(owned_event::job(package, hash, row)?);
                }
                if iterator_chain::covers(row) {
                    frame_proofs.insert(hash);
                    sequence_checks.push(iterator_chain::job(package, hash, row)?);
                }
                if memory_read::kind(&package.tables["functions"][hash]) == Some(true) {
                    frame_proofs.insert(hash);
                    sequence_checks.push(memory_read::loop_job(package, hash, &package.tables["functions"][hash])?);
                }
                if let Some(job) = owned_byte_update::proof_job(package, &package.tables["functions"][hash])? {
                    frame_proofs.insert(hash);
                    sequence_checks.push(job);
                }
                if let Some(job) = fallible_copy::proof_job(package, &package.tables["functions"][hash])? {
                    frame_proofs.insert(hash);
                    sequence_checks.push(job);
                }
                // Parser members carry local parser lemmas. The projection
                // checker must still refuse every other unknown source form.
                let parser = parser_proof::job(package, hash, row)?;
                let frame = frame_helpers::proof_job(package, hash, row)?;
                let layout = frame_layout::proof_job(package, row)?;
                let validator = validator_member::job(package, row)?;
                if !parser.iter().chain(&frame).chain(&layout).chain(&validator).any(|job| job["source_member"].is_string()) {
                    if let Some(job) = emission_proof::job(package, hash, row)? {
                        frame_proofs.insert(hash);
                        sequence_checks.push(job);
                    }
                }
                if let Some(job) = parser {
                    frame_proofs.insert(hash);
                    sequence_checks.push(job);
                }
                if let Some(job) = frame {
                    frame_proofs.insert(hash);
                    sequence_checks.push(job);
                }
                if let Some(job) = validator {
                    frame_proofs.insert(hash);
                    sequence_checks.push(job);
                }
                if let Some(job) = layout {
                    frame_proofs.insert(hash);
                    sequence_checks.push(job);
                }
            }
            no_behavioral_obligations.extend(checked.iter().copied().filter(|hash| {
                !obligations.contains_key(hash)
                    && !frame_proofs.contains(hash)
                    && !generic_providers.contains(hash)
                    && !proof_scope.contains(hash)
                    && !state_checks.contains(hash)
                    && !boundaries.dependencies.contains_key(hash)
                    && !ordinary_transfers.contains_key(*hash)
                    && !checked_file_transfers.contains_key(*hash)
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
            for job in record_result_jobs.iter().filter(|j| j.get("public_result_call").is_some()) {
                let call = &job["public_result_call"];
                if !["body_conformance", "call_refinement"].iter().all(|kind| {
                    record_result_jobs.iter().any(|provider|
                        provider["kind"] == *kind
                        && provider["implementation_hash"] == call["callee_impl_hash"]
                        && provider["contract_hash"] == call["required_contract_hash"]
                        && provider["rule_hash"] == job["rule_hash"]
                        && provider["struct_impl_hash"] == job["struct_impl_hash"]
                        && provider.get("public_result_call").is_none())
                })
                {
                    return Err(validation("missing independent record_result provider proof"));
                }
            }
            no_solver_jobs = checked.is_empty() && generic_providers.is_empty() && floating_jobs.is_empty()
                && state_compatibility_jobs.is_empty() && state_composition.is_null()
                && state_construction_jobs.is_empty() && record_result_jobs.is_empty()
                && state_mutation_jobs.is_empty() && managed_region_jobs.is_empty()
                && concurrency_jobs.is_empty();
        }
        let mut package_declarations = Rows::new();
        let mut tables = package.tables.clone();
        tables
            .get_mut("functions")
            .unwrap()
            .retain(|id, _| checked.contains(id.as_str()));
        for hash in checked {
            let row = &package.tables["functions"][hash];
            if action == "validate" && errno_adapter::forward::proof(package, row)?.is_some() {
                if obligations.get(hash).is_none_or(|checks| checks.iter().any(|check|
                    check["contract_hash"] != row["provided_contract_hash"])) {
                    return Err(validation("errno forwarding requires identical public promises"));
                }
                tables.get_mut("functions").unwrap().remove(hash);
                continue;
            }
            if let Some(signature) = record_providers.get(hash) {
                let view = tables.get_mut("functions").unwrap().get_mut(hash).unwrap();
                record_case::project(package, row, signature, view)?;
                continue;
            }
            // Keep the source signature and immutable pins. Only the private
            // proof view expands concrete sums into scalar components.
            if let Some(signature) = structural_result::proof::signature(package, row)? {
                let view = tables.get_mut("functions").unwrap().get_mut(hash).unwrap();
                let (typed, body) = structural_result::proof::project(package, row, &signature)?;
                if sum_call::covers(row) && structural_result::observer::covers(row, &signature) {
                    if let Some(reference) = record_call::external(row)? {
                        dependency_upgrade::declare_observer(package, &reference, &mut package_declarations)?;
                    } else {
                        view["checked_observer_call"] = row["canonical_body"]["body"]["call"]["reference"].clone();
                    }
                } else if let Some(reference) = structural_result::nominal::external(row)? {
                    dependency_upgrade::declare_nominal(package, &reference, &mut package_declarations)?;
                } else {
                    dependency_upgrade::declare_calls(package, &body, &mut package_declarations)?;
                }
                if structural_result::nominal::forwarding(row) {
                    view["checked_nominal_call"] = row["canonical_body"]["body"]["operation"]["forward"]["reference"].clone();
                }
                if case_providers.contains(hash) && structural_result::concrete_sum(row, &signature)
                    && llmlang_spg::named_function_text::nominal::scalar(&signature["result"]).is_none()
                {
                    let (params, comparison) = structural_result::proof::concrete_view(package, row, &signature, true)?;
                    view["sum_comparison"] = json!({"signature":params,"body":comparison});
                }
                view["sum_source_signature"] = signature;
                view["typed_signature"] = typed;
                view["canonical_body"] = body;
                continue;
            }
            // Unified-profile rows lower through the one AST→scalar-IR
            // converter of the unified body path: the verified IR is derived
            // from the same canonical AST the compiler consumes, so the
            // verified AST is the compiled AST (plan item 038).
            let (body, premises) = if let Some(plan) = layout_sizes.get(hash) {
                plan.proof_body()
            } else if unified_source::is_unified_row(package, row) {
                // Only entries with an admitted body projection participate
                // in the scalar verifier. Keep the original signature pins.
                match scalar_source::proof_signature(package, row) {
                    Ok(_) => {
                        // The guard alone is never a scalar implementation or
                        // an effect summary. Only this private verifier view
                        // pairs it with all managed publication obligations.
                        let body = if native_region::unified(row) {
                            if action == "verify" && !managed_region_jobs.iter().any(|job| job["implementation_hash"] == hash) {
                                return Err(validation("missing guarded publication proof job"));
                            }
                            native_region::checked(package, row)?;
                            let guard = native_region::exact_guarded_result(package, row)
                                .ok_or_else(|| validation("missing guarded publication projection"))?;
                            scalar_source::lower(&guard, &package.manifest.language_version)?
                        } else {
                            unified_source::proof_ir(package, row)?
                        };
                        dependency_upgrade::declare_calls(package, &body, &mut package_declarations)?;
                        (body, Vec::new())
                    }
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
        if case_providers.iter().any(|key| !tables["functions"].contains_key(*key)) {
            return Err(validation("function_case provider missing from scalar proof scope"));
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
        if !package_declarations.is_empty() {
            tables.insert("package_declarations".into(), package_declarations);
        }
        let enums = package.tables.get("constants").into_iter().flat_map(|rows| rows.iter())
            .filter(|(_,row)| row["canonical_declaration"]["kind"] == "enum")
            .map(|(pin,row)| (pin.clone(),row["canonical_declaration"].clone()))
            .collect::<serde_json::Map<_,_>>();
        if !enums.is_empty() && tables["structures"].values().any(|row| {
            row["canonical_declaration"]["fields"].as_array().is_some_and(|fields|
                fields.iter().any(|f| f["type"].get("constant_hash").is_some()))
        }) {
            let structures = json!(tables["structures"]);
            let scope = Value::Object(enums);
            for job in state_compatibility_jobs.iter_mut().chain(&mut state_mutation_jobs)
                .chain(&mut state_construction_jobs) {
                state_solver::bind_record_enums(job, &structures, &scope)?;
            }
            if !state_composition.is_null() { state_composition["record_enums"] = scope; }
        }
        if let Some(scope) = parent_record::word_scope(package)? {
            let structures = json!(tables["structures"]);
            for job in state_compatibility_jobs.iter_mut().chain(&mut state_mutation_jobs)
                .chain(&mut state_construction_jobs) {
                state_solver::bind_record_words(job, &structures, &scope)?;
            }
            if !state_composition.is_null() { state_composition["record_words"] = scope; }
        }
        let mut request = json!({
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
        if program.unified {
            let inputs = word_verification::inputs(package, &request)?;
            if !inputs.is_empty() { request["word_inputs"] = json!(inputs); }
        }
        Ok(VerificationPlan {
            request, generic_projection, managed_observations,
            no_behavioral_obligations: no_behavioral_obligations.into_iter().map(str::to_owned).collect(),
            unsupported, primitive_boundaries: boundaries.rows,
            syscall_boundaries: syscalls.rows, syscall_checks, ordinary_transfers, sequence_checks, index_subjects, owner_roots,
            pointer_origin_checks, no_solver_jobs, platform_premises, layout_sizes,
        })
    }

    /// Replay ordinary syscall evidence from the verified workspace's graph and exact stored obligation.
    fn review_scoped_transfers(
        &self, program: &Program, package: &Package, reachable: &BTreeSet<&str>, primitive_boundaries: &[Value],
    ) -> Result<BTreeMap<String, Value>> {
        let mut requirements = BTreeMap::new();
        for (implementation, row) in &program.tables["functions"] {
            if reachable.contains(implementation.as_str()) {
                if let Some(reference) = dependent_syscall::scoped_requirement(&row["canonical_body"])? {
                    requirements.insert(implementation.as_str(), reference);
                }
            }
        }
        if requirements.is_empty() {
            return Ok(BTreeMap::new());
        }
        let target = native::LINUX_X86_64;
        let members = publication::verification_members(self, program, target, &requirements.keys().copied().collect())?;
        let bindings = native::CallBindings { package_links: members.links, dependent_bindings: members.dependent_bindings,
            ..Default::default() };
        requirements.into_iter().map(|(implementation, requirement)| {
            let row = &program.tables["functions"][implementation];
            let edge = dependent_syscall::resolved_scoped_call(package, row, requirement, &bindings)?;
            let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(implementation, row).map_err(validation)?;
            let (id, obligation) = obligations::compatibility_row(&package.manifest, implementation,
                &function.provided_contract_hash, &edge.required_contract_hash, &edge)?;
            let mut stored = package.tables["verification_obligations"].values().filter(|row| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation
            });
            if stored.next() != Some(&obligation) || stored.next().is_some() {
                return Err(validation("ordinary transfer requires its exact stored primitive obligation"));
            }
            let primitive = primitive_boundaries.iter().find(|row| {
                row["implementation_hash"] == edge.callee_impl_hash && row["status"] == "ASSUMED"
                    && row["primitive"] == "builtin__syscall"
            }).ok_or_else(|| validation("ordinary transfer requires the resolved syscall primitive premise"))?;
            let correspondence = dependent_syscall::ordinary_review(package, &function, &edge)?
                .ok_or_else(|| validation("ordinary transfer verification requires reviewed correspondence"))?;
            let evidence = json!({
                "status": "CONDITIONAL", "implementation_hash": implementation, "obligation_hash": id,
                "correspondence": correspondence, "primitive_contract_hash": primitive["primitive_contract_hash"],
                "query_hash": hash(&("llmlang-workspace-ordinary-transfer/v1", implementation, &obligation,
                    &correspondence, primitive))?,
            });
            Ok((implementation.into(), evidence))
        }).collect()
    }

    fn check_plan(
        &self, action: &str, plan: &VerificationPlan, package: &Package,
        provider: &Program,
        unsupported: &[&Value],
    ) -> Result<Value> {
        let history_program = self.active_policies.selected(provider).map(|_| provider);
        self.check_plan_in_context(action, plan, package, history_program.map(|p| (p, None, None)), unsupported, None, None, None)
    }

    fn proof_directory(&self, native_context: Option<&Value>) -> Result<PathBuf> {
        let base = self.cache_root.join("proof-cache");
        Ok(match native_context {
            Some(context) => base.join("native").join(hash(context)?),
            None => base,
        })
    }

    fn check_plan_in_context(
        &self, action: &str, plan: &VerificationPlan, package: &Package,
        owner: Option<(&Program, Option<&verification_runs::Fresh>, Option<&Workspace>)>,
        unsupported: &[&Value], native_context: Option<&Value>,
        scoped_certificates: Option<&verification_runs::History<'_>>,
        scoped: Option<&verification_runs::History<'_>>,
    ) -> Result<Value> {
        let workspace = owner.and_then(|(_, _, ws)| ws);
        let owner = owner.map(|(p, fresh, _)| (p, fresh));
        let proof_directory = self.proof_directory(native_context)?;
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
        let policy = owner.and_then(|(program, _)| self.active_policies.selected(program));
        let uses_run_history = policy.is_some() || !plan.sequence_checks.is_empty()
            || plan.request["record_result_jobs"].as_array().is_some_and(|jobs| !jobs.is_empty())
            || plan.request["managed_region_jobs"].as_array().is_some_and(|jobs| jobs.iter().any(|j| j.get("protocol").is_some()))
            || plan.request["state_construction_jobs"].as_array().is_some_and(|jobs| !jobs.is_empty());
        let history = owner.filter(|_| uses_run_history)
            .map(|(program, _)| verification_runs::History::open(
                self, program, package, &plan.sequence_checks,
                workspace.and_then(|ws| ws.previous_certificates.as_ref()),
            )).transpose()?;
        let force_scalars = owner.is_some_and(|(program, request)| request
            .is_some_and(|request| request.selects_scalars(program)));
        let mut sequence_checks = plan.sequence_checks.clone();
        sequence_proof::replay_selected(
            self, package, &plan.index_subjects, &plan.owner_roots, &mut sequence_checks, |remaining| {
                self.with_z3_solver(|solver| sequence_proof::solve_selected(
                    remaining, solver, &proof_directory,
                    &plan.request["package"]["manifest"], history.as_ref().or(scoped_certificates),
                    owner.and_then(|(_, request)| request).filter(|_| !force_scalars),
                ))
            },
        )?;
        if plan.no_solver_jobs {
            let mut reply = if unsupported.is_empty() {
                let status = if plan.primitive_boundaries.is_empty() && plan.ordinary_transfers.is_empty() {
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
            if !plan.managed_observations.is_empty() {
                reply["report"]["managed_observations"] = json!(plan.managed_observations);
            }
            syscall_contracts::attach(&plan.syscall_boundaries, &mut reply, &plan.syscall_checks);
            if !plan.ordinary_transfers.is_empty() {
                reply["report"]["ordinary_transfers"] = json!(plan.ordinary_transfers);
            }
            sequence_proof::attach(&mut reply, sequence_checks);
            pointer_origin::attach(&mut reply, plan.pointer_origin_checks.clone());
            return Ok(reply);
        }
        let mut request = plan.request.clone();
        // Scalar-only plans may produce confirmed source/contract negatives.
        // Remove local receipts and regenerate both the projection and lowering.
        let scalar_fresh = owner.is_some_and(|(_, request)| request.is_some())
            && (force_scalars || plan.sequence_checks.is_empty());
        if scalar_fresh {
            request["force_scalar_batch"] = json!(true);
        } else if policy.is_some() {
            // Allow independently checked certificates, never ambient verdicts.
            request["certificate_directory"] = json!(proof_directory);
        } else if action == "verify" {
            request["proof_cache"] = json!({
                "directory": proof_directory,
                "server_digest": verification_runs::server_digest()?,
            });
        }
        let policy_history = history.as_ref().filter(|_| !scalar_fresh && policy.is_some());
        let solve = |floating_request: Value| {
            if action == "validate" {
                floating_native::run(&floating_request, None, &self.public_float_queries)
            } else {
                self.with_z3_solver(|solver| floating_native::run_in_context(
                    &floating_request, Some(solver), &self.public_float_queries, policy_history))
            }
        };
        let projections = scalar_fresh.then(proof_derivations::Derivations::uncached);
        let queries = scalar_fresh.then(proof_derivations::Derivations::uncached);
        let case_history = (!scalar_fresh && action == "verify"
            && policy != Some(verification_policy::Policy::Paranoid)).then(|| {
            function_case::History::new(self, package, workspace)
        });
        let run = |input: &Value| scalar_backend::handle(self, case_history, policy_history, &plan.generic_projection, input,
            projections.as_ref().unwrap_or(&self.scalar_projections),
            queries.as_ref().unwrap_or(&self.boogie_queries), solve,
            || self.check_state(input, history.as_ref(), scoped));
        let result = if request.get("word_inputs").is_some() {
            word_verification::check(package, &request, run)
        } else { run(&request) };
        let mut reply = match result {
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
            let passed = reply["ok"] == true;
            record_case::finish(&mut reply["report"], &request["record_result_jobs"], passed);
            if !plan.layout_sizes.is_empty() {
                let checks: Vec<_> = plan.layout_sizes.values().map(|size| {
                    let status = if size.verified(&reply["report"]) { "VERIFIED" } else { "UNVERIFIED" };
                    json!({"status": status, "platform_premise": size.premise()})
                }).collect();
                if reply["ok"] == true && checks.iter().any(|check| check["status"] != "VERIFIED") {
                    return Err(validation("backend omitted required layout size body or public refinement proofs"));
                }
                reply["report"]["layout_size_checks"] = json!(checks);
            }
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
                        || request["record_result_jobs"].as_array().unwrap().iter().zip(checks)
                            .any(|(job, check)| !state_solver::verified_record_result(
                                job, check, &request["package"]["manifest"], history.as_ref(),
                            ) && !history.as_ref().is_some_and(|owner| {
                                if check["verification_run_reuse"]["trusted"] == true
                                    && check.get("record_equation_key").is_none()
                                {
                                    return owner.ordinary_record(job).as_ref() == Some(check);
                                }
                                sequence_certificates::closed::verified(job, check, &request, owner)
                            }))
                })
            {
                return Err(ServerError::new("ToolError", "backend omitted required record result proofs"));
            }
            if reply["ok"] == true && request["managed_region_jobs"].as_array().into_iter().flatten().any(|job| {
                !reply["report"]["managed_region_checks"].as_array().is_some_and(|checks| {
                    if job.get("protocol").is_some() {
                        let selected: Vec<_> = checks.iter().filter(|c| c["implementation_hash"] == job["implementation_hash"]).cloned().collect();
                        return state_solver::verified_protocol(job, &selected);
                    }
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
            } else if reply["ok"] == true && (!plan.primitive_boundaries.is_empty() || !plan.ordinary_transfers.is_empty()) {
                reply["report"]["status"] = json!("PARTIALLY_VERIFIED");
            }
            reply["report"]["primitive_boundaries"] = json!(plan.primitive_boundaries);
            if !plan.managed_observations.is_empty() {
                reply["report"]["managed_observations"] = json!(plan.managed_observations);
            }
            syscall_contracts::attach(&plan.syscall_boundaries, &mut reply, &plan.syscall_checks);
            if !plan.ordinary_transfers.is_empty() {
                reply["report"]["ordinary_transfers"] = json!(plan.ordinary_transfers);
            }
            sequence_proof::attach(&mut reply, sequence_checks);
            pointer_origin::attach(&mut reply, plan.pointer_origin_checks.clone());
        }
        Ok(reply)
    }

    fn check_state(&self, request: &Value, history: Option<&verification_runs::History<'_>>, scoped: Option<&verification_runs::History<'_>>) -> Result<Value> {
        self.with_z3_solver(|solver| state_solver::evaluate(request, solver, &self.state_compositions, &self.record_queries, history, scoped))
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
    /// unavailable instead of guessing a bucket. The summary describes
    /// direct edits. The mandatory dependency gate also verifies transitive
    /// selections, even if the direct pin summary is empty.
    fn changed_package_pins_diagnostic(
        &self,
        workspace: &Workspace,
        candidate: &Program,
    ) -> Option<Value> {
        if !candidate.unified {
            return None;
        }
        let unavailable = |reason: String| Some(json!({"available": false, "reason": reason}));
        let previous = self.state.snapshots.get(&workspace.base_snapshot);
        if workspace.superseded || (!workspace.base_snapshot.is_empty() && previous.is_none()) {
            return unavailable("the workspace base has been superseded".into());
        }
        let imports = |program: &Program| -> Result<Vec<llmlang_spg::unified_imports::Import>> {
            llmlang_spg::unified_imports::from_rows(&program.tables["imports"], false)
                .map_err(validation)
        };
        let (before, after) = match (previous.map(imports).unwrap_or_else(|| Ok(Vec::new())), imports(candidate)) {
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

    fn verify_revision(&self, args: &RevisionInput, operation: &str, fresh: Option<&verification_runs::Fresh>) -> Result<RevisionVerification> {
        let stats = cache_stats::Scope::start();
        let _trace = ci_trace::Scope::start(Some(&args.workspace_id));
        let _probe_scope = boogie_verify::probe::Scope::start();
        let workspace = self.checked_workspace(args)?;
        let program = &workspace.program;
        // Verification persists evidence. A draft restored from a different
        // daemon build cannot authorize new proof or history writes.
        require_profile(program.unified, &program.manifest.language_version)?;
        self.check_workspace_base(workspace)?;
        let views = publication::Views::new(self, program);
        let verification = run_timing::verification(
            "verify_revision/verify admitted",
            || views.during(|| self.verify_admitted(args, workspace, &views, &stats, fresh)),
            |verified| &verified.response,
        )?;
        // Count completed verification even if a later commit gate refuses publication.
        cache_stats::journal(operation, &verification.response["cache_stats"]);
        Ok(verification)
    }

    fn verify_admitted(
        &self, args: &RevisionInput, workspace: &Workspace, views: &publication::Views,
        stats: &cache_stats::Scope, fresh: Option<&verification_runs::Fresh>,
    ) -> Result<RevisionVerification> {
        let program = &workspace.program;
        workspace.policies.validate(self, program)?;
        let package = run_timing::measure("admission", "validate revision", || {
            self.validate_in(program, Some(views))
        })
            .map_err(|error| dependency_upgrade::with_verified_selection(self, workspace, error))?;
        run_timing::measure("admission", "live inputs", || {
            self.check_live_inputs(program)
        })?;
        // The same closure check runs again on the final stamped candidate.
        let checked = run_timing::measure("mcp-stage", "verify_revision/publication gate", || {
            publication::check_revision_projection(self, program, Some(views))
        })?;
        // Diagnostic-only ADR-075 publication projection: reported in the
        // verify response, never written to the wire or any publication path.
        let publication = run_timing::measure(
            "mcp-stage", "verify_revision/publication projection",
            || Ok::<_, ServerError>(publication::revision_diagnostic(self, program, checked, Some(views))),
        )?;
        let inventory = if args.event_inventory.is_some() {
            if args.run_process_cases {
                return Err(invalid("event inventory does not admit process cases"));
            }
            Some(self.event_inventory(program, &package, args)?)
        } else {
            None
        };
        let scheduling = native::scheduling::projection(self, program, &package)?;
        let changed_pins = self.changed_package_pins_diagnostic(workspace, program);
        // Re-run this gate in commit (which calls verify_revision), even
        // without a direct pin edit. An active transitive selection can
        // change beneath an otherwise unchanged direct VersionHash.
        let upgrade = run_timing::measure("mcp-stage", "verify_revision/dependency upgrade", || {
            dependency_upgrade::check_in(self, program, &workspace.base_snapshot, Some(views))
        })?;
        if let Some(ref gate) = upgrade {
            if gate["ok"] != true {
                let report = json!({
                    "ok": false, "message": gate["message"],
                    "report": {"status": "REJECTED", "checks": []},
                });
                let mut response = json!({
                    "cache_stats": stats.report(&report["report"]),
                    "workspace_id": args.workspace_id,
                    "revision": args.expected_revision,
                    "publication_projection": publication,
                    "changed_package_pins": changed_pins,
                    "dependency_upgrade": gate, "report": report, "failures": gate["failures"],
                });
                // Keep the computed projection so a failed dependency check
                // cannot spuriously report a change to scheduling inputs.
                if let Some(projection) = scheduling {
                    response["scheduling_projection"] = projection;
                }
                // A failed dependency replay must not replace the previously
                // checked native inputs of this same revision.
                if workspace.reports.get(&args.expected_revision)
                    .is_some_and(|report| report.get("native_candidate").is_some()) {
                    return Err(ServerError::new("VerificationFailed",
                        "native candidate dependency verification failed").with_verification(response));
                }
                return Ok(RevisionVerification { portable: None, response });
            }
        }
        let portable = self.verify_portable_call(program, &package)?;
        let mut report = match &portable {
            Some(attempt) => json!({"report": attempt.caller_report}),
            None => self.backend_with_native_cleanup(
                "verify", program, &package, None, None, None, None, false, fresh, Some(workspace),
            )?,
        };
        if report["ok"] == true {
            self.check_layout_size_output(program, &package)?;
            let (checked, reserved, frames, helpers, launchers) = self.check_linked_publication_outputs(program)?;
            if !checked.is_empty() {
                if let Some(ids) = report["report"]["no_behavioral_obligations"].as_array_mut() {
                    ids.retain(|id| !id.as_str().is_some_and(|id| checked.contains_key(id)));
                }
                report["report"]["ordinary_frame_validator"] = json!(checked);
            }
            if !reserved.is_empty() {
                if let Some(ids) = report["report"]["no_behavioral_obligations"].as_array_mut() {
                    ids.retain(|id| !id.as_str().is_some_and(|id| reserved.contains_key(id)));
                }
                report["report"]["ordinary_reserved_renderer"] = json!(reserved);
            }
            if !frames.is_empty() {
                if let Some(ids) = report["report"]["no_behavioral_obligations"].as_array_mut() {
                    ids.retain(|id| !id.as_str().is_some_and(|id| frames.contains_key(id)));
                }
                report["report"]["ordinary_run_frame"] = json!(frames);
            }
            if !helpers.is_empty() {
                if let Some(ids) = report["report"]["no_behavioral_obligations"].as_array_mut() {
                    ids.retain(|id| !id.as_str().is_some_and(|id| helpers.contains_key(id)));
                }
                report["report"]["ordinary_project_helper"] = json!(helpers);
            }
            if !launchers.is_empty() {
                if let Some(ids) = report["report"]["no_behavioral_obligations"].as_array_mut() {
                    ids.retain(|id| !id.as_str().is_some_and(|id| launchers.contains_key(id)));
                }
                report["report"]["ordinary_compiler_launcher"] = json!(launchers);
            }
        }
        // Replay the conditional obligation and require the checked associated output for publication.
        let mut local = None;
        let mut staged_cleanups = BTreeMap::new();
        let mut all_bound = true;
        for (implementation, row) in &program.tables["functions"] {
            if row["canonical_body"]["body"]["kind"] != "file_release" {
                continue;
            }
            let local = local.get_or_insert_with(|| program.package());
            if let Some((replay, selected)) = native_resource::stdio_shape::replay_staged(self, program, local, implementation, row)? {
                native_resource::stdio_shape::check_staged_obligation(local, implementation, &replay)?;
                all_bound &= selected.is_some();
                staged_cleanups.insert(implementation, replay);
            }
        }
        let acquisitions = program.tables["functions"].values()
            .any(|row| row["canonical_body"]["body"]["kind"] == "file_acquisition");
        let closes = program.tables["functions"].values()
            .any(|row| row["canonical_body"]["body"]["kind"] == "file_close");
        let opens = program.tables["functions"].values()
            .any(|row| row["canonical_body"]["body"]["kind"] == "file_open");
        let seeks = program.tables["functions"].values()
            .any(|row| row["canonical_body"]["body"]["kind"] == "file_seek");
        let reads = program.tables["functions"].values()
            .any(|row| row["canonical_body"]["body"]["kind"] == "file_read");
        let writes = program.tables["functions"].values()
            .any(|row| row["canonical_body"]["body"]["kind"] == "file_write");
        let mut write_loops = BTreeMap::new();
        let mut literal_writes = BTreeMap::new();
        let mut stdio_entries = BTreeMap::new();
        for (id, row) in &program.tables["functions"] {
            if llmlang_spg::canonical_ast::file_write_all::FileWriteAll::covers(row) {
                let plan = write_all::replay(self, program, id, row)?;
                write_loops.insert(id.clone(), json!({"source": plan.evidence, "native": plan.native}));
            }
            if row["canonical_body"]["body"]["kind"] == "literal_write_loop" {
                literal_writes.insert(id.clone(), write_loop::replay(self, program, id, row)?.evidence);
            }
            if row["canonical_body"]["body"]["kind"] == "stdio_entry" {
                let plan = stdio_entry::replay(self, program, id, row)?;
                stdio_entries.insert(id.clone(), plan.evidence);
            }
        }
        let stdio_forwards = program.tables["functions"].values().any(|row| {
            llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&row["canonical_body"]).is_some()
        });
        let buffers = program.tables["functions"].values().any(|row| file_buffer::covers(row) || stream_dispatch::covers(row));
        if buffers || program.tables["functions"].values().any(errno_adapter::covers) || acquisitions || opens || closes || seeks || reads || writes || stdio_forwards || !staged_cleanups.is_empty() || !write_loops.is_empty() || !stdio_entries.is_empty() || !literal_writes.is_empty() {
            report["report"]["file_cleanup"] = json!(staged_cleanups);
            if report["ok"] == true {
                if all_bound {
                    let checked = self.check_file_resource_output(program, &package)?;
                    if buffers {
                        report["report"]["file_buffer_native_source"] = json!("CHECKED_CONDITIONAL");
                    }
                    if closes {
                        report["report"]["file_close_native_source"] = json!("CHECKED_CONDITIONAL");
                        report["report"]["file_close"] = json!(checked.closes);
                    }
                    if opens {
                        report["report"]["file_open_native_source"] = json!("CHECKED_CONDITIONAL");
                        report["report"]["file_open"] = json!(checked.opens);
                    }
                    if seeks {
                        report["report"]["file_seek_native_source"] = json!("CHECKED_CONDITIONAL");
                        report["report"]["file_seek"] = json!(checked.seeks);
                    }
                    if let Some(ids) = report["report"]["no_behavioral_obligations"].as_array_mut() {
                        ids.retain(|id| !id.as_str().is_some_and(|id| {
                            checked.opens.contains_key(id) || checked.closes.contains_key(id) || checked.seeks.contains_key(id)
                                || checked.stdio_forwards.contains_key(id)
                        }));
                    }
                    if stdio_forwards {
                        use llmlang_spg::canonical_ast::bootstrap_stdio_forward::{ordinary, Operation};
                        for (operation, source, field) in [
                            (Operation::Stdin, "bootstrap_stdin_native_source", "bootstrap_stdin"),
                            (Operation::Stdout, "bootstrap_stdout_native_source", "bootstrap_stdout"),
                            (Operation::Read, "bootstrap_read_native_source", "bootstrap_read"),
                            (Operation::WriteAll, "bootstrap_write_all_native_source", "bootstrap_write_all"),
                        ] {
                            let proofs: BTreeMap<_, _> = checked.stdio_forwards.iter().filter(|(implementation, _)| {
                                program.tables["functions"].get(*implementation).is_some_and(|row| {
                                    ordinary(&row["canonical_body"]) == Some(operation)
                                })
                            }).collect();
                            if !proofs.is_empty() {
                                report["report"][source] = json!("CHECKED_CONDITIONAL");
                                report["report"][field] = json!(proofs);
                            }
                        }
                        if report["report"]["status"] == "NO_OBLIGATIONS" {
                            report["report"]["status"] = json!("ASSUMPTIONS_RECORDED");
                        }
                    }
                    report["report"]["file_cleanup_native_source"] = json!("CHECKED");
                    if acquisitions {
                        report["report"]["file_acquisition_native_source"] = json!("CHECKED_CONDITIONAL");
                        report["report"]["descriptor_transfers"] = json!(checked.descriptor_transfers);
                    }
                    if reads {
                        report["report"]["file_read_native_source"] = json!("CHECKED_CONDITIONAL");
                    }
                    if writes {
                        report["report"]["file_write_native_source"] = json!("CHECKED_CONDITIONAL");
                    }
                    if !write_loops.is_empty() {
                        report["report"]["file_write_all_native_source"] = json!("CHECKED_CONDITIONAL");
                        report["report"]["file_write_all"] = json!(write_loops);
                        if let Some(ids) = report["report"]["no_behavioral_obligations"].as_array_mut() {
                            ids.retain(|id| !id.as_str().is_some_and(|id| write_loops.contains_key(id)));
                        }
                    }
                    if !literal_writes.is_empty() {
                        report["report"]["literal_write_loop"] = json!(literal_writes);
                    }
                    if !stdio_entries.is_empty() {
                        report["report"]["stdio_entry_native_source"] = json!("CHECKED_CONDITIONAL");
                        report["report"]["stdio_entry"] = json!(stdio_entries);
                        if let Some(ids) = report["report"]["no_behavioral_obligations"].as_array_mut() {
                            ids.retain(|id| !id.as_str().is_some_and(|id| stdio_entries.contains_key(id)));
                        }
                    }
                } else {
                    report["ok"] = json!(false);
                    report["report"]["status"] = json!("UNSUPPORTED");
                    report["message"] = json!("File release publication requires its checked associated binding");
                }
            }
        }
        if report["ok"] == true
            && (byte_update::missing_proof(
                &package, program.tables["functions"].keys().map(String::as_str), &report["report"],
            )? || owned_byte_update::missing_proof(
                &package, program.tables["functions"].keys().map(String::as_str), &report["report"],
            )? || fallible_copy::missing_proof(
                &package, program.tables["functions"].keys().map(String::as_str), &report["report"],
            )?)
        {
            report["ok"] = json!(false);
            report["report"]["status"] = json!("REJECTED");
            report["message"] = json!("byte operation requires its exact body and local provider proofs");
        }
        if report["ok"] == true
            && sequence_proof::missing_record_suffix_evidence(&package, &program.tables["functions"], &report["report"])?
        {
            report["ok"] = json!(false);
            report["report"]["status"] = json!("REJECTED");
            report["message"] = json!("record suffix requires verified body conformance for its exact contract");
        }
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
            let mut failures = verification_report::failures(&package, &report["report"])?;
            verification_report::bind_forwarded_failures(program, upgrade.as_ref(), &mut failures)?;
            failures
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
        if let Some(inventory) = inventory {
            inventory.enforce(&mut response)?;
        }
        if let Some(projection) = scheduling {
            response["scheduling_projection"] = projection;
        }
        if let Some(pins) = changed_pins {
            response["changed_package_pins"] = pins;
        }
        if let Some(upgrade) = upgrade {
            response["dependency_upgrade"] = upgrade;
        }
        // Reuse the last explicit request for this revision, including after
        // a daemon restart. Ordinary declaration publication stays independent
        // of provider availability until a candidate is requested.
        let previous = workspace.reports.get(&args.expected_revision)
            .and_then(|r| r.get("native_candidate"));
        let request = args.native_candidate.as_ref().map(serde_json::to_value).transpose()?
            .or_else(|| previous.map(|c| c["request"].clone()));
        if let Some(request) = request {
            if !program.unified || request["target"] != "linux-x86_64" || request["artifact_kind"] != "c_shared" {
                return Err(ServerError::new("UnsupportedProfile","native candidate requires a unified Linux x86-64 C shared build"));
            }
            if response["report"]["ok"] == true {
                // Limit replayed requests to candidate controls even if a
                // workspace came from persistent storage.
                let controls: NativeCandidate = serde_json::from_value(request.clone())?;
                let build: Build = serde_json::from_value(serde_json::to_value(controls)?)?;
                let inputs = self.build_selected(build, catalog_key(program)?, program, true)?;
                response["native_candidate"] = json!({"request":request,"build_inputs":inputs,
                    "status":"INPUTS_CHECKED","foreign_assumptions":"ASSUMED"});
            } else if previous.is_some() {
                // A failed verification cannot erase the earlier selection.
                return Err(ServerError::new("VerificationFailed",
                    "native candidate verification failed").with_verification(response));
            }
        }
        self.active_policies.describe(&mut response);
        Ok(RevisionVerification { portable, response })
    }

    fn successful_commit_report(report: &Value) -> bool {
        report["ok"] == true
            && matches!(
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
    }

    fn commit(&mut self, args: RevisionInput, required: Option<Value>) -> Result<Value> {
        if args.event_inventory.as_deref() == Some("inspect") {
            return Err(invalid("commit requires the preview event inventory digest"));
        }
        let mut workspace = run_timing::measure("mcp-stage", "commit_workspace/clone candidate", || {
            Ok::<_, ServerError>(self.checked_workspace(&args)?.clone())
        })?;
        let program = &workspace.program;
        require_profile(program.unified, &program.manifest.language_version)?;
        if let Some(pin) = &required {
            let prior = workspace.reports.get(&args.expected_revision).unwrap_or(&Value::Null);
            obligation_review::check_preview(&args, program, prior, pin)?;
        }
        // Unified publications use the selected content version. Only the
        // historical API requires a manual binding label.
        match program.selection.binding_version.as_deref() {
            Some(label) => safe_name(label)?,
            None if program.unified => {}
            None => return Err(invalid("select a binding version first")),
        }
        let constants_only = program.tables["functions"].is_empty()
            && program.tables.get("constants").is_some_and(|rows| !rows.is_empty());
        // An exact structure binding selects a publication root on its own.
        // A declaration, layout or private type without a binding does not.
        let structures_only = (program.unified
            || program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION)
            && !program.tables["structure_bindings"].is_empty();
        if program.tables["bindings"].is_empty() && program.selection.entry_point.is_none()
            && !constants_only && !structures_only && !publication::storage_publication(program)
        {
            return Err(validation("package must select a binding, entry point or data root"));
        }
        run_timing::measure("mcp-stage", "commit_workspace/check provisional identity", || {
            self.check_binding_version(program, &catalog_key(program)?)
        })?;
        let verification = run_timing::measure("mcp-stage", "commit_workspace/verify revision", || {
            self.verify_revision(&args, "commit_workspace", None)
        })?;
        if verification.response["report"]["ok"] == true {
            let report = &verification.response["report"]["report"];
            for (implementation, row) in &program.tables["functions"] {
                if frame_validator::ordinary_covers(row)
                    && report["ordinary_frame_validator"][implementation]["status"] != "CHECKED_LINKED_RUST"
                {
                    return Err(validation("ordinary validator publication requires replayed linked Rust evidence"));
                }
                if startup_frame::reserved_output::covers(row)
                    && report["ordinary_reserved_renderer"][implementation]["status"] != "CHECKED_LINKED_RUST"
                {
                    return Err(validation("reserved renderer publication requires replayed linked Rust evidence"));
                }
                if startup_frame::ordinary_output::covers(row)
                    && report["ordinary_run_frame"][implementation]["status"] != "CHECKED_LINKED_RUST"
                {
                    return Err(validation("ordinary run_frame publication requires replayed linked Rust evidence"));
                }
                if startup_frame::project_helper::covers(row)
                    && report["ordinary_project_helper"][implementation]["status"] != "CHECKED_LINKED_RUST"
                {
                    return Err(validation("project_helper publication requires replayed linked Rust evidence"));
                }
                if startup_frame::ordinary_launcher::covers(row)
                    && report["ordinary_compiler_launcher"][implementation]["status"] != "CHECKED_LINKED_RUST"
                {
                    return Err(validation("ordinary main publication requires replayed linked Rust evidence"));
                }
                if dependent_syscall::scoped_requirement(&row["canonical_body"])?.is_some()
                    && report["ordinary_transfers"][implementation]["status"] != "CONDITIONAL"
                {
                    return Err(validation("scoped syscall publication requires replayed conditional evidence"));
                }
            }
        }
        workspace.check_verified_selection(&verification.response)?;
        let verification = run_timing::measure("mcp-stage", "commit_workspace/record verification history", || {
            verification.record(self, &mut workspace)
        })?;
        workspace.record_report(&verification);
        let report = &verification["report"];
        if !Self::successful_commit_report(report) {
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
        let mut review = None;
        if let Some(pin) = &required {
            self.review_obligations(&args, program,
                workspace.reports.get_mut(&args.expected_revision).expect("recorded revision"),
                obligation_review::profile(&pin["profile"])?, Some(pin))?;
            review = Some(workspace.reports[&args.expected_revision]["obligation_review"].clone());
        }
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
        self.check_workspace_base(&workspace)?;
        let id = catalog_key(program)?;
        self.check_binding_version(program, &id)?;
        let path = self.package_path(program)?;
        let mut next = self.state.clone();
        next.activate(&id, workspace.program.clone());
        workspace.committed = Some(id.clone());
        next.workspaces.insert(args.workspace_id, workspace);
        self.persist_publication(next, &id, &path, "commit_workspace")?;
        let published = &self.state.snapshots[&id];
        let mut response = json!({"version": published.selection.binding_version, "package_path": path,
            "revision": args.expected_revision, "cache_stats": verification["cache_stats"]});
        self.active_policies.describe(&mut response);
        published.describe_publication(&mut response)?;
        if let Some(checked) = report["report"].get("ordinary_frame_validator") {
            response["ordinary_frame_validator"] = checked.clone();
        }
        for field in ["changed_package_pins", "dependency_upgrade"] {
            if let Some(value) = verification.get(field) {
                response[field] = value.clone();
            }
        }
        if let Some(inventory) = verification.get("event_inventory") {
            response["event_inventory"] = inventory.clone();
        }
        if let Some(review) = review {
            response["obligation_review"] = review;
        }
        Ok(response)
    }

    fn package_path(&self, program: &Program) -> Result<PathBuf> {
        check_package_name(&program.name)?;
        Ok(self.packages_dir.join(&program.name))
    }

    fn discover_packages(&mut self, requested: Option<&str>) -> Result<()> {
        let mut additions = BTreeMap::new();
        for entry in fs::read_dir(&self.packages_dir)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() || !entry.path().join("package.pb").is_file() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
            if check_package_name(&name).is_err() || self.active_unified(&name)?.is_some()
                || (requested != Some(name.as_str()) && self.unavailable_packages.contains_key(&name))
            {
                continue;
            }
            let loaded = Self::load_snapshot(&entry.path()).and_then(|(program, key)| {
                if program.name != name {
                    return Err(validation(format!("package metadata name does not match directory {name:?}")));
                }
                Ok((program, key))
            });
            match loaded {
                Ok((program, key)) => {
                    self.unavailable_packages.remove(&name);
                    additions.insert(key, program);
                }
                Err(error) => {
                    self.unavailable_packages.insert(name, (error.code, error.message));
                }
            }
        }
        if additions.is_empty() {
            return Ok(());
        }
        let previous = self.state.clone();
        let mut new_keys: Vec<_> = additions.keys().cloned().collect();
        self.state.snapshots.extend(additions);
        loop {
            let rejected: Vec<_> = new_keys.iter().filter_map(|key| {
                let program = &self.state.snapshots[key];
                self.revalidate_catalog_entry(key, program).err()
                    .map(|error| (key.clone(), program.name.clone(), error))
            }).collect();
            if rejected.is_empty() {
                break;
            }
            for (key, name, error) in rejected {
                self.state.snapshots.remove(&key);
                new_keys.retain(|item| item != &key);
                self.unavailable_packages.insert(name, (error.code, error.message));
            }
        }
        match Self::rebuild_body_index(&self.state.snapshots) {
            Ok(index) => self.body_index = index,
            Err(error) => {
                self.state = previous;
                return Err(error);
            }
        }
        Ok(())
    }

    fn check_binding_version(&self, program: &Program, id: &str) -> Result<()> {
        if self.state.snapshots.iter().any(|(old_id, old)| {
            old_id != id
                && old.name == program.name
                && old.selection.binding_version == program.selection.binding_version
                // A unified label is an alias. Replacement authority is
                // checked against the current publication separately.
                && !(old.unified && program.unified)
                // An unlabelled workspace base has no publication to redirect.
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
    /// identical to the manifest of every authorized publication already
    /// carrying the same VersionHash for the same package. A difference
    /// under the equal hash is a hash collision or a tampering attempt and
    /// fails closed as an integrity error instead of publishing or reusing
    /// anything. A change of an excluded field never reaches this check:
    /// import pins (U-IMP-6) and the binding-version label (plan item 063)
    /// stay outside the hashed projection, so a candidate that differs only
    /// in them keeps the same VersionHash with the same projection and is a
    /// replacement of the same version (plan item 064).
    fn check_version_hash_integrity(&self, program: &Program) -> Result<()> {
        if !program.unified {
            return Ok(());
        }
        let version_hash = Self::unified_version_hash(program)?;
        let document = &program.tables["versions"][version_hash]["selected_manifest"];
        for (old_id, old) in &self.state.snapshots {
            if !old.unified || old.name != program.name {
                continue;
            }
            let Ok(old_hash) = Self::unified_version_hash(old) else { continue };
            if old_hash != version_hash {
                continue;
            }
            if old.tables["versions"][old_hash]["selected_manifest"] != *document {
                return Err(validation(format!(
                    "VersionHash integrity failure: package {} at {version_hash} already carries \
                     a different canonical selected content in catalog entry {old_id}",
                    program.name,
                )));
            }
        }
        Ok(())
    }

    fn load_snapshot(path: &Path) -> Result<(Program, String)> {
        let unified = path.join("package.pb");
        if !unified.is_file() || path.join("package.json").try_exists()? {
            return Err(ServerError::new("UnsupportedProfile", "only unified package metadata is supported"));
        }
        let metadata: UnifiedMetadata = read_object(&unified)?;
        check_package_name(&metadata.name)?;
        let package = run_timing::measure("mcp-stage", "import_package/load package tables", || {
            llmlang_spg::load(path, VERSIONS, LoadOptions::default()).map_err(validation)
        })?;
        if !package.is_unified_profile() {
            return Err(validation("metadata and package profiles differ"));
        }
        let program = Program {
            unified: package.is_unified_profile(),
            name: metadata.name,
            selection: metadata.selection,
            manifest: package.manifest,
            tables: package.tables,
        };
        verification_runs::check_identities(&program)?;
        let index = run_timing::measure("storage", "derive features", || program.feature_index())?;
        run_timing::measure("storage", "check feature index", || index.check_stored(path).map_err(validation))?;
        let id = catalog_key(&program)?;
        Ok((program, id))
    }

    fn import(&mut self, path: &Path) -> Result<Value> {
        let (program, id) = Self::load_snapshot(path)?;
        self.import_snapshot(program, id)
    }

    fn import_snapshot(&mut self, program: Program, id: String) -> Result<Value> {
        self.import_snapshot_expected(program, id, None)
    }

    fn import_snapshot_expected(
        &mut self, program: Program, id: String, expected: Option<&Value>,
    ) -> Result<Value> {
        require_profile(program.unified, &program.manifest.language_version)?;
        // Plan item 067: the import joins the same publication gate, so a
        // concurrent commit and import never interleave inside their
        // resolve-to-store sections.
        let publication = std::sync::Arc::clone(&self.publication);
        let _publication = publication.lock().unwrap();
        let path = self.package_path(&program)?;
        self.check_binding_version(&program, &id)?;
        if expected.is_some() && !program.unified {
            return Err(invalid("expected_current only applies to unified imports"));
        }
        if catalog_key(&program)? != id {
            return Err(validation("package catalog key mismatch"));
        }
        self.check_replacement(&program, expected)?;
        // Share only the immutable candidate and active snapshot graphs
        // through import admission. End the borrow before activation.
        let views = publication::Views::new(self, &program);
        let mut accepted = None;
        let (ordinary_validator, reserved_renderers, ordinary_frames, ordinary_helpers, ordinary_launchers) = views.during(|| {
            let package = run_timing::measure("mcp-stage", "import_package/validate loaded program", || {
                self.validate_in(&program, Some(&views))
            })?;
            // Plan item 062: an imported unified package reconstructs its
            // claimed SelectedManifest and recomputes the VersionHash over its
            // own publication view, so substituted stamped tuples and content
            // that does not re-project to the claimed manifest fail closed
            // before the snapshot is admitted.
            run_timing::measure("mcp-stage", "import_package/reconstruct published selection", || {
                publication::check_import(self, &program)
            })?;
            self.check_live_inputs(&program)?;
            self.check_file_resource_output(&program, &package)?;
            self.check_layout_size_output(&program, &package)?;
            let outputs = self.check_linked_publication_outputs(&program)?;
            if !self.active_policies.is_empty() {
                let previous = if program.unified {
                    self.active_unified(&program.name)?.map_or("", |(id, _)| id.as_str())
                } else { "" };
                let mut candidate = Workspace::new(previous, program.clone(), self.active_policies.clone());
                let args: RevisionInput = serde_json::from_value(json!({
                    "workspace_id":"import", "expected_revision":0
                }))?;
                let stats = cache_stats::Scope::start();
                let verification = self.verify_admitted(&args, &candidate, &views, &stats, None)?;
                // Portable claims must close against the selected providers.
                // Never persist this temporary workspace or run process cases.
                let response = if verification.portable.is_some() {
                    verification.record(self, &mut candidate)?
                } else { verification.response };
                let report = &response["report"];
                if !Self::successful_commit_report(report)
                    && !verification_runs::Fresh::pending_process(&report["report"])
                {
                    return Err(ServerError::new("VerificationFailed", "import contract verification failed")
                        .with_verification(response));
                }
                accepted = Some(response);
            } else if program.unified {
                let previous = self.active_unified(&program.name)?.map_or("", |(id, _)| id.as_str());
                if let Some(gate) = dependency_upgrade::check_in(self, &program, previous, Some(&views))? {
                    if gate["ok"] != true {
                        return Err(ServerError::new("VerificationFailed",
                            gate["message"].as_str().unwrap_or("dependency upgrade failed"))
                            .with_verification(json!({"dependency_upgrade": gate})));
                    }
                }
            }
            Ok::<_, ServerError>(outputs)
        })?;
        drop(views);
        let mut next = self.state.clone();
        let unified = program.unified;
        next.activate(&id, program);
        if unified {
            self.persist_publication(next, &id, &path, "import_package")?;
        } else {
            run_timing::measure("mcp-stage", "import_package/persist state", || self.store(next))?;
        }
        let published = &self.state.snapshots[&id];
        let version = &published.selection.binding_version;
        let versions: BTreeSet<_> = self.state.snapshots.values()
            .filter(|old| old.name == published.name)
            .filter_map(|old| old.selection.binding_version.as_ref())
            .collect();
        let mut response = json!({"version": version, "versions": versions,
            "verification_status": "unchecked"});
        if let Some(verification) = accepted {
            response["contract_verification"] = verification;
            response["verification_status"] = json!("accepted");
            self.active_policies.describe(&mut response);
        }
        published.describe_publication(&mut response)?;
        if !ordinary_validator.is_empty() {
            response["ordinary_frame_validator"] = json!(ordinary_validator);
        }
        if !reserved_renderers.is_empty() {
            response["ordinary_reserved_renderer"] = json!(reserved_renderers);
        }
        if !ordinary_frames.is_empty() {
            response["ordinary_run_frame"] = json!(ordinary_frames);
        }
        if !ordinary_launchers.is_empty() {
            response["ordinary_compiler_launcher"] = json!(ordinary_launchers);
        }
        if !ordinary_helpers.is_empty() {
            response["ordinary_project_helper"] = json!(ordinary_helpers);
        }
        Ok(response)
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
            index.index_row(implementation, row).map_err(validation)?;
        }
        Ok(())
    }

    /// Index the retained workspace rows first, then check each proposal
    /// in request order. The final FUNCTIONS table has one row per ImplHash
    /// and cannot distinguish repeated proposals from an untouched row.
    /// The single-principal service exposes only its committed catalog and
    /// this workspace. The temporary index never survives a failed apply.
    fn staged_duplicate_diagnostics(
        committed: &FunctionIndex,
        snapshots: &BTreeMap<String, Program>,
        program: &Program,
        previous: &Program,
        proposals: &[String],
    ) -> Result<Vec<llmlang_spg::semantic_identity::DuplicateWarning>> {
        let mut diagnostics = Vec::new();
        if !program.unified || proposals.is_empty() {
            return Ok(diagnostics);
        }
        let mut staged = committed.clone();
        let functions = &program.tables["functions"];
        // A removal in the same batch can retire a proposed or prior row.
        for implementation in previous.tables["functions"].keys() {
            if let Some(row) = functions.get(implementation) {
                staged.index_row(implementation, row).map_err(validation)?;
            }
        }
        for implementation in proposals {
            if let Some(row) = functions.get(implementation) {
                diagnostics.extend(staged.insert_row(implementation, row).map_err(validation)?);
            }
        }
        Self::attach_published_contexts(snapshots, &mut diagnostics);
        Ok(diagnostics)
    }

    /// Attach the first accessible snapshot and binding in catalog order
    /// (ADR-074, item 097). A bucket can contain many implementations of the
    /// same body, and several proposals can report the same implementation.
    /// Inspect each relevant snapshot's bindings at most once per request.
    fn attach_published_contexts(
        snapshots: &BTreeMap<String, Program>,
        diagnostics: &mut [llmlang_spg::semantic_identity::DuplicateWarning],
    ) {
        use llmlang_spg::semantic_identity::DuplicateCandidateContext;
        let mut pending = BTreeMap::<&str, Vec<_>>::new();
        for warning in diagnostics {
            for candidate in &mut warning.candidates {
                pending.entry(&candidate.impl_hash).or_default().push(&mut candidate.context);
            }
        }
        for program in snapshots.values() {
            if pending.is_empty() {
                break;
            }
            if !program.unified {
                continue;
            }
            // A single warning should not require scanning a large FUNCTIONS
            // table. A large bucket should not be rescanned for each small owner.
            let functions = &program.tables["functions"];
            let mut selected: BTreeSet<&str> = if pending.len() <= functions.len() {
                pending.keys().copied().filter(|pin| functions.contains_key(*pin)).collect()
            } else {
                functions.keys().map(String::as_str).filter(|pin| pending.contains_key(*pin)).collect()
            };
            if selected.is_empty() {
                continue;
            }
            let version = program.selection.binding_version.as_deref()
                .or_else(|| Self::unified_version_hash(program).ok());
            let mut attach = |pin: &str, interface: Option<&str>| {
                for slot in pending.remove(pin).into_iter().flatten() {
                    *slot = version.map(|version| DuplicateCandidateContext {
                        package: program.name.clone(),
                        version: version.to_owned(),
                        interface: interface.map(str::to_owned),
                    });
                }
            };
            for row in program.tables["bindings"].values() {
                let Some(pin) = row["impl_hash"].as_str() else { continue };
                if selected.remove(pin) {
                    let name = row["interface_hash"].as_str()
                        .and_then(|hash| program.tables["interfaces"].get(hash))
                        .and_then(|row| row["name"].as_str());
                    attach(pin, name);
                    if selected.is_empty() {
                        break;
                    }
                }
            }
            // An unbound helper still belongs to this first snapshot.
            for pin in selected {
                attach(pin, None);
            }
        }
    }

    /// Rebuild the derived BodyHash → Set<ImplHash> duplicate index from the
    /// committed snapshots in catalog order (ADR-074). The index is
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
        let key = self.selection_key(args.package_name.as_deref(), args.snapshot_id.as_deref())?;
        let program = self.state.snapshots.get(&key)
            .filter(|program| program.unified || program.selection.binding_version.is_some())
            .ok_or_else(|| missing("unknown committed package"))?;
        let _probe_scope = boogie_verify::probe::Scope::start();
        self.build_selected(args, key, program, false)
    }

    fn build_selected(&self, args: Build, key: String, program: &Program, candidate: bool) -> Result<Value> {
        if args.expected_build_inputs.is_some() && !program.unified {
            return Err(invalid("expected_build_inputs requires a unified package"));
        }
        if let Some(pins) = &args.expected_imports {
            if !program.unified {
                return Err(invalid("root version and import checks require a unified package"));
            }
            let inputs = program.publication_inputs()?;
            if inputs["imports"] != *pins {
                return Err(ServerError::new("MissingDependency",
                    "recorded build inputs no longer match the current unified package"));
            }
        }
        require_profile(program.unified, &program.manifest.language_version)?;
        if program.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION
            && program.tables["bindings"].is_empty()
        {
            return Err(ServerError::new("UnsupportedProfile", "exact layout native builds require exact type lowering"));
        }
        let target = match args.target.as_str() {
            "linux-x86_64" => native::LINUX_X86_64,
            "linux-i686" if program.unified && args.artifact_kind != ArtifactKind::CShared => native::LINUX_I686,
            "macos-aarch64" => native::MACOS_AARCH64,
            _ => {
                return Err(ServerError::new(
                    "UnsupportedProfile",
                    "expected linux-x86_64, unified linux-i686 or macos-aarch64",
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
        // A committed unified publication has already passed all-target
        // validation. Recheck its local identities and resolve only the
        // providers reached by the selected target, recursively.
        let dependencies;
        let mut receipt = json!([]);
        let mut selected_bindings = json!([]);
        let mut feature_contexts = BTreeSet::new();
        let mut refinements = None;
        let mut capability_graph = Value::Null;
        let (mut package, selected) = if program.unified {
            publication::check_revision(self, program)?;
            changes::check_identities(&program.name, &program.package(), &program.selection)?;
            let members = publication::target_members(self, program, target, c_shared)?;
            dependencies = self.selected_providers(&members)?;
            for owner in std::iter::once(program).chain(dependencies.values().copied()) {
                feature_contexts.extend(dependency_upgrade::effects::check_limits(self,owner,Some((target,&members)))?);
            }
            if !feature_contexts.is_empty()
                && (args.runtime_profile != RuntimeProfile::Auto || c_shared || pinned_heavy_loop.is_some())
            {
                return Err(ServerError::new("UnsupportedProfile",
                    "only_features evidence requires the default native scalar artifact and runtime"));
            }
            // The stored feature index belongs to the active publication.
            // A candidate can select different exports and a new VersionHash.
            // Authenticate the base (including its index) against its own
            // snapshot and derive the candidate graph from the edited rows.
            if candidate {
                if let Some((_, base)) = self.active_unified(&program.name)? {
                    self.check_live_snapshot(base)?;
                }
            } else {
                self.check_live_snapshot(program)?;
            }
            capability_graph = members.capability_graph(self, program, target, !candidate)?;
            for provider in dependencies.values() {
                self.check_live_snapshot(provider)?;
            }
            refinements = Some(dependency_upgrade::build_refinements(
                self, program, &dependencies, target, &members, &capability_graph["digest"],
            )?);
            receipt = members.receipt();
            selected_bindings = members.selected_bindings();
            (self.combine_selected(program, &dependencies)?, Some((&dependencies, members)))
        } else {
            (self.validate(program)?, None)
        };
        if let Some(expected) = &args.expected_dependencies {
            if !program.unified {
                return Err(invalid("expected_dependencies only applies to unified builds"));
            }
            if receipt.as_array() != Some(expected) {
                return Err(ServerError::new("MissingDependency",
                    "recorded dependency selection no longer matches the current unified catalog"));
            }
        }
        let (output, header) = self.native_output_selected(
            program, &mut package, target, c_shared, args.runtime_profile, pinned_heavy_loop, selected,
            args.expected_native_resolutions.as_ref(),
            #[cfg(test)]
            None,
        )?;
        let captures_record = output.calls.keys().any(|id| package.tables["functions"].get(id)
            .is_some_and(|row| hosted::covers(row) && hosted::owner_pin(&row["canonical_body"]["body"]).is_some()));
        if captures_record {
            if feature_contexts.is_empty() {
                return Err(validation("missing compiled release evidence for hosted frame"));
            }
            hosted::check_frame_artifact(self, program, &package, &output, target)?;
        } else if !feature_contexts.is_empty() {
            dependency_upgrade::effects::check_runtime(program, &output, target, program.selection.entry_point.is_some())?;
        }
        let native_receipt = unified_native::receipt(&output)?;
        // Only the final linked executable identifies backend-introduced
        // imports. Candidate preparation is C shared and never links.
        let hosted_scalar = program.unified && target == native::LINUX_X86_64
            && args.runtime_profile == RuntimeProfile::Auto && output.executable
            && output.scalar_runtime_free && output.imports.is_empty()
            && output.native_resolutions.is_empty() && pinned_heavy_loop.is_none();
        let mut build_inputs = if program.unified {
            if target == native::LINUX_I686 && (output.words.is_empty() || !output.imports.is_empty()
                || output.calls.keys().any(|id| !output.words.contains_key(id))) {
                return Err(validation("linux-i686 requires a closed scalar word package"));
            }
            let mut inputs = args.build_inputs(program, &receipt, selected_bindings, &native_receipt,
                &output.source, pinned_heavy_loop)?;
            let protocols = native_region::protocol::attachment(&package, &output)?;
            if !protocols.is_empty() {
                inputs["managed_protocols"] = json!(protocols);
            }
            if !output.words.is_empty() {
                inputs["word_receipts"] = json!(output.words);
            }
            inputs["capability_graph_digest"] = capability_graph["digest"].clone();
            if let Some(startup) = capability_graph["inventory"].get("static_startup") {
                inputs["static_startup"] = startup.clone();
            }
            if !feature_contexts.is_empty() {
                inputs["feature_contexts"] = json!(feature_contexts);
            }
            if c_shared {
                let text = header.as_ref().ok_or_else(|| validation("missing generated C header"))?;
                inputs["generated_header_sha256"] = json!(format!("{:x}", Sha256::digest(text.as_bytes())));
                let compiler = publication_storage::linux_c_compiler()?;
                if compiler["version"] != inputs["rustc"] {
                    return Err(ServerError::new("ToolError", "Rust compiler differs in the compilation directory"));
                }
                inputs["native_compiler"] = compiler;
            }
            if let Some(refinements) = refinements {
                refinements.check_native(&output)?;
                if !refinements.contexts.is_empty() {
                    inputs["refinement_contexts"] = json!(refinements.contexts);
                }
            }
            // Check every known input before compilation. Only the final
            // hosted link digest is unavailable until after rustc returns.
            if args.expected_build_inputs.as_ref().is_some_and(|expected| {
                if !hosted_scalar { return *expected != inputs; }
                let mut expected = expected.clone();
                expected.as_object_mut().and_then(|o| o.remove("hosted_link_sha256")).is_none()
                    || expected != inputs
            }) {
                return Err(ServerError::new("MissingDependency",
                    "recorded build inputs differ from the resolved build"));
            }
            Some(inputs)
        } else {
            None
        };
        let native_context = unified_native::verification_context(&output)?;
        let shared_providers = unified_native::stage_shared(&output, area.path())?;
        if candidate {
            // Use the exact archive staging and symbol checks of native::compile,
            // but never compile, run, or publish the candidate artifact.
            c_abi::stage_archives(&output, Some(&self.root), area.path(), target)?;
            return build_inputs.ok_or_else(|| validation("missing unified candidate inputs"));
        }
        let runtime = native::compile(&output, &staged, target, c_shared, args.optimize, Some(&self.root))?;
        if hosted_scalar {
            let inputs = build_inputs.as_mut().ok_or_else(|| validation("missing hosted inputs"))?;
            inputs["hosted_link_sha256"] = json!(unified_native::inventory::hosted::digest(&staged, target, args.optimize)?);
            if args.expected_build_inputs.as_ref().is_some_and(|expected| expected != inputs) {
                return Err(ServerError::new("MissingDependency",
                    "recorded build inputs differ from the resolved hosted build"));
            }
        }
        if let Some(compiler) = build_inputs.as_ref().and_then(|i| i.get("native_compiler")) {
            if compiler != &publication_storage::linux_c_compiler()? {
                return Err(ServerError::new("ToolError","Rust compiler changed during native build"));
            }
        }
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
        let artifact_base = if program.unified {
            format!("{}-{}", program.name, Self::unified_version_hash(program)?)
        } else {
            key
        };
        let name = if c_shared {
            format!("libllmlang_{}{optimization}.so", artifact_base)
        } else if executable {
            format!("{}-{}{optimization}{heavy_variant}", artifact_base, args.target)
        } else if target == native::LINUX_I686 {
            format!("libllmlang_{}-linux-i686{optimization}.rlib", artifact_base)
        } else if target == native::MACOS_AARCH64 {
            format!("libllmlang_{}-macos-aarch64{optimization}.rlib", artifact_base)
        } else {
            format!("libllmlang_{}{optimization}.rlib", artifact_base)
        };
        let artifact = self.root.join("artifacts").join(&name);
        let mut response = json!({"target": args.target,
            "artifact": artifact, "exports": exports, "verification_status": "unchecked"});
        program.describe_publication(&mut response)?;
        if let Some(inputs) = build_inputs {
            response["build_inputs"] = inputs;
            response["resolved_dependencies"] = receipt;
        }
        if !output.ordinary_validator.subjects.is_empty() {
            response["ordinary_frame_validator"] = json!(output.ordinary_validator.subjects);
        }
        if !output.reserved_renderers.subjects.is_empty() {
            response["ordinary_reserved_renderer"] = json!(output.reserved_renderers.subjects);
        }
        if !output.managed_protocol_checks.is_empty() {
            response["managed_protocol_checks"] = json!(output.managed_protocol_checks);
        }
        if !output.ordinary_frames.subjects.is_empty() {
            response["ordinary_run_frame"] = json!(output.ordinary_frames.subjects);
        }
        if !output.ordinary_launchers.subjects.is_empty() {
            response["ordinary_compiler_launcher"] = json!(output.ordinary_launchers.subjects);
        }
        if !output.ordinary_helpers.subjects.is_empty() {
            response["ordinary_project_helper"] = json!(output.ordinary_helpers.subjects);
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
        // deterministically when the same inputs are rebuilt.
        if let Some(context) = native_context {
            response["native_resolutions"] = native_receipt;
            response["verification_context"] = context;
        }
        if !shared_providers.is_empty() {
            let mut providers = Vec::new();
            for path in shared_providers {
                let soname = path.file_name().unwrap().to_str().expect("ASCII native provider filename");
                let destination = artifact.with_file_name(soname);
                // Publish immutable companions before making their consumer visible.
                fs::rename(&path, &destination)?;
                providers.push(json!({"soname": soname, "artifact": destination}));
            }
            response["native_providers"] = json!(providers);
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

    // VersionHash, ImplHash and the feature index do not identify a spelling.
    // Reuse cold recovery's decoder and exact row comparison before consuming
    // an active publication, including a provider in a warm process.
    fn check_live_snapshot(&self, active: &Program) -> Result<()> {
        if !active.unified {
            return Ok(());
        }
        let path = self.package_path(active)?;
        self.live_decodes.authenticate(&path, active)
            .map_err(|e| validation(format!("live publication {}: {}", active.name, e.message)))
    }

    // A draft can legitimately differ from the live root. Authenticate
    // the current base separately and resolve pins from the edited graph.
    fn check_live_inputs(&self, program: &Program) -> Result<()> {
        if program.unified {
            self.checked_unified_inputs(program, |input| self.check_live_snapshot(input))?;
        }
        Ok(())
    }

    fn checked_unified_inputs<'a>(
        &'a self,
        program: &Program,
        check: impl Fn(&Program) -> Result<()>,
    ) -> Result<BTreeMap<String, &'a Program>> {
        if let Some((_, current)) = self.active_unified(&program.name)? {
            check(current)?;
        }
        let providers = self.resolve_unified_dependencies(program)?;
        for provider in providers.values() {
            check(provider)?;
        }
        Ok(providers)
    }

    fn revalidate_workspaces(&self, state: &State) -> Result<()> {
        for (id, workspace) in &state.workspaces {
            if !workspace.program.unified {
                continue;
            }
            // Only a newly created package lacks a stamp. A workspace
            // opened on a publication also has revision zero.
            let fresh = workspace.revision == 0 && workspace.base_snapshot.is_empty()
                && workspace.program.selection == Selection::default()
                && workspace.program.tables.values().all(BTreeMap::is_empty);
            if !fresh {
                publication::check_draft_selection(self, &workspace.program)
                    .map_err(|e| validation(format!("workspace {id}: {e}")))?;
            }
            let mut seen = BTreeSet::new();
            for (key, receipt) in &workspace.requests {
                let revision = receipt.result["revision"].as_u64()
                    .filter(|r| *r > 0 && *r <= workspace.revision)
                    .ok_or_else(|| validation("invalid workspace receipt revision"))?;
                if key.is_empty() || !seen.insert(revision) || receipt.result["workspace_id"] != *id
                    || receipt.result["package_name"] != workspace.program.name
                    || receipt.digest != hash(&(revision - 1, &receipt.operations))?
                {
                    return Err(validation(format!("invalid workspace receipt for {id}")));
                }
            }
        }
        Ok(())
    }

    /// Recheck content identities before using restored catalog rows. This
    /// does not require the other packages of a stale caller to be active.
    fn revalidate_catalog(&self, state: &State) -> Result<()> {
        self.revalidate_workspaces(state)?;
        for (id, program) in &state.snapshots {
            self.revalidate_catalog_entry(id, program)
                .map_err(|error| validation(format!("catalog entry {id}: {error}")))?;
        }
        Ok(())
    }

    fn revalidate_catalog_entry(&self, id: &str, program: &Program) -> Result<()> {
        if catalog_key(program)? != id {
            return Err(validation("snapshot identity mismatch"));
        }
        require_profile(program.unified, &program.manifest.language_version)?;
        verification_runs::check_layout(program)?;
        verification_runs::check_identities(program)?;
        self.check_version_hash_integrity(program)?;
        changes::check_identities(&program.name, &program.package(), &program.selection)?;
        publication::check_import(self, program)?;
        self.check_live_snapshot(program)
    }

    fn recover(&mut self) -> Result<()> {
        let pending = self.storage.pending()?;
        self.recover_loaded(pending)
    }

    fn recover_loaded(&mut self, pending: Option<PendingCommit>) -> Result<()> {
        if let Some(pending) = pending {
            check_state_layout(&pending.state)?;
            check_current_state(&pending.state)?;
            let program = pending
                .state
                .snapshots
                .get(&pending.catalog_key)
                .ok_or_else(|| validation("journal catalog entry missing"))?;
            let path = self.package_path(program)?;
            if path.try_exists()? {
                let (published, id) = Self::load_snapshot(&path)?;
                if id == pending.catalog_key && published.same_stored_program(program) {
                    // Finishing a switched publication has the same admission
                    // requirements as its writer. Keep the journal intact for
                    // an eligible daemon if this build can only inspect it.
                    require_profile(program.unified, &program.manifest.language_version)?;
                    if program.unified {
                        self.check_binding_version(program, &pending.catalog_key)?;
                        if let Some((_, current)) = self.active_unified(&program.name)? {
                            current.check_retained_functions(program)?;
                            if current.publication_inputs()? != program.publication_inputs()? {
                                self.check_replacement_paths(program)?;
                            }
                        }
                        self.check_pending_transition(&pending, program)?;
                        // Replay admission of the switched root against the
                        // unchanged providers, including exact call ownership
                        // and obligations. Other callers can have stale pins.
                        self.validate(program)?;
                    }
                    self.revalidate_catalog(&pending.state)?;
                    let index = Self::rebuild_body_index(&pending.state.snapshots)?;
                    self.store(pending.state)?;
                    self.body_index = index;
                    self.invalidate_publication_caches();
                } else if !program.unified || !self.state.snapshots.get(&id)
                    .is_some_and(|old| published.same_stored_program(old))
                    || published.name != program.name || !published.unified
                {
                    return Err(conflict("pending package publication conflicts with destination"));
                }
                // If the predecessor is still live, abort the interrupted
                // write. Staging cleanup itself may already have started.
            } else if program.unified && self.active_unified(&program.name)?.is_some() {
                // An exchange cannot leave an absent destination. Keep
                // both the journal and staged contents for recovery.
                return Err(conflict("pending unified publication is missing its live directory"));
            } else if program.unified {
                // An unswitched ordinary insertion already passed the writer's
                // context-free row check. Do not discard an unsupported
                // scoped journal merely because the destination is absent.
                for (key, row) in &program.tables["functions"] {
                    llmlang_spg::semantic_identity::SemanticFunction::from_row(key, row)
                        .map_err(validation)?;
                }
            }
        }
        self.clear_pending()
    }

    fn clear_pending(&mut self) -> Result<()> {
        let staged = self.packages_dir.join(".verilang-pending");
        if staged.try_exists()? {
            fs::remove_dir_all(staged)?;
            File::open(&self.root)?.sync_all()?;
            #[cfg(test)]
            transaction_tests::exit_after("publication-retired");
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
            ["package", id, "object", table, key] => {
                let selected = self.selection_key(Some(id), None)?;
                self.object_resource(&self.state.snapshots[&selected], "package", id, table, key)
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
        let graph = inspection::resolved_graph(&program.name, &mut package)?;
        let node = graph
            .objects()
            .find(|node| node.object().table == table && node.object().storage_key == key)
            .ok_or_else(|| missing("unknown object"))?;
        let link_to = |relation: &str, table: &str, key: &str| {
            json!({
                "relation": relation,
                "uri": format!("llmlang://{scope}/{}/object/{table}/{}", encode_segment(id), encode_segment(key)),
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
    // Reuse one owner-only snapshot across declarations. Merged provider
    // tables must never satisfy the caller's own authorization checks.
    let mut local = None;
    for row in program.tables["functions"].values() {
        let body = &row["canonical_body"];
        let generic = row["function_signature_hash"].as_str()
            .and_then(|id| program.tables["function_signatures"].get(id))
            .and_then(|signature| signature["function_signature_content"].as_str())
            .is_some_and(|signature| signature.starts_with('<'));
        let sum = program.unified && sum_call::covers(row);
        if program.unified && shared_call::covers(row) {
            shared_call::instance(local.get_or_insert_with(|| program.package()), row)?;
        } else if program.unified && shared_forward::covers(row) {
            unified_source::shared_forward(local.get_or_insert_with(|| program.package()), row)?;
        } else if sum {
            sum_call::check_declaration(local.get_or_insert_with(|| program.package()), &program.name, row)?;
        } else if program.unified && foreign_tail::covers(row) {
            foreign_tail::check_declaration(local.get_or_insert_with(|| program.package()), &program.name, row)?;
        } else if program.unified && hosted::covers(row) && body["body"]["mode"] == "driver" {
            hosted::check_declaration(local.get_or_insert_with(|| program.package()), &program.name, row)?;
        } else if program.unified && body["body"]["kind"] == "checked_apply"
            && body["body"]["callback"]["kind"] == "package_call"
        {
            changes::checked_callback::check_declaration(
                local.get_or_insert_with(|| program.package()), &program.name, body,
            )?;
        } else if program.unified && structural_result::record_sum::present(row) {
            structural_result::record_sum::check_declaration(
                local.get_or_insert_with(|| program.package()), &program.name, row,
            )?;
        } else if program.unified && record_call::covers(row) {
            record_call::check_declaration(local.get_or_insert_with(|| program.package()), &program.name, row)?;
        } else if program.unified && body["body"]["kind"] == llmlang_spg::named_function_text::nominal::KIND {
            structural_result::nominal::check_declaration(
                local.get_or_insert_with(|| program.package()), &program.name, row,
            )?;
        } else if program.unified && body["body"].get("kind").is_none()
            && body["body"].get("callable_form").is_none()
            && row["named_text"]["scalar_references"].as_array()
                .is_some_and(|refs| refs.iter().any(|r| r["kind"] == "package"))
        {
            structural_result::calls::check_declaration(
                local.get_or_insert_with(|| program.package()), &program.name, row,
            )?;
        }
        if generic {
            let source_primitive = if program.unified && body["body"]["kind"] == llmlang_spg::primitive::SOURCE {
                let name = unified_source::primitive_name(row)?
                    .ok_or_else(|| validation("expected registered source operation"))?;
                let prototype = llmlang_spg::primitive::source_signature(name)
                    .ok_or_else(|| validation("missing source operation prototype"))?;
                let signature = local.get_or_insert_with(|| program.package()).function_signature(row)
                    .map_err(validation)?;
                if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != prototype {
                    return Err(validation("source operation differs from its registered prototype"));
                }
                true
            } else {
                body.as_str().is_some_and(builtin::uses_source_primitive)
            };
            if !sum && !(authorized_owner(&program.name) && source_primitive) {
                let package = local.get_or_insert_with(|| program.package());
                if !program.unified {
                    let signature = package.function_signature(row).map_err(validation)?;
                    if native::generic_arithmetic(package, row, &signature.typed).is_some() {
                        generic_arithmetic::checked_ir(package, row)?;
                    } else if !sequence_proof::source_declaration(package, row, &signature.typed) {
                        return Err(validation("unsupported generic source declaration"));
                    }
                } else if let Some(profile) = unified_source::SequenceProfile::decode(body) {
                    unified_source::sequence_source(package, row, profile)?;
                } else if generic_arithmetic::unified(row)
                    || shared_call::covers(row)
                    || unified_source::is_empty_sequence(row)
                    || unified_source::is_vector_clone(row)
                    || unified_source::is_vector_extend(row)
                    || unified_source::is_vector_push(row)
                    || body["body"]["kind"] == llmlang_spg::named_function_text::parametric_move::KIND
                {
                    // Replay the same typed declaration and contract checks used
                    // for linking, before any dependency tables are combined.
                    unified_source::reference_ir(package, row)?;
                } else {
                    let signature = package.function_signature(row).map_err(validation)?;
                    structural_result::checked_generic_sum(package, row, &signature)?;
                }
            }
            if !source_primitive {
                let package = local.get_or_insert_with(|| program.package());
                let signature = package.function_signature(row).map_err(validation)?;
                native::validate_generic_signature(
                    &program.manifest.language_version, &signature.typed,
                    unified_source::is_unified_row(package, row),
                )?;
            }
        }
        if authorized_owner(&program.name) {
            continue;
        }
        if program.unified && unified_simd::source(row).or_else(||unified_float::source(row))
            .is_some_and(|source| builtin::uses_register_asm(source) || builtin::uses_cpu_supports(source))
        {
            return Err(validation("raw register assembly and capability queries require an operator-authorized provider"));
        }
        if program.unified && llmlang_spg::primitive::contains_call(body) {
            return Err(validation(format!(
                "primitive calls require package {} (found in package {})", authority().unwrap_or("<unconfigured>"), program.name
            )));
        }
        let builtin = if let Some(source) = body.as_str() {
            builtin::referenced_builtin(source)?
        } else {
            scalar_uses_fail(body).then(|| builtin::FAIL.into())
        };
        if let Some(builtin) = builtin {
            return Err(validation(format!(
                "{builtin} may only be used in package {} (found in package {})",
                authority().unwrap_or("<unconfigured>"), program.name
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
        // The unified v1 statement is tagged rather than positional.
        // Inspect nested branches and unbound bodies before publication.
        Value::Object(fields) => node["kind"] == "fail" || fields.values().any(scalar_uses_fail),
        _ => false,
    }
}

fn check_current_state(state: &State) -> Result<()> {
    state.check_active_names()?;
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
            !program.unified
                || !VERSIONS.contains(&program.manifest.language_version.as_str())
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
            "server state uses an unsupported SPG format",
        ));
    }
    for program in state
        .snapshots
        .values()
        .chain(state.workspaces.values().map(|workspace| &workspace.program))
    {
        verification_runs::check_layout(program)?;
        verification_runs::check_identities(program)?;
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
            "server state has an unresolved binding version",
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
            program.manifest.dependencies.is_empty()
                && llmlang_spg::unified_table_layout(&program.tables)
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
        "revision": workspace.revision,
        "state": if workspace.committed.is_some() { "committed" } else { "open" },
        "package": program.name,
        "version": program.selection.binding_version,
        "manifest": program.manifest,
        "exports": exports,
        "entry_point": program.selection.entry_point,
        "resource_uri": format!("llmlang://workspace/{id}"),
    });
    workspace.policies.describe(&mut result);
    if program.unified {
        result["package_name"] = json!(program.name);
    } else {
        result["base_snapshot"] = json!(workspace.base_snapshot);
        result["snapshot_id"] = json!(workspace.committed);
    }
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

/// Historical wire identity, retained only for the original profile.
fn snapshot_id(program: &Program) -> Result<String> {
    if program.unified {
        return Err(invalid("unified packages are selected by name"));
    }
    hash(&("llmlang-server-snapshot/v1", program))
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    if path.file_name().is_some_and(|name| name == "package.json") {
        let bytes = llmlang_spg::read_metadata(path).map_err(validation)?;
        return Ok(serde_json::from_slice(&bytes)?);
    }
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
    File::open(parent)?.sync_all()?;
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
    language_version: Option<String>,
    #[serde(default)]
    unified: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Import {
    path: String,
    #[serde(default, deserialize_with = "present_build_option")]
    expected_current: Option<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapshotInput {
    #[serde(default, deserialize_with = "present_build_option")]
    package_name: Option<String>,
    #[serde(default, deserialize_with = "present_build_option")]
    snapshot_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceInput {
    workspace_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevisionInput {
    #[serde(default, deserialize_with = "event_inventory::requested")]
    event_inventory: Option<String>,
    workspace_id: String,
    expected_revision: u64,
    #[serde(default)]
    run_process_cases: bool,
    #[serde(default, deserialize_with = "present_build_option")]
    native_candidate: Option<NativeCandidate>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct NativeCandidate {
    target: String,
    artifact_kind: String,
    optimize: bool,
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
    #[serde(default, deserialize_with = "present_build_option")]
    package_name: Option<String>,
    #[serde(default, deserialize_with = "present_build_option")]
    snapshot_id: Option<String>,
    #[serde(default, deserialize_with = "present_build_option")]
    expected_imports: Option<Value>,
    #[serde(default, deserialize_with = "present_build_option")]
    expected_build_inputs: Option<Value>,
    #[serde(default, deserialize_with = "present_build_option")]
    expected_dependencies: Option<Vec<Value>>,
    #[serde(default, deserialize_with = "present_build_option")]
    expected_native_resolutions: Option<Vec<Value>>,
    target: String,
    #[serde(default)]
    artifact_kind: ArtifactKind,
    #[serde(default)]
    runtime_profile: RuntimeProfile,
    #[serde(default)]
    optimize: bool,
    #[serde(default, deserialize_with = "present_build_option")]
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

#[derive(Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ArtifactKind {
    #[default]
    Native,
    CShared,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum RuntimeProfile {
    #[default]
    Auto,
    Independent,
}

#[cfg(test)]
mod tests {
    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
    mod typed_foreign { include!("foreign_tail_tests.rs"); }
    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
    mod native_dependency { include!("native_dependency_tests.rs"); }
    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
    mod callback_matrix { include!("callback_matrix_tests.rs"); }
    use super::*;

    /// Select the portable addition binding. Its public cases and the
    /// implementation's scalar contract have different identities.
    pub(super) fn calculator_add() -> (Package, String, String) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/0003-calculator");
        let package = llmlang_spg::load(&path, VERSIONS, Default::default()).unwrap();
        let interface = package.tables["interfaces"]
            .iter()
            .find(|(_, api)| api["name"] == "0003-calculator.add")
            .unwrap().0.clone();
        let mut bindings = package.tables["bindings"].values()
            .filter(|row| row["interface_hash"] == interface);
        let binding = bindings.next().unwrap();
        assert!(bindings.next().is_none());
        let pin = binding["impl_hash"].as_str().unwrap().to_owned();
        let implementation = &package.tables["functions"][&pin];
        let api = &package.tables["interfaces"][&interface];
        assert_eq!(implementation["function_signature_hash"], api["function_signature_hash"]);
        assert_ne!(implementation["provided_contract_hash"], api["public_contract_hash"]);
        (package, interface, pin)
    }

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
                {"op": "put_interface", "signature": "() -> ExitStatus", "id": "entry", "name": "unified_minimal.main",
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
            "package_name": committed["package_name"], "target": "linux-x86_64",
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
                {"op": "put_interface", "signature": "() -> ExitStatus", "id": "entry", "name": "unified_verified.main",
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
                {"op": "put_interface", "signature": "() -> ExitStatus", "id": "entry", "name": "unified_vertical.main",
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
        assert_eq!(imported["version_hash"], committed["version_hash"]);
        let built = builder.call("build_package", json!({
            "package_name": imported["package_name"], "target": "linux-x86_64",
        })).unwrap();
        let artifact = built["artifact"].as_str().unwrap().to_owned();
        let outcome = std::process::Command::new(&artifact).output().unwrap();
        assert_eq!(outcome.status.code(), Some(3), "{}", outcome.status);
        assert!(outcome.stdout.is_empty());
    }

    #[test]
    fn package_metadata_uses_the_spg_reader_budget() {
        let state = private_state_directory();
        let path = state.path().join("package.json");
        File::create(&path).unwrap().set_len(64 << 20).unwrap();
        let error = read_json::<Value>(&path).unwrap_err();
        assert!(error.message.contains("metadata exceeds byte limit"), "{error}");
    }

    #[test]
    fn reopens_only_matching_unified_catalogs() {
        for store in [StateStore::File, StateStore::Sqlite] {
            let state = private_state_directory();
            let id = {
                let mut server = Server::open_with_store(state.path(), store).unwrap();
                publish_unified_provider(&mut server, "restore_probe", "1", 42).0
            };
            {
                let server = Server::open_with_store(state.path(), store).unwrap();
                let mut changed = server.state.clone();
                changed.snapshots.get_mut(&id).unwrap().name = "changed".into();
                server.storage.save_state(&changed).unwrap();
            }
            let error = Server::open_with_store(state.path(), store).err().expect("mismatched snapshot");
            assert!(error.message.contains(&id), "{error}");
        }
    }

    fn published_slot(response: &Value) -> String {
        assert!(response.get("snapshot_id").is_none(), "{response}");
        unified_key(response["package_name"].as_str().unwrap())
    }

    fn slot_name(key: &str) -> &str {
        key.strip_prefix("unified:").unwrap()
    }

    /// Publish a minimal unified-profile provider: one constant function
    /// bound to its entry interface. Returns the catalog slot and VersionHash.
    pub(super) fn publish_unified_provider(
        server: &mut Server, name: &str, label: &str, result: i64,
    ) -> (String, String) {
        publish_unified_source(server, name, label, &format!("{{ return {result}i32; }}"))
    }

    fn publish_unified_source(
        server: &mut Server, name: &str, label: &str, source: &str,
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
                 "canonical_body": source,
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": format!("{name}.value"),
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
        let snapshot = published_slot(&committed);
        let version_hash = server.state.snapshots[&snapshot].tables["versions"]
            .keys().next().unwrap().clone();
        (snapshot, version_hash)
    }

    /// Author the new contents on a separate server. Replacing a live
    /// publication by import requires the previously observed inputs.
    pub(super) fn replace_unified_provider(
        server: &mut Server, name: &str, label: &str, result: i64,
    ) -> (String, String) {
        let directory = private_state_directory();
        let mut source = Server::open(directory.path()).unwrap();
        let (id, version) = publish_unified_provider(&mut source, name, label, result);
        let path = source.package_path(&source.state.snapshots[&id]).unwrap();
        let current = server.active_unified(name).unwrap().unwrap().1.publication_inputs().unwrap();
        let imported = server.call("import_package", json!({
            "path": path, "expected_current": current,
        })).unwrap();
        assert_eq!(published_slot(&imported), id);
        assert_eq!(imported["version_hash"], version);
        (id, version)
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
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": format!("{name}.main"),
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        }))
    }

    /// The production unified resolver (plan item 040): an available exact
    /// dependency resolves. The active unified provider must have the
    /// exact pinned VersionHash. Verify and commit admit the consumer
    /// with the resolved provider feeding the authorized
    /// graph, and the ADR-075 publication projection keeps the provider
    /// outside the caller's membership while the declared slot enters it
    /// without its selected version (U-IMP-6). Re-pinning the slot to another
    /// published snapshot of the same package resolves the new selection and
    /// changes the consumer’s import pins without changing its
    /// VersionHash (ADR-073).
    #[test]
    fn unified_import_slot_resolves_the_published_provider() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (first_id, first_hash) =
            publish_unified_provider(&mut server, "unified_provider", "1", 7);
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
        let first_snapshot = published_slot(&committed);
        let consumer_version = server.state.snapshots[&first_snapshot].tables["versions"]
            .keys().next().unwrap().clone();
        assert_eq!(
            server.state.snapshots[&first_snapshot].tables["imports"]
                ["unified_provider:native_package"]["version"],
            json!(first_hash),
        );

        let (second_id, second_hash) =
            replace_unified_provider(&mut server, "unified_provider", "2", 8);
        assert_ne!(first_hash, second_hash, "distinct selections carry distinct VersionHashes");
        assert_eq!(first_id, second_id);

        // Re-pin the same slot to the second published snapshot of the same
        // package: the exact new pin resolves (the first provider cannot
        // satisfy it), the resolved import changes and the consumer's
        // VersionHash stays the same (ADR-073, U-IMP-6).
        let reopened = server.call("open_workspace", json!({"package_name": slot_name(&first_snapshot)})).unwrap();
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
        let second_snapshot = published_slot(&committed);
        assert_eq!(second_snapshot, first_snapshot);
        assert_eq!(
            server.state.snapshots[&second_snapshot].tables["versions"]
                .keys().next().unwrap(),
            &consumer_version,
            "re-pinning preserves the caller VersionHash",
        );
        assert_eq!(
            server.state.snapshots[&second_snapshot].tables["imports"]
                ["unified_provider:native_package"]["version"],
            json!(second_hash),
        );
    }

    #[test]
    fn unified_catalog_uses_names_and_rejects_historical_selectors() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (slot, version) = publish_unified_provider(&mut server, "identity_provider", "1", 1);
        let path = server.package_path(&server.state.snapshots[&slot]).unwrap();
        assert!(path.join("package.pb").is_file() && !path.join("package.json").exists());
        let package = server.call("import_package", json!({"path": path})).unwrap();
        assert_eq!(package["version_hash"], version);
        assert_eq!(package["imports"], json!({}));
        let workspace = server.call("open_workspace", json!({"package_name":"identity_provider"})).unwrap();
        assert!(workspace.get("base_snapshot").is_none());
        let (same, other) = replace_unified_provider(&mut server, "identity_provider", "2", 2);
        assert_eq!(same, slot);
        assert_ne!(version, other);
        assert_eq!(server.state.snapshots.len(), 1);
        assert!(server.call("build_package", json!({"package_name":"identity_provider",
            "target":"linux-x86_64", "expected_version_hash": version})).is_err());
        assert!(server.call("build_package", json!({"package_name":"identity_provider",
            "target":"linux-x86_64", "expected_imports":{"invented":"bogus"}})).is_err());
        for value in [package, workspace] {
            assert!(value.get("snapshot_id").is_none());
        }
        for args in [json!({"snapshot_id":slot}), json!({"snapshot_id":other}),
                     json!({"package_name":"identity_provider","snapshot_id":slot})] {
            assert!(server.call("open_workspace", args).is_err());
        }
        assert!(server.call("import_package", json!({"path":path, "expected_snapshot_id":slot})).is_err());
    }

    #[test]
    fn unified_package_metadata_requires_a_named_protobuf_object() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let (slot, _) = publish_unified_provider(&mut server, "metadata", "1", 1);
        let program = &server.state.snapshots[&slot];
        let path = server.package_path(program).unwrap();
        let file = path.join("package.pb");
        let fields = json!([program.name, program.selection]);
        write_object(&file, &fields).unwrap();
        let error = server.call("import_package", json!({"path":path})).unwrap_err();
        assert!(error.message.contains("noncanonical Protobuf object"), "{error}");
        write_package_metadata(&path, &server.state.snapshots[&slot]).unwrap();
        fs::write(path.join("package.json"), b"{}").unwrap();
        let error = server.call("import_package", json!({"path":path})).unwrap_err();
        assert!(error.message.contains("ambiguous package metadata"), "{error}");
    }

    /// Missing, wrong-pinned, ambiguous and edition-incompatible unified
    /// dependencies are rejected fail-closed (plan item 040): the resolver
    /// never substitutes a version for a missing selected one, ambiguity
    /// reports the conflicting catalog slots in sorted order (022) and the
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

        // Simulate a corrupt catalog with a duplicate name. Neither
        // publication can be selected even when the version is identical.
        let mut replica = server.state.snapshots[&provider_id].clone();
        replica.tables.get_mut("imports").unwrap()
            .insert("libcrypto:shared_library_only".to_owned(),
                json!({"library": "libcrypto", "type": "shared_library_only",
                    "version": "3.0"}));
        let replica_id = format!("invalid-duplicate-{provider_id}");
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
        let replica_id = format!("invalid-duplicate-{provider_id}");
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
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": "unified_consumer.main",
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
        let snapshot = published_slot(&committed);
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
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": "unified_consumer.main",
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
        let snapshot = published_slot(&committed);
        assert_ne!(snapshot, provider_id);
    }

    /// A qualified package/interface call authors through the production
    /// change-set surface (plan item 102): the consumer declares the exact
    /// slot through put_import, retains the requirement rows (the interface,
    /// its public contract and the exact signature) without staging a local
    /// implementation. The suspending caller's qualified spelling lowers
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
        // and public contract re-derive the provider's exact identities.
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "unified-package-call-retained-rows",
            "operations": [
                {"op": "put_import", "library": "unified_provider",
                 "type": "native_package", "version": provider_hash},
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_interface", "signature": "() -> I32", "id": "requirement",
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
        assert!(program.tables["functions"].is_empty());
        assert_eq!(requirement["function_signature_hash"], provider_interface["function_signature_hash"]);
        let raw = server.call("inspect_spg", json!({"workspace_id":id})).unwrap();
        let key = requirement["interface_hash"].as_str().unwrap();
        assert_eq!(raw["tables"]["interfaces"][key]["functionSignatureHash"],
            requirement["function_signature_hash"]);
        let inline = server.call("inspect_spg", json!({
            "workspace_id":id, "mode":"inline", "table":"interfaces", "key":key,
        })).unwrap();
        assert_eq!(inline["tables"]["interfaces"][key]["function_signature"]["text"], "() -> I32");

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

        // A qualified subexpression alone cannot authorize a stackful body.
        for (case, source) in [
            ("plain", "{ return 7i32; }"),
            ("arithmetic", "{ return unified_provider::value() + 1i32; }"),
        ] {
            let error = server.call("apply_change_set", json!({
                "workspace_id": id, "expected_revision": revision,
                "idempotency_key": format!("unsupported-stackful-{case}"),
                "operations": [{"op":"put_function", "id":"caller",
                    "signature":"() -> I32 effects(suspends)",
                    "canonical_body":source, "provided_contract":contract_hash}],
            })).unwrap_err();
            assert_eq!(error.code, "InvalidArguments");
            assert!(error.message.contains("stackful suspension requires an admitted fiber boundary"), "{error}");
        }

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
                {"op": "put_interface", "signature": "() -> I32 effects(suspends)", "id": "api", "name": "unified_consumer.caller",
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
        assert_eq!(reference.function_signature_hash, requirement["function_signature_hash"]);

        // Verify, commit and the save/load round-trip admit the resolved
        // reference. The suspending caller stays outside the scalar proof
        // program, but the selected provider must still be proved.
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
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": "unified_foreign.work",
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

        for (key, signature, convention, diagnostic) in [
            ("cc", "(f: CFunction<I32,I32>) -> I32", "SysV", "unsupported foreign calling convention"),
            ("type", "(f: CFunction<Unit,I32>) -> I32", "C", "unsupported C function pointer"),
            ("safe", "safe () -> CFunction<I32,I32>", "C", "cannot be explicitly safe"),
        ] {
            let error = server.call("apply_change_set", json!({
                "workspace_id": id, "expected_revision": revision,
                "idempotency_key": format!("rejected-callback-{key}"),
                "operations": [
                    {"op": "put_function", "id": "wrong", "signature": signature,
                     "canonical_body": {"foreign": {"library": "support",
                         "type": "shared_library_only", "symbol": "choose",
                         "callingConvention": convention}},
                     "provided_contract": contract_hash},
                ],
            })).unwrap_err();
            assert!(error.message.contains(diagnostic), "{error}");
        }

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
                {"op": "put_interface", "signature": "unsafe (path: ByteSlice, flags: I32, mode: I32) -> I32", "id": "api", "name": "unified_rules.open",
                 "public_contract": {"local": "open_surface"}},
                {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "open"},
                 "expected_implementation": null, "arch": "aarch64", "os": "macos"},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        assert!(committed["package_name"].is_string(), "{committed}");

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
    /// the catalog slot.
    fn commit_unified_foreign_export_fixture(
        server: &mut Server, name: &str, library: &str, symbol: &str, export_symbol: &str,
    ) -> String {
        commit_unified_foreign_export_with_policy(
            server, name, library, symbol, export_symbol, "static_library_only",
        )
    }

    fn commit_unified_foreign_export_with_policy(
        server: &mut Server, name: &str, library: &str, symbol: &str, export_symbol: &str, policy: &str,
    ) -> String {
        commit_typed_foreign_export(server, name, library, symbol, export_symbol, policy, "(value: I32) -> I32")
    }

    fn commit_typed_foreign_export(
        server: &mut Server, name: &str, library: &str, symbol: &str, export_symbol: &str,
        policy: &str, signature: &str,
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
                {"op": "put_import", "library": library, "type": policy},
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "foreign", "signature": signature,
                 "canonical_body": {"foreign": {"library": library,
                     "type": policy, "symbol": symbol,
                     "callingConvention": "C"}},
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": signature, "id": "api", "name": format!("{name}.foreign"),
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
        published_slot(&committed)
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
    #[test]
    fn unified_callback_export() {
        use std::process::Command;
        let fixtures = tempfile::tempdir().unwrap();
        let source = fixtures.path().join("provider.c");
        let object = fixtures.path().join("provider.o");
        fs::write(&source, r#"
            typedef int (*callback)(int, double);
            callback choose(callback f, int x) {
                return f && f(x, 0.5) == 42 ? f : 0;
            }
        "#).unwrap();
        assert!(Command::new("cc").args(["-fPIC", "-c"]).arg(&source)
            .arg("-o").arg(&object).status().unwrap().success());
        for (policy, linkage, extension) in [
            ("static_library_first", "static", "a"),
            ("shared_library_first", "shared", "so"),
        ] {
            let state = private_state_directory();
            let mut server = Server::open(state.path()).unwrap();
            let snapshot = commit_typed_foreign_export(&mut server, "cb", "callback_probe", "choose",
                "llmlang_c_choose", policy,
                "unsafe (callback: CFunction<I32,F64,I32>, value: I32) -> CFunction<I32,F64,I32>");
            let args = json!({
                "package_name": slot_name(&snapshot), "target": "linux-x86_64", "artifact_kind": "c_shared",
            });
            let directory = state.path().join("native-libraries/linux-x86_64");
            fs::create_dir_all(&directory).unwrap();
            let archive = directory.join("libcallback_probe.a");
            let shared = directory.join("libcallback_probe.so");
            assert!(Command::new("cc").arg("-shared").arg(&object).arg("-o")
                .arg(&shared).status().unwrap().success());
            if linkage == "static" {
                // A valid shared alternative cannot rescue a selected archive.
                fs::write(&archive, b"invalid").unwrap();
                let error = server.call("build_package", args.clone()).unwrap_err();
                assert!(error.message.contains("regular static archive"), "{error}");
                fs::remove_file(&archive).unwrap();
            }
            assert!(Command::new("ar").arg("rcs").arg(&archive).arg(&object).status().unwrap().success());
            let built = server.call("build_package", args.clone()).unwrap();
            let mut stale = args;
            stale["expected_native_resolutions"] = built["native_resolutions"].clone();
            stale["expected_native_resolutions"][0]["contract"]["callbacks"][1]["contract"]["calling_convention"]
                = json!("SysV");
            assert_eq!(server.call("build_package", stale).unwrap_err().code, "MissingDependency");
            let selected = &built["native_resolutions"][0];
            assert_eq!(selected["symbol"], "choose");
            assert_eq!(selected["linkage"], linkage);
            assert_eq!(selected["type"], policy);
            assert_eq!(selected["identity"], verification_runs::file_digest(
                &directory.join(format!("libcallback_probe.{extension}"))).unwrap());
            let callbacks = selected["contract"]["callbacks"].as_array().unwrap();
            assert_eq!(callbacks.len(), 2);
            assert_eq!(callbacks[0]["slot"], json!({"parameter": 0}));
            assert_eq!(callbacks[1]["slot"], "result");
            for callback in callbacks {
                assert_eq!(callback["spelling"], "CFunction<I32,F64,I32>");
                assert_eq!(callback["contract"]["calling_convention"], "C");
                assert_eq!(callback["contract"]["target_abi"], "linux-x86_64-sysv");
            }
            let consumer = fixtures.path().join("client.c");
            let binary = fixtures.path().join("client");
            fs::write(&consumer, r#"
                static int calls;
                static int plus(int x, double y) { ++calls; return x + (int)(2*y); }
                int main(void) {
                    if (llmlang_c_choose(0, 0)) return 1;
                    int (*f)(int, double) = llmlang_c_choose(plus, 41);
                    return f != plus || calls != 1 || f(18, 1.5) != 21 || calls != 2;
                }
            "#).unwrap();
            assert!(Command::new("cc").args(["-Werror", "-include"]).arg(built["header"].as_str().unwrap())
                .arg(&consumer).arg(built["artifact"].as_str().unwrap()).arg("-o").arg(&binary)
                .status().unwrap().success());
            assert!(Command::new(&binary).status().unwrap().success(), "{linkage}");
        }
    }

    #[test]
    fn unified_callback_export_requires_the_exact_retained_prototype() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let signature = "unsafe (f: CFunction<CConstPtr<U8>,I32>) -> CFunction<I32,I32>";
        let snapshot = commit_typed_foreign_export(&mut server, "callbacks", "callback_probe",
            "choose", "llmlang_c_choose", "shared_library_only", signature);
        let version = Server::unified_version_hash(&server.state.snapshots[&snapshot]).unwrap().to_owned();
        // Check the retained requirement and binding separately from source
        // admission. A prototype alone cannot authorize an indirect call.
        for (client, prototype) in [
            ("consumer", signature),
            ("changed_arg", "unsafe (f: CFunction<CMutPtr<U8>,I32>) -> CFunction<I32,I32>"),
            ("changed_result", "unsafe (f: CFunction<CConstPtr<U8>,I32>) -> CFunction<I32,F64>"),
        ] {
            let workspace = server.call("create_package", json!({
                "name": client, "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                "unified": true,
            })).unwrap();
            let id = workspace["workspace_id"].as_str().unwrap();
            server.call("apply_change_set", json!({
                "workspace_id": id, "expected_revision": 0, "idempotency_key": "retain",
                "operations": [
                    {"op":"put_import","library":"callbacks","type":"native_package","version":version},
                    {"op":"put_contract","id":"plain","rules":[]},
                    {"op":"put_interface","signature":prototype,"id":"required",
                     "name":"callbacks.foreign","public_contract":{"local":"plain"}}
                ],
            })).unwrap();
            let package = server.state.workspaces[id].program.package();
            let required = changes::pinned_package_requirement(&package, "callbacks", "callbacks.foreign").unwrap();
            let provider = &server.state.snapshots[&snapshot];
            let select = |target| publication::select_package_binding(
                provider, &required, &required.qualified_interface, target,
            );
            assert!(select(native::MACOS_AARCH64).is_err());
            if prototype == signature {
                let selected = select(native::LINUX_X86_64).unwrap();
                assert_eq!(selected.interface_hash, required.required_interface_hash);
                let row = &provider.tables["functions"][selected.implementation_hash];
                assert_eq!(row["provided_contract_hash"], required.required_contract_hash);
                assert_eq!(row["function_signature_hash"], required.function_signature_hash);
            } else {
                assert!(select(native::LINUX_X86_64).is_err());
            }
        }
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
            "package_name": slot_name(&snapshot), "target": "linux-x86_64", "artifact_kind": "c_shared",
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
            "package_name": slot_name(&snapshot), "target": "linux-x86_64", "artifact_kind": "c_shared",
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

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn unified_archive_staging_honors_the_selected_identity() {
        let library = "llmlang_ranked";
        const OTHER: &str = "LLMLANG_TEST_OTHER_ARCHIVE";
        const SYMBOL: &str = "LLMLANG_TEST_RANKED_SYMBOL";
        let Some(other) = std::env::var_os(OTHER) else {
            // Only the higher ranked archive defines the requested symbol.
            // Put it second in path order, with LIBRARY_PATH local to a child.
            let first = tempfile::tempdir().unwrap();
            let second = tempfile::tempdir().unwrap();
            let mut candidates = [(&first, "ranked_first"), (&second, "ranked_second")]
                .map(|(root, symbol)| {
                    let path = static_archive_fixture(root.path(), library, symbol, "return value;");
                    (verification_runs::file_digest(&path).unwrap(), path, symbol)
                });
            candidates.sort();
            let [(_, other, _), (_, selected, symbol)] = candidates;
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "tests::unified_archive_staging_honors_the_selected_identity"])
                .env(OTHER, other).env(SYMBOL, symbol)
                .env("LIBRARY_PATH", selected.parent().unwrap())
                .output().unwrap();
            assert!(output.status.success(), "{}{}", String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr));
            return;
        };

        let state = private_state_directory();
        install_staged_archive(state.path(), "linux-x86_64", Path::new(&other));
        let symbol = std::env::var(SYMBOL).unwrap();
        let directory = PathBuf::from(std::env::var_os("LIBRARY_PATH").unwrap());
        let identity = verification_runs::file_digest(&directory.join(format!("lib{library}.a"))).unwrap();
        let mut server = Server::open(state.path()).unwrap();
        let snapshot = commit_unified_foreign_export_fixture(
            &mut server, "unified_ranked", library, &symbol, "llmlang_c_ranked",
        );
        let built = server.call("build_package", json!({
            "package_name": slot_name(&snapshot), "target": "linux-x86_64", "artifact_kind": "c_shared",
        })).unwrap();
        let receipt = &built["native_resolutions"][0];
        assert_eq!(receipt["identity"], identity);
        assert!(receipt.get("path").is_none());
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
    #[test]
    fn unified_shared_provider_is_bound_to_the_checked_companion_without_archive_fallback() {
        let state = private_state_directory();
        let fixtures = tempfile::tempdir().unwrap();
        let library = "llmlang_dynamic_fixture";
        let symbol = "llmlang_dynamic_multiply";
        let archive = static_archive_fixture(fixtures.path(), library, symbol, "return -1;");
        install_staged_archive(state.path(), "linux-x86_64", &archive);
        let source = fixtures.path().join("shared.c");
        let so = state.path().join("native-libraries/linux-x86_64").join(format!("lib{library}.so"));
        let compile = |definition: &str| {
            fs::write(&source, definition).unwrap();
            let status = std::process::Command::new("cc").args(["-shared", "-fPIC"])
                .arg(&source).arg("-o").arg(&so).status().unwrap();
            assert!(status.success());
        };
        let mut server = Server::open(state.path()).unwrap();
        let snapshot = commit_unified_foreign_export_with_policy(&mut server,
            "dynamic_fixture", library, symbol, "llmlang_c_multiply", "shared_library_first");
        let args = json!({"package_name": slot_name(&snapshot), "target": "linux-x86_64", "artifact_kind": "c_shared"});
        fs::copy(&archive, &so).unwrap();
        let error = server.call("build_package", args.clone()).unwrap_err();
        assert_eq!(error.code, "BuildFailed");
        assert!(error.message.contains("conflicting native artifact identity"), "{error}");
        for bad in ["int other(int x) { return x; }", "int llmlang_dynamic_multiply = 7;"] {
            compile(bad);
            let error = server.call("build_package", args.clone()).unwrap_err();
            assert_eq!(error.code, "BuildFailed");
            assert!(error.message.contains("does not define function"), "{error}");
        }
        compile("extern int missing_native_helper(int);\n\
            int llmlang_dynamic_multiply(int x) { return missing_native_helper(x); }");
        let error = server.call("build_package", args.clone()).unwrap_err();
        assert_eq!(error.code, "BuildFailed");
        assert!(error.message.contains("cannot link staged shared native artifact"), "{error}");
        compile("#include <errno.h>\n__attribute__((constructor)) static void init(void) { errno = 99; }\n\
            int llmlang_dynamic_multiply(int x) { return 7 * x; }");
        let expected = verification_runs::file_digest(&so).unwrap();
        let built = server.call("build_package", args).unwrap();
        let selected = &built["native_resolutions"][0];
        assert_eq!(selected["linkage"], "shared");
        assert_eq!(selected["identity"], expected);
        let provider = &built["native_providers"][0];
        assert_eq!(provider["soname"], unified_native::shared_filename(&expected));
        let copy = Path::new(provider["artifact"].as_str().unwrap());
        assert_eq!(verification_runs::file_digest(copy).unwrap(), expected);
        fs::remove_file(so).unwrap();
        // Relocate the consumer and the checked companion together. No source
        // directory, search path, archive or original provider is required.
        let relocated = fixtures.path().join("relocated");
        fs::create_dir(&relocated).unwrap();
        let library = relocated.join("libclient.so");
        fs::copy(built["artifact"].as_str().unwrap(), &library).unwrap();
        fs::copy(copy, relocated.join(copy.file_name().unwrap())).unwrap();
        let client = relocated.join("client");
        fs::write(&source, "#include <errno.h>\nextern int llmlang_c_multiply(int);\n\
            int main(void) { errno = 17; return llmlang_c_multiply(6) != 42 || errno != 17 \
                || llmlang_c_multiply(3) != 21 || errno != 17; }").unwrap();
        assert!(std::process::Command::new("cc").arg(&source).arg(&library)
            .arg("-o").arg(&client).status().unwrap().success());
        let run = std::process::Command::new(&client).current_dir(fixtures.path()).output().unwrap();
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    }

    #[test]
    fn unified_transitive_foreign_import_uses_the_declaring_packages_slot() {
        let state = private_state_directory();
        let fixtures = tempfile::tempdir().unwrap();
        let mut server = Server::open(state.path()).unwrap();
        let library = "llmlang_private_math";
        let archive = static_archive_fixture(fixtures.path(), library, "triple", "return 3 * value;");
        install_staged_archive(state.path(), "linux-x86_64", &archive);
        let vendor = commit_unified_foreign_export_fixture(&mut server, "vendor", library, "triple", "llmlang_c_triple");
        let version = Server::unified_version_hash(&server.state.snapshots[&vendor]).unwrap().to_owned();
        let client = server.call("create_package", json!({
            "name": "client", "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = &client["workspace_id"];
        let requirements = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0, "idempotency_key": "requirement",
            "operations": [
                {"op":"put_import","library":"vendor","type":"native_package","version":version},
                {"op":"put_import","library":library,"type":"static_library_only","version":"unavailable"},
                {"op":"put_contract","id":"plain","rules":[]},
                {"op":"put_interface","signature":"(value: I32) -> I32","id":"requirement",
                 "name":"vendor.foreign","public_contract":{"local":"plain"}}
            ],
        })).unwrap();
        let contract = &requirements["identities"]["plain"];
        let staged = server.call("apply_change_set", json!({
            "workspace_id":id, "expected_revision":requirements["revision"], "idempotency_key":"caller",
            "operations":[
                {"op":"put_function","id":"main","signature":"() -> ExitStatus",
                 "canonical_body":"{ return vendor::foreign(7i32); }","provided_contract":contract,
                 "arch":"x86_64","os":"linux"},
                {"op":"put_interface","signature":"() -> ExitStatus","id":"entry",
                 "name":"client.main","public_contract":contract},
                {"op":"bind","interface":{"local":"entry"},"implementation":{"local":"main"},
                 "expected_implementation":null,"arch":"x86_64","os":"linux"},
                {"op":"set_entry_point","implementation":{"local":"main"},"expected_implementation":null}
            ],
        })).unwrap();
        let scope = json!({"workspace_id":id,"expected_revision":staged["revision"]});
        let program = &server.state.workspaces[id.as_str().unwrap()].program;
        let members = publication::target_members(&server, program, native::LINUX_X86_64, false).unwrap();
        let package = server.combine_selected(program, &server.selected_providers(&members).unwrap()).unwrap();
        server.check_graph(program, &package, None).unwrap();
        let (implementation, slot) = members.foreign.iter().next().unwrap();
        assert_eq!(members.foreign.len(), 1);
        assert_eq!(slot.slot.version, None);
        let row = &package.tables["functions"][implementation];
        let resolve = |scope| unified_native::resolve_scoped_declaration(
            &package, row, native::LINUX_X86_64, Some(state.path()), scope,
        );
        assert_eq!(resolve(None).unwrap_err().code, "BuildFailed");
        let (_, receipt) = resolve(Some(slot)).unwrap();
        assert_eq!(receipt.owners, BTreeMap::from([("vendor".into(), version)]));
        assert_eq!(receipt.identity, verification_runs::file_digest(&archive).unwrap());
        // Resolution does not prove a linked foreign implementation. Keep the
        // scalar dependency gate closed for this unsupported call boundary.
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], false, "{verified}");
        assert_eq!(verified["dependency_upgrade"]["failures"][0]["qualified_interface"], "vendor.foreign");
        assert_eq!(server.call("commit_workspace", scope).unwrap_err().code, "VerificationFailed");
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
        let args = json!({"package_name": slot_name(&snapshot), "target": "linux-x86_64",
            "artifact_kind": "c_shared"});
        let first = server.call("build_package", args.clone()).unwrap();
        let mut replay = args.clone();
        replay["expected_native_resolutions"] = first["native_resolutions"].clone();
        let second = server.call("build_package", replay.clone()).unwrap();

        // The resolved artifact fields: the exact slot, the actual linkage,
        // the content-hash artifact identity, its provenance and the computed
        // Function ABI Contract of the emitted call.
        let resolutions = first["native_resolutions"].as_array().unwrap();
        assert_eq!(resolutions.len(), 1, "{first}");
        let resolution = &resolutions[0];
        assert_eq!(resolution["library"], "llmlang_receipt_math", "{first}");
        assert_eq!(resolution["owners"], json!({"unified_receipt": Server::unified_version_hash(&server.state.snapshots[&snapshot]).unwrap()}));
        let declaration = server.state.snapshots[&snapshot].tables["functions"].values().next().unwrap();
        assert_eq!(resolution["impl_hash"], declaration["impl_hash"]);
        assert_eq!(resolution["assumed_contract_hash"], declaration["provided_contract_hash"]);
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
        assert_eq!(first["verification_context"]["foreign_assumptions"], "ASSUMED");
        assert_eq!(first["verification_context"]["native_resolutions_digest"],
            hash(&first["native_resolutions"]).unwrap());
        for field in ["native_imports", "native_resolutions", "verification_context", "resolved_dependencies"] {
            assert_eq!(first[field], second[field], "{field} of {first} vs {second}");
        }
        for field in ["identity", "impl_hash", "assumed_contract_hash", "owners", "symbol", "contract",
            "linkage", "provenance", "version"] {
            let mut changed = replay.clone();
            changed["expected_native_resolutions"][0][field] = json!("changed");
            let error = server.call("build_package", changed).unwrap_err();
            assert_eq!(error.code, "MissingDependency", "{field}: {error}");
        }
        let published = Path::new(first["artifact"].as_str().unwrap());
        let before = verification_runs::file_digest(published).unwrap();
        let replacement = static_archive_fixture(fixtures.path(), "llmlang_receipt_math",
            "llmlang_receipt_triple", "return value * 4;");
        install_staged_archive(state.path(), "linux-x86_64", &replacement);
        assert_eq!(server.call("build_package", replay).unwrap_err().code, "MissingDependency");
        assert_eq!(verification_runs::file_digest(published).unwrap(), before);
        let rebuilt = server.call("build_package", args).unwrap();
        assert_ne!(rebuilt["native_resolutions"][0]["identity"], identity);
        assert_ne!(rebuilt["verification_context"], first["verification_context"]);
        let directory = |result: &Value| server.proof_directory(Some(&result["verification_context"])).unwrap();
        assert_ne!(directory(&first), directory(&rebuilt));
        assert_eq!(directory(&first), directory(&second));
        assert_eq!(server.proof_directory(None).unwrap(), state.path().join("proof-cache"));
    }

    #[test]
    fn active_darwin_build_rejects_version_one_native_receipts_before_linking() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "darwin_receipt", "unified": true,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let signature = "unsafe (fd: I32, command: I32, minimum: I32) -> I32";
        let staged = server.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "darwin-variadic-receipt",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_import", "library": "darwin_receipt_probe", "type": "static_library_only"},
                {"op": "put_contract", "id": "variadic", "rules": [
                    {"kind": "foreign_abi", "predicate": {"variadic_after": 2}}
                ]},
                {"op": "put_function", "id": "foreign", "signature": signature,
                 "canonical_body": {"foreign": {"library": "darwin_receipt_probe",
                     "type": "static_library_only", "symbol": "fcntl", "callingConvention": "C"}},
                 "provided_contract": {"local": "variadic"}, "arch": "aarch64", "os": "macos"},
                {"op": "put_interface", "id": "api", "name": "darwin_receipt.foreign",
                 "signature": signature, "public_contract": {"local": "variadic"}},
                {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "foreign"},
                 "arch": "aarch64", "os": "macos", "expected_implementation": null},
            ],
        })).unwrap();
        let committed = server.call("commit_workspace", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": staged["revision"],
        })).unwrap();

        // Discovery reads the archive header and hashes the contents. This
        // empty archive isolates that pre-link path without claiming an SDK
        // provider, a linkable fcntl implementation or a Darwin execution.
        let directory = state.path().join("native-libraries/macos-aarch64");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("libdarwin_receipt_probe.a"), b"!<arch>\n").unwrap();
        let snapshot = published_slot(&committed);
        let program = &server.state.snapshots[&snapshot];
        let target = native::MACOS_AARCH64;
        let members = publication::target_members(&server, program, target, false).unwrap();
        let dependencies = server.selected_providers(&members).unwrap();
        let dependency_receipt = members.receipt();
        let bindings = members.selected_bindings();
        let mut package = server.combine_selected(program, &dependencies).unwrap();
        let (output, _) = server.native_output_selected(
            program, &mut package, target, false, RuntimeProfile::Auto, None,
            Some((&dependencies, members)), None, None,
        ).unwrap();
        let receipt = unified_native::receipt(&output).unwrap();
        assert_eq!(receipt.as_array().unwrap().len(), 1);
        assert_eq!(receipt[0]["contract"]["formula_version"], 2);
        assert_eq!(receipt[0]["contract"]["parameters"][2]["placement"],
            json!({"stack_slot": {"byte_offset": 0, "byte_size": 8}}));

        // Version 1 recorded x2. Write the old receipt as historical data,
        // then read it back through the existing JSON request reader.
        let args = json!({"package_name": "darwin_receipt", "target": "macos-aarch64"});
        let build: Build = serde_json::from_value(args.clone()).unwrap();
        let active = build.build_inputs(program, &dependency_receipt, bindings, &receipt, &output.source, None).unwrap();
        let mut historical = active.clone();
        historical["native_resolutions"][0]["contract"]["formula_version"] = json!(1);
        historical["native_resolutions"][0]["contract"]["parameters"][2]["placement"] = json!({"registers": ["x2"]});
        let path = state.path().join("historical-build-inputs.json");
        let bytes = serde_json::to_vec(&historical).unwrap();
        fs::write(&path, &bytes).unwrap();
        let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();

        let mut native_replay = args.clone();
        native_replay["expected_native_resolutions"] = saved["native_resolutions"].clone();
        let error = server.call("build_package", native_replay).unwrap_err();
        assert_eq!(error.code, "MissingDependency");
        assert!(error.message.contains("recorded native resolution does not match"), "{error}");

        let mut full_replay = args;
        full_replay["expected_build_inputs"] = saved;
        let error = server.call("build_package", full_replay).unwrap_err();
        assert_eq!(error.code, "MissingDependency");
        assert!(error.message.contains("recorded build inputs differ"), "{error}");
        assert_eq!(fs::read(path).unwrap(), bytes);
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
                {"op": "put_interface", "signature": "() -> ExitStatus", "id": "entry", "name": "unified_two_target.main",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"},
                 "implementation": {"local": "main"}, "expected_implementation": null},
                {"op": "put_interface", "signature": "(value: I32) -> I32", "id": "linux_api",
                 "name": "unified_two_target.linux_math", "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "linux_api"},
                 "implementation": {"local": "foreign_math"}, "expected_implementation": null,
                 "arch": "x86_64", "os": "linux"},
                {"op": "put_interface", "signature": "(value: I32) -> I32", "id": "macos_api",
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
        let snapshot = published_slot(&committed);

        // The Linux build resolves and links its own static archive and never
        // probes the macOS backend: the missing macOS implementation of the
        // macOS-only binding is not a Linux dependency, so the executable
        // builds and runs.
        install_staged_archive(state.path(), "linux-x86_64", &archive);
        let built = server.call("build_package", json!({
            "package_name": slot_name(&snapshot), "target": "linux-x86_64",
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
            "package_name": slot_name(&snapshot), "target": "macos-aarch64",
        })).unwrap_err();
        assert_eq!(failure.code, "BuildFailed");
        assert!(failure.message.contains(
            "no eligible native artifact candidate for System:shared_library_only on macos-aarch64-c"),
            "{failure}");

        // Keep the same Linux-compatible bytes in the Darwin staging
        // directory. The target path alone must exclude them on Linux.
        let libraries = state.path().join("native-libraries");
        fs::rename(libraries.join("linux-x86_64"), libraries.join("macos-aarch64")).unwrap();
        let failure = server.call("build_package", json!({
            "package_name": slot_name(&snapshot), "target": "linux-x86_64",
        })).unwrap_err();
        assert_eq!(failure.code, "BuildFailed");
        assert!(failure.message.contains(
            "no eligible native artifact candidate for llmlang_two_target_math:static_library_only on linux-x86_64-sysv"),
            "{failure}");
    }

    /// Change the selected import pin while preserving the version
    /// projection when the same slot was already declared.
    pub(super) fn republish_with_changed_pin(
        server: &mut Server, snapshot: &str, slot: &str, new_pin: &str, key: &str,
    ) -> Value {
        let reopened = server.call("open_workspace", json!({"package_name": slot_name(&snapshot)})).unwrap();
        let workspace_id = reopened["workspace_id"].as_str().unwrap().to_owned();
        let revision = reopened["revision"].as_u64().unwrap();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": revision,
            "idempotency_key": key,
            "operations": [
                {"op": "put_import", "library": slot, "type": "native_package", "version": new_pin},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": workspace_id, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        server.call("commit_workspace", scope).unwrap()
    }

    #[test]
    fn unified_publication_replaces_one_live_directory_and_discards_retired_snapshots() {
        for store in [StateStore::File, StateStore::Sqlite] {
            let state = private_state_directory();
            let mut server = Server::open_with_store(state.path(), store).unwrap();
            let (old_helper, old_pin) = publish_unified_provider(&mut server, "helper", "1", 7);
            let old_body = server.state.snapshots[&old_helper].tables["functions"]
                .values().next().unwrap()["body_hash"].as_str().unwrap().to_owned();
            let workspace = stage_unified_consumer_slot(
                &mut server, "provider", "helper", Some(&old_pin));
            let staged = author_unified_consumer(&mut server, &workspace, 0, "provider").unwrap();
            let published = server.call("commit_workspace", json!({
                "workspace_id": workspace, "expected_revision": staged["revision"],
            })).unwrap();
            let first_id = &*published_slot(&published);
            let path = server.package_path(&server.state.snapshots[first_id]).unwrap();
            let draft = server.call("open_workspace", json!({"package_name": slot_name(&first_id)})).unwrap();
            let draft_scope = json!({"workspace_id": draft["workspace_id"], "expected_revision": 0});
            server.call("verify_workspace", draft_scope.clone()).unwrap();

            server.call("find_functions_by_parameter_types", json!({
                "scope": {"package_name": "helper"}, "parameters": []
            })).unwrap();
            assert!(!server.discovery_scans.lock().unwrap().is_empty());
            let (helper, new_pin) = replace_unified_provider(&mut server, "helper", "2", 8);
            assert!(server.discovery_scans.lock().unwrap().is_empty());
            assert!(server.body_index.candidates(&old_body).next().is_none());
            let replacement = republish_with_changed_pin(
                &mut server, first_id, "helper", &new_pin, "provider-repin",
            );
            let second_id = &*published_slot(&replacement);
            assert_eq!(second_id, first_id);
            assert_ne!(published["imports"], replacement["imports"]);
            assert_eq!(replacement["version_hash"], published["version_hash"]);
            assert_eq!(replacement["package_path"], published["package_path"]);
            let stale = server.call("commit_workspace", draft_scope).unwrap_err();
            assert_eq!(stale.code, "Conflict");
            assert_eq!(stale.verification.unwrap()["publication"], json!({
                "package_name": "provider",
                "previous": {"version_hash": replacement["version_hash"], "imports": replacement["imports"]},
                "candidate": {"version_hash": published["version_hash"], "imports": published["imports"]},
            }));
            assert!(server.state.workspaces.contains_key(draft["workspace_id"].as_str().unwrap()));
            assert!(!server.state.workspaces.contains_key(&workspace));
            assert_eq!(server.state.snapshots.len(), 2);
            assert!(server.state.snapshots.contains_key(&helper));
            assert!(server.state.snapshots.contains_key(second_id));
            assert_eq!(server.state.snapshots[first_id].publication_inputs().unwrap()["imports"], replacement["imports"]);
            assert!(server.resolution_receipts.lock().unwrap().is_empty());
            drop(server);

            let mut server = Server::open_with_store(state.path(), store).unwrap();
            assert_eq!(Server::load_snapshot(&path).unwrap().1, second_id);
            assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
            assert!(!state.path().join("pending-package").exists());
            assert!(!server.storage.has_pending().unwrap());
            assert!(server.body_index.candidates(&old_body).next().is_none());
            assert_eq!(server.state.snapshots[first_id].publication_inputs().unwrap()["imports"], replacement["imports"]);
            let imported = server.call("import_package", json!({"path": path})).unwrap();
            assert_eq!(imported["imports"], replacement["imports"]);
            assert_eq!(server.state.snapshots.len(), 2);
        }
    }

    #[test]
    fn unified_reuse_preserves_the_published_alias_across_restart() {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), StateStore::File).unwrap();
        let (current, _) = publish_unified_provider(&mut server, "same", "1", 7);
        let source_dir = private_state_directory();
        let mut source = Server::open(source_dir.path()).unwrap();
        let (same, _) = publish_unified_provider(&mut source, "same", "2", 7);
        assert_eq!(current, same);
        let path = source.package_path(&source.state.snapshots[&same]).unwrap();
        let response = server.call("import_package", json!({"path": path})).unwrap();
        assert_eq!(response["version"], "1");
        drop(server);
        let server = Server::open_with_store(directory.path(), StateStore::File).unwrap();
        assert_eq!(server.state.snapshots[&same].selection.binding_version.as_deref(), Some("1"));
    }

    #[test]
    fn unified_import_rejects_implicit_and_stale_replacements() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let (current, _) = publish_unified_provider(&mut server, "replace", "1", 7);
        let source_dir = private_state_directory();
        let mut source = Server::open(source_dir.path()).unwrap();
        let (new, _) = publish_unified_provider(&mut source, "replace", "2", 8);
        let path = source.package_path(&source.state.snapshots[&new]).unwrap();
        let live = server.package_path(&server.state.snapshots[&current]).unwrap();
        let before = server.state.snapshots[&current].publication_inputs().unwrap();
        let after = source.state.snapshots[&new].publication_inputs().unwrap();
        for args in [json!({"path": path}), json!({"path": path, "expected_current": after})] {
            let stale = server.call("import_package", args).unwrap_err();
            assert_eq!(stale.code, "Conflict");
            assert_eq!(stale.verification.unwrap()["publication"], json!({
                "package_name": "replace", "previous": before, "candidate": after,
            }));
            assert_eq!(Server::load_snapshot(&live).unwrap().1, current);
            assert_eq!(server.state.snapshots[&current].publication_inputs().unwrap(), before);
            assert!(!server.root.join("pending-package").exists());
        }
        let args = json!({"path": path, "expected_current": before});
        server.call("import_package", args.clone()).unwrap();
        assert_eq!(server.call("import_package", args).unwrap_err().code, "Conflict");
        assert_eq!(Server::load_snapshot(&live).unwrap().1, new);
        assert_eq!(server.state.snapshots[&current].publication_inputs().unwrap(), after);
    }

    #[test]
    fn unified_replacement_invalidates_verified_and_replayed_transitive_inputs() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let (_, first_pin) = publish_unified_provider(&mut server, "leaf", "1", 7);
        let mut consumer = |name: &str, slot: &str, pin: &str| {
            let workspace = stage_unified_consumer_slot(&mut server, name, slot, Some(pin));
            let staged = author_unified_consumer(&mut server, &workspace, 0, name).unwrap();
            server.call("commit_workspace", json!({
                "workspace_id": workspace, "expected_revision": staged["revision"],
            })).unwrap()
        };
        let middle = consumer("middle", "leaf", &first_pin);
        let caller = consumer("caller", "middle", middle["version_hash"].as_str().unwrap());
        let root = &*published_slot(&caller);
        let workspace = server.call("open_workspace", json!({"package_name": slot_name(&root)})).unwrap();
        let scope = json!({"workspace_id": workspace["workspace_id"], "expected_revision": 0});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], true);
        server.resolve_unified_dependencies(&server.state.snapshots[root]).unwrap();
        let previous = server.resolution_receipts.lock().unwrap()[root].clone();
        assert_eq!(previous.len(), 2);

        let (_, second_pin) = replace_unified_provider(&mut server, "leaf", "2", 8);
        let replacement = republish_with_changed_pin(
            &mut server, published_slot(&middle).as_str(), "leaf", &second_pin, "repin",
        );
        assert_eq!(middle["version_hash"], replacement["version_hash"]);
        let error = server.call("commit_workspace", scope.clone()).unwrap_err();
        assert_eq!(error.code, "Conflict");
        assert!(error.message.contains("verified dependency selections changed"));
        let refreshed = server.call("verify_workspace", scope).unwrap();
        assert_eq!(refreshed["dependency_upgrade"]["providers"]["middle"]["imports"],
            replacement["imports"]);
        server.resolution_receipts.lock().unwrap().insert(root.to_owned(), previous);
        let error = server.resolve_unified_dependencies(&server.state.snapshots[root]).err().unwrap();
        assert_eq!(error.code, "MissingDependency");
    }

    #[test]
    fn unified_recovery_handles_both_sides_of_the_directory_exchange() {
        let source_dir = private_state_directory();
        let mut source = Server::open(source_dir.path()).unwrap();
        let (new, _) = publish_unified_provider(&mut source, "recovery", "2", 8);
        let candidate = &source.state.snapshots[&new];
        for store in [StateStore::File, StateStore::Sqlite] {
            for exchanged in [false, true] {
                let directory = private_state_directory();
                let mut server = Server::open_with_store(directory.path(), store).unwrap();
                let (old, _) = publish_unified_provider(&mut server, "recovery", "1", 7);
                let live = server.package_path(candidate).unwrap();
                let staged = server.root.join("pending-package");
                llmlang_spg::save(&staged, &candidate.package(), SaveOptions::default()).unwrap();
                write_package_metadata(&staged, candidate).unwrap();
                let old_program = server.state.snapshots[&old].clone();
                let mut next = server.state.clone();
                next.activate(&new, candidate.clone());
                server.storage.save_pending(PendingCommit {
                    state: next, catalog_key: new.clone(),
                }).unwrap();
                if exchanged {
                    live_publication::exchange(&staged, &live).unwrap();
                }
                drop(server);

                let server = Server::open_with_store(directory.path(), store).unwrap();
                let expected = if exchanged { &new } else { &old };
                let expected_program = if exchanged { candidate } else { &old_program };
                assert!(server.state.snapshots[expected].same_stored_program(expected_program));
                assert!(Server::load_snapshot(&live).unwrap().0.same_stored_program(expected_program));
                assert_eq!(&Server::load_snapshot(&live).unwrap().1, expected);
                assert_eq!(server.state.snapshots.keys().collect::<Vec<_>>(), vec![expected]);
                assert_snapshot_indexed(&server, expected);
                assert!(!server.storage.has_pending().unwrap());
                assert!(!staged.exists());
            }
        }
    }

    #[test]
    fn named_recovery_checks_the_retained_row_even_when_journal_matches_disk() {
        for store in [StateStore::File, StateStore::Sqlite] {
            let directory = private_state_directory();
            let mut server = Server::open_with_store(directory.path(), store).unwrap();
            let (slot, version) = publish_unified_source(
                &mut server, "named", "1", "{ let total = 7i32; return total; }",
            );
            let other = private_state_directory();
            let mut source = Server::open_with_store(other.path(), store).unwrap();
            let (same, revision) = publish_unified_source(
                &mut source, "named", "1", "{ let price = 7i32; return price; }",
            );
            assert_eq!(slot, same);
            assert_ne!(version, revision);
            let original = &server.state.snapshots[&slot];
            let renamed = &source.state.snapshots[&same];
            let (pin, row) = original.tables["functions"].first_key_value().unwrap();
            let (other_pin, other_row) = renamed.tables["functions"].first_key_value().unwrap();
            assert_eq!(row["body_hash"], other_row["body_hash"]);
            assert_eq!(row["canonical_body"], other_row["canonical_body"]);
            assert_ne!(row["named_text"], other_row["named_text"]);
            assert_ne!(pin, other_pin);
            let mut retained = server.state.clone();
            retained.snapshots.get_mut(&slot).unwrap().tables.get_mut("functions").unwrap()
                .get_mut(pin).unwrap()["named_text"] = other_row["named_text"].clone();
            let old = server.package_path(original).unwrap();
            let replacement = source.package_path(renamed).unwrap();
            let saved = directory.path().join("prior");
            let bytes = fs::read(old.join("functions.dump")).unwrap();
            assert_ne!(bytes, fs::read(replacement.join("functions.dump")).unwrap());
            // Swap complete publications so both v3 graphs are internally valid.
            fs::rename(&old, &saved).unwrap();
            fs::rename(&replacement, &old).unwrap();
            for (tool, args) in [
                ("inspect_spg", json!({"package_name":"named","table":"functions"})),
                ("open_workspace", json!({"package_name":"named"})),
                ("build_package", json!({"package_name":"named","target":"linux-x86_64"})),
            ] {
                let error = server.call(tool, args).unwrap_err();
                assert_eq!(error.code, "ValidationFailed");
                assert!(error.message.contains("differs from the restored catalog"), "{error}");
            }
            fs::rename(&old, &replacement).unwrap();
            fs::rename(&saved, &old).unwrap();
            server.call("inspect_spg", json!({"package_name":"named","table":"functions"})).unwrap();
            // The journal and disk agree. Only the retained catalog row has
            // the other spelling under the original v3 implementation key.
            let valid = server.state.clone();
            server.storage.save_pending(PendingCommit { state: valid.clone(), catalog_key: slot }).unwrap();
            server.store(retained).unwrap();
            let failure = server.recover().unwrap_err();
            assert_eq!(failure.code, "ValidationFailed");
            assert!(failure.message.contains("semantic function identity mismatch"), "{failure}");
            drop(source);
            drop(server);
            let failure = Server::open_with_store(directory.path(), store).err().unwrap();
            assert_eq!(failure.code, "ValidationFailed");
            assert!(failure.message.contains("semantic function identity mismatch"), "{failure}");
            let storage = Storage::open(directory.path(), store).unwrap();
            assert!(storage.has_pending().unwrap());
            storage.save_state(&valid).unwrap();
            drop(storage);
            let server = Server::open_with_store(directory.path(), store).unwrap();
            assert!(!server.storage.has_pending().unwrap());
            assert_eq!(fs::read(old.join("functions.dump")).unwrap(), bytes);
        }
    }

    #[test]
    fn unified_exchange_recovery_distinguishes_exact_pins_at_one_version() {
        let publish = |server: &mut Server, value| {
            let (_, pin) = publish_unified_provider(server, "leaf", "1", value);
            let (slot, _) = publish_unified_provider(server, "middle", "1", 1);
            republish_with_changed_pin(server, &slot, "leaf", &pin, "initial")
        };
        let source_dir = private_state_directory();
        let mut source = Server::open(source_dir.path()).unwrap();
        let replacement = publish(&mut source, 8);
        for store in [StateStore::File, StateStore::Sqlite] {
            for (step, switched) in [("publication-journal", false), ("publication-switched", true)] {
                let directory = private_state_directory();
                let mut server = Server::open_with_store(directory.path(), store).unwrap();
                let original = publish(&mut server, 7);
                assert_eq!(original["version_hash"], replacement["version_hash"]);
                assert_ne!(original["imports"], replacement["imports"]);
                replace_unified_provider(&mut server, "leaf", "1", 8);
                drop(server);
                transaction_tests::interrupt(directory.path(), step, json!({
                    "sqlite": store == StateStore::Sqlite, "tool": "import_package",
                    "args": {"path": replacement["package_path"], "expected_current": {
                        "version_hash": original["version_hash"], "imports": original["imports"],
                    }},
                }));
                let server = Server::open_with_store(directory.path(), store).unwrap();
                let expected = if switched { &replacement } else { &original };
                let (_, active) = server.active_unified("middle").unwrap().unwrap();
                assert_eq!(active.publication_inputs().unwrap()["imports"], expected["imports"]);
                let (disk, _) = Server::load_snapshot(&server.package_path(active).unwrap()).unwrap();
                assert!(disk.same_stored_program(active));
                assert!(!server.storage.has_pending().unwrap());
                assert!(!directory.path().join("pending-package").exists());
            }
        }
    }

    #[test]
    fn unified_state_write_failure_restores_the_live_package() {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), StateStore::File).unwrap();
        let (current, _) = publish_unified_provider(&mut server, "rollback", "1", 7);
        let source_dir = private_state_directory();
        let mut source = Server::open(source_dir.path()).unwrap();
        let (new, _) = publish_unified_provider(&mut source, "rollback", "2", 8);
        let path = source.package_path(&source.state.snapshots[&new]).unwrap();
        let live = server.package_path(&server.state.snapshots[&current]).unwrap();
        // Force only the state persist to fail after the directory exchange.
        let before = server.state.snapshots[&current].publication_inputs().unwrap();
        let state = server.root.join("state.pb");
        let saved = server.root.join("saved.pb");
        fs::rename(&state, &saved).unwrap();
        fs::create_dir(&state).unwrap();
        let err = server.call("import_package", json!({
            "path": path, "expected_current": before,
        })).unwrap_err();
        assert_eq!(err.code, "IoError");
        fs::remove_dir(&state).unwrap();
        fs::rename(&saved, &state).unwrap();
        assert_eq!(Server::load_snapshot(&live).unwrap().1, current);
        assert!(server.state.snapshots.contains_key(&current));
        assert_eq!(Server::load_snapshot(&live).unwrap().0.publication_inputs().unwrap(), before);
        assert!(!server.storage.has_pending().unwrap());
        assert!(!server.root.join("pending-package").exists());
        drop(server);
        let server = Server::open_with_store(directory.path(), StateStore::File).unwrap();
        assert_snapshot_indexed(&server, &current);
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
        let reopened = server.call("open_workspace", json!({"package_name": slot_name(&first_id)})).unwrap();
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
        // unchanged in its live directory.
        let after: BTreeSet<_> = server.state.snapshots.keys().cloned().collect();
        assert_eq!(after, before, "{after:?}");
        let live = server.package_path(&server.state.snapshots[&first_id]).unwrap();
        assert!(Server::load_snapshot(&live).unwrap().0.same_stored_program(&server.state.snapshots[&first_id]));
    }

    /// Concurrent identical writes are idempotent. Competing drafts
    /// with different contents cannot silently replace the winner.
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
                json!({"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": format!("{name}.value"),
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
        ) -> Vec<Result<Value>> {
            std::thread::scope(|threads| {
                let jobs: Vec<_> = scopes.into_iter().map(|scope| {
                    let server = std::sync::Arc::clone(server);
                    threads.spawn(move || server.lock().unwrap().call("commit_workspace", scope))
                }).collect();
                jobs.into_iter().map(|job| job.join().unwrap()).collect()
            })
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
        // same version and the catalog keeps exactly one publication.
        let ids: BTreeSet<String> = commit_all(&server, identical.to_vec()).into_iter()
            .map(|result| {
                let committed = result.unwrap();
                assert_eq!(committed["version"], json!("1"), "{committed}");
                published_slot(&committed)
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

        let writes = commit_all(&server, different.to_vec());
        assert_eq!(writes.iter().filter(|result| result.is_ok()).count(), 1);
        assert_eq!(writes.iter().filter_map(|result| result.as_ref().err())
            .filter(|error| error.code == "Conflict").count(), 3);
        let winner = writes.into_iter().find_map(Result::ok).unwrap();
        let catalog = server.lock().unwrap();
        let (id, program) = catalog.active_unified("atomic_different").unwrap().unwrap();
        assert_eq!(winner["version_hash"], Server::unified_version_hash(program).unwrap());
        assert_eq!(Server::load_snapshot(&catalog.package_path(program).unwrap()).unwrap().1, *id);
    }

    /// Plan item 068: the production publication pipeline computes the
    /// identifiers of a unified package automatically. A unified candidate
    /// authors and publishes without any set_version operation or manual
    /// binding version: the commit response carries the content-addressed
    /// package name and VersionHash stamped into the published VERSIONS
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
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": "auto_identified.value",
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
        let snapshot = published_slot(&committed);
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
        let fresh_state = private_state_directory();
        let mut fresh = Server::open(fresh_state.path()).unwrap();
        let imported = fresh.call("import_package", json!({"path": path})).unwrap();
        assert_eq!(published_slot(&imported), snapshot);
        assert_eq!(imported["version"], json!(null));
        let reopened = server.call("open_workspace", json!({"package_name": slot_name(&snapshot)})).unwrap();
        let recommitted = server.call("commit_workspace", json!({
            "workspace_id": reopened["workspace_id"], "expected_revision": reopened["revision"],
        })).unwrap();
        assert_eq!(published_slot(&recommitted), snapshot);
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

    fn commit_calling_consumer(server: &mut Server, name: &str, slot: &str, version: &str) -> String {
        let workspace = server.call("create_package", json!({
            "name": name, "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = &workspace["workspace_id"];
        let requirements = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0, "idempotency_key": "requirement",
            "operations": [
                {"op": "put_import", "library": slot, "type": "native_package", "version": version},
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_interface", "signature": "() -> I32", "id": "requirement",
                 "name": format!("{slot}.value"), "public_contract": {"local": "plain"}},
            ],
        })).unwrap();
        let contract = &requirements["identities"]["plain"];
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": requirements["revision"],
            "idempotency_key": "caller",
            "operations": [
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": format!("{{ return {slot}::value(); }}"), "provided_contract": contract},
                {"op": "put_interface", "signature": "() -> ExitStatus", "id": "entry",
                 "name": format!("{name}.main"), "public_contract": contract},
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
        published_slot(&committed)
    }

    #[test]
    fn unified_linux_build_ignores_an_unavailable_macos_only_dependency() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let (_, version) = publish_unified_provider(&mut server, "maclib", "1", 7);
        let id = stage_unified_consumer_slot(&mut server, "portable", "maclib", Some(&version));
        let requirements = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0, "idempotency_key": "requirement",
            "operations": [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_interface", "signature": "() -> I32", "id": "requirement",
                 "name": "maclib.value", "public_contract": {"local": "plain"}},
            ],
        })).unwrap();
        let contract = &requirements["identities"]["plain"];
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": requirements["revision"],
            "idempotency_key": "target-roots",
            "operations": [
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": "{ return 4i32; }", "provided_contract": contract},
                {"op": "put_interface", "signature": "() -> ExitStatus", "id": "entry",
                 "name": "portable.main", "public_contract": contract},
                {"op": "bind", "interface": {"local": "entry"}, "implementation": {"local": "main"},
                 "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
                {"op": "put_function", "id": "apple", "signature": "() -> I32",
                 "canonical_body": "{ return maclib::value(); }", "provided_contract": contract},
                {"op": "put_interface", "signature": "() -> I32", "id": "apple_api",
                 "name": "portable.apple", "public_contract": contract},
                {"op": "bind", "interface": {"local": "apple_api"}, "implementation": {"local": "apple"},
                 "arch": "aarch64", "os": "macos", "expected_implementation": null},
            ],
        })).unwrap();
        let published = server.call("commit_workspace", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
        })).unwrap();
        replace_unified_provider(&mut server, "maclib", "2", 8);
        let linux = server.call("build_package", json!({
            "package_name": published["package_name"], "target": "linux-x86_64",
        })).unwrap();
        assert_eq!(linux["resolved_dependencies"], json!([]));
        let mac = server.call("build_package", json!({
            "package_name": published["package_name"], "target": "macos-aarch64",
        })).unwrap_err();
        assert_eq!(mac.code, "MissingDependency", "{mac}");
        assert!(mac.message.contains("maclib") && mac.message.contains(&version));
    }

    #[test]
    fn unified_build_replays_only_the_exact_active_dependency_receipt() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (_, initial_pin) = publish_unified_provider(&mut server, "helper", "1", 42);
        let (base, _) = publish_unified_provider(&mut server, "receipt_provider", "1", 7);
        let first = republish_with_changed_pin(&mut server, &base, "helper", &initial_pin, "add");
        let provider_id = &published_slot(&first);
        let consumer_id = commit_calling_consumer(
            &mut server, "receipt_consumer", "receipt_provider", first["version_hash"].as_str().unwrap(),
        );

        // The first build records every reached slot and its selected inputs (022).
        let built = server.call("build_package", json!({
            "package_name": slot_name(&consumer_id), "target": "linux-x86_64",
        })).unwrap();
        assert_eq!(built["resolved_dependencies"], json!([
            {"importer": "receipt_consumer", "library": "receipt_provider",
             "version_hash": first["version_hash"], "imports": first["imports"]},
        ]), "{built}");

        let replay = json!({
            "package_name": slot_name(&consumer_id), "target": "linux-x86_64",
            "expected_dependencies": built["resolved_dependencies"],
        });
        let exact = json!({
            "package_name": "receipt_consumer", "target": "linux-x86_64",
            "expected_build_inputs": built["build_inputs"],
        });
        let rebuilt = server.call("build_package", exact.clone()).unwrap();
        assert_eq!(built["build_inputs"], rebuilt["build_inputs"]);
        assert_eq!(built["resolved_dependencies"], rebuilt["resolved_dependencies"]);
        for field in ["rustc", "generated_source_sha256", "language_version",
            "language_component_registry_digest", "target", "runtime_profile", "capability_graph_digest"]
        {
            let mut forged = exact.clone();
            forged["expected_build_inputs"][field] = json!("changed");
            assert_eq!(server.call("build_package", forged).unwrap_err().code, "MissingDependency");
        }
        for key in ["version_hash", "imports", "library", "importer"] {
            let mut forged = replay.clone();
            forged["expected_dependencies"][0][key] = json!("ab".repeat(32));
            assert_eq!(server.call("build_package", forged).unwrap_err().code, "MissingDependency");
        }
        // Change only a provider pin outside its VersionHash. The caller
        // still selects the same VersionHash but its old receipt is stale.
        let (_, second_pin) = replace_unified_provider(&mut server, "helper", "2", 43);
        let second = republish_with_changed_pin(&mut server, provider_id, "helper", &second_pin, "edit");
        assert_eq!(first["version_hash"], second["version_hash"]);
        assert_ne!(first["imports"], second["imports"]);
        assert_eq!(server.call("build_package", replay).unwrap_err().code, "MissingDependency");
        assert_eq!(server.call("build_package", exact).unwrap_err().code, "MissingDependency");
        let fresh = server.call("build_package", json!({
            "package_name": slot_name(&consumer_id), "target": "linux-x86_64",
        })).unwrap();
        assert_eq!(fresh["resolved_dependencies"], json!([
            {"importer": "receipt_consumer", "library": "receipt_provider",
             "version_hash": second["version_hash"], "imports": second["imports"]},
        ]));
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
        let snapshot = published_slot(&committed);
        let reopened = server.call("open_workspace", json!({"package_name": slot_name(&snapshot)})).unwrap();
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

        let (second_id, second_hash) =
            replace_unified_provider(&mut server, "pins_provider", "2", 8);
        assert_eq!(first_id, second_id);
        assert_ne!(first_hash, second_hash);

        // Re-pin the slot to the second published version: the changed pin
        // is detected.
        let reopened = server.call("open_workspace", json!({"package_name": slot_name(&snapshot)})).unwrap();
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
        let reopened = server.call("open_workspace", json!({"package_name": slot_name(&snapshot)})).unwrap();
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

    #[test]
    fn unified_changed_pin_resolves_the_new_provider() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (_provider1_id, first_hash) =
            publish_unified_provider(&mut server, "pins_provider", "1", 7);
        let consumer_id = commit_calling_consumer(
            &mut server, "pins_consumer", "pins_provider", &first_hash,
        );

        // The build resolves fresh and records the receipt for the committed
        // consumer (022).
        let built = server.call("build_package", json!({
            "package_name": slot_name(&consumer_id), "target": "linux-x86_64",
        })).unwrap();
        assert_eq!(built["resolved_dependencies"], json!([
            {"importer": "pins_consumer", "library": "pins_provider",
             "version_hash": first_hash, "imports": {}},
        ]), "{built}");
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        assert_eq!(std::process::Command::new(built["artifact"].as_str().unwrap())
            .status().unwrap().code(), Some(7));

        let (_provider2_id, second_hash) =
            replace_unified_provider(&mut server, "pins_provider", "2", 8);

        // Re-pinning the slot makes the candidate a new resolved context:
        // the resolution is fresh (the recorded provider does not carry the
        // new pin), the verify diagnostic names the changed pin and the
        // commit response carries it.
        let reopened = server.call("open_workspace", json!({"package_name": slot_name(&consumer_id)})).unwrap();
        let repinned = reopened["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": repinned, "expected_revision": reopened["revision"],
            "idempotency_key": "repin",
            "operations": [
                {"op": "put_import", "library": "pins_provider", "type": "native_package",
                 "version": second_hash},
            ],
        })).unwrap();
        let scope = json!({
            "workspace_id": repinned, "expected_revision": staged["revision"],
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
        let republished = published_slot(&committed);

        // The re-pinned publication resolves fresh: its receipt selects the
        // newly pinned provider snapshot.
        let built = server.call("build_package", json!({
            "package_name": slot_name(&republished), "target": "linux-x86_64",
        })).unwrap();
        assert_eq!(built["resolved_dependencies"], json!([
            {"importer": "pins_consumer", "library": "pins_provider",
             "version_hash": second_hash, "imports": {}},
        ]), "{built}");
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        assert_eq!(std::process::Command::new(built["artifact"].as_str().unwrap())
            .status().unwrap().code(), Some(8));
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
    /// the retained requirement catalog supplied explicitly so tests can
    /// control the exact pin independently of qualified source resolution.
    /// The identity uses the same `SemanticFunction` formulas. Returns the new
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
    pub(super) fn restamp_unified(program: &mut Program, moved: &BTreeMap<String, String>) {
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
        changes::stamp_unified_selection(&program.name, &mut package, entry.as_deref(), bindings).unwrap();
        program.tables = package.tables;
        program.selection.entry_point = entry;
    }

    #[test]
    fn unified_transitive_resolution_reports_both_conflicting_paths_and_shares_matches() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (first_id, first_hash) =
            publish_unified_provider(&mut server, "unified_shared", "1", 1);
        let (second_id, second_hash) =
            replace_unified_provider(&mut server, "unified_shared", "2", 2);
        assert_eq!(first_id, second_id);
        assert_ne!(first_hash, second_hash);

        // The middle provider declares its own slot on the shared package,
        // pinned to the second version in its own context.
        let middle = stage_unified_consumer_slot(
            &mut server, "unified_middle", "unified_shared", Some(&second_hash));
        let staged = author_unified_consumer(&mut server, &middle, 0, "unified-middle").unwrap();
        let scope = json!({"workspace_id": middle, "expected_revision": staged["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let middle_id = published_slot(&committed);
        let middle_hash = server.state.snapshots[&middle_id].tables["versions"]
            .keys().next().unwrap().clone();

        // The consumer declares the SAME library name pinned to the FIRST
        // version plus a slot on the middle provider.
        let consumer = stage_unified_consumer_slot(
            &mut server, "unified_consumer", "unified_shared", Some(&first_hash));
        server.state.workspaces.get_mut(&consumer).unwrap().program.tables
            .get_mut("imports").unwrap()
            .insert("unified_middle:native_package".to_owned(),
                json!({"library": "unified_middle", "type": "native_package",
                    "version": middle_hash}));
        let mut program = server.state.workspaces.remove(&consumer).unwrap().program;
        let error = server.resolve_unified_dependencies(&program).err().unwrap();
        assert_eq!(error.code, "MissingDependency");
        for text in ["unified_consumer -> unified_shared",
            "unified_consumer -> unified_middle -> unified_shared", &first_hash, &second_hash]
        {
            assert!(error.message.contains(text), "{error}");
        }
        program.tables.get_mut("imports").unwrap()
            .get_mut("unified_shared:native_package").unwrap()["version"] = json!(second_hash);
        let resolved = server.resolve_unified_dependencies(&program).unwrap();
        assert_eq!(resolved.len(), 2);
        assert!(resolved.contains_key(&second_id));
        assert!(resolved.contains_key(&middle_id));
    }

    /// A package dependency cycle in the publication catalog fails the
    /// transitive resolution with a deterministic diagnostic (plan item 041
    /// cycle detection; the minimal 046 rejection). ADR-073 requires cycle
    /// diagnostics consistent with the existing graph rules without
    /// legalizing package import cycles, so the resolver rejects every
    /// cycle it can observe. The cycle is built by re-pinning the committed
    /// slot of the middle package to a rebuilt version of the first one
    /// (the selected version is outside the VersionHash projection,
    /// U-IMP-6), so both publications stay self-consistent.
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
        let second_id = published_slot(&committed);
        let second_hash = server.state.snapshots[&second_id].tables["versions"]
            .keys().next().unwrap().clone();

        // Rebuild the first package as a snapshot that imports the second:
        // the mutated program is re-stamped under its own content identity
        // and replaces the original snapshot.
        let mut cyclic = server.state.snapshots[&base_id].clone();
        cyclic.tables.get_mut("imports").unwrap()
            .insert("cyclic_b:native_package".to_owned(),
                json!({"library": "cyclic_b", "type": "native_package",
                    "version": second_hash}));
        restamp_unified(&mut cyclic, &BTreeMap::new());
        let cyclic_id = catalog_key(&cyclic).unwrap();
        let cyclic_hash = cyclic.tables["versions"].keys().next().unwrap().clone();
        server.state.activate(&cyclic_id, cyclic);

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
    /// STRUCTURE_BINDINGS and EXPORTS rows.
    fn stamped_unified_fixture(name: &str) -> Program {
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
            ("structures", structure, row),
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
        let signature = package
            .stage_function_signature(&json!({"parameters": [], "result": "I64"}))
            .unwrap();
        let interface = llmlang_spg::semantic_identity::interface_hash(
            &format!("{name}.I"), &contract, &signature,
        ).unwrap();
        package.tables.get_mut("interfaces").unwrap().insert(interface.clone(), json!({
            "interface_hash": interface, "name": format!("{name}.I"),
            "public_contract_hash": contract, "function_signature_hash": signature,
        }));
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
            name, &mut package, None,
            vec![(interface.clone(), String::new(), String::new(), implementation)],
        )
        .unwrap();
        Program {
            unified: true,
            name: name.to_owned(),
            selection: Selection {
                binding_version: Some("1".into()),
                entry_point: None,
                publication_projection: false,
            },
            manifest: package.manifest,
            tables: package.tables,
        }
    }

    /// Save one variant of the stamped fixture under its own snapshot
    /// identity and import it into a fresh server.
    fn import_variant(
        server: &mut Server, state: &Path, program: &Program, name: &str,
    ) -> Result<Value> {
        let path = state.join(name);
        llmlang_spg::save(&path, &program.package(), SaveOptions::default()).map_err(validation)?;
        write_package_metadata(&path, program)?;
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
        let target_state = private_state_directory();
        let mut server = Server::open(target_state.path()).unwrap();
        let program = stamped_unified_fixture("stamp_import");
        let imported = import_variant(&mut server, state.path(), &program, "clean").unwrap();
        assert_eq!(imported["package_name"], program.name);
        let snapshot = published_slot(&imported);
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
        let mut tampered = stamped_unified_fixture("stamp_binding");
        tamper_binding(&mut tampered);
        let error =
            import_variant(&mut server, state.path(), &tampered, "substituted_binding").unwrap_err();
        assert!(error.message.contains("is not stamped by a version-stamped"), "{error}");
        assert!(!server.state.snapshots.contains_key(&catalog_key(&tampered).unwrap()));

        // A substituted export declaration and a dropped structure binding
        // row are rejected the same way.
        let mut tampered = stamped_unified_fixture("stamp_export");
        let export_key = tampered.tables["exports"].keys().next().unwrap().clone();
        tampered.tables.get_mut("exports").unwrap().get_mut(&export_key).unwrap()
            ["declaration"]["symbol"] = json!("llmlang_c_other");
        let error =
            import_variant(&mut server, state.path(), &tampered, "substituted_export").unwrap_err();
        assert!(error.message.contains("is not stamped by a version-stamped"), "{error}");

        let mut tampered = stamped_unified_fixture("stamp_structure");
        let structure_key = tampered.tables["structure_bindings"].keys().next().unwrap().clone();
        tampered.tables.get_mut("structure_bindings").unwrap().remove(&structure_key);
        let error =
            import_variant(&mut server, state.path(), &tampered, "dropped_structure").unwrap_err();
        assert!(error.message.contains("is not stamped by a version-stamped"), "{error}");

        // A tampered VERSIONS row is rejected before the import path even
        // runs: the self-verifying record decode recomputes the VersionHash
        // from the carried manifest bytes (U-VER-2).
        let mut tampered = stamped_unified_fixture("stamp_hash");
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
        let program = stamped_unified_fixture("closure_import");
        let server = Server::open(state.path()).unwrap();
        publication::check_import(&server, &program).unwrap();

        // The sidecar cannot turn an ordinary bound function into an entry
        // point while retaining exactly the original package identity.
        let mut redirected = program.clone();
        redirected.selection.entry_point = redirected.tables["functions"].keys().next().cloned();
        assert_eq!(program.publication_inputs().unwrap(), redirected.publication_inputs().unwrap());
        let error = publication::check_import(&server, &redirected).unwrap_err();
        assert!(error.message.contains("entry point"), "{error}");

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
        /// provider's own slot (the rebuilt and the leaf catalog slot).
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
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": "unified_provider.value",
                 "public_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "() -> I32", "id": "extra_entry", "name": "unified_provider.extra",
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
        let base_id = published_slot(&committed);

        // Rebuild the middle snapshot with its own package call into the
        // leaf: the value function's body becomes one exact package call and
        // the caller carries the leaf's retained requirement rows (its
        // interface, contract and signature), which stay members of the
        // caller's publication (ADR-075). The mutated program is re-stamped
        // under its own content identity and replaces the original snapshot.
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
        let middle_id = catalog_key(&middle_program).unwrap();
        let middle_hash = middle_program.tables["versions"].keys().next().unwrap().clone();
        // This is an input to real MCP authoring below. Switch the
        // restamped provider on disk together with its catalog entry.
        let path = server.package_path(&middle_program).unwrap();
        let mut next = server.state.clone();
        next.activate(&middle_id, middle_program);
        server.persist_publication(next, &middle_id, &path, "fixture").unwrap();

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
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": "unified_consumer.main",
                 "public_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "() -> I32", "id": "aux_entry", "name": "unified_consumer.aux",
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

        // Rewrite both consumer bodies before restamping the bindings,
        // entry point and retained requirements as one coherent selection.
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

        restamp_unified(&mut program, &moved);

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

    #[test]
    fn proof_requirement_does_not_inherit_the_first_reaching_caller() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let fixture = multi_target_fixture(&mut server);
        let mut program = fixture.program;
        // The portable entry and macOS auxiliary share a contract. Reach the
        // auxiliary's provider through that rule even with its binding absent.
        let functions = &program.tables["functions"];
        let contract = functions[&fixture.main_impl]["provided_contract_hash"].as_str().unwrap().to_owned();
        let extra: llmlang_spg::canonical_ast::PackageCall = serde_json::from_value(
            functions[&fixture.aux_impl]["canonical_body"]["body"]["statements"][0]["value"]["reference"].clone(),
        ).unwrap();
        let rule = "ab".repeat(32);
        program.tables.get_mut("contract_rules").unwrap().insert(format!("{contract}:{rule}"), json!({
            "contract_hash":contract, "rule_hash":rule, "kind":"ensures",
            "predicate":{"package_call":extra,"arguments":[]}
        }));

        for (target, executable) in [(native::LINUX_X86_64, false), (native::MACOS_AARCH64, true)] {
            let members = publication::target_members(&server, &program, target, false).unwrap();
            let origins: BTreeSet<_> = members.requirements.iter()
                .filter(|(name, _, call, id)| name == &program.name && call == &extra && id == &fixture.extra_impl)
                .map(|(_, origin, _, _)| origin.clone()).collect();
            let mut expected = BTreeSet::from([None]);
            if executable {
                expected.insert(Some(fixture.aux_impl.clone()));
            }
            assert_eq!(origins, expected);
            assert!(!members.links.contains_key(&(fixture.main_impl.clone(), extra.clone())));
            assert_eq!(members.links.contains_key(&(fixture.aux_impl.clone(), extra.clone())), executable);
            let providers = server.selected_providers(&members).unwrap();
            let graph = members.capability_graph(&server, &program, target, false).unwrap();
            dependency_upgrade::build_refinements(
                &server, &program, &providers, target, &members, &graph["digest"],
            ).unwrap();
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

    #[test]
    fn unified_build_conflicting_pins_include_the_two_reached_paths() {
        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let fixture = multi_target_fixture(&mut server);
        let mut program = fixture.program;
        let wrong_pin = "ab".repeat(32);
        program.tables.get_mut("imports").unwrap().insert(
            "unified_transitive:native_package".into(), json!({
                "library": "unified_transitive", "type": "native_package", "version": wrong_pin,
            }),
        );
        let (_, leaf) = server.active_unified("unified_transitive").unwrap().unwrap();
        let (interface, row) = leaf.tables["interfaces"].iter().next().unwrap();
        program.tables.get_mut("interfaces").unwrap().insert(interface.clone(), row.clone());
        let reference = llmlang_spg::canonical_ast::PackageCall {
            package_slot: leaf.name.clone(), qualified_interface: "unified_transitive.value".into(),
            required_interface_hash: interface.clone(),
            required_contract_hash: row["public_contract_hash"].as_str().unwrap().into(),
            function_signature_hash: row["function_signature_hash"].as_str().unwrap().into(),
        };
        let new = reproject_unified_package_call(&mut program, &fixture.aux_impl, reference);
        restamp_unified(&mut program, &BTreeMap::from([(fixture.aux_impl, new)]));
        publication::target_members(&server, &program, native::LINUX_X86_64, false).unwrap();
        let error = publication::target_members(&server, &program, native::MACOS_AARCH64, false)
            .err().unwrap();
        assert_eq!(error.code, "MissingDependency");
        for text in ["unified_consumer -> unified_transitive",
            "unified_consumer -> unified_provider -> unified_transitive", &wrong_pin, &fixture.leaf_hash]
        {
            assert!(error.message.contains(text), "{error}");
        }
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

    #[test]
    fn rejects_cross_edition_snapshot_with_matching_name_and_version() {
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
    fn resolves_dependencies_by_binding_version_and_refuses_snapshot_pins_without_rewriting() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let provider = publish_historical_provider(&mut server, "provider", "1", 4);
        let provider_id = provider["snapshot_id"].as_str().unwrap();
        let version = provider["version"].as_str().unwrap();
        assert_eq!(server.dependency("provider", version).unwrap().0, provider_id);
        for (name, pin) in [("provider", provider_id), ("different", version)] {
            let error = server.dependency(name, pin).err().unwrap();
            assert_eq!(error.code, "MissingDependency");
        }

        let mut legacy = dependency_consumer(&mut server, "provider", version, "{ 0 }");
        legacy.manifest.dependencies.insert("provider".into(), provider_id.into());
        let legacy_id = snapshot_id(&legacy).unwrap();
        server.state.snapshots.insert(legacy_id, legacy);
        let path = directory.path().join("state.json");
        write_atomic(&path, &server.state).unwrap();
        drop(server);

        let original = fs::read(&path).unwrap();
        let error = Server::open_with_store(directory.path(), StateStore::File).err().unwrap();
        assert_eq!(error.code, "UnsupportedProfile");
        assert_eq!(error.message, "server state has an unresolved binding version");
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(!directory.path().join("state.pb").exists());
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
            "name": "arithmetic",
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
                {"op": "put_interface", "id": "api", "name": "arithmetic.checked_add",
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
        let package = server.validate(program).unwrap();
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

    #[test]
    fn unified_builtin_wrappers_author_verify_publish_and_lower_without_scalar_substitution() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "builtin", "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        let mut operations = vec![json!({"op":"put_contract","id":"plain","rules":[]})];
        let syscall = "(number: USize, arg0: USize, arg1: USize, arg2: USize, arg3: USize, arg4: USize, arg5: USize) -> I64";
        for (name, signature, args) in [
            ("syscall", syscall, "number, arg0, arg1, arg2, arg3, arg4, arg5"),
            ("trap", "() -> Never", ""),
            ("libc_thread_errno_slot", "() -> CMutPtr<I32>", ""),
            ("libc_task_errno_slot", "() -> CMutPtr<I32>", ""),
        ] {
            let (arch, os) = if name == "trap" { ("", "") } else { native::LINUX_X86_64 };
            let api = format!("api_{name}");
            operations.extend([
                json!({"op":"put_function","id":name,"signature":signature,
                    "canonical_body":format!("{{ builtin__{name}({args}) }}"),"arch":arch,"os":os,
                    "provided_contract":{"local":"plain"}}),
                json!({"op":"put_interface","id":api,"name":format!("builtin.{name}"),
                    "signature":signature,"public_contract":{"local":"plain"}}),
                json!({"op":"bind","interface":{"local":api},"implementation":{"local":name},
                    "arch":arch,"os":os,"expected_implementation":null}),
            ]);
        }
        let changed = server.call("apply_change_set", json!({
            "workspace_id":id, "expected_revision":0, "idempotency_key":"unified-builtins",
            "operations":operations,
        })).unwrap();
        let program = &server.state.workspaces[id].program;
        let package = program.package();
        assert_eq!(program.tables["functions"].len(), 4);
        assert!(program.tables["verification_obligations"].is_empty(), "raw primitives create no call pins");
        for row in program.tables["functions"].values() {
            assert!(unified_source::primitive_name(row).unwrap().is_some());
            assert!(unified_source::scalar_ir(&package, row).is_err());
        }
        let mut other = program.clone();
        other.name = "other".into();
        assert!(check_builtin_access(&other).is_err());
        let scope = json!({"workspace_id":id,"expected_revision":changed["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], true, "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let published = &server.state.snapshots[&published_slot(&committed)];
        assert_eq!(published.tables["verification_obligations"].len(), 4);
        let runs = &published.tables["verification_runs"];
        assert!(runs.values().all(|run| run["status"] == "ASSUMED"));
        // Verify and commit may record separate attempts on each obligation.
        let attempted: BTreeSet<_> = runs.values().map(|run| run["obligation_hash"].as_str().unwrap()).collect();
        assert_eq!(attempted, published.tables["verification_obligations"].keys().map(String::as_str).collect());

        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            let built = server.call("build_package", json!({
                "package_name":committed["package_name"], "target":"linux-x86_64",
            })).unwrap();
            assert!(Path::new(built["artifact"].as_str().unwrap()).is_file());
        }

        let source = lowered_translation_unit("builtin", true, json!(operations));
        let tokens: String = source.split_whitespace().collect();
        assert!(tokens.contains("invoke_syscall(number,[arg0,arg1,arg2,arg3,arg4,arg5])"));
        assert!(tokens.contains("std::process::abort()"));
        assert!(!tokens.contains("Result<i64"));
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
        let signature = "(a: I32, b: I32) -> I32";
        let mut operations = exported_function("unified_sum", signature, "{ return a + b; }");
        operations[3]["signature"] = json!(signature);
        let ordinary = lowered_translation_unit("unified_sum", true, operations);
        assert!(ordinary.contains("Result < I32 , LlmlangError >"), "{ordinary}");
        assert!(ordinary.contains("pub enum LlmlangError"), "{ordinary}");

        let hosted = lowered_translation_unit("unified_entry", true, json!([
            {"op": "set_version", "version": "1", "expected_version": null},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
             "canonical_body": "{ return 3i32; }", "provided_contract": {"local": "plain"}},
            {"op": "put_interface", "signature": "() -> ExitStatus", "id": "entry", "name": "unified_entry.main",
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
    fn json_recovers_published_package_after_interruption() {
        check_published_package_recovery(StateStore::File);
    }

    #[test]
    fn sqlite_recovers_published_package_after_interruption() {
        check_published_package_recovery(StateStore::Sqlite);
    }

    fn check_published_package_recovery(kind: StateStore) {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), kind).unwrap();

        let package = Package::empty(Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        });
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
                catalog_key: id.clone(),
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
                "op": "put_interface", "signature": "() -> I32", "id": format!("entry{index}"),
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
        publish_historical_provider(&mut server, "index_provider", "1", 3);
        assert_eq!(
            server.body_index,
            llmlang_spg::semantic_identity::FunctionIndex::default(),
            "historical catalog packages are not indexed",
        );

        let committed = publish_unified_functions(&mut server, "unified_index_track", "1", &[3, 5]);
        let snapshot = &*published_slot(&committed);
        assert_snapshot_indexed(&server, snapshot);

        let destination = private_state_directory();
        let mut fresh = Server::open(destination.path()).unwrap();
        let imported = fresh.call("import_package", json!({"path": committed["package_path"]})).unwrap();
        assert_eq!(imported["version_hash"], committed["version_hash"]);
        assert_snapshot_indexed(&fresh, snapshot);
        assert_eq!(fresh.body_index, server.body_index);
    }

    /// Plan item 092: the rebuilt index is identical to the pre-restart
    /// index after a full reopen of the persisted state.
    #[test]
    fn body_index_rebuilds_identically_after_reopen() {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), StateStore::File).unwrap();
        let committed = publish_unified_functions(&mut server, "unified_index_reopen", "1", &[7, 8]);
        let snapshot = published_slot(&committed);
        assert_snapshot_indexed(&server, &snapshot);
        let expected = server.body_index.clone();
        drop(server);

        let reopened = Server::open_with_store(directory.path(), StateStore::File).unwrap();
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
        let second = publish_unified_functions(&mut author, "unified_order_second", "1", &[9, 7]);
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

        // Both publications own the exact same implementation of 7. It
        // leaves the live index only when its last owner is replaced.
        let shared = &author.state.snapshots[&published_slot(&first)].tables["functions"];
        let (key, row) = shared.first_key_value().unwrap();
        assert!(author.state.snapshots[&published_slot(&second)].tables["functions"].contains_key(key));
        let body = row["body_hash"].as_str().unwrap();
        for (name, remains) in [("unified_order_first", true), ("unified_order_second", false)] {
            replace_unified_provider(&mut left, name, "2", 11);
            assert_eq!(left.body_index.candidates(body).next(), remains.then_some(key.as_str()));
            assert_eq!(left.body_index, Server::rebuild_body_index(&left.state.snapshots).unwrap());
        }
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
                {"op": "put_interface", "signature": "() -> I32", "id": "first_entry",
                 "name": format!("{name}.first"), "public_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "() -> I32", "id": "second_entry",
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
        assert_eq!(candidates[0]["impl_hash"], first, "{diagnostics:?}");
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
        let snapshot = &*published_slot(&committed);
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
        let snapshot = published_slot(&published);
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

    fn assert_exact_advisory(response: &Value, identity: &str) {
        let warnings = response["diagnostics"].as_array().unwrap();
        assert_eq!(warnings.len(), 1, "{response}");
        let warning = &warnings[0];
        assert_eq!(warning["code"], "DuplicateFunctionBody");
        assert_eq!(warning["severity"], "warning");
        assert!(warning["recommendation"].as_str().unwrap().contains("Reuse"));
        let candidates = warning["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0]["impl_hash"], identity);
        assert_eq!(candidates[0]["exact_identity"], true);
        assert_eq!(candidates[0]["compatibility"], "proven");
    }

    #[test]
    fn body_index_exact_proposals_survive_normalization_and_request_replay() {
        let source = private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "unified_alias_proposals",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        // The resolver can visit local IDs in a different order. The
        // contract is a forward reference. Both proposals retain the same
        // local name and format to the same immutable text.
        let request = json!({
            "workspace_id": id, "expected_revision": 0, "idempotency_key": "aliases",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_function", "id": "z", "signature": "() -> I32",
                 "canonical_body": "{ let result = 7i32; return result; }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_function", "id": "a", "signature": "() -> I32",
                 "canonical_body": "{let result = (7i32); return (result);}",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_interface", "id": "left", "signature": "() -> I32",
                 "name": "unified_alias_proposals.left", "public_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "right", "signature": "() -> I32",
                 "name": "unified_alias_proposals.right", "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "left"},
                 "implementation": {"local": "z"}, "expected_implementation": null},
                {"op": "bind", "interface": {"local": "right"},
                 "implementation": {"local": "a"}, "expected_implementation": null},
            ],
        });
        let response = server.call("apply_change_set", request.clone()).unwrap();
        let identity = response["identities"]["z"].as_str().unwrap();
        assert_eq!(response["identities"]["a"], identity);
        assert_exact_advisory(&response, identity);
        assert_eq!(server.call("apply_change_set", request).unwrap(), response);
        assert_eq!(server.state.workspaces[id].revision, 1);
        assert_eq!(server.state.workspaces[id].program.tables["functions"].len(), 1);
        let metadata = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 1, "idempotency_key": "no-function",
            "operations": [{"op": "put_contract", "id": "again", "rules": []}],
        })).unwrap();
        assert_eq!(metadata["diagnostics"], json!([]));
        let committed = server.call("commit_workspace", json!({
            "workspace_id": id, "expected_revision": metadata["revision"],
        })).unwrap();
        let published = &server.state.snapshots[published_slot(&committed).as_str()];
        assert_eq!(published.tables["functions"].len(), 1);
        assert_eq!(published.tables["functions"][identity]["named_text"]["text"],
                   "{ let result = 7i32; return result; }");
        assert_eq!(published.tables["bindings"].len(), 2);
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
        assert_exact_advisory(&replay, &identity);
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
    /// identical proposal reuses the object with an advisory, and the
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
                {"op": "put_interface", "signature": "() -> I32", "id": "original_entry",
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
                {"op": "put_interface", "signature": "() -> I32", "id": "twin_entry",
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

        // A new proposal for the original still reports both visible
        // candidates. Only the exact match establishes compatibility.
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
        let warnings = replay["diagnostics"].as_array().unwrap();
        assert_eq!(warnings.len(), 1, "{replay}");
        let candidates = warnings[0]["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 2);
        assert!(candidates[0]["impl_hash"].as_str() < candidates[1]["impl_hash"].as_str());
        for (hash, exact, compatibility) in [
            (&original, true, "proven"), (&twin, false, "not_checked"),
        ] {
            let candidate = candidates.iter().find(|row| row["impl_hash"] == hash.as_str()).unwrap();
            assert_eq!(candidate["exact_identity"], exact);
            assert_eq!(candidate["compatibility"], compatibility);
        }

        // The advisory never blocks: the admissible duplicate with its own
        // ImplHash verifies and commits alongside the original.
        let scope = json!({"workspace_id": id, "expected_revision": replay["revision"]});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let committed = server.call("commit_workspace", scope).unwrap();
        let program = &server.state.snapshots[published_slot(&committed).as_str()];
        assert_eq!(program.tables["functions"].len(), 2);
        assert!(program.tables["functions"].contains_key(&original));
        assert!(program.tables["functions"].contains_key(&twin));
    }

    /// Commit one portable unified function under the given provided
    /// contract and return the catalog slot with the function's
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
                {"op": "put_interface", "signature": "() -> I32", "id": "original_entry",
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
        let snapshot = published_slot(&committed);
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
                {"op": "put_interface", "signature": "() -> I32", "id": "twin_entry",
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
        let twin_snapshot = &*published_slot(&committed);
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
                {"op": "put_interface", "signature": "() -> I32", "id": "twin_entry",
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
        let mut server = Server::open_with_store(directory.path(), StateStore::File).unwrap();
        let (_snapshot, identity, body) = commit_one_portable_function(
            &mut server, "unified_reput_reopen", "reput-reopen-original", "plain", json!([]),
        );
        drop(server);

        let mut reopened = Server::open_with_store(directory.path(), StateStore::File).unwrap();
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
                {"op": "put_interface", "signature": "() -> I32", "id": "twin_entry",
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
        let twin_snapshot = &*published_slot(&committed);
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
        let snapshot = published_slot(&committed);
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
                {"op": "put_interface", "signature": "() -> I32", "id": "seed_entry",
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
                {"op": "put_interface", "signature": "() -> I32", "id": "twin_entry",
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

    // Both workspaces propose the same pair of functions. Before publication,
    // each sees only the earlier proposal from its own batch.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn body_index_staged_candidates_isolated_between_workspaces() {
        let root = private_state_directory();
        let mut server = Server::open(root.path()).unwrap();
        let first = stage_same_body_functions(&mut server, "scope_one", "one");
        let second = stage_same_body_functions(&mut server, "scope_two", "two");
        assert_eq!(first["identities"]["first"], second["identities"]["first"]);
        assert_eq!(first["identities"]["second"], second["identities"]["second"]);
        assert_eq!(first["diagnostics"], second["diagnostics"]);
        assert_eq!(second["diagnostics"].as_array().unwrap().len(), 1);
        let candidates = second["diagnostics"][0]["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0]["impl_hash"], second["identities"]["first"]);
        assert_eq!(candidates[0]["exact_identity"], false);
        assert!(candidates[0].get("context").is_none());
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

        // Match the first server's body exactly. An architecture-only
        // target gives this implementation its own distinguishable hash.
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
                 "canonical_body": "{ return 42i32; }", "arch": "x86_64",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "() -> I32", "id": "original_entry",
                 "name": "unified_isolation_b.original",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "original_entry"},
                 "implementation": {"local": "original"}, "expected_implementation": null,
                 "arch": "x86_64"},
            ],
        })).unwrap();
        let own_impl = own["identities"]["original"].as_str().unwrap().to_owned();
        let other_id = staged["workspace_id"].as_str().unwrap();
        assert_eq!(
            first.state.workspaces[other_id].program.tables["functions"][&first_impls[0]]["body_hash"],
            second.state.workspaces[id].program.tables["functions"][&own_impl]["body_hash"],
        );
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
                    {"kind": "ensures", "predicate": "result == 42"},
                ]},
                {"op": "put_function", "id": "twin", "signature": "() -> I32",
                 "canonical_body": "{ return 42i32; }",
                 "provided_contract": {"local": "strict"}},
                {"op": "put_interface", "signature": "() -> I32", "id": "twin_entry",
                 "name": "unified_isolation_b_twin.twin",
                 "public_contract": {"local": "strict"}},
                {"op": "bind", "interface": {"local": "twin_entry"},
                 "implementation": {"local": "twin"}, "expected_implementation": null},
            ],
        })).unwrap();
        let diagnostics = twin["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{twin}");
        assert_eq!(diagnostics[0]["code"], "DuplicateFunctionBody");
        assert_eq!(diagnostics[0]["candidates"].as_array().unwrap().len(), 1);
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
    /// commit response carries the package name and exact pins alongside
    /// the VersionHash, and the re-imported publications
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
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": "unified_provider.value",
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
        let provider_snapshot = published_slot(&provider_committed);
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
                {"op": "put_interface", "signature": "() -> ExitStatus", "id": "entry", "name": "unified_mcp_cycle.main",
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

        // The commit response carries the package name and its VersionHash.
        let committed = server.call("commit_workspace", scope).unwrap();
        let consumer_snapshot = published_slot(&committed);
        assert!(committed["version_hash"].as_str().is_some(), "{committed}");
        assert_ne!(consumer_snapshot, provider_snapshot);

        // Re-import and build in a fresh server: both publications land
        // through import_package and the consumer build resolves the
        // re-imported provider through the pinned slot.
        let fresh_directory = private_state_directory();
        let mut fresh = Server::open(fresh_directory.path()).unwrap();
        let provider_import = fresh.call("import_package",
            json!({"path": provider_committed["package_path"]})).unwrap();
        assert_eq!(published_slot(&provider_import), provider_snapshot);
        let consumer_import = fresh.call("import_package",
            json!({"path": committed["package_path"]})).unwrap();
        assert_eq!(published_slot(&consumer_import), consumer_snapshot);
        let built = fresh.call("build_package", json!({
            "package_name": slot_name(&consumer_snapshot), "target": "linux-x86_64",
        })).unwrap();
        // The build reaches local calls only. The declared provider is
        // part of publication and verification, but no target call uses it.
        assert_eq!(built["resolved_dependencies"], json!([]), "{built}");
        let artifact = built["artifact"].as_str().unwrap().to_owned();
        let outcome = std::process::Command::new(&artifact).output().unwrap();
        assert_eq!(outcome.status.code(), Some(3), "{}", outcome.status);
        assert!(outcome.stdout.is_empty());
    }
}
