//! Complete valuations after conservative simplification of generated integer
//! sequence queries. Only a freshly lowered wire may enter the checker.
//! A ground predicate that does not reduce is a free Boolean atom. This
//! over-approximates the integer models, even for dependent predicates.
pub(crate) mod closed;
pub(crate) mod lookup;
mod cuts;
mod ground;
#[cfg(any(test, any()))]
pub(crate) use ground::segments::{words as frame_words, Byte as FrameByte};
use std::collections::{BTreeMap, BTreeSet};

type Id = usize;
const F: Id = 0;
const T: Id = 1;

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug)]
enum Node {
    Bool(bool),
    Number(i128),
    Symbol(String, bool),
    Call(String, Vec<Id>),
    Not(Id),
    And(Vec<Id>),
    Equal(Id, Id),
    Less(Id, Id),
    Choice(Id, Id, Id),
}

#[derive(Default)]
struct Terms {
    nodes: Vec<Node>,
    ids: BTreeMap<Node, Id>,
    bindings: BTreeMap<String, Id>,
    functions: BTreeSet<String>,
    fuel: usize,
    extended: bool,
    closed_record: bool,
    copy_lookup: bool,
    depths: Option<Vec<u8>>,
}

use Node::*;
impl Terms {
    fn intern(&mut self, node: Node) -> Option<Id> {
        let cost = match &node {
            And(xs) | Call(_, xs) => xs.len() + 1,
            _ => 1,
        };
        self.fuel = self.fuel.checked_sub(cost)?;
        let id = self.nodes.len();
        if id >= 8192 {
            return None;
        }
        let index = *self.ids.entry(node.clone()).or_insert(id);
        if id == index {
            // Bound expanded DAG depth as well as the syntax depth in
            // the parameterized grammar. Earlier formats are unchanged.
            if let Some(depths) = &mut self.depths {
                let max = match &node {
                    Choice(c, x, y) => depths[*c].max(depths[*x]).max(depths[*y]),
                    Equal(x, y) | Less(x, y) => depths[*x].max(depths[*y]),
                    Not(x) => depths[*x],
                    Call(_, xs) | And(xs) => xs.iter().map(|&x| depths[x]).max().unwrap_or(0),
                    _ => 0,
                };
                if max >= 64 {
                    return None;
                }
                depths.push(max + 1);
            }
            self.nodes.push(node)
        }
        Some(index)
    }

    fn boolean(&self, x: Id) -> bool {
        match self.nodes[x] {
            Number(_) | Call(..) | Symbol(_, false) => false,
            Choice(_, a, _) => self.boolean(a),
            _ => true,
        }
    }

    fn not(&mut self, x: Id) -> Option<Id> {
        match self.nodes[x] {
            Bool(b) => Some(usize::from(!b)),
            Not(y) => Some(y),
            _ => self.intern(Not(x)),
        }
    }

    fn and(&mut self, xs: &[Id]) -> Option<Id> {
        if xs.contains(&F) {
            return Some(F);
        }
        let mut group = BTreeSet::new();
        for &x in xs {
            match &self.nodes[x] {
                And(ys) => {
                    self.fuel = self.fuel.checked_sub(ys.len())?;
                    group.extend(ys.iter().copied());
                }
                Bool(true) => (),
                _ => {
                    group.insert(x);
                }
            }
        }
        if group
            .iter()
            .any(|&x| matches!(self.nodes[x],Not(y) if group.contains(&y)))
        {
            return Some(F);
        }
        match group.len() {
            0 => Some(T),
            1 => group.first().copied(),
            _ => self.intern(And(group.into_iter().collect())),
        }
    }

    fn or(&mut self, xs: &[Id]) -> Option<Id> {
        let negated = xs
            .iter()
            .map(|&x| self.not(x))
            .collect::<Option<Vec<_>>>()?;
        let all = self.and(&negated)?;
        self.not(all)
    }

    fn choice(&mut self, c: Id, a: Id, b: Id) -> Option<Id> {
        if a == b || c == T {
            return Some(a);
        }
        if c == F {
            return Some(b);
        }
        if self.boolean(a) {
            let nc = self.not(c)?;
            let yes = self.and(&[c, a])?;
            let no = self.and(&[nc, b])?;
            return self.or(&[yes, no]);
        }
        self.intern(Choice(c, a, b))
    }

