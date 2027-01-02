//! Optional complete-package gate for the first iterator event fragment.
//! Rebuild the obligations from source even on commit after a warm preview.

use super::{boolean_certificates, invalid, proof_receipts::digest, Package, Program,
            Result, RevisionInput, Server, ServerError};
use regex::Regex;
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const PROFILE: &str = "first-event-inventory/v2";

pub(super) fn requested<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<String>, D::Error> {
    let value = String::deserialize(d)?;
    if value == "inspect" || (value.len() == 64
        && value.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')))
    {
        Ok(Some(value))
    } else {
        Err(serde::de::Error::custom("invalid event inventory request"))
    }
}

fn unsupported() -> ServerError {
    ServerError::new("UnsupportedProfile", "complete first-event inventory unavailable")
}

pub(super) struct Inventory {
    receipt: Value,
    counterexample: bool,
}

impl Inventory {
    pub(super) fn enforce(self, response: &mut Value) -> Result<()> {
        let report = &response["report"];
        let expected = self.receipt["items"].as_array().ok_or_else(unsupported)?;
        let observed = report["report"]["sequence_checks"].as_array().ok_or_else(unsupported)?;
        if expected.len() != observed.len() {
            return Err(unsupported());
        }
        for (item, row) in expected.iter().zip(observed) {
            for key in ["kind", "implementation_hash", "interface_hash", "rule_hash", "contract_hash"] {
                if item[key] != row[key] {
                    return Err(unsupported());
                }
            }
            if item["kind"] == "body_conformance" && row["history_query_digest"] != item["query_digest"] {
                return Err(unsupported());
            }
            if item["evidence"].get("false_indices").is_some() && row["status"] != "VERIFIED" {
                return Err(unsupported());
            }
        }
        let accepted = report["ok"] == true && report["report"]["status"] == "VERIFIED"
            && response["failures"].as_array().is_some_and(Vec::is_empty);
        response["event_inventory"] = self.receipt;
        if self.counterexample {
            return Err(ServerError::new("EventCounterexample", "checked first-event counterexample")
                .with_verification(response.take()));
        }
        if !accepted {
            return Err(unsupported());
        }
        Ok(())
    }
}

impl Server {
    pub(super) fn event_inventory(
        &self, program: &Program, package: &Package, args: &RevisionInput,
    ) -> Result<Inventory> {
        let tables = &package.tables;
        let functions = &tables["functions"];
        let bindings = &tables["bindings"];
        if functions.is_empty() || functions.len() > 64 || bindings.is_empty()
            || bindings.len() > 64 || program.selection.entry_point.is_some()
            || !package.manifest.dependencies.is_empty()
            || tables["verification_obligations"].values().any(|r| r["kind"] == "call_compatibility")
        {
            return Err(unsupported());
        }
        let plan = self.prepare_backend("verify", program, package, None)?;
        if !plan.no_solver_jobs || !plan.unsupported.is_empty()
            || !plan.no_behavioral_obligations.is_empty() || !plan.platform_premises.is_empty()
            || !plan.pointer_origin_checks.is_empty() || !plan.primitive_boundaries.is_empty()
            || !plan.syscall_checks.is_empty() || !plan.syscall_boundaries.is_empty()
            || plan.sequence_checks.len() != functions.len()+bindings.len()
        {
            return Err(unsupported());
        }
        // Derive the required roster from the package, not the solver's output.
        let mut pending = BTreeSet::new();
        for id in functions.keys() {
            pending.insert((id.as_str(), None));
        }
        for binding in bindings.values() {
            let id = binding["impl_hash"].as_str().ok_or_else(unsupported)?;
            let public = binding["interface_hash"].as_str().ok_or_else(unsupported)?;
            let interface = tables["interfaces"].get(public).ok_or_else(unsupported)?;
            let function = functions.get(id).ok_or_else(unsupported)?;
            if interface["public_contract_hash"] != function["provided_contract_hash"]
                || !pending.insert((id, Some(public)))
            {
                return Err(unsupported());
            }
        }
        // Deliberately smaller than the ordinary syn parser. Match only a
        // single pull, direct return/continue and a None exit on exhaustion.
        let source = Regex::new(concat!(
            r"\A\s*\{\s*for\s+([a-zA-Z_][a-zA-Z0-9_]*)\s+in\s+([a-zA-Z_][a-zA-Z0-9_]*)\s*\{\s*",
            r"(?:return\s+Some\s*\(\s*([a-zA-Z_][a-zA-Z0-9_]*)\s*\)|return\s+None|continue)",
            r"\s*;\s*\}\s*None\s*\}\s*\z"
        )).map_err(|_| unsupported())?;
        let mut items = Vec::new();
        let mut counterexample = false;
        for job in &plan.sequence_checks {
            let id = job["implementation_hash"].as_str().ok_or_else(unsupported)?;
            let public = match job["kind"].as_str() {
                Some("body_conformance") if job["interface_hash"].is_null() => None,
                Some("public_refinement") => Some(job["interface_hash"].as_str().ok_or_else(unsupported)?),
                _ => return Err(unsupported()),
            };
            if !pending.remove(&(id, public)) {
                return Err(unsupported());
            }
            let row = functions.get(id).ok_or_else(unsupported)?;
            let mut rules = tables["contract_rules"].values()
                .filter(|r| r["contract_hash"] == job["contract_hash"]);
            let rule = rules.next().ok_or_else(unsupported)?;
            if rules.next().is_some() || row["provided_contract_hash"] != job["contract_hash"]
                || rule["rule_hash"] != job["rule_hash"] || rule["kind"] != "ensures"
                || rule["predicate"] != job["predicate"]
            {
                return Err(unsupported());
            }
            let body = row["canonical_body"].as_str().ok_or_else(unsupported)?;
            let captures = source.captures(body).ok_or_else(unsupported)?;
            // Independently bind the source, declaration and postcondition.
            let signature = package.function_signature(row).map_err(|_| unsupported())?.typed;
            let [element] = signature["type_parameters"].as_array().ok_or_else(unsupported)?.as_slice()
                else { return Err(unsupported()) };
            let element = element.as_str().ok_or_else(unsupported)?;
            let [input] = signature["parameters"].as_array().ok_or_else(unsupported)?.as_slice()
                else { return Err(unsupported()) };
            let receiver = input["name"].as_str().ok_or_else(unsupported)?;
            if input["type"] != format!("MutIterator<{element}>")
                || signature["result"] != format!("Option<{element}>")
                || llmlang_spg::canonical_ast::binding_ident(receiver).is_none()
                || llmlang_spg::canonical_ast::binding_ident(&captures[1]).is_none()
                || &captures[2] != receiver
                || job["predicate"] != format!("first_iterator_event({receiver})")
                || !rule["check_boundary"].is_null()
            {
                return Err(unsupported());
            }
            let violates = match captures.get(3) {
                None => true,
                Some(item) if item.as_str() == &captures[1] => false,
                _ => return Err(unsupported()),
            };
            let wire = job["conditions"].as_str().ok_or_else(unsupported)?;
            let key = boolean_certificates::key(&plan.request["package"]["manifest"], wire)
                .ok_or_else(unsupported)?;
            let evidence = boolean_certificates::event_evidence(wire, &key, violates)
                .ok_or_else(unsupported)?;
            counterexample |= violates;
            items.push(json!({
                "kind":job["kind"], "implementation_hash":id, "interface_hash":public,
                "contract_hash":job["contract_hash"], "rule_hash":job["rule_hash"],
                "predicate":job["predicate"], "body_digest":digest(json!(body)).ok_or_else(unsupported)?,
                "wire":wire, "query_digest":key, "polarity":"counterexample",
                "assumptions":[], "evidence":evidence,
            }));
        }
        if !pending.is_empty() {
            return Err(unsupported());
        }
        let source_id = self.generator_inputs(PROFILE, program, None, None)?;
        let mut receipt = json!({"profile":PROFILE, "workspace_id":args.workspace_id,
            "revision":args.expected_revision, "source":source_id, "manifest":package.manifest,
            "items":items});
        let key = digest(receipt.clone()).ok_or_else(unsupported)?;
        let requested = args.event_inventory.as_deref().ok_or_else(|| invalid("inventory not requested"))?;
        if requested != "inspect" && requested != key {
            return Err(ServerError::new("StaleEvidence", "event inventory does not match this revision"));
        }
        receipt["digest"] = json!(key);
        Ok(Inventory { receipt, counterexample })
    }
}
