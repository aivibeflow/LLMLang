//! Private, ephemeral projection for a freshly checked candidate. A proof
//! here discharges one formula. Nothing here signs an enclosing inference,
//! creates an attempt for an unpublished caller, or grants coverage.
use super::*;
use crate::{sequence_certificates as cert, Program};
use llmlang_spg::VerificationCertificate;
use serde::Serialize;

#[derive(Serialize)]
enum Rule {
    #[serde(rename = "source.sequence.dispatch/v1")]
    SequenceDispatch,
}

#[derive(Serialize)]
enum Group {
    Reserve,
    Premise,
    ReturnedSequence,
    Safety,
    MaximalExtent,
}

fn text(x: &Value) -> Result<&str> {
    x.as_str().ok_or_else(invalid)
}

pub(crate) fn preview(
    d: &SelectedDispatch,
    owner: &Program,
    vectors: &Program,
    p: &Value,
    premises: &[Value],
) -> Result<Batch> {
    let sel = d.selection();
    let f = d.function();
    let checker = verification_runs::server_digest()?;
    let root = owner.package();
    let manifest = &root.manifest;
    let imports = &owner.tables["imports"];
    let safety = &p["conditional_safety"];
    let plan = generate(d, p)?;
    require(
        owner.unified
            && manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            && f.arch.is_empty()
            && matches!(f.os.as_str(), "c-lang" | "rust-lang")
            && sel["member"] == json!(["", f.os])
            && sel["candidate"]["implementation"] == f.impl_hash
            && sel["selected"]["version"] == Server::unified_version_hash(owner)?
            && sel[VECTOR_PROVIDER_KEY]["version"] == Server::unified_version_hash(vectors)?
            && imports.len() == 1
            && imports
                .values()
                .all(|r| r["library"] == vectors.name && r["version"] == sel[VECTOR_PROVIDER_KEY]["version"])
            && safety["checker"] == checker
            && safety["queries"] == json!(plan.queries)
            && safety["normal_exits"] == json!(plan.exits)
            && p["root_proof"].is_null(),
    )?;
    let mut inputs = p.clone();
    let map = inputs.as_object_mut().ok_or_else(invalid)?;
    map.remove("digest");
    require(p["digest"] == requirements_digest(&inputs)?)?;
    inputs
        .as_object_mut()
        .ok_or_else(invalid)?
        .remove("conditional_safety");
    require(
        safety["context"]
            == hash(&(
                "scoped-dispatch-conditions/v1",
                &inputs,
                checker,
                EXTENT,
                &plan.queries,
                &plan.exits,
            ))?,
    )?;
    let base = verification_runs::projection_input(
        owner,
        &[(vectors.name.clone(), vectors)].into_iter().collect(),
    )?;
    let profile = json!({"language":manifest.language_version,
        "registry":manifest.language_component_registry_digest,"member":sel["member"],
        "semantics":"typed-source/conditional-return-v1"});
    let environment = json!({"base_version":sel["selected"]["version"],
        "candidate":sel["candidate"],"member":sel["member"],
        "stage":hash(&p["staged_membership"])?,"version":p["staged_membership"]["candidate_version"],
        "imports":imports,"providers":hash(&(sel,&p["provider_checks"],&p["provider_instances"],
            &p["provider_dependencies"],&p["provider_graph"]))?,
        "features":hash(&p["prospective_features"])?,"sites":hash(&p["staged_dependencies"])?,
        "requirements":p["digest"],"checker":checker,"extent":EXTENT,
        "generator":"private-dispatch-occurrences/v1"});
    let mut jobs = Vec::new();
    let mut proofs = Vec::new();
    let mut evidence = Vec::new();
    let mut ids = BTreeSet::new();
    let mut add = |group: Group,
                   ordinal: usize,
                   name: &str,
                   wire: &str,
                   key: String,
                   supplied: Option<&Value>|
     -> Result<()> {
        let mut issued = json!({});
        if supplied.is_none() {
            cert::record(wire, &key, &mut issued, true);
        }
        let raw = supplied.unwrap_or(&issued["checked_certificate"]);
        let fragments = match text(&raw["format"])? {
            cert::FORMAT => false,
            cert::FRAGMENTS => true,
            _ => return Err(invalid()),
        };
        let proof: VerificationCertificate = serde_json::from_value(raw.clone())?;
        let mut replayed = json!({});
        require(
            proof.fits_local_run()
                && serde_json::to_value(&proof)? == *raw
                && cert::replay(wire, &key, &proof, fragments, &mut replayed),
        )?;
        let wire_key = hash(&(
            "llmlang-bool-enumeration/v1",
            &manifest.language_version,
            &manifest.language_component_registry_digest,
            wire,
        ))?;
        let context = json!({"check_kind":"internal_lemma","revision":1,
            "rule":Rule::SequenceDispatch,"profile":profile,"group":group,"ordinal":ordinal,
            "subject":name,"wire_key":wire_key,"certificate_query_digest":key,
            "selection":environment});
        let mut row = json!({"kind":"internal_lemma","caller_impl_hash":f.impl_hash});
        let id = verification_runs::obligation(&mut row, &context, &base)?;
        require(ids.insert(id.clone()))?;
        llmlang_spg::unified_record_proto_json(manifest, "verification_obligations", &id, &row)
            .map_err(|_| invalid())?;
        evidence.push(replayed);
        proofs.push((wire.to_owned(), raw.clone()));
        jobs.push(
            json!({"group":group,"ordinal":ordinal,"subject":name,"obligation":row,
            "query":key,"wire_key":wire_key,"certificate_digest":hash(raw)?}),
        );
        Ok(())
    };
    let res = &p["source_reserve"];
    let reserve = reserve::claims();
    require(reserve.len() == 14 && array(&res["checks"])?.len() == reserve.len())?;
    for (i, (name, wire)) in reserve.into_iter().enumerate() {
        let row = &res["checks"][i];
        require(row["name"] == name && row["wire"] == wire)?;
        add(
            Group::Reserve,
            i,
            name,
            &wire,
            hash(&(&res["context"], name, &wire))?,
            Some(&row["proof"]),
        )?;
    }
    let claims = composition::claims(p)?;
    require(claims.len() == 58 && claims.len() == premises.len())?;
    for (i, ((name, wire), record)) in claims.iter().zip(premises).enumerate() {
        require(record["name"] == *name && record["wire"] == *wire)?;
        let (group, n) = if i < 38 {
            (Group::Premise, i)
        } else {
            (Group::ReturnedSequence, i - 38)
        };
        add(
            group,
            n,
            name,
            wire,
            composition::key(p, name, wire)?,
            Some(&record["replay"]["checked_certificate"]),
        )?;
    }
    require(plan.queries.len() == 30)?;
    for (i, q) in plan.queries.iter().enumerate() {
        let name = format!("safety/{i}/{}", text(&q["digest"])?);
        let w = text(&q["conditions"])?;
        add(
            Group::Safety,
            i,
            &name,
            w,
            composition::key(p, &name, w)?,
            None,
        )?;
    }
    let reader = reserve::bound(
        &root,
        &sel["selected"],
        super::reader_name(sel).ok_or_else(invalid)?,
    )
    .ok_or_else(invalid)?;
    let endpoint = endpoint::derive(p, &reader.canonical_body["body"], sel)?;
    require(endpoint.len() == 9)?;
    for (i, (name, w)) in endpoint.iter().enumerate() {
        let key = hash(&(
            "private-maximal-reader/v1",
            &p["digest"],
            &reader.impl_hash,
            &reader.body_hash,
            checker,
            name,
            w,
        ))?;
        add(Group::MaximalExtent, i, name, w, key, None)?;
    }
    require(jobs.len() == 111)?;

    Ok(Batch {
        proofs,
        evidence,
        view: json!({"rule":Rule::SequenceDispatch,"profile":profile,"projection":base,
        "selection":environment,"jobs":jobs}),
    })
}

