//! Closed, typed arithmetic goals. Nodes may reference only earlier nodes.
//! Fold each node once with exact integers and emit the original operation
//! (never its computed answer) for the separate SMT query.

use crate::{validation, Result};
use llmlang_spg::VerificationCertificate;
use num_bigint::{BigInt, Sign};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt::Write;

pub(super) type Id = usize;
const MAX_NODES: usize = 32_768;
const MAX_EDGES: usize = 131_072;
const MAX_BITS: u64 = 4096;
const MAX_QUERY: usize = 4 * 1024 * 1024;
pub(super) const FORMAT: &str = "llmlang-function-case/v1";
const HEADER_BYTES: usize = 64 + 32 + 2 + 2;
// A raw trace larger than an entire SPG record can never be published.
pub(super) const MAX_PAYLOAD: usize = 1 << 20;

pub(super) struct Trace {
    pub size: usize,
    payload: Option<Vec<u8>>,
}

impl Trace {
    pub fn measured_certificate(
        &self, solver_cpu_ns: Option<u64>, certificate_cpu_ns: Option<u64>,
    ) -> Result<Option<Value>> {
        let Some(payload) = &self.payload else { return Ok(None) };
        VerificationCertificate::for_measured_run(FORMAT, payload, solver_cpu_ns, certificate_cpu_ns)
            .map_err(validation)?
            .map(serde_json::to_value)
            .transpose()
            .map_err(validation)
    }

    // The writer's CPU threshold never substitutes for checking an existing proof.
    pub fn replay(&self, candidates: &[VerificationCertificate]) -> Result<Option<Value>> {
        let Some(payload) = &self.payload else { return Ok(None) };
        candidates.iter().find(|c| c.payload() == payload.as_slice())
            .map(serde_json::to_value).transpose().map_err(validation)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Bool,
    Int,
}

#[derive(Clone, PartialEq, Eq)]
enum Atom {
    Boolean(bool),
    Integer(BigInt),
}

struct Node {
    sort: Sort,
    // None denotes a symbolic diagnostic expression.
    folded: Option<Atom>,
}

#[derive(Default)]
pub(super) struct Terms {
    nodes: Vec<Node>,
    edges: usize,
    script: String,
    symbolic: bool,
}

impl Terms {
    fn node(&self, id: Id) -> Result<&Node> {
        self.nodes
            .get(id)
            .ok_or_else(|| validation("unknown function_case term"))
    }

    fn push(&mut self, sort: Sort, folded: Option<Atom>, expr: Option<String>) -> Result<Id> {
        if matches!(&folded, Some(Atom::Integer(n)) if n.bits() > MAX_BITS) {
            return Err(validation("function_case integer bit limit exceeded"));
        }
        let id = self.nodes.len();
        if id >= MAX_NODES
            || self.script.len() + expr.as_ref().map_or(0, String::len) + 128 > MAX_QUERY
        {
            return Err(validation("function_case formula limit exceeded"));
        }
        let ty = if sort == Sort::Bool { "Bool" } else { "Int" };
        writeln!(self.script, "(declare-const t{id} {ty})").unwrap();
        if let Some(expr) = expr {
            writeln!(self.script, "(assert (= t{id} {expr}))").unwrap();
        }
        self.nodes.push(Node { sort, folded });
        Ok(id)
    }

    pub(super) fn literal(&mut self, v: &Value) -> Result<Id> {
        if let Some(b) = v.as_bool() {
            return self.push(Sort::Bool, Some(Atom::Boolean(b)), Some(b.to_string()));
        }
        let n = if let Some(n) = v.as_i64() {
            BigInt::from(n)
        } else if let Some(n) = v.as_u64() {
            BigInt::from(n)
        } else if let Some(text) = v.as_str() {
            let digits = text.strip_prefix('-').unwrap_or(text);
            if digits.is_empty()
                || digits.len() > 1234
                || !digits.bytes().all(|b| b.is_ascii_digit())
            {
                return Err(validation("invalid or oversized function_case decimal"));
            }
            text.parse::<BigInt>().map_err(validation)?
        } else {
            return Err(validation("expected a Boolean or exact integer term"));
        };
        let expr = if n.sign() == Sign::Minus {
            format!("(- {})", n.magnitude())
        } else {
            n.to_string()
        };
        self.push(Sort::Int, Some(Atom::Integer(n)), Some(expr))
    }

