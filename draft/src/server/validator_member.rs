//! Source-only ordinary frame validator proof jobs. The typed source
//! checker and the integer transfer query both depend on live leaf proofs.
use super::{
    changes, frame_helpers, frame_layout, hash, obligations::ResolvedCall, unified_source,
    validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{frame_validator::SIGNATURE, empty_length_contract as EMPTY},
    named_function_text::{validator_member as member, NamedFunctionText},
    semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};

const KIND: &str = "checked_ordinary_validator_source";
const CHECKER: &str = "llmlang-ordinary-member-transfer/v1";

fn binding<'a>(package: &'a Package, pin: &str, os: &str) -> Result<&'a Value> {
    let mut rows = package.tables["bindings"].values().filter(|row| {
        row["impl_hash"] == pin
            && llmlang_spg::target_scope(row).is_ok_and(|scope| scope == ("", os))
    });
    let binding = rows
        .next()
        .ok_or_else(|| validation("missing validator provider binding"))?;
    let interface = binding["interface_hash"]
        .as_str()
        .and_then(|id| package.tables["interfaces"].get(id))
        .ok_or_else(|| validation("missing validator provider interface"))?;
    let row = package.tables["functions"]
        .get(pin)
        .ok_or_else(|| validation("missing validator provider"))?;
    if rows.next().is_some()
        || interface["function_signature_hash"] != row["function_signature_hash"]
        || interface["public_contract_hash"] != EMPTY()
        || row["provided_contract_hash"] != EMPTY()
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", os)
    {
        return Err(validation("wrong validator source binding"));
    }
    Ok(binding)
}

pub(super) fn calls(package: &Package, row: &Value) -> Result<Option<Vec<ResolvedCall>>> {
    let os = row["os"].as_str().unwrap_or_default();
    if row["arch"] != "" || !llmlang_spg::source_member("", os) || row["named_text"].is_null() {
        return Ok(None);
    }
    let text: NamedFunctionText =
        serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    if text.scalar_signature.as_deref() != Some(SIGNATURE) {
        return Ok(None);
    }
    let function = SemanticFunction::from_row(row["impl_hash"].as_str().unwrap_or_default(), row)
        .map_err(validation)?;
    changes::check_exact_function_contract(package, EMPTY())?;
    let pins = member::pins(os).map_err(validation)?;
    let mut edges = Vec::new();
    for id in pins {
        binding(package, id, os)?;
        edges.push(ResolvedCall {
            callee_impl_hash: id.into(),
            required_contract_hash: EMPTY().into(),
            binding: None,
        });
    }
    if function.provided_contract_hash != EMPTY()
        || !frame_layout::checked_row(package, &package.tables["functions"][pins[2]])?
            .is_some_and(|nested| nested[..] == edges[3..])
    {
        return Err(validation("validator layout must use the same two leaves"));
    }
    Ok(Some(edges))
}

