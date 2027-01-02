//! Resolve plain verdicts only after deriving the same row and context used
//! for publication. Proof replay is independent of this index.
use super::{
    obligation, report_hit, run_identity, sequence_context, sequence_row, state_context, state_row, History,
};
use crate::{verification_policy::Policy, Program};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

struct Latest<'a> {
    time: u128,
    verified: Option<&'a Value>,
    has_certificate: bool,
}

#[derive(Default)]
pub(super) struct Verdicts<'a>(BTreeMap<&'a str, Latest<'a>>);

impl<'a> Verdicts<'a> {
    pub(super) fn new(program: &'a Program, policy: Option<Policy>) -> Self {
        let mut index = Self::default();
        if !matches!(policy, Some(Policy::Trust | Policy::CertificateTrust)) {
            return index;
        }
        for (id, run) in &program.tables["verification_runs"] {
            let Some(key) = run["obligation_hash"].as_str() else {
                continue;
            };
            let timestamp = run["checked_at"].as_str().and_then(|s| s.parse::<u128>().ok());
            let verified = timestamp.is_some()
                && run["status"] == "VERIFIED"
                && run["run_id"] == *id
                && run_identity(
                    key,
                    "VERIFIED",
                    run["toolchain_digest"].as_str().unwrap_or_default(),
                    run["checked_at"].as_str().unwrap_or_default(),
                )
                .ok()
                .as_ref()
                    == Some(id);
            // Unorderable timestamps and ties with a non-positive status
            // cannot supply a latest, unambiguous positive verdict.
            let time = timestamp.unwrap_or(u128::MAX);
            let entry = index.0.entry(key).or_insert(Latest {
                time,
                verified: verified.then_some(run),
                has_certificate: false,
            });
            if time > entry.time {
                entry.time = time;
                entry.verified = verified.then_some(run);
            } else if time == entry.time && !verified {
                entry.verified = None;
            }
            entry.has_certificate |=
                run.get("certificate").is_some() || run.get("certificate_size_bytes").is_some();
        }
        index
    }
}