    fn equal(&mut self, a: Id, b: Id) -> Option<Id> {
        self.fuel = self.fuel.checked_sub(1)?;
        if a == b {
            return Some(T);
        }
        if self.boolean(a) {
            let nb = self.not(b)?;
            return self.choice(a, b, nb);
        }
        if let (Number(x), Number(y)) = (&self.nodes[a], &self.nodes[b]) {
            return Some(usize::from(x == y));
        }
        for (x, y) in [(a, b), (b, a)] {
            if let Choice(c, left, right) = self.nodes[x] {
                let yes = self.equal(left, y)?;
                let no = self.equal(right, y)?;
                return self.choice(c, yes, no);
            }
        }
        // Zero is a common boundary in exit and length tests. Express its
        // equality via the same strict comparisons used by range premises.
        if matches!(self.nodes[a], Number(0)) || matches!(self.nodes[b], Number(0)) {
            let x = self.less(a, b)?;
            let y = self.less(b, a)?;
            let neq = self.or(&[x, y])?;
            return self.not(neq);
        }
        self.intern(Equal(a.min(b), a.max(b)))
    }

    fn less(&mut self, a: Id, b: Id) -> Option<Id> {
        if a == b {
            return Some(F);
        }
        // The copy model compares an index with a conditional end.
        // Split only in this additional grammar, keeping earlier proof
        // encodings stable. Both comparisons must type-check and fit.
        if self.copy_lookup {
            self.fuel = self.fuel.checked_sub(1)?;
            if let Choice(c, left, right) = self.nodes[b] {
                let yes = self.less(a, left)?;
                let no = self.less(a, right)?;
                return self.choice(c, yes, no);
            }
        }
        if let Number(y) = self.nodes[b] {
            if let Number(x) = self.nodes[a] {
                return Some(usize::from(x < y));
            }
            // Over integers x < y iff !(y-1 < x).
            let pred = self.intern(Number(y.checked_sub(1)?))?;
            let lower = self.intern(Less(pred, a))?;
            return self.not(lower);
        }
        // a < x+1 over mathematical integers iff !(x < a).
        if let Call(op, args) = &self.nodes[b] {
            if op == "+" {
                for i in 0..2 {
                    if matches!(self.nodes[args[i]], Number(1)) {
                        let lt = self.less(args[1 - i], a)?;
                        return self.not(lt);
                    }
                }
            }
        }
        self.intern(Less(a, b))
    }

