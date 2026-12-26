//! A diagnostic, cooperative Boolean search session. No workspace receipts.
use super::Query;
use crate::{proof_receipts::digest, Result, ServerError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const PROFILE: &str = "bool-clause/v1";
const EVIDENCE: &str = "model-or-false-indices/v1";
const SLICE: usize = 4;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Declare(u8),
    Assert(Vec<i8>),
    Push,
    Pop,
    Check(Vec<i8>),
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Capabilities {},
    Start {
        profile: String,
        evidence: String,
        commands: Option<Vec<Command>>,
        wire: Option<String>,
        rows: usize,
    },
    Resume { cursor: String },
    Cancel { cursor: String },
}

fn literal(n: i8) -> String {
    if n < 0 { format!("(not b{})", n.unsigned_abs()) } else { format!("b{n}") }
}

fn terms(ns: &[i8]) -> String {
    ns.iter().copied().map(literal).collect::<Vec<_>>().join(" ")
}

impl Command {
    fn line(&self) -> String {
        match self {
            Self::Declare(i) => format!("(declare-const b{i} Bool)"),
            Self::Assert(ns) if ns.len() == 1 => format!("(assert {})", literal(ns[0])),
            Self::Assert(ns) => format!("(assert (or {}))", terms(ns)),
            Self::Push => "(push 1)".into(),
            Self::Pop => "(pop 1)".into(),
            Self::Check(ns) if ns.is_empty() => "(check-sat)".into(),
            Self::Check(ns) => format!("(check-sat-assuming ({}))", terms(ns)),
        }
    }

    fn parse(line: &str) -> Option<Self> {
        fn literals(mut s: &str) -> Option<Vec<i8>> {
            let mut out = Vec::new();
            while !s.is_empty() {
                let negative = s.starts_with("(not ");
                s = s.strip_prefix(if negative { "(not b" } else { "b" })?;
                let n = s.as_bytes().first()?.checked_sub(b'0')?;
                if !(1..=8).contains(&n) { return None; }
                s = s.get(1..)?;
                if negative { s = s.strip_prefix(')')?; }
                out.push(if negative { -(n as i8) } else { n as i8 });
                if !s.is_empty() { s = s.strip_prefix(' ')?; }
            }
            Some(out)
        }
        let parsed = match line {
            "(push 1)" => Self::Push,
            "(pop 1)" => Self::Pop,
            "(check-sat)" => Self::Check(vec![]),
            _ if line.starts_with("(declare-const ") => Self::Declare(
                line.strip_prefix("(declare-const b")?.strip_suffix(" Bool)")?.parse().ok()?),
            _ if line.starts_with("(assert ") => {
                let body = line.strip_prefix("(assert ")?.strip_suffix(')')?;
                Self::Assert(literals(if let Some(or) = body.strip_prefix("(or ") {
                    or.strip_suffix(')')?
                } else { body })?)
            }
            _ => Self::Check(literals(line.strip_prefix("(check-sat-assuming (")?.strip_suffix("))")?)?),
        };
        (parsed.line() == line).then_some(parsed)
    }
}

struct Job {
    started: Instant,
    commands: Vec<Command>,
    wire: String,
    identity: String,
    clauses: Vec<Vec<i8>>,
    variables: u8,
    rows: usize,
    witnesses: Vec<u8>,
}

impl Job {
    fn prepare(commands: Option<Vec<Command>>, wire: Option<String>, rows: usize) -> Option<Self> {
        let commands = match (commands, wire) {
            (Some(c), None) => c,
            (None, Some(s)) if s.len() <= 8192 => {
                s.split('\n').map(Command::parse).collect::<Option<Vec<_>>>()?
            }
            _ => return None,
        };
        if commands.len() > 64 || !matches!(commands.last(), Some(Command::Check(_))) {
            return None;
        }
        let mut variables = 0;
        let mut clauses = Vec::new();
        let mut frames = Vec::new();
        for (i, cmd) in commands.iter().enumerate() {
            let valid = |ns: &[i8]| ns.len() <= 8 && ns.iter().all(|n| {
                n.unsigned_abs() > 0 && n.unsigned_abs() <= variables
            });
            match cmd {
                Command::Declare(n) if i < 8 && usize::from(*n) == i+1 && i == variables as usize => {
                    variables = *n;
                }
                Command::Assert(ns) if !ns.is_empty() && valid(ns) => clauses.push(ns.clone()),
                Command::Push => frames.push(clauses.len()),
                Command::Pop => clauses.truncate(frames.pop()?),
                Command::Check(ns) if i+1 == commands.len() && valid(ns) => {
                    clauses.extend(ns.iter().map(|n| vec![*n]));
                }
                _ => return None,
            }
        }
        if clauses.is_empty() { return None; }
        let wire = commands.iter().map(Command::line).collect::<Vec<_>>().join("\n");
        let identity = digest(json!([PROFILE, EVIDENCE, commands, rows]))?;
        Some(Self { started: Instant::now(), commands, wire, identity, clauses,
                    variables, rows, witnesses: vec![] })
    }

