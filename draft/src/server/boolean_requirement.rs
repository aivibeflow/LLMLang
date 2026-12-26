//! Require a named rechecked history entry on a workspace preview.
//! This filter cannot grant verification or change the ordinary solver path.
use super::{boolean_certificates::FORMAT, invalid, Result, ServerError};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Requirement {
    format: String,
    implementation_hash: String,
    obligation_hash: String,
    run_id: String,
    query_digest: String,
    #[serde(default, deserialize_with = "explicit_query")]
    query: Option<ReplayQuery>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplayQuery {
    profile: String,
    wire: String,
    rows: usize,
    #[serde(default, deserialize_with = "explicit_limit")]
    history_rows: Option<u32>,
}

fn explicit_limit<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<u32>, D::Error> {
    u32::deserialize(d).map(Some)
}

// Like cache_stats, all sequence checking is synchronous on the request thread.
// Keep enforcement separate from diagnostics and restore the scope on every exit.
thread_local! {
    static REMAINING: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

struct Restore(Option<u32>);

impl Drop for Restore {
    fn drop(&mut self) {
        REMAINING.set(self.0);
    }
}

pub(super) fn verify(
    requirement: Option<&Requirement>,
    run: impl FnOnce() -> Result<super::RevisionVerification>,
) -> Result<super::RevisionVerification> {
    let limit = requirement.and_then(|pin| pin.query.as_ref()?.history_rows);
    let _restore = Restore(REMAINING.replace(limit));
    let mut verification = run()?;
    if let Some(limit) = limit {
        let used = limit - REMAINING.get().expect("active history budget");
        verification.response["cache_stats"]["boolean_history_rows"] = Value::from(used);
    }
    Ok(verification)
}

// Reserve a whole domain even when a candidate fails its first witness.
pub(super) fn reserve_history(wire: &str) -> Result<()> {
    if let Some(left) = REMAINING.get() {
        if let Some(rows) = super::boolean_certificates::replay_rows(wire) {
            let remaining = left.checked_sub(rows as u32).ok_or_else(|| {
                ServerError::new("BooleanHistoryLimit", "insufficient aggregate Boolean history rows")
            })?;
            REMAINING.set(Some(remaining));
        }
    }
    Ok(())
}

// An explicitly null query must never silently drop the caller's budget.
fn explicit_query<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<ReplayQuery>, D::Error> {
    ReplayQuery::deserialize(d).map(Some)
}

impl Requirement {
    pub(super) fn take(args: &mut Value) -> Result<Option<Self>> {
        let Some(value) = args.as_object_mut().and_then(|map| map.remove("required_boolean_replay"))
        else {
            return Ok(None);
        };
        // A present null or malformed requirement must not become an ordinary request.
        let pin: Self = serde_json::from_value(value)?;
        if pin.format != FORMAT {
            return Err(ServerError::new("UnsupportedProfile", "unsupported Boolean replay format"));
        }
        for field in [&pin.implementation_hash, &pin.obligation_hash, &pin.run_id, &pin.query_digest] {
            if field.len() != 64 || !field.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) {
                return Err(invalid("invalid Boolean replay digest"));
            }
        }
        Ok(Some(pin))
    }

    // Only the selected replay is bounded. Other obligations still use normal verification.
    pub(super) fn preflight(&self, manifest: &Value) -> Result<()> {
        use super::boolean_certificates::{key, replay_rows};
        let Some(query) = &self.query else { return Ok(()) };
        if query.profile != "sequence-bool/v1" {
            return Err(ServerError::new("UnsupportedProfile", "unsupported Boolean query profile"));
        }
        let rows = replay_rows(&query.wire)
            .ok_or_else(|| invalid("unsupported Boolean assertion stream"))?;
        if query.rows > 256 || rows > query.rows {
            return Err(ServerError::new("BooleanReplayLimit", "invalid or insufficient replay row budget"));
        }
        if key(manifest, &query.wire).as_deref() != Some(self.query_digest.as_str()) {
            return Err(ServerError::new("RequiredEvidenceMissing", "Boolean query digest mismatch"));
        }
        Ok(())
    }

    pub(super) fn check(&self, response: &Value) -> Result<()> {
        let rows = &response["report"]["report"]["sequence_checks"];
        let mut matches = rows.as_array().into_iter().flatten().filter(|row| {
            let reused = &row["verification_run_reuse"];
            let evidence = &row["certificate_evidence"];
            row["kind"] == "body_conformance"
                && row["status"] == "VERIFIED"
                && row["implementation_hash"] == self.implementation_hash
                && row["history_query_digest"] == self.query_digest
                && row["solver_check"] == false
                && reused["run_id"] == self.run_id
                && reused["obligation_hash"] == self.obligation_hash
                && reused["certificate_rechecked"] == true
                && reused["solver_check_avoided"] == true
                && evidence["query_digest"] == self.query_digest
                && evidence["source"] == "replayed"
                && evidence["tools"]["format"] == FORMAT
                && evidence["tools"]["checker"] == "native-complete-valuation/v1"
                && row["checked_certificate"]["format"] == FORMAT
        });
        if response["report"]["ok"] != true || matches.next().is_none() || matches.next().is_some() {
            return Err(ServerError::new(
                "RequiredEvidenceMissing",
                "verification requires one exact rechecked Boolean run",
            ));
        }
        Ok(())
    }
}