    /// A single free result variable is reserved for contract ambiguity queries.
    pub(super) fn symbol(&mut self, boolean: bool) -> Result<Id> {
        if self.symbolic {
            return Err(validation("duplicate function_case result symbol"));
        }
        let id = self.push(if boolean { Sort::Bool } else { Sort::Int }, None, None)?;
        self.symbolic = true;
        Ok(id)
    }

    pub(super) fn op(&mut self, op: &str, args: &[Id]) -> Result<Id> {
        use Sort::{Bool, Int};
        if args.len() > MAX_EDGES - self.edges {
            return Err(validation("function_case edge limit exceeded"));
        }
        let sorts = args
            .iter()
            .map(|&id| Ok(self.node(id)?.sort))
            .collect::<Result<Vec<_>>>()?;
        let sort = match (op, sorts.as_slice()) {
            ("+" | "-" | "*" | "quotient" | "mod", [Int, Int]) | ("negate", [Int]) => Int,
            ("<" | ">" | "<=" | ">=", [Int, Int]) | ("not", [Bool]) => Bool,
            ("and" | "or", types) if types.iter().all(|ty| *ty == Bool) => Bool,
            ("==" | "!=", [a, b]) if a == b => Bool,
            ("ite", [Bool, a, b]) if a == b => *a,
            _ => {
                return Err(validation(
                    "unsupported or ill-typed function_case operation",
                ))
            }
        };
        if op == "mod"
            && !matches!(&self.nodes[args[1]].folded,
            Some(Atom::Integer(d)) if d.sign() == Sign::Plus)
        {
            return Err(validation(
                "function_case mod requires a positive constant divisor",
            ));
        }
        let operands = args
            .iter()
            .map(|&id| self.nodes[id].folded.as_ref())
            .collect::<Option<Vec<_>>>();
        let folded = operands.map(|values| fold(op, &values)).transpose()?;
        let id = self.push(sort, folded, Some(render(op, args)))?;
        self.edges += args.len();
        Ok(id)
    }

    pub(super) fn query(&self, goal: Id) -> Result<String> {
        if self.node(goal)?.sort != Sort::Bool {
            return Err(validation("function_case goal must be Boolean"));
        }
        Ok(format!("{}(assert (not t{goal}))\n", self.script))
    }

    // Folded integers have at most MAX_BITS bits. Count the complete trace
    // before allocating it, including zero's empty magnitude and the final bit.
    pub(super) fn trace(&self, goal: Id, query_hash: &str) -> Result<Option<Trace>> {
        if query_hash.len() != 64
            || !query_hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(validation("invalid function_case query hash"));
        }
        if !self.check(goal)? {
            return Ok(None);
        }
        let mut size = HEADER_BYTES + 1;
        for node in &self.nodes {
            size += match &node.folded {
                Some(Atom::Boolean(_)) => 1,
                Some(Atom::Integer(n)) => 3 + n.bits().div_ceil(8) as usize,
                None => return Err(validation("incomplete function_case valuation")),
            };
        }
        let payload = (size <= MAX_PAYLOAD).then(|| self.encode(goal, query_hash, size)).transpose()?;
        Ok(Some(Trace { size, payload }))
    }

    /// Canonical closed valuation for the current DAG, never a stored verdict.
    /// Replay regenerates the formula and compares the entire certificate.
    /// Header: 64 ASCII hex bytes for the contextual query hash, SHA-256 of
    /// the exact negated SMT query, then big-endian u16 goal and node count.
    /// In node order, false/true are 0/1. Integers are 2 (nonnegative) or 3
    /// (negative), a big-endian u16 byte count and unsigned big-endian
    /// magnitude (empty for zero). The last byte evaluates the asserted
    /// negation and must be false for a proof of the original goal.
    fn encode(&self, goal: Id, query_hash: &str, size: usize) -> Result<Vec<u8>> {
        let mut payload = Vec::with_capacity(size);
        payload.extend_from_slice(query_hash.as_bytes());
        payload.extend_from_slice(&Sha256::digest(self.query(goal)?.as_bytes()));
        payload.extend_from_slice(&u16::try_from(goal).map_err(validation)?.to_be_bytes());
        payload.extend_from_slice(
            &u16::try_from(self.nodes.len())
                .map_err(validation)?
                .to_be_bytes(),
        );
        for node in &self.nodes {
            match &node.folded {
                Some(Atom::Boolean(b)) => payload.push(u8::from(*b)),
                Some(Atom::Integer(n)) => {
                    let (sign, mut bytes) = n.to_bytes_be();
                    if sign == Sign::NoSign {
                        bytes.clear();
                    }
                    payload.push(if sign == Sign::Minus { 3 } else { 2 });
                    payload.extend_from_slice(
                        &u16::try_from(bytes.len())
                            .map_err(validation)?
                            .to_be_bytes(),
                    );
                    payload.extend_from_slice(&bytes);
                }
                None => return Err(validation("incomplete function_case valuation")),
            }
        }
        payload.push(0);
        debug_assert_eq!(size, payload.len());
        Ok(payload)
    }

