//! Partial correctness of a selected source dispatcher with an empty function
//! contract. One proof instruction per vector site and per ordinary return.
//! The ordered citations are run IDs, never a replacement for their proofs.
//! This module only sees the private stage after the real dependency gate.
use super::*;
use crate::sequence_proof::dispatch::{self, Batch};
use llmlang_spg::hosted_vector::SelectedDispatch;

const FORMAT: &str = "llmlang-source-dispatch-body/v1";
const CLAIM: &str = "valid typed arguments; every normal return transfers one initialized ByteVec; fatal events have no successor";

pub(super) struct Inputs<'a> {
    pub server: &'a Server,
    pub selected: &'a SelectedDispatch,
    pub base: &'a Program,
    pub vectors: &'a Program,
    pub builtin: &'a Program,
    pub pending: &'a Value,
    pub batch: &'a Batch,
    pub citations: &'a [String],
    pub tools: &'a str,
}

fn invalid() -> ServerError { crate::validation("invalid scoped source body derivation") }
fn require(b: bool) -> Result<()> { b.then_some(()).ok_or_else(invalid) }
fn array(v: &Value) -> Result<&[Value]> { v.as_array().map(Vec::as_slice).ok_or_else(invalid) }

// E = empty, C = clone with terminal push failure, A = reserve then append.
// T = tail transfer, M = move, R = rejection. Absolute paths, slot IDs,
// release lists and the corresponding proof queries are in the context.
type Term = (String, Vec<String>, String, String);