// Check coverage and disjointness of the abstract interpreter's proposed
// extent partition. Independently translate each ordered capacity call and
// verify its assignment and first failing branch over the full loan domain.
fn conditions(facts: &Value) -> Result<String> {
    let bad = || validation("malformed guarded extent proof");
    let capacity = &facts["capacity"];
    let extent = &capacity["extent"];
    let num = |v: &Value| v.as_u64().ok_or_else(bad);
    let maximum = |v: &Value| -> Result<u128> {
        let bits = num(v)?;
        if !(1..=64).contains(&bits) {
            return Err(bad());
        }
        Ok((1_u128 << bits) - 1)
    };
    let domain = maximum(&extent["slice_index_bits"])?;
    let signed = maximum(&extent["signed_result_bits"])? >> 1;
    let guard = num(&extent["reject_above"])?;
    let mut goals = vec![format!("(=> fits (<= n {signed}))")];
    let mut terms = Vec::new();
    let mut success: Vec<String> = Vec::new();
    let mut exits = Vec::new();
    for call in capacity["calls"].as_array().ok_or_else(bad)? {
        let arg = |v: &Value| match v["kind"].as_str() {
            Some("literal_i32") => Ok(num(&v["value"])?.to_string()),
            Some("narrowed_length_i32")
                if num(&v["binding"])? == num(&extent["narrowed_binding"])? =>
            {
                Ok("n".into())
            }
            _ => Err(bad()),
        };
        let [left, right] = call["arguments"].as_array().ok_or_else(bad)?.as_slice() else {
            return Err(bad());
        };
        let reject = &call["rejection"];
        if num(&reject["result_binding"])? != num(&call["result_binding"])?
            || reject["returns"] != false
        {
            return Err(bad());
        }
        let term = format!("(cap {} {})", arg(left)?, arg(right)?);
        let pass = format!("(= {term} {})", num(&reject["reject_if_not_equal"])?);
        exits.push((
            format!(
                "/body/statements/{}/then_branch/0",
                num(&reject["statement"])?
            ),
            format!("(and fits {} (not {pass}))", success.join(" ")),
        ));
        success.push(pass);
        terms.push(term);
    }
    if terms.is_empty() {
        return Err(bad());
    }
    let proceeds = format!("(and fits {})", success.join(" "));
    let mut regions = Vec::new();
    for part in facts["source"]["entry_partitions"]
        .as_array()
        .ok_or_else(bad)?
    {
        let [lo, hi] = part["length"].as_array().ok_or_else(bad)?.as_slice() else {
            return Err(bad());
        };
        let region = format!("(<= {} n {})", num(lo)?, num(hi)?);
        let continues = part["continues"].as_bool().ok_or_else(bad)?;
        let mut expected = vec![format!("(= {proceeds} {continues})")];
        let results = &part["ordered_capacity_results"];
        if results.is_null() {
            expected.push("(not fits)".into());
        } else {
            let values = results.as_array().ok_or_else(bad)?;
            if values.len() != terms.len() {
                return Err(bad());
            }
            expected.push("fits".into());
            for (term, value) in terms.iter().zip(values) {
                expected.push(format!("(= {term} {})", num(value)?));
            }
            if !continues {
                let path = part["returned"]["source"].as_str().ok_or_else(bad)?;
                expected.push(
                    exits
                        .iter()
                        .find(|(p, _)| p == path)
                        .ok_or_else(bad)?
                        .1
                        .clone(),
                );
            }
        }
        if (continues && !part["returned"].is_null())
            || (!continues && part["returned"]["value"] != false)
        {
            return Err(bad());
        }
        goals.push(format!("(=> {region} (and {}))", expected.join(" ")));
        regions.push(format!("(ite {region} 1 0)"));
    }
    if regions.is_empty() {
        return Err(bad());
    }
    goals.push(format!("(= 1 (+ {}))", regions.join(" ")));
    Ok(format!(
        r#"
(declare-const n Int)
(define-fun cap ((a Int) (b Int)) Int (ite (< b a) 0 1))
(define-fun fits () Bool (<= n {guard}))
(assert (<= 0 n {domain}))
(assert (not (and {})))
"#,
        goals.join("\n")
    ))
}

pub(super) fn job(package: &Package, row: &Value) -> Result<Option<Value>> {
    let Some(edges) = calls(package, row)? else {
        return Ok(None);
    };
    let root = SemanticFunction::from_row(row["impl_hash"].as_str().unwrap_or_default(), row)
        .map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let mut required = Vec::new();
    let mut bodies = Vec::new();
    for i in [0, 2, 3, 4] {
        let pin = &edges[i].callee_impl_hash;
        let provider = &package.tables["functions"][pin];
        let job = if i == 2 {
            frame_layout::proof_job(package, provider)?
        } else {
            frame_helpers::proof_job(package, pin, provider)?
        }
        .ok_or_else(|| validation("missing validator provider proof obligation"))?;
        required.push(json!({"binding":binding(package,pin,&root.os)?,"kind":job["kind"],"implementation_hash":pin,
            "function_signature_hash":job["function_signature_hash"],"contract_hash":job["contract_hash"],"body_hash":job["body_hash"],"query_digest":job["query_digest"]}));
        bodies.push(unified_source::decode_row(package, provider)?.body);
    }
    let [capacity, layout, stride, reader] = bodies.as_slice() else {
        return Err(validation("incomplete validator dependencies"));
    };
    let facts = member::deductions(&root, &signature, [capacity, layout, stride, reader])
        .map_err(validation)?;
    // Distinguish selected proof subjects when the solver groups identical wires.
    let wire = format!(
        "; {CHECKER} {} {}\n{}",
        root.os,
        root.impl_hash,
        conditions(&facts)?
    );
    let mut job = json!({"kind":KIND,"checker":CHECKER,"implementation_hash":root.impl_hash,
        "body_hash":root.body_hash,"contract_hash":root.provided_contract_hash,
        "function_signature_hash":root.function_signature_hash,"source_member":root.os,
        "providers":edges,"required_proofs":required,"source_facts":facts,"conditions":wire});
    let query = hash(&(
        CHECKER,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &job,
    ))?;
    job["query_digest"] = json!(query);
    Ok(Some(job))
}