// No Deserialize or constructor from a report. Only preview can close a batch.
pub(crate) struct Batch {
    view: Value,
    proofs: Vec<(String, Value)>,
    evidence: Vec<Value>,
}
impl Batch {
    pub(crate) fn report(&self) -> Value {
        json!({"sequence_checks":self.evidence})
    }
    pub(crate) fn rows(&self) -> impl Iterator<Item = (&Value, &Value)> {
        self.view["jobs"]
            .as_array()
            .expect("generated job array")
            .iter()
            .zip(&self.proofs)
            .map(|(j, (_, c))| (&j["obligation"], c))
    }

    pub(crate) fn replay(
        &self,
        staged: &Program,
        selected: &SelectedDispatch,
        citations: &[String],
        tools: &str,
    ) -> Result<()> {
        let env = &self.view["selection"];
        let checks = array(&self.view["jobs"])?;
        require(
            checks.len() == 111
                && self.proofs.len() == checks.len()
                && citations.len() == checks.len()
                && env["candidate"] == selected.selection()["candidate"]
                && env["member"] == selected.selection()["member"]
                && env["version"] == Server::unified_version_hash(staged)?
                && env["imports"] == json!(staged.tables["imports"])
                && env["checker"] == verification_runs::server_digest()?,
        )?;
        let mut seen = BTreeSet::new();
        for ((j, (wire, certified)), id) in checks.iter().zip(&self.proofs).zip(citations) {
            let obligation = &j["obligation"];
            let key = text(&obligation["obligation_hash"])?;
            let run = staged.tables["verification_runs"]
                .get(id)
                .ok_or_else(invalid)?;
            require(
                seen.insert(id)
                    && staged.tables["verification_obligations"].get(key) == Some(obligation)
                    && run["obligation_hash"] == key
                    && run["run_id"] == *id
                    && run["status"] == "VERIFIED"
                    && run["toolchain_digest"] == tools
                    && run["certificate"] == *certified,
            )?;
            let proof: VerificationCertificate =
                serde_json::from_value(run["certificate"].clone())?;
            let expected = verification_runs::run_row(
                key,
                "VERIFIED",
                tools,
                text(&run["checked_at"])?,
                Some(serde_json::from_value(certified.clone())?),
            )?;
            require(
                expected.0 == *id
                    && expected.1 == *run
                    && proof.fits_local_run()
                    && cert::replay(
                        wire,
                        text(&j["query"])?,
                        &proof,
                        certified["format"] == cert::FRAGMENTS,
                        &mut json!({}),
                    ),
            )?;
        }
        Ok(())
    }
    // A regenerated roster is required even after the writer has checked
    // its output. Never promote an arbitrary collection of successful rows.
    pub(crate) fn enclose(
        &self,
        selected: &SelectedDispatch,
        base: &Program,
        vectors: &Program,
        staged: &Program,
        pending: &Value,
        citations: &[String],
        tools: &str,
    ) -> Result<Value> {
        let f = selected.function();
        let sel = selected.selection();
        let package = base.package();
        let version = Server::unified_version_hash(staged)?;
        let contract = &f.provided_contract_hash;
        crate::changes::check_exact_function_contract(&package, contract)?;
        require(
            contract == llmlang_spg::canonical_ast::empty_length_contract()
                && sel["candidate"]["contract"] == *contract
                && sel["candidate"]["signature"] == f.function_signature_hash
                && sel["candidate"]["body"] == f.body_hash
                && staged.tables["functions"].get(&f.impl_hash) == Some(&json!(f))
                && staged.tables["versions"][version]
                    == pending["staged_membership"]["version_row"]
                && pending["staged_membership"]["imports"] == json!(staged.tables["imports"])
                && pending["prospective_features"]["status"] == "complete"
                && pending["publication"] == "Unsupported"
                && pending["execution"] == "Unsupported"
                && pending.get("root_proof") == Some(&Value::Null),
        )?;
        crate::sequence_proof::returned::check_traces(&package, selected, pending)?;
        // Match the successful owner on every exit, the initialized prefix
        // on each ordinary failure and the absence of any successor on abort.
        endpoint::branch_paths(pending, selected)?;
        let mut conclusions = Vec::new();
        let mut tail = 0usize;
        let mut frame = false;
        let t = &pending["returned_sequences"];
        let traces = [
            &t["helpers"][0],
            &t["helpers"][1],
            &t["links"]["validator"],
            &t["links"]["join"],
            &t["decimal"]["offset"],
            &t["decimal"]["read"],
        ];
        for exit in generate(selected, pending)?.exits {
            let transfer = &exit["transfer"];
            let result = if transfer == "empty owner" {
                json!({"fresh_empty":true})
            } else if let Some(pin) = transfer["tail"].as_str() {
                let trace = traces.get(tail).ok_or_else(invalid)?;
                require(trace["helper"] == pin && sel["calls"][tail + 1]["impl_hash"] == pin)?;
                tail += 1;
                json!({"selected_tail":pin,"derivation":hash(trace)?})
            } else {
                require(
                    !frame && tail == 6 && transfer["move"].is_u64() && transfer["length"].is_u64(),
                )?;
                frame = true;
                transfer.clone()
            };
            conclusions.push(json!({"return":exit["path"],"owner":result}));
        }
        require(tail == 6 && frame && conclusions.len() == 17)?;
        // Rebuild every expected occurrence from the current scoped root.
        // The stored rows cannot choose the proof key, role or wire.
        let claims = composition::claims(pending)?;
        let mut proofs = Vec::new();
        for (i, (name, wire)) in claims.iter().enumerate() {
            let run = staged.tables["verification_runs"]
                .get(citations.get(i + 14).ok_or_else(invalid)?)
                .ok_or_else(invalid)?;
            proofs.push(json!({"name":name,"wire":wire,"replay":{"checked_certificate":run["certificate"]}}));
        }
        let expected = preview(selected, base, vectors, pending, &proofs)?;
        require(expected.view == self.view)?;
        expected.replay(staged, selected, citations, tools)?;
        // A conditional source sequent internal to this invocation. Run IDs
        // are consumed above, never projected into a stable semantic key.
        let mut view = self.view.clone();
        view["conditional_inference"] = json!({
            "rule":"source.sequence.dispatch.exits/v1","implementation":f.impl_hash,
            "contract":contract,"member":sel["member"],"version":version,
            "requirements":pending["digest"],"normal_exits":conclusions,
            "ordinary_errors":pending["source_reserve"]["subject"]["ordinary_exits"],
            "terminal":pending["source_reserve"]["subject"]["fatal"],
            "premise":t["premise"],"body_conformance":null
        });
        Ok(view)
    }
}