impl Inputs<'_> {
    fn subject(&self, staged: &Program) -> Result<Value> {
        let f = self.selected.function();
        let mut row = json!({"kind":"body_conformance","caller_impl_hash":f.impl_hash});
        let input = projection_input(staged, &[(self.vectors.name.clone(),self.vectors)].into_iter().collect())?;
        let occurrences = self.batch.rows().map(|(o,c)| hash(&(o,c))).collect::<Result<Vec<_>>>()?;
        let context = json!({"check_kind":FORMAT,"claim":CLAIM,
            "candidate":self.selected.selection()["candidate"],"member":["",f.os],
            "requirements":self.pending["digest"],"occurrences":occurrences,
            "checker":server_digest()?,"toolchain":self.tools});
        obligation(&mut row, &context, &input)?;
        Ok(row)
    }

    fn propose(&self, row: &Value) -> Result<Vec<u8>> {
        let s = &self.pending["source_reserve"]["subject"];
        let ops: String = array(&s["sites"])?.iter().map(|x|
            if x["empty_copy"] == true {'E'} else if x["copy_into"].is_u64() {'C'} else {'A'}
        ).collect();
        let exits: String = array(&s["ordinary_exits"])?.iter().map(|x|
            if x["transfer"]["tail"].is_string() {'T'} else if x["transfer"]["move"].is_u64() {'M'} else {'R'}
        ).collect();
        Ok(serde_json::to_vec(&(&row["obligation_hash"],self.citations,ops,exits))?)
    }

    fn check(&self, staged: &Program, row: &Value, raw: &[u8]) -> Result<Value> {
        require(raw.len() < 10_000 && &self.subject(staged)? == row)?;
        let term: Term = serde_json::from_slice(raw)?;
        require(serde_json::to_vec(&term)? == raw && row["obligation_hash"] == term.0
            && term.1 == self.citations && term.2.len()==79 && term.3.len()==39)?;
        let f = self.selected.function();
        let p = self.pending;
        let t = &p["returned_sequences"];
        // The contract has no additional predicate or error variant. A
        // bridge-level diagnostic cannot appear in this source judgment.
        require(f.canonical_body["body"]["result"] == "Vector<U8>"
            && f.provided_contract_hash == llmlang_spg::canonical_ast::empty_length_contract()
            && staged.tables["contracts"].get(&f.provided_contract_hash).ok_or_else(invalid)?["contract_kind"] == "function"
            && !staged.tables["contract_rules"].values().any(|r|r["contract_hash"]==f.provided_contract_hash)
            && t["premise"]=="valid shared input and successful resources for each returning operation"
            && t["source_exits"]=="one owner transferred on normal return, no ordinary error variant, failed clone push terminates without unwind")?;
        dispatch::replay_resources(self.server,self.selected,self.base,self.vectors,self.builtin,p).ok_or_else(invalid)?;
        // This rederives safety, endpoints (including USize::MAX), all six
        // typed traces, and the exact 111 proof occurrences. It checks the
        // complete run rows and replays each certificate, including on reload.
        let view = self.batch.enclose(self.selected,self.base,self.vectors,staged,p,&term.1,self.tools)?;
        let s=&p["source_reserve"]["subject"];
        let trap=dispatch::trap_name(self.selected.selection()).ok_or_else(invalid)?;
        let sites=array(&s["sites"])?;
        let exits=array(&s["ordinary_exits"])?;
        require(sites.len()==term.2.len() && exits.len()==term.3.len() && s["fatal"]=="no successor")?;
        let mut empty=BTreeMap::new();
        let mut owners=BTreeMap::<&str,Vec<u64>>::new();
        // Partial-correctness induction over a finite evaluation. A returning
        // prefix can extend only via covered capacity or successful growth
        // and completed pushes (reserve lemmas 0..12). At the first overflow,
        // denial or failed push there is no continuation to prove. Repeated
        // append visits preserve the same owner stack, independently of length.
        for (op,site) in term.2.bytes().zip(sites) {
            let path=site["site"].as_str().ok_or_else(invalid)?;
            let (caller,_)=path.split_once('/').ok_or_else(invalid)?;
            let live=owners.entry(caller).or_default();
            require(site["live"]==json!(live) && live.len()<=3)?;
            match op {
                b'E' => {
                    let at=path.strip_suffix("/value").ok_or_else(invalid)?;
                    require(site["empty_copy"]==true && site["reserve"]==false
                        && empty.insert(at,live.clone()).is_none())?;
                }
                b'C' => {
                    let id=site["copy_into"].as_u64().ok_or_else(invalid)?;
                    require(site["on_push_error"]==trap && live.len()<3 && !live.contains(&id))?;
                    live.push(id);
                }
                b'A' => require(site["reserve"]==crate::native::VECTOR_RESERVE
                    && site["append_to"].as_u64()==Some(*live.last().ok_or_else(invalid)?))?,
                _ => return Err(invalid()),
            }
        }
        // Reject returns consume only the initialized prefix (lemma 13).
        // The success move removes exactly one owner before reverse drops.
        // Every forwarded result is justified by a distinct selected tail.
        let mut tails=BTreeSet::new();
        let mut moved=BTreeSet::new();
        for (op,exit) in term.3.bytes().zip(exits) {
            let path=exit["return"].as_str().ok_or_else(invalid)?;
            let (caller,_)=path.split_once('/').ok_or_else(invalid)?;
            let transfer=&exit["transfer"];
            let mut release=match op {
                b'R' if transfer==&json!({"fresh_empty":true}) => empty.remove(path).ok_or_else(invalid)?,
                b'T' => {
                    let pin=transfer["tail"].as_str().ok_or_else(invalid)?;
                    require(caller==f.impl_hash && pin!=caller && tails.insert(pin))?;
                    Vec::new()
                }
                b'M' => {
                    let mut stack=owners.get(caller).ok_or_else(invalid)?.clone();
                    require(moved.insert(caller) && transfer["move"].as_u64()==Some(stack.pop().ok_or_else(invalid)?))?;
                    stack
                }
                _ => return Err(invalid()),
            };
            release.reverse();
            require(exit["release"]==json!(release))?;
        }
        require(empty.is_empty() && moved.remove(f.impl_hash.as_str()) && moved==tails && tails.len()==6 && owners.len()==7)?;
        Ok(view)
    }

    pub(super) fn issue(&self, staged: &mut Program, report: &Value) -> Result<Value> {
        let row=self.subject(staged)?;
        let key=row["obligation_hash"].as_str().ok_or_else(invalid)?;
        require(!staged.tables["verification_obligations"].contains_key(key))?;
        let raw=self.propose(&row)?;
        self.check(staged,&row,&raw)?;
        let cert=VerificationCertificate::for_local_run(FORMAT,&raw).map_err(crate::validation)?.ok_or_else(invalid)?;
        let encoded=json!(cert);
        let attempt=Attempt {metrics: Default::default(),direct_scalar_body:false, status:"VERIFIED",
            certificate:Some(&encoded),local_proof_key:None,local_certificate:false,reused_run_id:None,trusted:false};
        let ids=record_projection(self.server,staged,report,Projection{
            obligations:[(key.to_owned(),row.clone())].into_iter().collect(),
            outcomes:[(key.to_owned(),attempt)].into_iter().collect()})?;
        check_layout(staged)?;
        check_identities(staged)?;
        let [id]=ids.as_slice() else {return Err(invalid())};
        let run=staged.tables["verification_runs"].get(id).ok_or_else(invalid)?;
        let current=staged.tables["verification_obligations"].get(key).ok_or_else(invalid)?;
        require(current==&row && run["certificate"]==encoded && run["certificate"]["format"]==FORMAT
            && run["obligation_hash"]==key && run["toolchain_digest"]==self.tools && run["status"]=="VERIFIED")?;
        let proof:VerificationCertificate=serde_json::from_value(run["certificate"].clone())?;
        let mut view=self.check(staged,current,proof.payload())?;
        llmlang_spg::Graph::from_selected_dispatch(&staged.package(), &staged.name,self.selected)
            .map_err(crate::validation)?;
        #[cfg(test)]
        self.refusals(staged,current,proof.payload())?;
        // Times and run IDs are deliberately ephemeral in this discard-only
        // transaction. No stable receipt or workspace proof is fabricated.
        view["staged_body"]=json!({"format":FORMAT,"claim":CLAIM,"obligation":row,
            "certificate_bytes":proof.payload().len(),"cited_runs":self.citations.len(),
            "projection":projection_input(staged,&[(self.vectors.name.clone(),self.vectors)].into_iter().collect())?,
            "toolchain":self.tools,"durable":false});
        Ok(view)
    }
}


