//! The verification run cache (plan-classes: `verification_runs` as the
//! proof-evidence cache).
//!
//! Every discharged verification obligation may carry one persisted run row
//! in the package-local `verification_runs` table. The table is the only
//! cache: invalidation is systematic, through obligation identities, and the
//! cache stores positive outcomes only.
//!
//! # Run rows
//!
//! A run row follows the SPG `VerificationRun` record (two denormalized
//! columns were added, see `draft/build/library/proto/spg.proto`):
//!
//! | column | meaning |
//! |---|---|
//! | `run_id` | content address: `sha256` over `llmlang-verification-run/v1` and (obligation hash, status, toolchain digest, clock) |
//! | `obligation_hash` | the discharged `verification_obligations` row (graph pin) |
//! | `status` | the verifier outcome for the obligation; only positive outcomes are ever persisted |
//! | `toolchain_digest` | digest of the verifier toolchain (Boogie, Z3, z3-solver versions) that produced the run; a cache hit requires an exact match |
//! | `evidence_ref` | where the evidence lives in the verifier's report (`scalar:<impl>`, `state:<impl>`, `state_probe:<contract>`, `floating:<kind>:<impl>`) |
//! | `checked_at` | the server's monotonic run clock at the verify that produced the run (no wall-clock timestamps: package snapshots must stay deterministic) |
//! | `verification_context_hash` | copy of the obligation row's context hash, so a lookup is self-contained |
//! | `implementation_hash` | the implementation identity the run was produced for; empty for contract-level probe runs |
//!
//! The evidence *source* marker (`"fresh"` vs `"cached:<run_id>"`) is a
//! property of the verification report, not of the run row: a row records an
//! execution, and reusing it never rewrites it.
//!
//! # Cache validity and the due set
//!
//! An obligation is *cached* when a run row exists that (a) references the
//! obligation hash, (b) carries a positive status (`VERIFIED` or
//! `PROVED_UNDER_ASSUMPTION`), (c) carries the current toolchain digest, and
//! (d) carries the obligation's verification context hash. Everything else
//! is *due*. Any doubt invalidates the cache (fail-closed): a missing
//! column, an unknown status, a toolchain upgrade, or a changed context
//! forces a re-run. Negative outcomes (`REJECTED`, `ERROR`, `UNKNOWN`,
//! timeouts, unsupported proofs) are never persisted, so they always
//! re-run.
//!
//! The Boogie/Z3 tool versions are deliberately **not** part of the
//! obligation `verification_context_hash`: obligation identities are derived
//! at ChangeSet time from package content only, so the SPG stays
//! tool-independent (a dump's obligation identities cannot depend on the
//! verifying machine). Tool-version invalidation happens at the run level
//! through `toolchain_digest`, which gives the same guarantee — a toolchain
//! upgrade makes every cached run ineligible — without probing solver
//! binaries during obligation derivation.
//!
//! # What is cached per contour
//!
//! - *Scalar contour* (`call_compatibility`, `body_conformance`,
//!   `public_refinement` obligation rows): the Boogie batch is built from a
//!   whole proof scope, so caching is contour-granular — the batch is
//!   skipped only when every scalar-scope obligation row is cached; when it
//!   runs, every positively verified obligation gets a fresh run. Functions
//!   whose proofs rest on recorded primitive assumptions
//!   (`primitive_boundaries` dependencies) are never cached: their
//!   assumption basis is not part of the obligation context yet.
//! - *State contour* (`state_contract` rows): per-callable. A callable whose
//!   rows are all cached is lowered to its `required_` spec only, and its
//!   report entry is synthesized from the cache. Compatibility probes are
//!   cached per contract: the probe is skipped only when the contract has
//!   obligation rows and all of them are cached (the probe run is pinned to
//!   the lexicographically smallest row of that contract). A contract
//!   without obligation rows — no callable writes its revision — always
//!   re-runs its probe, fail-closed. Unsupported state proofs are re-derived
//!   on every verify and never cached.
//! - *Floating contour*: jobs are independent, so caching is per check; a
//!   job runs only when its obligation row is due.
//!
//! The syscalls evidence, unsupported-proof derivation, and process cases
//! are pure derivations; they run fresh on every verify and are not cached.
//!
//! # Where runs live
//!
//! Runs are package-local. A workspace's runs discharge the workspace's
//! active obligation rows (rows are re-derived and stale runs are dropped by
//! [`super::obligations::replace`] on every ChangeSet). Commit saves the
//! same rows into the package snapshot: the committed obligations are
//! exactly the workspace's active obligations, so runs travel with the dump
//! verbatim, and a workspace re-opened from a snapshot (fresh import) sees a
//! valid cache. Runs of dependency packages are never merged
//! (`combined_package` excludes the table) and are never referenced: every
//! run discharges an obligation whose caller is local.
//!
//! In addition to the hash-model invalidation above, a ChangeSet that
//! removes objects clears the obligation and run tables wholesale (the C05
//! removal rule: verification evidence applies to an accepted revision and
//! must be regenerated).

