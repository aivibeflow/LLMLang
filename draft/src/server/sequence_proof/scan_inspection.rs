//! Read-only observation of the synchronous workspace planner. Never add
//! inspection fields to jobs: the complete job participates in reuse keys.
use super::{unsupported, Package, Result};
use crate::{publication, require_profile, validation, RevisionInput, Server};
use llmlang_spg::canonical_ast::verification_ir::terms::{scan, VERSION};
use serde_json::{json, Value};
use std::cell::RefCell;

const TARGET: (&str, &str) = crate::native::LINUX_X86_64;

struct Capture {
    implementation: String,
    rows: Vec<Value>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Capture>> = const { RefCell::new(None) };
}

// Only the explicit inspection entry point installs an observer. Disallow
// nesting and clear the observer on early return or unwinding.
struct Scope;
impl Drop for Scope {
    fn drop(&mut self) {
        ACTIVE.with(|slot| slot.borrow_mut().take());
    }
}

impl Scope {
    fn start(implementation: &str) -> Result<Self> {
        ACTIVE.with(|slot| {
            let mut current = slot.borrow_mut();
            if current.is_some() {
                return Err(unsupported());
            }
            *current = Some(Capture {
                implementation: implementation.into(),
                rows: vec![],
            });
            Ok(Self)
        })
    }

    fn finish(self) -> Result<Vec<Value>> {
        ACTIVE.with(|slot| {
            slot.borrow_mut()
                .take()
                .map(|c| c.rows)
                .ok_or_else(unsupported)
        })
    }
}

/// Called only after the ordinary unified body, contract and intrinsic checks,
/// before constructing any solver text for this job.
pub(super) fn observe(
    package: &Package,
    implementation: &str,
    check: &Value,
    rule: &Value,
) -> Result<()> {
    ACTIVE.with(|slot| {
        let mut current = slot.borrow_mut();
        let Some(capture) = current.as_mut() else { return Ok(()) };
        if capture.implementation != implementation { return Ok(()); }
        match check["kind"].as_str() {
            Some("body_conformance") => (),
            Some("public_refinement") if check["interface_hash"].is_string() => (),
            Some("call_refinement") => return Ok(()),
            _ => return Err(unsupported()),
        }
        let row = &package.tables["functions"][implementation];
        let scope = llmlang_spg::target_scope(row).map_err(validation)?;
        if !llmlang_spg::target_matches(scope, TARGET) || !rule["rule_hash"].is_string()
            || !row["function_signature_hash"].is_string() || !row["body_hash"].is_string()
        { return Err(unsupported()); }
        let ast = crate::unified_source::decode_row(package, row)?;
        let signature = package.function_signature(row).map_err(validation)?;
        let projection = scan::project(&ast, &signature, TARGET).map_err(|_| unsupported())?;
        let canonical = String::from_utf8(projection.obligation.encode().map_err(validation)?)
            .map_err(|_| unsupported())?;
        capture.rows.push(json!({
            "grammar": VERSION, "projection_digest": projection.digest,
            "canonical_obligation": canonical, "phases": projection.phases,
            "check": check, "implementation_hash": implementation,
            "function_signature_hash": row["function_signature_hash"],
            "body_hash": row["body_hash"], "rule_hash": rule["rule_hash"],
            "predicate": rule["predicate"], "source_scope": scope,
            "target": TARGET, "language_version": package.manifest.language_version,
            "language_component_registry_digest": package.manifest.language_component_registry_digest,
            "intrinsics": ["slice::len"], "solver_assumptions": []
        }));
        Ok(())
    })
}

impl Server {
    /// Inspect a local implementation's body and public scan roles on
    /// Linux x86-64. Uses ordinary workspace validation and fresh planning,
    /// never runs a solver, publishes evidence or selects a verdict.
    pub fn inspect_workspace_scan(
        &self,
        workspace_id: &str,
        expected_revision: u64,
        implementation: &str,
    ) -> Result<Value> {
        let args = RevisionInput {
            workspace_id: workspace_id.into(),
            expected_revision,
            event_inventory: None,
            run_process_cases: false,
            native_candidate: None,
        };
        let workspace = self.checked_workspace(&args)?;
        let program = &workspace.program;
        require_profile(program.unified, &program.manifest.language_version)?;
        self.check_workspace_base(workspace)?;
        if !program.unified || !program.tables["functions"].contains_key(implementation) {
            return Err(unsupported());
        }
        let views = publication::Views::new(self, program);
        views.during(|| {
            let package = self.validate_in(program, Some(&views))?;
            self.check_live_inputs(program)?;
            let deps = self.dependency_packages(program)?;
            // Refuse an ambiguous, shadowed or missing target binding. Match
            // the complete set of selected public roles, not just one witness.
            let catalog = Self::native_catalog(program)?;
            let mut bindings = std::collections::BTreeMap::new();
            for binding in catalog.values().filter(|b| {
                b.implementations
                    .values()
                    .any(|rows| rows.values().any(|id| id == implementation))
            }) {
                let (target_scope, selected) =
                    binding.select(TARGET, &program.tables["functions"])?;
                if selected != implementation
                    || bindings
                        .insert(
                            binding.pin.interface_hash.as_str(),
                            (target_scope, &binding.pin),
                        )
                        .is_some()
                {
                    return Err(unsupported());
                }
            }
            if bindings.is_empty() {
                return Err(unsupported());
            }
            let scope = Scope::start(implementation)?;
            let plan = self.prepare_with_conditions(
                "verify",
                program,
                &package,
                None,
                &deps,
                false,
                &crate::proof_derivations::Derivations::uncached(),
            )?;
            let mut rows = scope.finish()?;
            let jobs: Vec<_> = plan
                .sequence_checks
                .iter()
                .filter(|job| {
                    job["implementation_hash"] == implementation
                        && matches!(
                            job["kind"].as_str(),
                            Some("body_conformance" | "public_refinement")
                        )
                })
                .collect();
            if rows.len() != jobs.len()
                || rows
                    .iter()
                    .filter(|r| r["check"]["kind"] == "body_conformance")
                    .count()
                    != 1
                || !rows
                    .iter()
                    .any(|r| r["check"]["kind"] == "public_refinement")
            {
                return Err(unsupported());
            }
            for (row, job) in rows.iter_mut().zip(jobs) {
                let wire = job["conditions"].as_str().ok_or_else(unsupported)?;
                let expected = super::sequence_job(&row["check"], implementation, row, wire.into());
                if wire.is_empty() || &expected != job {
                    return Err(unsupported());
                }
                row["package"] = json!(program.name);
                row["version_hash"] = json!(Self::unified_version_hash(program)?);
                row["dependencies"] = json!(program.manifest.dependencies);
                if job["kind"] == "public_refinement" {
                    let interface = job["interface_hash"].as_str().ok_or_else(unsupported)?;
                    let (scope, pin) = bindings.remove(interface).ok_or_else(unsupported)?;
                    if pin.required_contract_hash != job["contract_hash"] {
                        return Err(unsupported());
                    }
                    row["interface"] = json!(pin);
                    row["binding_scope"] = json!(scope);
                }
                row["conditions"] = json!(wire);
                row["inspection_digest"] = json!(crate::hash(&(
                    "llmlang-workspace-scan-inspection/v1",
                    workspace_id,
                    expected_revision,
                    &*row,
                ))?);
            }
            if !bindings.is_empty() {
                return Err(unsupported());
            }
            Ok(json!({"inspection_only":true, "workspace_id":workspace_id,
                      "revision":expected_revision, "items":rows}))
        })
    }
}

#[cfg(test)]
mod tests;