#[cfg(test)]
impl Inputs<'_> {
    fn refusals(&self, stage: &Program, row: &Value, raw: &[u8]) -> Result<()> {
        let mut role = row.clone();
        role["kind"] = json!("internal_lemma");
        assert!(self.check(stage, &role, raw).is_err());
        for change in 0..6 {
            let mut term: Term = serde_json::from_slice(raw)?;
            match change {
                0 => term.1.swap(0,1),
                1 => term.1[0] = term.1[1].clone(),
                2 => {term.1.pop();},
                3 => term.0 = self.citations[0].clone(),
                4 => term.2.replace_range(0..1, "C"),
                _ => term.3.replace_range(0..1, "M"),
            }
            let damaged = serde_json::to_vec(&term)?;
            assert_ne!(damaged,raw);
            assert!(self.check(stage,row,&damaged).is_err());
        }
        // A valid run ID does not identify the proof bytes.
        let mut changed = stage.clone();
        let runs = changed.tables.get_mut("verification_runs").unwrap();
        let other = runs[&self.citations[1]]["certificate"].clone();
        runs.get_mut(&self.citations[0]).unwrap()["certificate"] = other;
        check_identities(&changed)?;
        assert!(self.check(&changed,row,raw).is_err());
        for key in ["body_hash","provided_contract_hash","os"] {
            let mut changed = stage.clone();
            changed.tables.get_mut("functions").unwrap().get_mut(&self.selected.function().impl_hash).unwrap()[key]=json!("changed");
            assert!(self.check(&changed,row,raw).is_err());
        }
        for path in ["/selection/member/1","/prospective_features/status",
            "/returned_sequences/premise","/source_reserve/subject/fatal",
            "/source_reserve/subject/ordinary_exits/0/release",
            "/staged_dependencies/0/required_contract_hash"] {
            let mut pending = self.pending.clone();
            *pending.pointer_mut(path).unwrap()=json!("altered");
            let other=Inputs { pending:&pending,..*self };
            assert!(other.check(stage,row,raw).is_err(),"{path}");
        }
        eprintln!("private body replay refused 17 altered inputs including unchanged leaf run ID");
        Ok(())
    }
}