use super::{hash, Result};
use llmlang_spg::Tables;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The only run status persisted by this slice: a fully proven obligation.
/// `PROVED_UNDER_ASSUMPTION` is a recognized positive for forward
/// compatibility, but assumption-based proofs are not recorded yet (their
/// assumption basis is not pinned in the obligation context).
pub(super) const POSITIVE_RUN_STATUSES: &[&str] = &["VERIFIED", "PROVED_UNDER_ASSUMPTION"];

/// The obligation kinds whose evidence the scalar Boogie batch discharges.
pub(super) const SCALAR_ROW_KINDS: &[&str] = &[
    "call_compatibility",
    "body_conformance",
    "public_refinement",
];

/// The obligation kinds the run cache discharges.
pub(super) fn cacheable_kind(kind: &str) -> bool {
    SCALAR_ROW_KINDS.contains(&kind) || kind == super::state_obligations::OBLIGATION_KIND
}

/// The active obligation rows of one program, indexed by the shapes the
/// report dispositions resolve against.
#[derive(Debug, Default)]
pub(super) struct ObligationIndex {
    /// obligation hash -> row.
    pub rows: BTreeMap<String, Value>,
    /// implementation -> `body_conformance` obligation hash.
    pub body: BTreeMap<String, String>,
    /// (implementation, public contract) -> `public_refinement` obligation hash.
    pub refinement: BTreeMap<(String, String), String>,
    /// (caller, callee, required contract) -> `call_compatibility` obligation hash.
    pub edge: BTreeMap<(String, String, String), String>,
    /// state-contract obligation hashes per caller implementation.
    pub state_by_caller: BTreeMap<String, Vec<String>>,
    /// state-contract obligation hashes per state contract hash.
    pub state_by_contract: BTreeMap<String, Vec<String>>,
    /// The provided contract of every implementation, for the state
    /// contour's discharge of provided-conformance rows.
    pub provided_by_impl: BTreeMap<String, String>,
}

impl ObligationIndex {
    /// Index the active obligation rows of one program's local tables. Rows
    /// of kinds outside the cache's scope (none today) are carried in
    /// `rows` only.
    pub(super) fn build(tables: &Tables) -> Self {
        let mut index = Self::default();
        for (impl_hash, row) in &tables["functions"] {
            if let Some(provided) = row["provided_contract_hash"].as_str() {
                index
                    .provided_by_impl
                    .insert(impl_hash.clone(), provided.to_owned());
            }
        }
        for (obligation_hash, row) in &tables["verification_obligations"] {
            let kind = row["kind"].as_str().unwrap_or_default();
            if !cacheable_kind(kind) {
                continue;
            }
            index.rows.insert(obligation_hash.clone(), row.clone());
            let caller = row["caller_impl_hash"].as_str().unwrap_or_default();
            match kind {
                "body_conformance" => {
                    index.body.insert(caller.to_owned(), obligation_hash.clone());
                }
                "public_refinement" => {
                    if let (Some(public), Some(impl_hash)) = (
                        row["public_contract_hash"].as_str(),
                        row["caller_impl_hash"].as_str(),
                    ) {
                        index
                            .refinement
                            .insert((impl_hash.to_owned(), public.to_owned()), obligation_hash.clone());
                    }
                }
                "call_compatibility" => {
                    if let (Some(callee), Some(required)) = (
                        row["callee_impl_hash"].as_str(),
                        row["caller_required_contract_hash"].as_str(),
                    ) {
                        index.edge.insert(
                            (caller.to_owned(), callee.to_owned(), required.to_owned()),
                            obligation_hash.clone(),
                        );
                    }
                }
                super::state_obligations::OBLIGATION_KIND => {
                    index
                        .state_by_caller
                        .entry(caller.to_owned())
                        .or_default()
                        .push(obligation_hash.clone());
                    if let Some(contract) = row["public_contract_hash"].as_str() {
                        index
                            .state_by_contract
                            .entry(contract.to_owned())
                            .or_default()
                            .push(obligation_hash.clone());
                    }
                }
                _ => {}
            }
        }
        for list in index.state_by_caller.values_mut() {
            list.sort();
        }
        for list in index.state_by_contract.values_mut() {
            list.sort();
        }
        index
    }

    /// The obligation hash of the contract-level compatibility probe run for
    /// one state contract: the lexicographically smallest active obligation
    /// row of that contract. Contracts without rows return `None`; their
    /// probes always re-run.
    pub(super) fn probe_anchor(&self, contract: &str) -> Option<&str> {
        self.state_by_contract
            .get(contract)
            .and_then(|rows| rows.first())
            .map(String::as_str)
    }
}

/// The cached report entry marker prefix of contract-level compatibility
/// probe runs. A probe run discharges the contract's probe evidence only —
/// never the obligation row it is anchored on.
pub(super) fn is_probe_run(run: &Value) -> bool {
    run["evidence_ref"]
        .as_str()
        .is_some_and(|reference| reference.starts_with("state_probe:"))
}

