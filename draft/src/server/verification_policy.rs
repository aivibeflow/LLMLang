//! Consumer settings live on the workspace or server, never in a published package.
use super::{invalid, safe_name, Program, Result, Server};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Policy {
    Trust,
    CertificateTrust,
    Verify,
    Paranoid,
}

#[derive(Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verification_policy: Option<Policy>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    import_verification_policies: BTreeMap<String, Policy>,
}

impl Settings {
    // Resolve only on a request-local copy. Restored workspaces with no
    // explicit selection follow the current daemon's policy after restart.
    pub fn with_default(mut self, policy: Option<Policy>) -> Self {
        self.verification_policy = self.verification_policy.or(policy);
        self
    }

    pub fn take(args: &mut Value, workspace: bool) -> Result<Self> {
        let Some(fields) = args.as_object_mut() else {
            return Ok(Self::default());
        };
        let verification_policy = fields
            .remove("verification_policy")
            .map(serde_json::from_value)
            .transpose()?;
        let mut settings = Self {
            verification_policy,
            ..Self::default()
        };
        if workspace {
            if let Some(overrides) = fields.remove("import_verification_policies") {
                settings.import_verification_policies = serde_json::from_value(overrides)?;
                for name in settings.import_verification_policies.keys() {
                    safe_name(name)?;
                }
            }
        }
        Ok(settings)
    }

    pub fn is_empty(&self) -> bool {
        self.verification_policy.is_none() && self.import_verification_policies.is_empty()
    }

    pub fn selected(&self, program: &Program) -> Option<Policy> {
        self.import_verification_policies
            .get(&program.name)
            .copied()
            .or(self.verification_policy)
    }

    // A new workspace may declare overrides before adding the dependency.
    // Check the actual graph again at preview and publication.
    pub fn validate(&self, server: &Server, program: &Program) -> Result<()> {
        if !self.import_verification_policies.is_empty() {
            let dependencies = server.dependency_packages(program)?;
            for name in self.import_verification_policies.keys() {
                if name == &program.name || !dependencies.values().any(|p| &p.name == name) {
                    return Err(invalid(format!(
                        "verification policy for unselected import {name}"
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn describe(&self, result: &mut Value) {
        if !self.is_empty() {
            result
                .as_object_mut()
                .unwrap()
                .extend(json!(self).as_object().unwrap().clone());
        }
    }
}

#[cfg(all(test, any()))]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the pinned Boogie and Z3 toolchain"]
    fn missing_and_damaged_case_traces_require_search_even_with_verified_runs() -> Result<()> {
        let dir = crate::tests::private_state_directory();
        let mut server = Server::open(dir.path())?;
        let ws = server.call(
            "create_package",
            json!({
                "name":"flags", "unified":true, "language_version":"2.5.8.1.1",
                "verification_policy":"certificate_trust",
            }),
        )?;
        let id = ws["workspace_id"].as_str().unwrap();
        server.call("apply_change_set", json!({
            "workspace_id":id, "expected_revision":0, "idempotency_key":"case",
            "operations":[
                {"op":"put_contract","id":"c","rules":[
                    {"kind":"function_case","predicate":{"args":[false],"expect":{"ok":true}}}]},
                {"op":"put_function","id":"f","signature":"(value: Bool) -> Bool",
                    "canonical_body":"{ if value { return false; } return true; }","provided_contract":{"local":"c"}},
                {"op":"put_interface","id":"api","name":"flags.flip","signature":"(value: Bool) -> Bool",
                    "public_contract":{"local":"c"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"f"},
                    "expected_implementation":null}
            ]
        }))?;
        let request = json!({"workspace_id":id, "expected_revision":1});
        let initial = server.call("verify_workspace", request.clone())?;
        assert_eq!(initial["report"]["ok"], true, "{initial}");
        for damaged in [false, true] {
            let workspace = server.state.workspaces.get_mut(id).unwrap();
            let runs = workspace.program.tables.get_mut("verification_runs").unwrap();
            let mut changed = 0;
            for row in runs.values_mut().filter(|r| r.get("certificate").is_some()) {
                changed += 1;
                if damaged {
                    let payload = row["certificate"]["payload"].as_str().unwrap();
                    // Preserve the query header, format and payload length.
                    let mut bytes = payload.as_bytes().to_vec();
                    bytes[90] = if bytes[90] == b'A' { b'B' } else { b'A' };
                    row["certificate"]["payload"] = json!(String::from_utf8(bytes).unwrap());
                } else {
                    let fields = row.as_object_mut().unwrap();
                    fields.remove("certificate");
                    fields.remove("certificate_size_bytes");
                    fields.remove("certificate_cpu_ns");
                }
            }
            assert!(changed > 0);
            let verified = server.call("verify_workspace", request.clone())?;
            assert_eq!(verified["report"]["ok"], true);
            assert_eq!(verified["cache_stats"]["direct_z3_checks_started"], 2);
            assert_eq!(verified["cache_stats"]["boogie_batches_started"], 0);
            for case in verified["report"]["report"]["function_cases"].as_array().unwrap() {
                assert_eq!(case["certificate_replayed"], false);
                assert!(case.get("verification_run_reuse").is_none());
            }
        }
        Ok(())
    }
}