    fn apply(&mut self, op: &str, xs: &[Id]) -> Option<Id> {
        let ints = xs.iter().all(|&x| !self.boolean(x));
        let bools = xs.iter().all(|&x| self.boolean(x));
        match (op, xs) {
            ("not", [x]) if bools => self.not(*x),
            ("and", _) if bools && !xs.is_empty() => self.and(xs),
            ("or", _) if bools && !xs.is_empty() => self.or(xs),
            ("=>", [x, y]) if bools => {
                let n = self.not(*x)?;
                self.or(&[n, *y])
            }
            ("ite", [c, x, y]) if self.boolean(*c) && self.boolean(*x) == self.boolean(*y) => {
                self.choice(*c, *x, *y)
            }
            ("=", [x, y]) if bools || ints => self.equal(*x, *y),
            ("distinct", _) if (bools || ints) && (2..=8).contains(&xs.len()) => {
                let mut pairs = Vec::new();
                for (i, &x) in xs.iter().enumerate() {
                    for &y in &xs[..i] {
                        let eq = self.equal(x, y)?;
                        pairs.push(self.not(eq)?);
                    }
                }
                self.and(&pairs)
            }
            ("<=", [l, x, h]) if ints => {
                if let (Number(lo), Number(hi)) = (&self.nodes[*l], &self.nodes[*h]) {
                    let (lo, hi) = (*lo, *hi);
                    if (0..=3).contains(&hi.checked_sub(lo)?) {
                        let mut cases = Vec::new();
                        for n in lo..=hi {
                            let k = self.intern(Number(n))?;
                            cases.push(self.equal(*x, k)?);
                        }
                        return self.or(&cases);
                    }
                }
                let a = self.less(*x, *l)?;
                let b = self.less(*h, *x)?;
                let bad = self.or(&[a, b])?;
                self.not(bad)
            }
            ("<" | ">" | "<=" | ">=", [x, y]) if ints => {
                let lt = if matches!(op, "<" | ">=") {
                    self.less(*x, *y)?
                } else {
                    self.less(*y, *x)?
                };
                if op.ends_with('=') {
                    self.not(lt)
                } else {
                    Some(lt)
                }
            }
            ("+" | "-", [a, b, c]) if self.extended && ints => {
                let first = self.apply(op, &[*a, *b])?;
                self.apply(op, &[first, *c])
            }
            ("<" | "<=", [a, b, c, d]) if self.extended && ints => {
                let x = self.apply(op, &[*a, *b])?;
                let y = self.apply(op, &[*b, *c])?;
                let z = self.apply(op, &[*c, *d])?;
                self.and(&[x, y, z])
            }
            ("<", [a, b, c]) if self.extended && ints => {
                let x = self.less(*a, *b)?;
                let y = self.less(*b, *c)?;
                self.and(&[x, y])
            }
            ("+" | "*", [x, y]) if ints => {
                if let (Number(a), Number(b)) = (&self.nodes[*x], &self.nodes[*y]) {
                    let n = if op == "+" {
                        a.checked_add(*b)?
                    } else {
                        a.checked_mul(*b)?
                    };
                    return self.intern(Number(n));
                }
                self.intern(Call(op.into(), vec![*x.min(y), *x.max(y)]))
            }
            ("mod", [x, m]) if ints && matches!(self.nodes[*m],Number(n) if n>0) => {
                if matches!(&self.nodes[*x],Call(inner,args) if inner=="mod" && args[1]==*m) {
                    return Some(*x);
                }
                self.intern(Call(op.into(), xs.to_vec()))
            }
            ("-", [x]) if self.closed_record && ints => {
                let Number(n) = self.nodes[*x] else {
                    return None;
                };
                self.intern(Number(n.checked_neg()?))
            }
            ("-", [x, y]) if self.closed_record && ints => {
                let (Number(a), Number(b)) = (&self.nodes[*x], &self.nodes[*y]) else {
                    return None;
                };
                self.intern(Number(a.checked_sub(*b)?))
            }
            ("-" | "div", [_, _]) if ints => self.intern(Call(op.into(), xs.to_vec())),
            (_, [_]) if ints && self.functions.contains(op) => {
                self.intern(Call(op.into(), xs.to_vec()))
            }
            _ => None,
        }
    }

    fn term(
        &mut self,
        t: &mut std::iter::Peekable<std::str::SplitAsciiWhitespace<'_>>,
        depth: usize,
    ) -> Option<Id> {
        if depth > 64 {
            return None;
        }
        match t.next()? {
            "(" => {
                let op = t.next()?;
                if self.closed_record && !matches!(op, "+" | "-" | "*" | "=" | "<=" | "and" | "not")
                {
                    return None;
                }
                if self.extended && op == "let" {
                    // Only the single non-shadowing local used by the index emitter.
                    if [t.next()?, t.next()?, t.next()?] != ["(", "(", "next"]
                        || self.bindings.contains_key("next")
                    {
                        return None;
                    }
                    let value = self.term(t, depth + 1)?;
                    if [t.next()?, t.next()?] != [")", ")"] {
                        return None;
                    }
                    self.bindings.insert("next".into(), value);
                    let body = self.term(t, depth + 1)?;
                    self.bindings.remove("next");
                    return (t.next()? == ")").then_some(body);
                }
                let mut args = Vec::new();
                while *t.peek()? != ")" {
                    if args.len() >= 256 {
                        return None;
                    }
                    args.push(self.term(t, depth + 1)?);
                }
                t.next()?;
                self.apply(op, &args)
            }
            "true" => Some(T),
            "false" => Some(F),
            name => {
                if let Some(&id) = self.bindings.get(name) {
                    return Some(id);
                }
                if self.closed_record && name.starts_with('-') {
                    return None;
                }
                let n = if self.extended && !name.starts_with('-') {
                    i128::from(name.parse::<u64>().ok()?)
                } else {
                    i128::from(name.parse::<i64>().ok()?)
                };
                if n.to_string() != name {
                    return None;
                }
                self.intern(Number(n))
            }
        }
    }

    fn parse(wire: &str) -> Option<(Self, Vec<Id>)> {
        Self::parse_mode(wire, false)
    }

    fn parse_mode(wire: &str, extended: bool) -> Option<(Self, Vec<Id>)> {
        Self::parse_scoped(wire, extended, false)
    }