/// The common eligibility checks for any run row against its anchor
/// obligation row: positive status, current toolchain, matching context,
/// matching obligation reference.
fn eligible_run(run: &Value, obligation: &Value, toolchain: &str) -> bool {
    let positive = run["status"]
        .as_str()
        .is_some_and(|status| POSITIVE_RUN_STATUSES.contains(&status));
    let toolchain_matches = run["toolchain_digest"].as_str() == Some(toolchain);
    let context_matches = run["verification_context_hash"].as_str()
        == obligation["verification_context_hash"].as_str()
        && obligation["verification_context_hash"].is_string();
    let references = run["obligation_hash"].as_str().is_some_and(|referenced| {
        obligation["obligation_hash"].as_str() == Some(referenced)
    });
    positive && toolchain_matches && context_matches && references
}

/// Is one run row an eligible cache entry for one active obligation row
/// under the current toolchain? Any mismatch — status, toolchain, context,
/// obligation reference — makes the run ineligible (fail-closed). Probe
/// runs are never obligation evidence.
pub(super) fn valid_run(run: &Value, obligation: &Value, toolchain: &str) -> bool {
    !is_probe_run(run) && eligible_run(run, obligation, toolchain)
}

/// The cache partition of one program's active obligations.
#[derive(Debug, Default)]
pub(super) struct Partition {
    /// obligation hash -> the eligible cached run.
    pub cached: BTreeMap<String, Value>,
    /// obligation hashes with no eligible cached run.
    pub due: BTreeSet<String>,
    /// state contract hash -> the eligible cached compatibility probe run.
    pub probe_runs: BTreeMap<String, Value>,
}

/// Partition the active obligation rows into cached and due under the
/// current toolchain digest. When several run rows claim one obligation,
/// the one with the greatest `checked_at` clock wins; ties break on
/// `run_id`, deterministically. Probe runs are matched per contract
/// separately (they never discharge their anchor obligation).
pub(super) fn partition(
    index: &ObligationIndex,
    runs: &BTreeMap<String, Value>,
    toolchain: &str,
) -> Partition {
    let mut by_obligation: BTreeMap<&str, &Value> = BTreeMap::new();
    let mut probes: BTreeMap<&str, &Value> = BTreeMap::new();
    for (run_id, run) in runs {
        let Some(obligation) = run["obligation_hash"].as_str() else {
            continue;
        };
        if !index.rows.contains_key(obligation) {
            continue;
        }
        let by = if is_probe_run(run) { &mut probes } else { &mut by_obligation };
        match by.get(obligation) {
            Some(existing)
                if clock_of(existing) > clock_of(run)
                    || (clock_of(existing) == clock_of(run)
                        && existing["run_id"].as_str().unwrap_or_default()
                            >= run_id.as_str()) => {}
            _ => {
                by.insert(obligation, run);
            }
        }
    }
    let mut result = Partition::default();
    for (obligation_hash, row) in &index.rows {
        match by_obligation
            .get(obligation_hash.as_str())
            .filter(|run| valid_run(run, row, toolchain))
        {
            Some(run) => {
                result.cached.insert(obligation_hash.clone(), (*run).clone());
            }
            None => {
                result.due.insert(obligation_hash.clone());
            }
        }
    }
    for (contract, rows) in &index.state_by_contract {
        let Some(anchor) = rows.first() else {
            continue;
        };
        if let Some(run) = probes.get(anchor.as_str()).filter(|run| {
            eligible_run(run, &index.rows[anchor.as_str()], toolchain)
        }) {
            result.probe_runs.insert(contract.clone(), (*run).clone());
        }
    }
    result
}

fn clock_of(run: &Value) -> u64 {
    run["checked_at"].as_str().and_then(|at| at.parse().ok()).unwrap_or(0)
}

/// One persisted run row for a discharged obligation. `implementation` is
/// `None` for contract-level probe runs (the row's implementation column
/// stays empty).
pub(super) fn run_row(
    obligation_hash: &str,
    obligation: &Value,
    status: &str,
    toolchain: &str,
    clock: u64,
    evidence_ref: &str,
    implementation: Option<&str>,
) -> Result<Value> {
    let context = obligation["verification_context_hash"]
        .as_str()
        .unwrap_or_default();
    let run_id = format!(
        "sha256:{}",
        hash(&(
            "llmlang-verification-run/v1",
            json!({
                "obligation_hash": obligation_hash,
                "status": status,
                "toolchain_digest": toolchain,
                "checked_at": clock.to_string(),
                // The evidence reference distinguishes the run kinds that
                // share an anchor obligation (a body run and the contract
                // compatibility probe run).
                "evidence_ref": evidence_ref,
            })
        ))?
    );
    Ok(json!({
        "run_id": run_id,
        "obligation_hash": obligation_hash,
        "status": status,
        "toolchain_digest": toolchain,
        "evidence_ref": evidence_ref,
        "checked_at": clock.to_string(),
        "verification_context_hash": context,
        "implementation_hash": implementation.unwrap_or_default(),
    }))
}

