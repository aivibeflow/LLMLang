//! Optional owner-local approval on top of ordinary scalar verification.
//! Hold the SQLite writer reservation through the server's publication point.

use super::{hash, snapshot_id, Program, Result, Server, ServerError};
use ed25519_dalek::{Signature, VerifyingKey};
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

fn denied() -> ServerError {
    ServerError::new(
        "AdmissionDenied",
        "missing, invalid or inactive issuer evidence",
    )
}

fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(denied())
    }
}

fn bytes<const N: usize>(text: &str) -> Result<[u8; N]> {
    require(text.len() == N * 2 && text.is_ascii())?;
    let mut result = [0; N];
    for (i, byte) in result.iter_mut().enumerate() {
        let pair = &text[2 * i..2 * i + 2];
        require(
            pair.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)),
        )?;
        *byte = u8::from_str_radix(pair, 16).map_err(|_| denied())?;
    }
    Ok(result)
}

fn field<'a>(v: &'a Value, name: &str) -> Result<&'a str> {
    v[name].as_str().ok_or_else(denied)
}

// Only a connected, single-binding DAG of exact local scalar calls is admitted.
// Every non-root body and every distinct call pin needs its own endorsement.
fn roles(program: &Program, verification: &Value) -> Result<(BTreeSet<String>, String)> {
    let report = &verification["report"]["report"];
    require(
        verification["report"]["ok"] == true
            && verification["failures"] == json!([])
            && report["status"] == "VERIFIED"
            && report["scalar_status"] == "VERIFIED"
            && report["primitive_boundaries"] == json!([])
            && program.manifest.dependencies.is_empty(),
    )?;
    bytes::<32>(field(report, "boogie_source_sha256")?)?;
    let tables = &program.tables;
    let bindings = &tables["bindings"];
    require(bindings.len() == 1)?;
    let binding = bindings.values().next().ok_or_else(denied)?;
    let root = field(binding, "impl_hash")?;
    let interface = tables["interfaces"]
        .get(field(binding, "interface_hash")?)
        .ok_or_else(denied)?;
    let public = field(interface, "public_contract_hash")?;
    let mut graph = BTreeMap::new();
    let mut remaining = BTreeSet::new();
    for (id, row) in &tables["functions"] {
        require(row["arch"] == "" && row["os"] == "")?;
        graph.insert(id.as_str(), BTreeSet::new());
        remaining.insert((id.as_str(), "body_conformance", None, None));
    }
    remaining.insert((root, "public_refinement", None, Some(public)));
    let calls = report["calls"].as_array().ok_or_else(denied)?;
    require(!calls.is_empty())?;
    for call in calls {
        let from = field(call, "caller_impl_hash")?;
        let to = field(call, "callee_impl_hash")?;
        graph.get_mut(from).ok_or_else(denied)?.insert(to);
        remaining.insert((
            from,
            "call_compatibility",
            Some(to),
            Some(field(call, "required_contract_hash")?),
        ));
    }
    let mut seen = BTreeSet::new();
    let mut todo = vec![root];
    while let Some(node) = todo.pop() {
        if seen.insert(node) {
            todo.extend(graph.get(node).ok_or_else(denied)?.iter().copied());
        }
    }
    require(seen.len() == graph.len())?;
    while !graph.is_empty() {
        let leaves: BTreeSet<_> = graph
            .iter()
            .filter_map(|(&id, edges)| edges.is_empty().then_some(id))
            .collect();
        require(!leaves.is_empty())?;
        graph.retain(|id, edges| {
            edges.retain(|target| !leaves.contains(target));
            !leaves.contains(id)
        });
    }
    let mut verified = BTreeSet::new();
    let mut tools = BTreeSet::new();
    for rid in verification["run_ids"].as_array().ok_or_else(denied)? {
        let run = tables["verification_runs"]
            .get(rid.as_str().ok_or_else(denied)?)
            .ok_or_else(denied)?;
        require(run["status"] == "VERIFIED" && verified.insert(field(run, "obligation_hash")?))?;
        tools.insert(field(run, "toolchain_digest")?);
    }
    let mut roles = BTreeSet::new();
    for (id, row) in &tables["verification_obligations"] {
        let caller = field(row, "caller_impl_hash")?;
        let kind = field(row, "kind")?;
        let contract = row["caller_required_contract_hash"]
            .as_str()
            .or(row["public_contract_hash"].as_str());
        require(
            verified.remove(id.as_str())
                && remaining.remove(&(caller, kind, row["callee_impl_hash"].as_str(), contract)),
        )?;
        if caller != root || kind == "call_compatibility" {
            roles.insert(id.clone());
        }
    }
    require(!roles.is_empty() && remaining.is_empty() && verified.is_empty() && tools.len() == 1)?;
    Ok((roles, tools.pop_first().ok_or_else(denied)?.to_owned()))
}