    #[cfg(test)]
    pub(super) fn certificate(&self, goal: Id, query_hash: &str) -> Result<Option<Value>> {
        let Some(trace) = self.trace(goal, query_hash)? else { return Ok(None) };
        trace.measured_certificate(None, None)
    }

    pub(super) fn check(&self, goal: Id) -> Result<bool> {
        if self.symbolic {
            return Err(validation(
                "symbolic diagnostic is not a closed function_case proof",
            ));
        }
        match &self.node(goal)?.folded {
            Some(Atom::Boolean(value)) => Ok(*value),
            _ => Err(validation("function_case goal must be closed and Boolean")),
        }
    }
}

fn fold(op: &str, values: &[&Atom]) -> Result<Atom> {
    use Atom::{Boolean as B, Integer as I};
    Ok(match (op, values) {
        ("+", [I(a), I(b)]) => I(a + b),
        ("-", [I(a), I(b)]) => I(a - b),
        ("*", [I(a), I(b)]) => I(a * b),
        ("negate", [I(a)]) => I(-a),
        ("quotient", [I(a), I(b)]) => I(if b.sign() == Sign::NoSign {
            BigInt::from(0)
        } else {
            a / b
        }),
        ("mod", [I(a), I(b)]) => {
            let r = a % b;
            I(if r.sign() == Sign::Minus { r + b } else { r })
        }
        ("==", [a, b]) => B(a == b),
        ("!=", [a, b]) => B(a != b),
        ("<", [I(a), I(b)]) => B(a < b),
        (">", [I(a), I(b)]) => B(a > b),
        ("<=", [I(a), I(b)]) => B(a <= b),
        (">=", [I(a), I(b)]) => B(a >= b),
        ("not", [B(a)]) => B(!a),
        ("and", args) => B(args.iter().all(|x| **x == B(true))),
        ("or", args) => B(args.iter().any(|x| **x == B(true))),
        ("ite", [B(c), a, b]) => {
            if *c {
                (**a).clone()
            } else {
                (**b).clone()
            }
        }
        _ => return Err(validation("unsupported closed function_case operation")),
    })
}