/// Record a run row in the table, replacing any earlier run of the same
/// kind for the same obligation: an obligation carries at most one body run
/// and at most one contract-probe run (its latest of each).
pub(super) fn record(runs: &mut BTreeMap<String, Value>, row: Value) {
    let obligation = row["obligation_hash"].as_str().unwrap_or_default().to_owned();
    let probe = is_probe_run(&row);
    runs.retain(|_, run| {
        run["obligation_hash"].as_str() != Some(obligation.as_str())
            || is_probe_run(run) != probe
    });
    if let Some(run_id) = row["run_id"].as_str() {
        runs.insert(run_id.to_owned(), row);
    }
}

/// The `"cached:<run_id>"` evidence marker of one cached run.
pub(super) fn cached_marker(run: &Value) -> String {
    format!("cached:{}", run["run_id"].as_str().unwrap_or_default())
}

/// Synthesize the report entries for scalar obligations served from the
/// cache. Entries mirror the verifier's fresh shape closely enough for the
/// failure resolver (verified dispositions, inhabited domains, no
/// counterexamples) and carry the cache marker; the evidence is advisory:
/// cached obligations can never contribute failures.
pub(super) fn cached_scalar_checks(partition: &Partition, index: &ObligationIndex) -> Vec<Value> {
    let mut entries = Vec::new();
    let mut impls: BTreeSet<&str> = index.body.keys().map(String::as_str).collect();
    for (impl_hash, _) in index.refinement.keys() {
        impls.insert(impl_hash.as_str());
    }
    for impl_hash in impls {
        let body = index
            .body
            .get(impl_hash)
            .and_then(|hash_value| partition.cached.get(hash_value));
        let refinements: Vec<&Value> = index
            .refinement
            .range((impl_hash.to_owned(), String::new())..)
            .take_while(|(candidate, _)| candidate.0 == impl_hash)
            .filter_map(|(_, hash_value)| partition.cached.get(hash_value))
            .collect();
        let Some(marker) = body.or_else(|| refinements.first().copied()) else {
            continue;
        };
        let mut entry = json!({
            "function": impl_hash,
            "impl_hash": impl_hash,
            "domains": {
                "public": {"status": "inhabited"},
                "provided": {"status": "inhabited"},
            },
            "body_counterexamples": [],
            "refinement_counterexamples": [],
            "evidence": cached_marker(marker),
        });
        if body.is_some() {
            entry["body"] = json!("verified");
        }
        if !refinements.is_empty() {
            entry["refinement"] = json!("verified");
        }
        entries.push(entry);
    }
    entries
}

/// Synthesize the state report entries (functions and compatibility probes)
/// for the cached part of the state contour. `aliases` maps implementation
/// hashes to the verifier's stable aliases; entries for callables outside
/// `aliases` fall back to the implementation hash. `modes` carries each
/// state contract's declared compatibility mode.
pub(super) fn cached_state_entries(
    partition: &Partition,
    index: &ObligationIndex,
    aliases: &BTreeMap<String, String>,
    modes: &BTreeMap<String, String>,
) -> (Vec<Value>, Vec<Value>) {
    let mut functions = Vec::new();
    for (impl_hash, rows) in &index.state_by_caller {
        if !rows.iter().all(|hash_value| partition.cached.contains_key(hash_value)) {
            continue;
        }
        let Some(run) = rows.iter().find_map(|hash_value| partition.cached.get(hash_value)) else {
            continue;
        };
        let alias = aliases.get(impl_hash).map(String::as_str).unwrap_or(impl_hash);
        functions.push(json!({
            "function": alias,
            "impl_hash": impl_hash,
            "body": "verified",
            "witnesses": [],
            "evidence": cached_marker(run),
        }));
    }
    let mut compatibility = Vec::new();
    for (contract, rows) in &index.state_by_contract {
        // The probe is cached only when the contract's obligations are all
        // discharged by body runs and a valid probe run exists.
        if !rows.iter().all(|hash_value| partition.cached.contains_key(hash_value)) {
            continue;
        }
        let Some(run) = partition.probe_runs.get(contract) else {
            continue;
        };
        compatibility.push(json!({
            "compatibility": contract,
            "mode": modes.get(contract).map(String::as_str).unwrap_or("static"),
            "status": "compatible",
            "evidence": cached_marker(run),
        }));
    }
    (functions, compatibility)
}

/// The cached report entry for one floating-point check served from the
/// cache. `subject` carries the job's identifying fields (kind,
/// implementation hash, contract hashes).
pub(super) fn cached_floating_entry(subject: &Value, run: &Value) -> Value {
    let mut entry = json!({
        "kind": subject["kind"],
        "implementation_hash": subject["implementation_hash"],
        "contract_hash": subject["contract_hash"],
        "provided_contract_hash": subject["provided_contract_hash"],
        "status": "VERIFIED",
        "evidence": cached_marker(run),
    });
    for optional in ["interface_hash", "caller_impl_hash", "callee_impl_hash"] {
        if let Some(value) = subject.get(optional) {
            entry[optional] = value.clone();
        }
    }
    entry
}