impl Server {
    // An open connection with BEGIN IMMEDIATE serializes admission with votes
    // and withdrawals. It writes nothing and rolls back on every exit path.
    fn evaluate_issuers(
        &self,
        workspace: &str,
        program: &Program,
        v: &Value,
    ) -> Result<(Connection, Value)> {
        let db = Connection::open_with_flags(
            self.root.join("issuers.sqlite3"),
            OpenFlags::SQLITE_OPEN_READ_WRITE,
        )?;
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        db.execute_batch("BEGIN IMMEDIATE")?;
        let policy: String =
            db.query_row("SELECT body FROM policy WHERE id=1", [], |row| row.get(0))?;
        let policy: Value = serde_json::from_str(&policy)?;
        let pin = hash(&policy)?;
        require(self.issuer_policy.as_ref() == Some(&pin))?;
        let keys: Vec<String> = serde_json::from_value(policy["keys"].clone())?;
        let quorum = policy["quorum"].as_u64().ok_or_else(denied)? as usize;
        require(quorum > 0 && quorum <= keys.len() && keys.windows(2).all(|p| p[0] < p[1]))?;
        let (roles, toolchain) = roles(program, v)?;
        let mut source = serde_json::to_value(program)?;
        source["tables"]
            .as_object_mut()
            .ok_or_else(denied)?
            .remove("verification_runs");
        let subject = json!({"domain":"llmlang-issuer-admission/v1", "policy":pin,
            "workspace":workspace, "revision":v["revision"], "source":source, "roles":roles,
            "query":v["report"]["report"]["boogie_source_sha256"], "toolchain":toolchain});
        let claim = hash(&subject)?;
        let mut grants = BTreeMap::new();
        let mut vetoes = vec![];
        let mut closed = true;
        for role in roles {
            let mut selected = vec![];
            let mut stmt = db.prepare(
                "SELECT issuer,approve,signature FROM votes
                WHERE claim=? AND role=? AND NOT EXISTS
                (SELECT 1 FROM revoked WHERE revoked.issuer=votes.issuer)
                ORDER BY issuer,approve",
            )?;
            let mut rows = stmt.query([&claim, &role])?;
            while let Some(row) = rows.next()? {
                let issuer: String = row.get(0)?;
                let approve: i64 = row.get(1)?;
                let sig: String = row.get(2)?;
                require(keys.contains(&issuer) && matches!(approve, 0 | 1))?;
                let key = VerifyingKey::from_bytes(&bytes(&issuer)?).map_err(|_| denied())?;
                let ballot =
                    serde_json::to_vec(&("llmlang-issuer-vote/v1", &claim, &role, approve == 1))?;
                key.verify_strict(&ballot, &Signature::from_bytes(&bytes(&sig)?))
                    .map_err(|_| denied())?;
                if approve == 0 {
                    vetoes.push(json!([role, issuer, sig]));
                } else {
                    selected.push(json!([issuer, sig]));
                }
            }
            closed &= selected.len() >= quorum;
            grants.insert(role, selected);
        }
        let decision = json!({"subject":subject, "claim":claim, "closed":closed,
            "allowed":closed && vetoes.is_empty(), "grants":grants, "vetoes":vetoes});
        Ok((db, decision))
    }

    pub(super) fn issuer_check(
        &self,
        workspace: &str,
        program: &Program,
        v: &mut Value,
        enforce: bool,
    ) -> Result<Option<Connection>> {
        if self.issuer_policy.is_none() {
            return Ok(None);
        }
        let (lock, decision) = self
            .evaluate_issuers(workspace, program, v)
            .map_err(|e| e.with_verification(v.clone()))?;
        v["issuer_admission"] = decision;
        if enforce && v["issuer_admission"]["allowed"] != true {
            return Err(denied().with_verification(v.clone()));
        }
        Ok(Some(lock))
    }

    pub(super) fn issuer_build(&self, id: &str, program: &Program) -> Result<Option<Connection>> {
        if self.issuer_policy.is_none() {
            return Ok(None);
        }
        require(snapshot_id(program)? == id)?;
        let (key, workspace) = self
            .state
            .workspaces
            .iter()
            .find(|(_, w)| w.committed.as_deref() == Some(id))
            .ok_or_else(denied)?;
        let v = workspace
            .reports
            .get(&workspace.revision)
            .ok_or_else(denied)?;
        let prior = &v["issuer_admission"];
        let (lock, now) = self.evaluate_issuers(key, program, v)?;
        require(
            prior["allowed"] == true && now["allowed"] == true && prior["claim"] == now["claim"],
        )?;
        // Count only signatures present at publication, never later replacements.
        let quorum: usize = lock.query_row(
            "SELECT json_extract(body,'$.quorum') FROM policy WHERE id=1",
            [],
            |r| r.get(0),
        )?;
        for (role, votes) in now["grants"].as_object().ok_or_else(denied)? {
            let old = prior["grants"][role].as_array().ok_or_else(denied)?;
            require(
                votes
                    .as_array()
                    .ok_or_else(denied)?
                    .iter()
                    .filter(|v| old.contains(v))
                    .count()
                    >= quorum,
            )?;
        }
        Ok(Some(lock))
    }
}