    fn advance(&mut self) -> Value {
        let count = 1usize << self.variables;
        for _ in 0..SLICE {
            let row = self.witnesses.len();
            if row == count || row == self.rows { break; }
            let false_clause = self.clauses.iter().position(|clause| {
                !clause.iter().any(|n| {
                    let bit = 1usize << (n.unsigned_abs() - 1);
                    (row & bit != 0) == (*n > 0)
                })
            });
            match false_clause {
                Some(index) => self.witnesses.push(index as u8),
                None => return self.checked(Some(row)),
            }
        }
        if self.witnesses.len() == count { return self.checked(None); }
        let status = if self.witnesses.len() == self.rows { "limit" } else { "pending" };
        json!({"status":status,"rows":self.witnesses.len()})
    }

    // Re-evaluate the active assertions through the server certificate decoder.
    // The scoped claim uses its own key and cannot be a package certificate.
    fn checked(&self, model: Option<usize>) -> Value {
        let mut lines: Vec<_> = (1..=self.variables).map(|i| Command::Declare(i).line()).collect();
        lines.extend(self.clauses.iter().map(|c| Command::Assert(c.clone()).line()));
        let Some(query) = Query::parse(&lines.join("\n")) else {
            return json!({"status":"invalid_evidence"});
        };
        if let Some(row) = model {
            if row < query.valuations && query.assertions.iter().all(|term| term.value(row)) {
                let assignment: Vec<_> = (0..self.variables).map(|i| row & (1 << i) != 0).collect();
                return json!({"status":"sat","model":assignment,"rows":row+1});
            }
        } else {
            let mut payload = self.identity.as_bytes().to_vec();
            payload.extend(&self.witnesses);
            if query.check(&self.identity, &payload) {
                return json!({"status":"unsat","false_indices":self.witnesses,"rows":query.valuations});
            }
        }
        json!({"status":"invalid_evidence"})
    }
}

#[derive(Default)]
pub struct Jobs(BTreeMap<String, Job>);

impl Jobs {
    pub fn execute(&mut self, request: Request) -> Result<Value> {
        self.0.retain(|_, job| job.started.elapsed() < Duration::from_secs(60));
        let mut job = match request {
            Request::Capabilities {} => return Ok(json!({
                "profile":PROFILE,"evidence":EVIDENCE,"slice":SLICE,"max_rows":256,
                "max_commands":64,"max_variables":8,"max_literals":8,"ttl_seconds":60,
                "max_pending":8,"max_bytes":8192
            })),
            Request::Start { profile, evidence, commands, wire, rows } => {
                if profile != PROFILE || evidence != EVIDENCE {
                    return Ok(json!({"status":"unsupported"}));
                }
                if rows > 256 { return Ok(json!({"status":"limit"})); }
                let Some(job) = Job::prepare(commands, wire, rows) else {
                    return Ok(json!({"status":"unsupported"}));
                };
                job
            }
            Request::Resume { cursor } => {
                let Some(job) = self.0.remove(&cursor) else { return Ok(json!({"status":"stale"})); };
                job
            }
            Request::Cancel { cursor } => {
                let Some(job) = self.0.remove(&cursor) else { return Ok(json!({"status":"stale"})); };
                return Ok(json!({"status":"cancelled","identity":job.identity,"rows":job.witnesses.len()}));
            }
        };
        let mut response = job.advance();
        response["identity"] = json!(job.identity);
        response["commands"] = json!(job.commands);
        response["wire"] = json!(job.wire);
        if response["status"] == "pending" {
            if self.0.len() >= 8 { return Ok(json!({"status":"limit"})); }
            let mut bytes = [0; 16];
            getrandom::getrandom(&mut bytes)
                .map_err(|e| ServerError::new("IoError", e.to_string()))?;
            let cursor = format!("{:032x}", u128::from_be_bytes(bytes));
            response["cursor"] = json!(cursor);
            self.0.insert(cursor, job);
        }
        Ok(response)
    }
}
