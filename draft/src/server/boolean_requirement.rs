//! Require a named rechecked history entry on a workspace preview.
//! This filter cannot grant verification or change the ordinary solver path.
use super::{boolean_certificates::FORMAT, invalid, Result, ServerError};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Requirement {
    format: String,
    implementation_hash: String,
    obligation_hash: String,
    run_id: String,
    query_digest: String,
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