// Only typed, whitelisted operations and numeric node IDs reach this renderer.
fn render(op: &str, args: &[Id]) -> String {
    match (op, args) {
        ("and", []) => "true".into(),
        ("or", []) => "false".into(),
        ("and" | "or", [a]) => format!("t{a}"),
        ("quotient", [a, b]) => {
            // SMT div rounds differently on negative integers. Divide absolute
            // magnitudes before restoring the sign and totalize division by zero.
            format!("(ite (= t{b} 0) 0 (let ((q (div (ite (< t{a} 0) (- t{a}) t{a}) (ite (< t{b} 0) (- t{b}) t{b})))) (ite (= (< t{a} 0) (< t{b} 0)) q (- q))))")
        }
        _ => {
            let name = match op {
                "==" => "=",
                "!=" => "distinct",
                "negate" => "-",
                _ => op,
            };
            let mut expr = format!("({name}");
            for id in args {
                write!(expr, " t{id}").unwrap();
            }
            expr.push(')');
            expr
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signed_quotients_and_positive_moduli_have_distinct_rounding_rules() -> Result<()> {
        let mut t = Terms::default();
        for a in -8i64..=8 {
            for b in -3i64..=3 {
                let x = t.literal(&json!(a))?;
                let y = t.literal(&json!(b))?;
                let quotient = t.op("quotient", &[x, y])?;
                let expected = t.literal(&json!(a.checked_div(b).unwrap_or(0)))?;
                let equal = t.op("==", &[quotient, expected])?;
                assert!(t.check(equal)?);
                if b > 0 {
                    let modulus = t.op("mod", &[x, y])?;
                    let expected = t.literal(&json!(a.rem_euclid(b)))?;
                    let equal = t.op("==", &[modulus, expected])?;
                    assert!(t.check(equal)?);
                } else {
                    assert!(t.op("mod", &[x, y]).is_err());
                }
            }
        }
        Ok(())
    }

    #[test]
    fn shared_terms_keep_exact_values_and_render_the_unfolded_goal() -> Result<()> {
        let mut t = Terms::default();
        let max = t.literal(&json!(u64::MAX))?;
        let one = t.literal(&json!(1))?;
        let wide = t.op("+", &[max, one])?;
        let square = t.op("*", &[wide, wide])?;
        let expected = t.literal(&json!("340282366920938463463374607431768211456"))?;
        let same = t.op("==", &[square, expected])?;
        let different = t.op("!=", &[square, expected])?;
        let selected = t.op("ite", &[same, wide, one])?;
        let larger = t.op(">", &[selected, max])?;
        let goal = t.op("and", &[same, larger])?;
        assert!(t.check(goal)?);
        assert!(!t.check(different)?);
        let script = t.query(goal)?;
        assert_eq!(script.matches("(+ t0 t1)").count(), 1);
        assert!(script.contains("(* t2 t2)"));
        assert!(script.ends_with(&format!("(assert (not t{goal}))\n")));
        assert!(!script.contains("check-sat"));
        Ok(())
    }

    #[test]
    fn reject_open_proofs_ill_typed_operations_and_invalid_references() -> Result<()> {
        let mut t = Terms::default();
        let yes = t.op("and", &[])?;
        let no = t.op("or", &[])?;
        assert!(t.check(yes)?);
        assert!(!t.check(no)?);
        let zero = t.literal(&json!(0))?;
        for bad in [
            json!("0) (assert false)"),
            json!("1_1"),
            json!(0.5),
            json!(null),
        ] {
            assert!(t.literal(&bad).is_err());
        }
        assert!(t.check(zero).is_err());
        assert!(t.query(zero).is_err());
        assert!(t.op("ite", &[yes, no, zero]).is_err());
        assert!(t.op("==", &[zero, yes]).is_err());
        assert!(t.op("+", &[zero]).is_err());
        assert!(t.op("not", &[usize::MAX]).is_err());
        assert!(t.op("invented", &[]).is_err());
        let result = t.symbol(false)?;
        let eq = t.op("==", &[result, zero])?;
        assert!(t
            .query(eq)?
            .contains(&format!("(declare-const t{result} Int)")));
        assert!(t.symbol(true).is_err());
        assert!(t.check(eq).is_err());
        assert!(t.check(yes).is_err());
        Ok(())
    }

    #[test]
    fn certificate_binds_every_node_the_exact_query_and_its_polarity() -> Result<()> {
        use llmlang_spg::VerificationCertificate;
        let hash = "ab".repeat(32);
        let mut t = Terms::default();
        let x = t.literal(&json!(-256))?;
        let y = t.op("negate", &[x])?;
        let sum = t.op("+", &[x, y])?;
        let negative = t.op("<", &[sum, x])?;
        let goal = t.op("not", &[negative])?;
        let encoded = t.certificate(goal, &hash)?.unwrap();
        assert_eq!(encoded["format"], "llmlang-function-case/v1");
        let cert: VerificationCertificate = serde_json::from_value(encoded.clone()).unwrap();
        let bytes = cert.payload();
        assert_eq!(&bytes[..64], hash.as_bytes());
        let exact = format!("{}(assert (not t4))\n", t.script);
        assert_eq!(&bytes[64..96], &Sha256::digest(exact.as_bytes())[..]);
        assert_ne!(
            &bytes[64..96],
            &Sha256::digest(format!("{}(assert t4)\n", t.script))[..]
        );
        // Goal 4, five nodes. Values -256, 256, 0, false, true, then false for !goal.
        assert_eq!(
            &bytes[96..],
            &[0, 4, 0, 5, 3, 0, 2, 1, 0, 2, 0, 2, 1, 0, 2, 0, 0, 0, 1, 0]
        );
        assert_eq!(t.certificate(goal, &hash)?.as_ref(), Some(&encoded));
        assert_ne!(
            t.certificate(goal, &"cd".repeat(32))?.as_ref(),
            Some(&encoded)
        );
        for offset in [0, 64, 97, 99, 100, 103, 109, 113, bytes.len() - 1] {
            let mut damaged = bytes.to_vec();
            damaged[offset] ^= 1;
            let stored =
                VerificationCertificate::for_local_run("llmlang-function-case/v1", &damaged)
                    .unwrap()
                    .unwrap();
            assert_ne!(t.certificate(goal, &hash)?, Some(json!(stored)));
        }
        Ok(())
    }

    #[test]
    fn certificate_rejects_false_open_or_untyped_goals_and_stale_formulas() -> Result<()> {
        let hash = "a".repeat(64);
        let mut t = Terms::default();
        let x = t.literal(&json!(8))?;
        let no = t.op("<", &[x, x])?;
        let yes = t.op("==", &[x, x])?;
        assert!(t.certificate(x, &hash).is_err());
        assert!(t.certificate(usize::MAX, &hash).is_err());
        assert!(t.certificate(no, &hash)?.is_none());
        assert!(t.certificate(yes, &"A".repeat(64)).is_err());
        assert!(t.certificate(yes, &hash[..63]).is_err());
        let mut other = Terms::default();
        let x = other.literal(&json!(8))?;
        other.op("!=", &[x, x])?;
        let equal = other.op("==", &[x, x])?;
        // Same valuation and goal index, different intermediate operation.
        let proof = t.certificate(yes, &hash)?.unwrap();
        assert_ne!(other.certificate(equal, &hash)?, Some(proof));
        t.symbol(true)?;
        assert!(t.certificate(yes, &hash).is_err());
        Ok(())
    }

    #[test]
    fn certificate_cutoff_includes_header_and_final_negation() -> Result<()> {
        let mut t = Terms::default();
        let hash = "d".repeat(64);
        // 100 bytes of header, 9,898 one-byte valuations, one negation.
        for _ in 0..9_898 {
            t.literal(&json!(true))?;
        }
        let cert: llmlang_spg::VerificationCertificate =
            serde_json::from_value(t.certificate(9_897, &hash)?.unwrap()).unwrap();
        assert_eq!(cert.payload().len(), 9_999);
        let next = t.literal(&json!(true))?;
        assert!(t.check(next)?);
        let trace = t.trace(next, &hash)?.unwrap();
        let size = trace.size;
        assert_eq!(size, 10_000);
        let boundary = 6_000_000_000;
        assert!(trace.measured_certificate(Some(boundary), None)?.is_none());
        let proof = trace.measured_certificate(Some(boundary), Some(1))?.unwrap();
        let cert: VerificationCertificate = serde_json::from_value(proof.clone()).unwrap();
        assert_eq!(cert.payload().len(), size);
        let mut bytes = cert.payload().to_vec();
        assert_eq!(trace.replay(&[cert])?, Some(proof));
        *bytes.last_mut().unwrap() = 1;
        let damaged = VerificationCertificate::for_measured_run(FORMAT, &bytes, None, Some(boundary + 1))
            .unwrap().unwrap();
        assert!(trace.replay(&[damaged])?.is_none());
        let last = t.literal(&json!(true))?;
        let trace = t.trace(last, &hash)?.unwrap();
        let size = trace.size;
        assert_eq!(size, 10_001);
        assert!(trace.measured_certificate(Some(boundary + 1), None)?.is_none());
        assert!(trace.measured_certificate(None, Some(boundary + 600_001))?.is_some());
        Ok(())
    }

    #[test]
    fn trace_beyond_record_capacity_keeps_only_the_size() -> Result<()> {
        let mut t = Terms::default();
        let mut n = t.literal(&json!(2))?;
        for _ in 0..11 {
            n = t.op("*", &[n, n])?;
        }
        // 2^2048 takes 257 bytes plus tag and length.
        for _ in 0..4096 {
            n = t.op("negate", &[n])?;
        }
        let goal = t.op("==", &[n, n])?;
        let trace = t.trace(goal, &"d".repeat(64))?.unwrap();
        assert!(trace.size > MAX_PAYLOAD);
        assert!(trace.payload.is_none());
        assert!(trace.measured_certificate(Some(u64::MAX), None)?.is_none());
        Ok(())
    }

    #[test]
    fn cap_decimal_size_arithmetic_growth_and_graph_size() -> Result<()> {
        let mut t = Terms::default();
        assert!(t.literal(&json!("1".repeat(1235))).is_err());
        let mut power = t.literal(&json!(2))?;
        for _ in 0..11 {
            power = t.op("*", &[power, power])?;
        }
        assert!(t.op("*", &[power, power]).is_err());
        let yes = t.literal(&json!(true))?;
        assert!(t.op("and", &vec![yes; MAX_EDGES + 1]).is_err());
        for _ in t.nodes.len()..MAX_NODES {
            t.op("not", &[yes])?;
        }
        assert!(t.op("not", &[yes]).is_err());
        Ok(())
    }
}