pub(super) fn reconcile(checks: &mut [Value]) {
    for index in 0..checks.len() {
        let job = &checks[index];
        if job["kind"] != KIND || job["status"] != "VERIFIED" {
            continue;
        }
        let ready = job["required_proofs"].as_array().is_some_and(|required| {
            required.len() == 4
                && required.iter().all(|expected| {
                    checks.iter().any(|provider| {
                        provider["source_member"] == job["source_member"]
                            && provider["status"] == "VERIFIED"
                            && [
                                "kind",
                                "implementation_hash",
                                "function_signature_hash",
                                "contract_hash",
                                "body_hash",
                                "query_digest",
                            ]
                            .iter()
                            .all(|key| {
                                !expected[*key].is_null() && expected[*key] == provider[*key]
                            })
                    })
                })
        });
        if !ready {
            checks[index]["status"] = json!("UNKNOWN");
            checks[index]["reason"] =
                json!("validator lacks complete live source provider evidence");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::z3_solver::{Outcome, Solver};
    use llmlang_spg::canonical_ast::{frame_validator::vir_prefix::header, AstEnvelope};
    use std::time::{Duration, Instant};

    #[test]
    #[ignore = "requires Z3"]
    fn guarded_partition_mutations() {
        let package = llmlang_spg::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../packages/bootstrap_rust_compiller"),
            crate::VERSIONS,
            Default::default(),
        )
        .unwrap();
        let row = package.tables["functions"]
            .values()
            .find(|row| crate::frame_validator::ordinary_covers(row))
            .unwrap();
        let ast: AstEnvelope = serde_json::from_value(row["canonical_body"].clone()).unwrap();
        let header = header::project_header(&ast.body).unwrap();
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |facts: &Value| {
            solver
                .check(
                    &conditions(facts).unwrap(),
                    &[],
                    false,
                    Instant::now() + Duration::from_secs(5),
                )
                .unwrap()
        };
        // Check the independent transfer reader against the actual entry
        // and changed bounds. Altered partitions must be refuted.
        for (lo, hi) in [(9, 1284), (7, 900)] {
            let mut facts = json!({"capacity":header.capacity,"source":{"entry_partitions":[
                {"length":[0,lo-1],"continues":false,"ordered_capacity_results":[0,1],"returned":{"source":"/body/statements/5/then_branch/0","value":false}},
                {"length":[lo,hi],"continues":true,"ordered_capacity_results":[1,1],"returned":null},
                {"length":[hi+1,i32::MAX],"continues":false,"ordered_capacity_results":[1,0],"returned":{"source":"/body/statements/6/then_branch/0","value":false}},
                {"length":[2147483648_u64,u64::MAX],"continues":false,"ordered_capacity_results":null,"returned":{"source":"/body/statements/1/then_branch/0","value":false}}
            ]}});
            facts["capacity"]["calls"][0]["arguments"][0]["value"] = json!(lo);
            facts["capacity"]["calls"][1]["arguments"][1]["value"] = json!(hi);
            assert!(matches!(solve(&facts), Outcome::Unsat(_)));
            for (path, value) in [
                ("/capacity/extent/reject_above", json!(2147483648_u64)),
                ("/source/entry_partitions/0/length/1", json!(lo)),
                ("/source/entry_partitions/1/length/0", json!(lo + 1)),
                (
                    "/source/entry_partitions/2/ordered_capacity_results/1",
                    json!(1),
                ),
                (
                    "/source/entry_partitions/2/returned/source",
                    json!("/body/statements/5/then_branch/0"),
                ),
            ] {
                let mut changed = facts.clone();
                *changed.pointer_mut(path).unwrap() = value;
                assert!(matches!(solve(&changed), Outcome::Sat(_)), "{path}");
            }
        }
    }
}