/// True for report entries synthesized from cached runs: recording fresh
/// runs from them would rewrite cache entries (reuse never rewrites a run).
fn cached_marked(entry: &Value) -> bool {
    entry["evidence"]
        .as_str()
        .is_some_and(|marker| marker.starts_with("cached:"))
}

/// Build the run rows for one fresh verification reply: every obligation
/// whose evidence the reply positively establishes gets a run.
///
/// * `report` is the merged `report` object (scalar `checks` with
///   `identities`, `floating_checks`, `state_checks`). Cached entries carry
///   a `cached:` evidence marker and never contribute runs.
/// * `partition` is the cache partition read before the run: a row's
///   constituent evidence may still be cached while the row itself re-ran.
/// * `scalar_ran` says whether the scalar Boogie batch ran; `batched` lists
///   the implementations whose procedures it discharged (float-only
///   implementations establish their rows through the floating contour).
/// * `excluded` lists implementations whose proofs rest on recorded
///   primitive assumptions; their obligations are never cached.
pub(super) fn fresh_runs(
    report: &Value,
    partition: &Partition,
    index: &ObligationIndex,
    scalar_ran: bool,
    batched: &BTreeSet<String>,
    excluded: &BTreeSet<String>,
    toolchain: &str,
    clock: u64,
) -> Result<BTreeMap<String, Value>> {
    let mut runs = BTreeMap::new();
    let record_for = |obligation_hash: &str,
                          evidence_ref: String,
                          implementation: Option<&str>,
                          runs: &mut BTreeMap<String, Value>|
     -> Result<()> {
        let Some(row) = index.rows.get(obligation_hash) else {
            return Ok(());
        };
        if implementation.is_some_and(|impl_hash| excluded.contains(impl_hash)) {
            return Ok(());
        }
        let run = run_row(
            obligation_hash,
            row,
            "VERIFIED",
            toolchain,
            clock,
            &evidence_ref,
            implementation,
        )?;
        record(runs, run);
        Ok(())
    };

    // Map every floating check onto its obligation row and fold the
    // dispositions per row: a row whose floating evidence is not entirely
    // verified is blocked, a row whose only floating evidence verified is
    // established through the floating contour.
    let floating_row = |check: &Value| -> Option<String> {
        let impl_hash = check["implementation_hash"].as_str()?;
        let kind = check["kind"].as_str()?;
        let contract = check["contract_hash"].as_str().unwrap_or_default();
        match kind {
            "body_conformance" => index.body.get(impl_hash).cloned(),
            "public_refinement" => index
                .refinement
                .get(&(impl_hash.to_owned(), contract.to_owned()))
                .cloned(),
            "callee_precondition" => index
                .edge
                .get(&(
                    impl_hash.to_owned(),
                    check["callee_impl_hash"].as_str().unwrap_or_default().to_owned(),
                    contract.to_owned(),
                ))
                .cloned(),
            "call_refinement" => index
                .refinement
                .get(&(impl_hash.to_owned(), contract.to_owned()))
                .cloned(),
            _ => None,
        }
    };
    let mut floating_rows: BTreeMap<String, bool> = BTreeMap::new();
    for check in report["floating_checks"].as_array().into_iter().flatten() {
        let Some(row) = floating_row(check) else {
            continue;
        };
        let verified = check["status"].as_str() == Some("VERIFIED");
        floating_rows
            .entry(row)
            .and_modify(|established| *established = *established && verified)
            .or_insert(verified);
    }
    let floating_blocked = |obligation_hash: &str| {
        floating_rows.get(obligation_hash).copied() == Some(false)
    };
    let floating_established = |obligation_hash: &str| {
        floating_rows.get(obligation_hash).copied() == Some(true)
    };

    // Scalar dispositions, per alias: (implementation, required-or-public)
    // with the body and refinement dispositions. An implementation may be
    // verified under several pairs; its body evidence is positive only
    // when every pair's body procedure verified.
    let mut bodies: BTreeMap<&str, bool> = BTreeMap::new();
    let mut refinements: BTreeMap<(&str, &str), bool> = BTreeMap::new();
    if scalar_ran {
        for check in report["checks"].as_array().into_iter().flatten() {
            let Some(identity) = report["identities"]
                .get(check["function"].as_str().unwrap_or_default())
            else {
                continue;
            };
            let (Some(impl_hash), Some(required)) = (
                identity["implementation_hash"].as_str(),
                identity["required_or_public_contract_hash"].as_str(),
            ) else {
                continue;
            };
            if check["body"].as_str() == Some("verified") {
                bodies.entry(impl_hash).or_insert(true);
            } else {
                bodies.insert(impl_hash, false);
            }
            if check["refinement"].as_str() == Some("verified") {
                refinements.entry((impl_hash, required)).or_insert(true);
            } else {
                refinements.insert((impl_hash, required), false);
            }
        }
    }
    let body_verified = |impl_hash: &str| bodies.get(impl_hash).copied().unwrap_or(false);
    let refinement_verified = |impl_hash: &str, contract: &str| {
        refinements
            .get(&(impl_hash, contract))
            .copied()
            .unwrap_or(false)
    };
    // A non-batched (floating-contour) implementation has no batch
    // dispositions; its row is established by its floating checks alone.
    let body_side = |impl_hash: &str, obligation_hash: &str| {
        body_verified(impl_hash)
            || (!batched.contains(impl_hash) && floating_established(obligation_hash))
    };
    let refinement_side = |impl_hash: &str, contract: &str, obligation_hash: &str| {
        refinement_verified(impl_hash, contract)
            || (!batched.contains(impl_hash) && floating_established(obligation_hash))
            || index
                .refinement
                .get(&(impl_hash.to_owned(), contract.to_owned()))
                .is_some_and(|row| partition.cached.contains_key(row))
    };

    for (impl_hash, obligation_hash) in &index.body {
        if body_side(impl_hash, obligation_hash) && !floating_blocked(obligation_hash) {
            record_for(
                obligation_hash,
                format!("scalar_body:{impl_hash}"),
                Some(impl_hash),
                &mut runs,
            )?;
        }
    }
    for ((impl_hash, public), obligation_hash) in &index.refinement {
        if refinement_side(impl_hash, public, obligation_hash)
            && !floating_blocked(obligation_hash)
        {
            record_for(
                obligation_hash,
                format!("scalar_refinement:{impl_hash}:{public}"),
                Some(impl_hash),
                &mut runs,
            )?;
        }
    }
    for ((caller, callee, required), obligation_hash) in &index.edge {
        // The edge's evidence is the caller's verified body or floating
        // precondition check (the callee's declared precondition at the
        // call site) plus the established refinement of the
        // (callee, required) pair. State-scope callers have no scalar body
        // dispositions; their edges are never cached.
        if body_side(caller, obligation_hash)
            && refinement_side(callee, required, obligation_hash)
            && !floating_blocked(obligation_hash)
        {
            record_for(
                obligation_hash,
                format!("scalar_edge:{caller}->{callee}:{required}"),
                Some(caller),
                &mut runs,
            )?;
        }
    }

    // State dispositions: a verified callable body re-establishes every
    // state obligation of that callable plus its provided-conformance rows
    // (the state program proves the provided contract through entry
    // premises and exit ensures, and the refinement when the public
    // contract equals the provided one). Entries synthesized from cached
    // runs are skipped: reuse never rewrites a run.
    for check in report["state_checks"]["functions"].as_array().into_iter().flatten() {
        let (Some(impl_hash), Some("verified")) = (
            check["impl_hash"].as_str(),
            check["body"].as_str(),
        ) else {
            continue;
        };
        if cached_marked(check) || excluded.contains(impl_hash) {
            continue;
        }
        let provided = index.provided_by_impl.get(impl_hash).map(String::as_str);
        for obligation_hash in index.state_by_caller.get(impl_hash).into_iter().flatten() {
            record_for(
                obligation_hash,
                format!("state_body:{impl_hash}"),
                Some(impl_hash),
                &mut runs,
            )?;
        }
        if let Some(row) = index.body.get(impl_hash) {
            record_for(row, format!("state_body:{impl_hash}"), Some(impl_hash), &mut runs)?;
        }
        if let Some(provided) = provided {
            if let Some(row) = index.refinement.get(&(impl_hash.to_owned(), provided.to_owned()))
            {
                record_for(
                    row,
                    format!("state_refinement:{impl_hash}:{provided}"),
                    Some(impl_hash),
                    &mut runs,
                )?;
            }
        }
    }
    for probe in report["state_checks"]["compatibility"].as_array().into_iter().flatten() {
        let (Some(contract), Some("compatible")) = (
            probe["compatibility"].as_str(),
            probe["status"].as_str(),
        ) else {
            continue;
        };
        if cached_marked(probe) {
            continue;
        }
        let Some(anchor) = index.probe_anchor(contract) else {
            continue;
        };
        record_for(anchor, format!("state_probe:{contract}"), None, &mut runs)?;
    }
    Ok(runs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn obligation(kind: &str, caller: &str, context: &str) -> Value {
        let mut row = json!({
            "kind": kind,
            "caller_impl_hash": caller,
            "verification_context_hash": context,
        });
        row["obligation_hash"] = json!(format!("ob:{caller}:{kind}:{context}"));
        row
    }

    fn tables(obligations: &[Value]) -> Tables {
        let mut tables = Tables::default();
        let mut rows = BTreeMap::new();
        for row in obligations {
            rows.insert(
                row["obligation_hash"].as_str().unwrap().to_owned(),
                row.clone(),
            );
        }
        tables.insert("verification_obligations".into(), rows);
        tables.insert("functions".into(), BTreeMap::new());
        tables
    }

    fn run_for(row: &Value, toolchain: &str, clock: u64, status: &str) -> Value {
        run_row(
            row["obligation_hash"].as_str().unwrap(),
            row,
            status,
            toolchain,
            clock,
            "test",
            Some(row["caller_impl_hash"].as_str().unwrap()),
        )
        .unwrap()
    }

    #[test]
    fn run_rows_are_content_addressed_and_toolchain_pinned() {
        let row = obligation("body_conformance", "impl-a", "ctx-1");
        let first = run_for(&row, "boogie-1", 1, "VERIFIED");
        let same = run_for(&row, "boogie-1", 1, "VERIFIED");
        assert_eq!(first, same);
        assert_eq!(first["verification_context_hash"], json!("ctx-1"));
        assert_eq!(first["implementation_hash"], json!("impl-a"));
        // A different toolchain or clock produces a different run identity.
        assert_ne!(first, run_for(&row, "boogie-2", 1, "VERIFIED"));
        assert_ne!(first, run_for(&row, "boogie-1", 2, "VERIFIED"));
    }

    #[test]
    fn partition_requires_status_toolchain_and_context() {
        let row = obligation("body_conformance", "impl-a", "ctx-1");
        let index = ObligationIndex::build(&tables(&[row.clone()]));
        let hash_value = row["obligation_hash"].as_str().unwrap().to_owned();

        let verified = run_for(&row, "t1", 1, "VERIFIED");
        let mut runs = BTreeMap::new();
        record(&mut runs, verified);
        let split = partition(&index, &runs, "t1");
        assert!(split.cached.contains_key(&hash_value) && split.due.is_empty());

        // A negative or unresolved outcome never satisfies the cache.
        for status in ["REJECTED", "ERROR", "UNKNOWN", "UNSUPPORTED", "TIMEOUT"] {
            let mut runs = BTreeMap::new();
            record(&mut runs, run_for(&row, "t1", 1, status));
            let split = partition(&index, &runs, "t1");
            assert!(split.cached.is_empty() && split.due.contains(&hash_value), "{status}");
        }
        // A toolchain upgrade invalidates the run.
        let mut runs = BTreeMap::new();
        record(&mut runs, run_for(&row, "t1", 1, "VERIFIED"));
        let split = partition(&index, &runs, "t2");
        assert!(split.cached.is_empty() && split.due.contains(&hash_value));
        // A context mismatch invalidates the run (fail-closed even though
        // the obligation hash still matches).
        let mut changed = row.clone();
        changed["verification_context_hash"] = json!("ctx-2");
        let changed_index = ObligationIndex::build(&tables(&[changed]));
        let split = partition(&changed_index, &runs, "t1");
        assert!(split.cached.is_empty());
        // A run without the denormalized context column is ineligible.
        let mut bare = run_for(&row, "t1", 1, "VERIFIED");
        bare["verification_context_hash"] = Value::Null;
        let mut runs = BTreeMap::new();
        record(&mut runs, bare);
        let split = partition(&index, &runs, "t1");
        assert!(split.cached.is_empty() && split.due.contains(&hash_value));
    }

    #[test]
    fn recording_replaces_the_previous_run_of_one_obligation() {
        let row = obligation("body_conformance", "impl-a", "ctx-1");
        let mut runs = BTreeMap::new();
        record(&mut runs, run_for(&row, "t1", 1, "VERIFIED"));
        record(&mut runs, run_for(&row, "t1", 2, "VERIFIED"));
        assert_eq!(runs.len(), 1);
        assert!(runs.values().all(|run| run["checked_at"] == json!("2")));
    }

    #[test]
    fn index_resolves_rows_for_every_disposition_shape() {
        let body = obligation("body_conformance", "f", "c1");
        let mut refinement = obligation("public_refinement", "f", "c2");
        refinement["public_contract_hash"] = json!("pub");
        let mut edge = obligation("call_compatibility", "g", "c3");
        edge["callee_impl_hash"] = json!("f");
        edge["caller_required_contract_hash"] = json!("pub");
        let mut state = obligation("state_contract", "h", "c4");
        state["public_contract_hash"] = json!("state-contract");
        let index = ObligationIndex::build(&tables(&[
            body.clone(),
            refinement.clone(),
            edge.clone(),
            state.clone(),
        ]));
        assert_eq!(index.body["f"], body["obligation_hash"]);
        assert_eq!(index.refinement[&("f".into(), "pub".into())], refinement["obligation_hash"]);
        assert_eq!(
            index.edge[&("g".into(), "f".into(), "pub".into())],
            edge["obligation_hash"]
        );
        assert_eq!(index.state_by_caller["h"], vec![state["obligation_hash"].as_str().unwrap()]);
        assert_eq!(
            index.state_by_contract["state-contract"],
            vec![state["obligation_hash"].as_str().unwrap()]
        );
        assert_eq!(index.probe_anchor("state-contract").unwrap(), state["obligation_hash"]);
        assert_eq!(index.probe_anchor("absent"), None);
    }

    #[test]
    fn fresh_runs_record_verified_scalar_and_state_evidence() {
        let body_row = obligation("body_conformance", "f", "c1");
        let mut callee_row = obligation("body_conformance", "g", "c5");
        callee_row["obligation_hash"] = json!("ob:g");
        let mut state_row = obligation("state_contract", "h", "c4");
        state_row["public_contract_hash"] = json!("state-contract");
        let index = ObligationIndex::build(&tables(&[body_row.clone(), callee_row, state_row.clone()]));

        let report = json!({
            "identities": {
                "function_0": {
                    "implementation_hash": "f",
                    "required_or_public_contract_hash": "pub-f",
                    "provided_contract_hash": "prov-f",
                },
            },
            "checks": [
                {"function": "function_0", "body": "verified", "refinement": "verified"},
            ],
            "floating_checks": [],
            "state_checks": {
                "functions": [
                    {"impl_hash": "h", "body": "verified"},
                ],
                "compatibility": [
                    {"compatibility": "state-contract", "status": "compatible",
                     "evidence": "fresh"},
                ],
            },
        });
        let runs = fresh_runs(
            &report,
            &Partition::default(),
            &index,
            true,
            &BTreeSet::new(),
            &BTreeSet::new(),
            "t1",
            7,
        )
        .unwrap();
        // f's body run is recorded; g never verified, so its row stays due;
        // h's state run and the contract probe run (anchored on h's row) exist.
        assert!(runs.values().any(|run| run["obligation_hash"] == body_row["obligation_hash"]));
        assert!(!runs.values().any(|run| run["obligation_hash"] == json!("ob:g")));
        assert!(runs.values().any(|run| run["obligation_hash"] == state_row["obligation_hash"]));
        assert!(runs
            .values()
            .any(|run| run["evidence_ref"] == json!("state_probe:state-contract")));
        assert!(runs.values().all(|run| run["checked_at"] == json!("7")));

        // A failed state body records nothing for its obligations.
        let rejected = json!({
            "identities": {},
            "checks": [],
            "floating_checks": [],
            "state_checks": {
                "functions": [{"impl_hash": "h", "body": "error"}],
                "compatibility": [],
            },
        });
        let runs = fresh_runs(
            &rejected,
            &Partition::default(),
            &index,
            true,
            &BTreeSet::new(),
            &BTreeSet::new(),
            "t1",
            8,
        )
        .unwrap();
        assert!(runs.is_empty());

        // Entries synthesized from the cache never rewrite a run.
        let merged = json!({
            "identities": {},
            "checks": [],
            "floating_checks": [],
            "state_checks": {
                "functions": [
                    {"impl_hash": "h", "body": "verified", "evidence": "cached:sha256:old"},
                ],
                "compatibility": [
                    {"compatibility": "state-contract", "status": "compatible",
                     "evidence": "cached:sha256:old"},
                ],
            },
        });
        let runs = fresh_runs(
            &merged,
            &Partition::default(),
            &index,
            true,
            &BTreeSet::new(),
            &BTreeSet::new(),
            "t1",
            9,
        )
        .unwrap();
        assert!(runs.is_empty());
    }

    #[test]
    fn cached_entries_carry_markers_and_verified_dispositions() {
        let mut state_row = obligation("state_contract", "h", "c4");
        state_row["public_contract_hash"] = json!("state-contract");
        let index = ObligationIndex::build(&tables(&[state_row.clone()]));
        let mut runs = BTreeMap::new();
        record(&mut runs, run_for(&state_row, "t1", 3, "VERIFIED"));
        record(
            &mut runs,
            run_row(
                state_row["obligation_hash"].as_str().unwrap(),
                &state_row,
                "VERIFIED",
                "t1",
                3,
                "state_probe:state-contract",
                None,
            )
            .unwrap(),
        );
        let split = partition(&index, &runs, "t1");
        let aliases = BTreeMap::from([("h".to_owned(), "state_0".to_owned())]);
        let modes = BTreeMap::from([("state-contract".to_owned(), "static".to_owned())]);
        let (functions, compatibility) = cached_state_entries(&split, &index, &aliases, &modes);
        assert_eq!(functions.len(), 1);
        assert_eq!(functions[0]["function"], json!("state_0"));
        assert_eq!(functions[0]["body"], json!("verified"));
        assert!(functions[0]["evidence"]
            .as_str()
            .unwrap()
            .starts_with("cached:sha256:"));
        assert_eq!(compatibility.len(), 1);
        assert_eq!(compatibility[0]["status"], json!("compatible"));
        assert_eq!(compatibility[0]["compatibility"], json!("state-contract"));
        assert_eq!(compatibility[0]["mode"], json!("static"));
    }

    #[test]
    fn a_probe_run_never_discharges_its_anchor_obligation() {
        let mut state_row = obligation("state_contract", "h", "c4");
        state_row["public_contract_hash"] = json!("state-contract");
        let hash_value = state_row["obligation_hash"].as_str().unwrap().to_owned();
        let index = ObligationIndex::build(&tables(&[state_row.clone()]));
        let mut runs = BTreeMap::new();
        record(
            &mut runs,
            run_row(
                &hash_value,
                &state_row,
                "VERIFIED",
                "t1",
                1,
                "state_probe:state-contract",
                None,
            )
            .unwrap(),
        );
        let split = partition(&index, &runs, "t1");
        // The compatible probe run is eligible probe evidence, but the
        // callable's obligation stays due: only a body run discharges it.
        assert!(split.cached.is_empty() && split.due.contains(&hash_value));
        assert!(split.probe_runs.contains_key("state-contract"));
    }
}
