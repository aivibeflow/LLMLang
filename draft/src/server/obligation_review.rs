//! Optional exact preview barrier. The preview is a concurrency pin, never proof authority.
use super::{
    hash, sequence_proof, z3_solver::Outcome, Program, Result, RevisionInput, Server, ServerError,
};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub(super) fn profile(value: &Value) -> Result<&str> {
    match value.as_str() {
        Some(name @ ("remaining" | "double_remaining" | "guarded_remaining" | "state")) => Ok(name),
        _ => Err(mismatch()),
    }
}

fn mismatch() -> ServerError {
    ServerError::new(
        "ObligationReviewFailed",
        "require an intact matching preview and a complete verified obligation roster",
    )
}

fn pin(
    args: &RevisionInput,
    program: &Program,
    verification: &Value,
    review: &Value,
) -> Result<Value> {
    let subject = hash(&(
        "llmlang-obligation-preview/v1",
        &args.workspace_id,
        args.expected_revision,
        args.run_process_cases,
        program,
        &verification["run_ids"],
        &verification["report"],
        review,
    ))?;
    Ok(json!({"subject":subject,"ids":review["ids"],"profile":review["profile"]}))
}

pub(super) fn check_preview(
    args: &RevisionInput,
    program: &Program,
    verification: &Value,
    required: &Value,
) -> Result<()> {
    let review = &verification["obligation_review"];
    if review["verified"] != true
        || pin(args, program, verification, review)? != *required
        || verification["required_obligations"] != *required
    {
        return Err(mismatch());
    }
    Ok(())
}

impl Server {
    pub(super) fn review_obligations(
        &self,
        args: &RevisionInput,
        program: &Program,
        verification: &mut Value,
        profile: &str,
        required: Option<&Value>,
    ) -> Result<()> {
        let report = &verification["report"]["report"];
        let mut ids = Vec::new();
        let mut valid = verification["report"]["ok"] == true && report["status"] == "VERIFIED";
        for run in verification["run_ids"].as_array().ok_or_else(mismatch)? {
            let run_id = run.as_str().ok_or_else(mismatch)?;
            let row = program.tables["verification_runs"]
                .get(run_id)
                .ok_or_else(mismatch)?;
            let id = row["obligation_hash"].as_str().ok_or_else(mismatch)?;
            let mut record = program.tables["verification_obligations"]
                .get(id)
                .ok_or_else(mismatch)?
                .clone();
            if record
                .as_object_mut()
                .ok_or_else(mismatch)?
                .remove("obligation_hash")
                .as_ref()
                != Some(&row["obligation_hash"])
                || hash(&("llmlang-verification-obligation/v1", &record))? != id
                || row["run_id"] != *run
                || hash(&(
                    "llmlang-verification-run/v2",
                    id,
                    &row["status"],
                    &row["toolchain_digest"],
                    &row["checked_at"],
                ))? != run_id
            {
                return Err(mismatch());
            }
            valid &= row["status"] == "VERIFIED";
            ids.push(hash(&(
                "llmlang-reviewed-run/v1",
                id,
                &row["toolchain_digest"],
                &row["status"],
            ))?);
        }
        ids.sort();
        if ids.is_empty() || ids.windows(2).any(|p| p[0] == p[1]) {
            valid = false;
        }
        let mut goals = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        for check in report["sequence_checks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["kind"] == "body_conformance")
        {
            let implementation = check["implementation_hash"].as_str().ok_or_else(mismatch)?;
            let source = program.tables["functions"]
                .get(implementation)
                .and_then(|f| f["canonical_body"].as_str())
                .ok_or_else(mismatch)?;
            let (combined, parts) = sequence_proof::byte_partition(
                source,
                check["predicate"].as_str().ok_or_else(mismatch)?,
                match profile {
                    "remaining" => sequence_proof::SliceRank::Remaining,
                    "double_remaining" => sequence_proof::SliceRank::DoubleRemaining,
                    "guarded_remaining" => sequence_proof::SliceRank::GuardedRemaining,
                    _ => return Err(mismatch()),
                },
            )?;
            let key = super::boolean_certificates::key(
                &serde_json::to_value(&program.manifest)?,
                &combined,
            )
            .ok_or_else(mismatch)?;
            let roles: Vec<_> = parts.iter().map(|(role, _)| *role).collect();
            let prefix: &[&str] = if profile == "guarded_remaining" {
                &["initiation", "rank_entry", "rank_exhaustion", "body"]
            } else {
                &["initiation", "body"]
            };
            if check["history_query_digest"] != key
                || goals.len() + parts.len() > 64
                || roles.len() < prefix.len() + 5
                || !roles.starts_with(prefix)
                || roles.last() != Some(&"exit")
                || roles[prefix.len()..roles.len() - 1].chunks(4).any(|group| {
                    group != ["preservation", "progress", "rank_domain", "rank_decrease"]
                })
            {
                return Err(mismatch());
            }
            self.with_z3_solver(|solver| {
                for (index, (role, wire)) in parts.into_iter().enumerate() {
                    let id = hash(&(
                        "llmlang-byte-vc/v1",
                        implementation,
                        &check["rule_hash"],
                        &key,
                        index,
                        role,
                        &wire,
                    ))?;
                    let status = match solver.check(&wire, &[], false, deadline)? {
                        Outcome::Unsat(_) => "UNSAT",
                        Outcome::Sat(_) => "SAT",
                        Outcome::Unknown(_) => "UNKNOWN",
                    };
                    valid &= status == "UNSAT";
                    goals.push(json!({
                        "id":id, "implementation":implementation, "rule":check["rule_hash"],
                        "combined":key, "index":index, "role":role, "wire":wire, "status":status,
                    }));
                    ids.push(id);
                }
                Ok(())
            })?;
        }
        if goals.is_empty() != (profile == "state")
            || goals.is_empty()
                && !report["state_mutation_checks"]
                    .as_array()
                    .is_some_and(|r| !r.is_empty())
        {
            return Err(mismatch());
        }
        let review = json!({"profile":profile,"ids":ids,"goals":goals,"verified":valid});
        if required.is_some_and(|r| !valid || r["ids"] != review["ids"]) {
            return Err(mismatch());
        }
        verification["required_obligations"] = pin(args, program, verification, &review)?;
        verification["obligation_review"] = review;
        Ok(())
    }
}