    fn parse_scoped(wire: &str, extended: bool, closed_record: bool) -> Option<(Self, Vec<Id>)> {
        if wire.len() > 16384 || !wire.is_ascii() {
            return None;
        }
        let text = wire.replace('(', " ( ").replace(')', " ) ");
        let mut t = text.split_ascii_whitespace().peekable();
        let mut pool = Self {
            fuel: 65536,
            extended,
            closed_record,
            depths: closed_record.then(Vec::new),
            ..Self::default()
        };
        pool.intern(Bool(false))?;
        pool.intern(Bool(true))?;
        let mut assertions = Vec::new();
        let mut aliases = 0;
        while t.peek().is_some() {
            if t.next()? != "(" {
                return None;
            }
            match t.next()? {
                "assert" => {
                    let x = pool.term(&mut t, 0)?;
                    if !pool.boolean(x) || assertions.len() == 255 {
                        return None;
                    }
                    assertions.push(x)
                }
                decl @ ("declare-const" | "declare-fun" | "define-fun") => {
                    let name = t.next()?;
                    if closed_record && (decl != "define-fun" || !assertions.is_empty()) {
                        return None;
                    }
                    let limit = if closed_record && name.starts_with("component_") {
                        80
                    } else {
                        64
                    };
                    if name.len() > limit
                        || !name.as_bytes().first()?.is_ascii_alphabetic()
                        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                        || matches!(
                            name,
                            "true"
                                | "false"
                                | "Int"
                                | "Bool"
                                | "div"
                                | "mod"
                                | "and"
                                | "or"
                                | "not"
                                | "ite"
                                | "distinct"
                                | "let"
                                | "forall"
                                | "exists"
                                | "as"
                                | "match"
                                | "par"
                        )
                        || pool.bindings.contains_key(name)
                        || pool.functions.contains(name)
                    {
                        return None;
                    }
                    if decl != "declare-fun" {
                        if decl == "define-fun" {
                            aliases += 1;
                            if !extended
                                || aliases > (if closed_record { 96 } else { 8 })
                                || t.next()? != "("
                                || t.next()? != ")"
                            {
                                return None;
                            }
                        }
                        let sort = match t.next()? {
                            "Int" => false,
                            "Bool" => true,
                            _ => return None,
                        };
                        if closed_record && sort {
                            return None;
                        }
                        let id = if decl == "define-fun" {
                            let value = pool.term(&mut t, 48)?;
                            if pool.boolean(value) != sort {
                                return None;
                            }
                            value
                        } else {
                            pool.intern(Symbol(name.into(), sort))?
                        };
                        pool.bindings.insert(name.into(), id);
                    } else {
                        let copy = extended && matches!(name, "before" | "source");
                        let indexed = name
                            .strip_prefix("at")
                            .is_some_and(|rest| rest.bytes().all(|x| x.is_ascii_digit()));
                        if !(indexed || copy)
                            || [t.next()?, t.next()?, t.next()?, t.next()?]
                                != ["(", "Int", ")", "Int"]
                        {
                            return None;
                        }
                        pool.copy_lookup |= copy;
                        pool.functions.insert(name.into());
                    }
                }
                _ => return None,
            }
            if t.next()? != ")" {
                return None;
            }
        }
        // Each of these three claims follows from the complete current
        // input. Refuting even one suffices. The first assertion often
        // supplies a length bound. Other bounds can exceed the atom cap.
        if closed_record
            && (aliases == 0
                || assertions.len() != 1
                || !matches!(pool.nodes[assertions[0]], Bool(_)))
        {
            return None;
        }
        let goal = *assertions.last()?;
        if closed_record {
            return Some((pool, vec![goal]));
        }
        let bounded = pool.and(&[assertions[0], goal])?;
        let all = pool.and(&assertions)?;
        Some((pool, vec![goal, bounded, all]))
    }