// Only a newly verified stage can ask for replay. The retained program
// supplies attempt bytes, never the set of jobs, selection or toolchain.
impl DispatchAttempt {
    pub(crate) fn replay(
        &self, server: &Server, selected: &SelectedDispatch, base: &Program,
        vectors: &Program, builtin: &Program, candidate: &Program, pending: &Value,
        premises: &[Value], retained: &Program, pin: &str,
    ) -> Result<()> {
        let batch = dispatch::preview(selected, base, vectors, pending, premises)?;
        let tools = hash(&("llmlang-verification-toolchain/v1", toolchain(server, &batch.report())?))?;
        let inputs = Inputs {
            server, selected, base, vectors, builtin, pending,
            batch: &batch, citations: &[], tools: &tools,
        };
        let root = inputs.subject(candidate)?;
        require(self.view["staged_body"]["obligation"] == root)?;
        let mut expected = candidate.clone();
        let obligations = expected.tables.get_mut("verification_obligations").ok_or_else(invalid)?;
        let mut order = Vec::new();
        for row in batch.rows().map(|(o, _)| o).chain(std::iter::once(&root)) {
            let key = row["obligation_hash"].as_str().ok_or_else(invalid)?;
            require(obligations.insert(key.to_owned(), row.clone()).is_none())?;
            order.push(key);
        }
        require(order.len() == 112)?;
        // The selected artifact is exactly one issuance over the stamped
        // base. Old attempts on that base must survive byte for byte.
        // Never select the first or most recent matching run.
        let previous = candidate.tables.get("verification_runs").ok_or_else(invalid)?;
        let rows = retained.tables.get("verification_runs").ok_or_else(invalid)?;
        require(rows.len() == previous.len() + order.len())?;
        let mut index = BTreeMap::new();
        for (id, run) in rows {
            if let Some(old) = previous.get(id) {
                require(old == run)?;
                continue;
            }
            let key = run["obligation_hash"].as_str().ok_or_else(invalid)?;
            require(index.insert(key, id).is_none()
                && run["status"] == "VERIFIED" && run["toolchain_digest"] == tools)?;
        }
        let mut ids = order.iter().map(|k| index.get(*k).copied().cloned().ok_or_else(invalid))
            .collect::<Result<Vec<_>>>()?;
        require(ids.len() == index.len())?;
        let body_id = ids.pop().ok_or_else(invalid)?;
        expected.tables.insert("verification_runs".into(), rows.clone());
        require(expected == *retained)?;
        check_layout(retained)?;
        check_identities(retained)?;
        let inputs = Inputs { citations: &ids, ..inputs };
        let run = &rows[&body_id];
        let certificate = &run["certificate"];
        require(certificate["format"] == FORMAT && certificate["payload"].as_str()
            .is_some_and(|payload| payload.len() <= 13_332))?;
        let proof: VerificationCertificate = serde_json::from_value(certificate.clone())?;
        require(proof.fits_local_run() && json!(proof) == *certificate)?;
        let payload = proof.payload().to_vec();
        let (id, exact) = run_row(root["obligation_hash"].as_str().ok_or_else(invalid)?,
            "VERIFIED", &tools, run["checked_at"].as_str().ok_or_else(invalid)?, Some(proof))?;
        require(id == body_id && exact == *run)?;
        // Rederive every expected leaf and the parent derivation before
        // comparing the independently retained attempt pin. Run identity
        // alone does not bind certificate bytes.
        inputs.check(retained, &root, &payload)?;
        llmlang_spg::Graph::from_selected_dispatch(&retained.package(), &retained.name, selected)
            .map_err(crate::validation)?;
        require(hash(retained)? == pin)
    }
}