impl<'a> History<'a> {
    fn trusted(&self, mut row: Value, context: Value, premise: &str, issues: bool) -> Option<&'a Value> {
        if self.verdicts.0.is_empty() {
            return None;
        }
        let key = obligation(&mut row, &context, premise).ok()?;
        let latest = self.verdicts.0.get(key.as_str())?;
        if self.policy == Some(Policy::CertificateTrust) && (issues || latest.has_certificate) {
            return None;
        }
        (self.program.tables["verification_obligations"].get(&key) == Some(&row))
            .then_some(latest.verified)
            .flatten()
    }

    fn body(&self, implementation: &str, premise: &str, evidence: &Value) -> Option<&'a Value> {
        let function = self.program.tables["functions"].get(implementation)?;
        let mut context = json!({"contract_hash":function["provided_contract_hash"]});
        super::evidence_context(self.program, evidence, &mut context);
        self.trusted(
            json!({"kind":"body_conformance","caller_impl_hash":implementation}),
            context,
            premise,
            false,
        )
    }

    fn refinement(
        &self,
        binding: &Value,
        contract: &str,
        premise: &str,
        evidence: &Value,
    ) -> Option<&'a Value> {
        let mut context = json!({"binding":binding});
        super::evidence_context(self.program, evidence, &mut context);
        self.trusted(
            json!({"kind":"public_refinement","caller_impl_hash":binding["impl_hash"],
            "public_contract_hash":contract}),
            context,
            premise,
            false,
        )
    }

    // A Boogie check combines two procedures and their domain probes.
    // A required call contract without its own refinement row still needs
    // search. Never infer it from an unrelated public binding.
    pub fn scalar(
        &self,
        check: &Value,
        identities: &Map<String, Value>,
        body_queries: &BTreeMap<&str, &str>,
    ) -> Option<Vec<&'a Value>> {
        let identity = identities.get(check["function"].as_str()?)?;
        let implementation = identity["implementation_hash"].as_str()?;
        let contract = identity["required_or_public_contract_hash"].as_str()?;
        let premise = check["modular_query_hash"]
            .as_str()
            .filter(|_| self.program.unified)
            .unwrap_or(&self.input);
        // The provided and public aliases can have different modular
        // queries. Projection records the body under the provided alias.
        let body = body_queries
            .get(implementation)
            .copied()
            .filter(|_| self.program.unified)
            .unwrap_or(&self.input);
        let mut runs = vec![self.body(implementation, body, check)?];
        for binding in self.program.tables["bindings"]
            .values()
            .filter(|b| b["impl_hash"] == implementation)
        {
            let interface = self.program.tables["interfaces"].get(binding["interface_hash"].as_str()?)?;
            if interface["public_contract_hash"] == contract {
                runs.push(self.refinement(binding, contract, premise, check)?);
            }
        }
        if runs.len() == 1 && identity["provided_contract_hash"] != contract {
            return None;
        }
        Some(runs)
    }

    pub fn portable(&self, caller: &str, input: &str, admission: &str) -> Option<Vec<&'a Value>> {
        super::portable_subjects(self.program, caller, admission)
            .into_iter()
            .map(|(row, context)| self.trusted(row, context, input, false))
            .collect()
    }

    pub fn ordinary(&self, check: &Value) -> Option<&'a Value> {
        let implementation = check["implementation_hash"].as_str()?;
        let contract = check["contract_hash"].as_str()?;
        match check["kind"].as_str()? {
            "body_conformance"
                if self.program.tables["functions"].get(implementation)?["provided_contract_hash"]
                    == contract =>
            {
                self.body(implementation, &self.input, check)
            }
            "public_refinement" => {
                let interface = check["interface_hash"].as_str()?;
                let mut bindings = self.program.tables["bindings"]
                    .values()
                    .filter(|b| b["impl_hash"] == implementation && b["interface_hash"] == interface);
                let binding = bindings.next()?;
                if bindings.next().is_some() {
                    return None;
                }
                self.refinement(binding, contract, &self.input, check)
            }
            _ => None,
        }
    }

    pub fn ordinary_record(&self, job: &Value) -> Option<Value> {
        let mut check = job.clone();
        check.as_object_mut()?.remove("record_result")?;
        let run = self.ordinary(&check)?;
        self.accept(&mut check, run);
        Some(check)
    }

    pub fn trusted_case(&self, case: &Value) -> Option<&'a Value> {
        let (row, context) = super::case_identity(case).ok()?;
        self.trusted(row, context, &self.input, true)
    }

    pub fn trusted_equation(&self, check: &Value) -> Option<&'a Value> {
        self.trusted(
            sequence_row(check),
            super::equation_context(check),
            &self.input,
            true,
        )
    }

    pub fn trusted_state(&self, check: &Value, issues: bool) -> Option<&'a Value> {
        self.trusted(state_row(check), state_context(check), &self.input, issues)
    }

    pub fn sequence_policy(&self, check: &Value) -> Option<Policy> {
        self.sequence_owner(check).unwrap_or(self).policy
    }

    pub fn trusted_sequence(&self, check: &Value, key: Option<&str>, issues: bool) -> Option<&'a Value> {
        let owner = self.sequence_owner(check).unwrap_or(self);
        if let Some(key) = key {
            owner.trusted(
                sequence_row(check),
                sequence_context(check, key),
                &owner.input,
                issues,
            )
        } else {
            owner.ordinary(check)
        }
    }

    pub fn accept(&self, result: &mut Value, run: &Value) {
        report_hit(result, run, "package", false);
        result["verification_run_reuse"]["trusted"] = json!(true);
        result["status"] = json!("VERIFIED");
        result["solver_check"] = json!(false);
        if let Some(owner) = self.sequence_owner(result) {
            result["verification_run_reuse"]["provider"] = json!(owner.program.name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verification_runs::{projection_input, run_row};
    use crate::{Result, Server};

    #[test]
    fn verdicts_require_current_query_scope_and_unambiguous_latest_status() -> Result<()> {
        let state = crate::tests::private_state_directory();
        let mut server = Server::open(state.path())?;
        let ws = server.call(
            "create_package",
            json!({
                "name":"scoped", "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                "verification_policy":"trust",
            }),
        )?;
        let workspace = server
            .state
            .workspaces
            .remove(ws["workspace_id"].as_str().unwrap())
            .unwrap();
        server.active_policies = workspace.policies;
        let mut program = workspace.program;
        let deps = BTreeMap::new();
        let input = projection_input(&program, &deps)?;
        let check = json!({"implementation_hash":"impl","contract_hash":"contract","rule_hash":"rule"});
        let mut row = sequence_row(&check);
        let key = obligation(&mut row, &sequence_context(&check, "query"), &input)?;
        program
            .tables
            .get_mut("verification_obligations")
            .unwrap()
            .insert(key.clone(), row);
        let mut latest = None;
        for (time, status, accepted) in [
            ("9", "VERIFIED", true),
            ("10", "REJECTED", false),
            ("10", "VERIFIED", false),
            ("11", "VERIFIED", true),
        ] {
            let (id, run) = run_row(&key, status, "tools", time, None)?;
            program
                .tables
                .get_mut("verification_runs")
                .unwrap()
                .insert(id.clone(), run);
            let h = History::selected(&server, &program, &deps)?;
            let hit = h.trusted_sequence(&check, Some("query"), true);
            assert_eq!(hit.is_some(), accepted);
            assert!(h.trusted_sequence(&check, Some("different"), true).is_none());
            if accepted {
                assert_eq!(hit.unwrap()["run_id"], id);
                latest = Some(id);
            }
        }
        server.active_policies = crate::verification_policy::Settings::take(
            &mut json!({"verification_policy":"certificate_trust"}),
            true,
        )?;
        let h = History::selected(&server, &program, &deps)?;
        assert!(h.trusted_sequence(&check, Some("query"), true).is_none());
        assert!(h.trusted_sequence(&check, Some("query"), false).is_some());
        // A retained size proves that missing bytes do not mean no issuer.
        program
            .tables
            .get_mut("verification_runs")
            .unwrap()
            .get_mut(&latest.unwrap())
            .unwrap()["certificate_size_bytes"] = json!("10000");
        let h = History::selected(&server, &program, &deps)?;
        assert!(h.trusted_sequence(&check, Some("query"), false).is_none());
        Ok(())
    }
}