    // Number only the residual predicates reachable from the selected
    // assertion. Interned terms form a DAG in strictly increasing ID order.
    fn plan(&self, root: Id) -> Option<(Vec<Id>, usize)> {
        let mut used = vec![false; root + 1];
        used[root] = true;
        let mut atoms = 0;
        let mut plan = Vec::new();
        for i in (0..=root).rev() {
            if !used[i] {
                continue;
            }
            plan.push(i);
            match &self.nodes[i] {
                Bool(_) => (),
                Not(x) => used[*x] = true,
                And(xs) => {
                    for &x in xs {
                        used[x] = true
                    }
                }
                Less(..) | Equal(..) | Symbol(_, true) => {
                    atoms += 1;
                    if atoms > 8 {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        plan.reverse();
        Some((plan, 1 << atoms))
    }

    fn evaluate(&self, plan: &[Id], mask: usize, values: &mut [bool]) {
        let mut bit = 1;
        for &x in plan {
            values[x] = match &self.nodes[x] {
                Bool(b) => *b,
                Not(y) => !values[*y],
                And(ys) => ys.iter().all(|&y| values[y]),
                _ => {
                    let b = mask & bit != 0;
                    bit <<= 1;
                    b
                }
            }
        }
    }

    fn parts(&self, id: Id) -> &[Id] {
        match &self.nodes[id] {
            And(xs) => xs,
            _ => std::slice::from_ref(&self.ids[&self.nodes[id]]),
        }
    }

    fn issue(&self, assertions: &[Id]) -> Option<Vec<u8>> {
        for (index, &root) in assertions.iter().enumerate() {
            let Some((plan, count)) = self.plan(root) else {
                continue;
            };
            let mut values = vec![false; root + 1];
            let mut proof = vec![index as u8];
            for mask in 0..count {
                self.evaluate(&plan, mask, &mut values);
                let Some(&witness) = self.parts(root).iter().find(|&&x| !values[x]) else {
                    break;
                };
                proof.extend((witness as u16).to_le_bytes());
            }
            if proof.len() == 1 + 2 * count {
                return Some(proof);
            }
        }
        None
    }

    fn check(&self, assertions: &[Id], proof: &[u8]) -> Option<()> {
        let (&index, bytes) = proof.split_first()?;
        let root = *assertions.get(usize::from(index))?;
        let (plan, count) = self.plan(root)?;
        if bytes.len() != 2 * count {
            return None;
        }
        let mut values = vec![false; root + 1];
        for (mask, pair) in bytes.chunks_exact(2).enumerate() {
            let witness = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            if !self.parts(root).contains(&witness) {
                return None;
            }
            self.evaluate(&plan, mask, &mut values);
            if values[witness] {
                return None;
            }
        }
        Some(())
    }
}

pub(super) const FRAGMENTS: &str = "llmlang-sequence-fragments/v1";
pub(super) const FORMAT: &str = "llmlang-sequence-valuation/v1";
use crate::proof_metrics::Metrics;
use llmlang_spg::VerificationCertificate;
use serde_json::{json, Value};

// The common sequence key binds the full current wire and language. One
// claim byte follows the key, then a little-endian false conjunct ID for
// each assignment, in increasing mask order. IDs refer to the checker's
// own interned terms. No term or rule comes from the package.
fn checked(wire: &str, key: &str, payload: &[u8]) -> Option<()> {
    let proof = payload.strip_prefix(key.as_bytes())?;
    let (pool, claims) = Terms::parse(wire)?;
    pool.check(&claims, proof)
}

fn annotate(
    key: &str,
    certificate: &VerificationCertificate,
    source: &str,
    fragments: bool,
    check: &mut Value,
) {
    check["checked_certificate"] = json!(certificate);
    describe(key, source, fragments, check);
}

fn describe(key: &str, source: &str, fragments: bool, check: &mut Value) {
    let (format, checker) = if fragments {
        (FRAGMENTS, "native-sequence-fragments/v1")
    } else {
        (FORMAT, "native-sequence-valuation/v1")
    };
    check["certificate_evidence"] = json!({
        "query_digest": key, "source": source,
        "tools":{"format":format,"checker":checker}
    });
}

pub(super) fn replay(
    wire: &str,
    key: &str,
    certificate: &VerificationCertificate,
    fragments: bool,
    check: &mut Value,
) -> bool {
    let valid = if fragments {
        certificate
            .payload()
            .strip_prefix(key.as_bytes())
            .and_then(|proof| cuts::verify(wire, proof))
    } else {
        checked(wire, key, certificate.payload())
    };
    if valid.is_none() {
        return false;
    }
    annotate(key, certificate, "replayed", fragments, check);
    true
}

pub(super) fn record(wire: &str, key: &str, check: &mut Value, has_history: bool) {
    let start = crate::proof_metrics::thread_cpu_ns();
    let previous = Terms::parse(wire).and_then(|(pool, claims)| pool.issue(&claims));
    let fragments = previous.is_none();
    // A standalone dependency check embeds its whole result in the
    // verification context hash. It has no owner history to publish to.
    // Preserve the previous evidence there, including earlier formats.
    let issue = if has_history {
        cuts::certificate
    } else {
        cuts::legacy_certificate
    };
    let Some(proof) = previous.or_else(|| issue(wire)) else {
        return;
    };
    let mut payload = key.as_bytes().to_vec();
    payload.extend(&proof);
    let cpu_ns = crate::proof_metrics::elapsed(start);
    let format = if fragments {
        if cuts::verify(wire, &proof).is_none() {
            return;
        }
        FRAGMENTS
    } else {
        if checked(wire, key, &payload).is_none() {
            return;
        }
        FORMAT
    };
    // Record the complete verified payload before the inline storage limit.
    // Embedded jobs retain their byte-stable result for dependency hashing.
    if has_history {
        crate::proof_metrics::certificate(check, payload.len(), cpu_ns);
    }
    if let Ok(Some(certificate)) = Metrics::from_check(check).inline(format, &payload) {
        annotate(key, &certificate, "generated", fragments, check);
    } else if has_history {
        // The checker contributes to the toolchain digest even when the
        // writer omits the payload. Time only affects payload retention.
        describe(key, "generated", fragments, check);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proof(wire: &str) -> Option<Vec<u8>> {
        let (pool, claims) = Terms::parse(wire)?;
        pool.issue(&claims)
    }

    #[test]
    fn oversized_sequence_generation_uses_cpu_budget_and_replays_checked_bytes() {
        // Eight independent splits yield 256 branches. Each branch has
        // a strict cycle of 11 inequalities, requiring ten cut steps.
        let mut wire = String::new();
        for i in 0..11 {
            wire.push_str(&format!("(declare-const x{i} Int)"));
        }
        for i in 0..16 {
            wire.push_str(&format!("(declare-const b{i} Bool)"));
        }
        wire.push_str("(assert (and ");
        for i in 0..11 {
            wire.push_str(&format!("(< x{i} x{})", (i + 1) % 11));
        }
        for i in 0..8 {
            wire.push_str(&format!("(or b{i} b{})", i + 8));
        }
        wire.push_str("))");
        let key = crate::boolean_certificates::key(&json!({}), &wire).unwrap();
        let size = key.len() + cuts::certificate(&wire).unwrap().len();
        assert!(size >= 10_000);
        let mut report = json!({});
        record(&wire, &key, &mut report, true);
        assert!(report.get("checked_certificate").is_none());
        assert_eq!(report["certificate_size_bytes"], size.to_string());
        assert!(report["certificate_cpu_ns"].as_str().unwrap().parse::<u64>().is_ok());
        assert!(report.get("solver_cpu_ns").is_none());

        // Supply solver CPU directly to keep the test independent of solver speed.
        let solver_ns = size as u64 * 600_000 + 1;
        let mut costly = json!({"solver_cpu_ns": solver_ns.to_string()});
        record(&wire, &key, &mut costly, true);
        assert_eq!(costly["certificate_size_bytes"], report["certificate_size_bytes"]);
        assert_eq!(report["certificate_evidence"]["source"], "generated");
        assert_eq!(report["certificate_evidence"], costly["certificate_evidence"]);
        let cert: VerificationCertificate =
            serde_json::from_value(costly["checked_certificate"].clone()).unwrap();
        assert_eq!(cert.payload().len(), size);
        let mut replayed = json!({});
        assert!(replay(&wire, &key, &cert, true, &mut replayed));
        assert_eq!(replayed["checked_certificate"], costly["checked_certificate"]);
        assert_eq!(replayed["certificate_evidence"]["source"], "replayed");
        assert!(replayed.get("solver_cpu_ns").is_none());
        assert!(replayed.get("certificate_cpu_ns").is_none());
        // Even with a matching key the cuts must refute the current query.
        let changed = wire.replace("(< x10 x0)", "(< x0 x10)");
        assert!(!replay(&changed, &key, &cert, true, &mut json!({})));

        // The same work in a standalone dependency cannot affect its hash.
        let mut embedded = json!({});
        record(&wire, &key, &mut embedded, false);
        assert_eq!(embedded, json!({}));
    }

    #[test]
    fn witnesses_are_bound_to_the_current_claim_and_every_mask() {
        // Not a syntactic contradiction. Each assignment refutes a different
        // conjunct. Reachable Boolean atoms stand for exact integer tests.
        let wire = "(declare-const x Int)(declare-const y Int)
            (assert (and (or (< x y) (> x y)) (not (< x y)) (not (> x y))))";
        let key = super::super::boolean_certificates::key(&json!({}), wire).unwrap();
        let mut payload = key.as_bytes().to_vec();
        payload.extend(proof(wire).unwrap());
        assert_eq!(payload.len(), 64 + 1 + 2 * 4);
        assert!(checked(wire, &key, &payload).is_some());
        assert!(checked(wire, &"a".repeat(64), &payload).is_none());
        for i in 64..payload.len() {
            let mut changed = payload.clone();
            changed[i] = 255;
            assert!(checked(wire, &key, &changed).is_none());
        }
        assert!(checked(wire, &key, &payload[..payload.len() - 2]).is_none());
        let mut extra = payload.clone();
        extra.extend([0, 0]);
        assert!(checked(wire, &key, &extra).is_none());
        let mut forged = payload.clone();
        forged.copy_within(65..67, 67);
        assert!(checked(wire, &key, &forged).is_none());
        let weaker = wire.replace("(not (> x y))", "true");
        assert!(proof(&weaker).is_none());
        assert!(checked(&weaker, &key, &payload).is_none());
    }

    #[test]
    fn identities_have_satisfiable_neighbours() {
        for (valid, from, to) in [
            (
                "(distinct (at0 (+ x 1)) (at0 (+ 1 x)))",
                "at0 (+ 1",
                "at1 (+ 1",
            ),
            ("(distinct (* 3 x) (* x 3))", "x 3", "x 2"),
            (
                "(distinct (mod (mod x (+ 1 255)) 256) (mod x 256))",
                "255",
                "254",
            ),
            (
                "(distinct (<= 1 x 3) (or (= x 1) (= x 2) (= x 3)))",
                "1 x 3",
                "1 x 4",
            ),
            ("(distinct (> x 3) (>= x 4))", ">= x 4", ">= x 5"),
            ("(and (< x y) (> (+ x 1) y))", "x 1", "x 2"),
            (
                "(distinct (ite (< x y) 1 0) (ite (> y x) 1 0))",
                "> y x",
                ">= y x",
            ),
            ("(distinct 2 0 2)", "0 2", "0 3"),
            ("(and (>= x 0) (not (> x 0)) (distinct x 0))", "x 0", "x -1"),
        ] {
            let wire = format!(
                "(declare-const x Int)(declare-const y Int)
                (declare-fun at0 (Int) Int)(declare-fun at1 (Int) Int)(assert {valid})"
            );
            let witness = proof(&wire).expect(valid);
            let changed = wire.replacen(from, to, 1);
            let (pool, claims) = Terms::parse(&changed).unwrap();
            assert!(pool.issue(&claims).is_none(), "{changed}");
            assert!(pool.check(&claims, &witness).is_none(), "{changed}");
        }
    }

    #[test]
    fn unsupported_or_badly_typed_wires_get_no_evidence() {
        for wire in [
            "(declare-const x Real)(assert false)",
            "(declare-const x Int)(declare-const x Bool)(assert false)",
            "(declare-const x Int)(assert (not x))",
            "(assert (distinct (ite true 1 false) 1))",
            "(assert (distinct (at0 1) (at0 1)))",
            "(assert (= (mod 5 0) 1))",
            "(assert (<= 0 1 2 3))",
            "(assert (= 1 true))",
            "(assert (= 01 0))",
            "(assert false)(pop 1)",
            "(assert (forall ((x Int)) false))",
            "(assert (let ((x false)) x))",
            "(assert (= 0 (* 8 (* 9223372036854775807 9223372036854775807))))",
        ] {
            assert!(Terms::parse(wire).is_none(), "{wire}")
        }
        let deep = format!("(assert {}false{})", "(not ".repeat(66), ")".repeat(66));
        assert!(Terms::parse(&deep).is_none());
        let mut wire = String::new();
        for i in 0..9 {
            wire.push_str(&format!("(declare-const a{i} Bool)"));
        }
        wire.push_str(
            "(assert (and (or a0 a1 a2 a3 a4 a5 a6 a7 a8) (not a0) (not a1)
            (not a2) (not a3) (not a4) (not a5) (not a6) (not a7) (not a8)))",
        );
        assert!(proof(&wire).is_none());
    }
}
