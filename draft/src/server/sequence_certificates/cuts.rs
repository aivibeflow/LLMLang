//! Integer inequalities over opaque terms. Issuance searches for an
//! elimination order. Replay checks only the submitted pairs and pivots.
mod traversal;
use super::{Id, Node::*, Terms};
use std::collections::{BTreeMap, BTreeSet};

// sum(coeff[i] * x[i]) <= rhs. Unrecognized terms get independent integer
// variables. Quotients are fresh variables indexed by their term + 8192.
#[derive(Clone, Default, Eq, PartialEq, Ord, PartialOrd, Debug)]
struct Row {
    coeff: BTreeMap<Id, i128>,
    rhs: i128,
}

fn gcd(mut x: i128, mut y: i128) -> i128 {
    while y != 0 {
        (x, y) = (y, x % y);
    }
    x
}

impl Row {
    fn add(&mut self, i: Id, n: i128) -> Option<()> {
        let sum = self.coeff.get(&i).copied().unwrap_or(0).checked_add(n)?;
        if sum == 0 {
            self.coeff.remove(&i);
        } else {
            self.coeff.insert(i, sum);
        }
        (self.coeff.len() <= 32).then_some(())
    }
    fn plus(&mut self, other: &Self, n: i128) -> Option<()> {
        self.rhs = self.rhs.checked_add(other.rhs.checked_mul(n)?)?;
        for (&i, &k) in &other.coeff {
            self.add(i, k.checked_mul(n)?)?;
        }
        Some(())
    }
    // An integer linear combination is divisible by the gcd. Round the
    // right hand side down, including for negative nonmultiples.
    fn normalized(mut self) -> Option<Self> {
        let mut d = 0;
        for k in self.coeff.values() {
            d = gcd(d, k.checked_abs()?);
        }
        if d > 1 {
            self.rhs = self.rhs.div_euclid(d);
            for k in self.coeff.values_mut() {
                *k /= d;
            }
        }
        Some(self)
    }
    fn contradiction(&self) -> bool {
        self.coeff.is_empty() && self.rhs < 0
    }
    fn cut(&self, other: &Self, pivot: Id) -> Option<Self> {
        let a = *self.coeff.get(&pivot)?;
        let b = *other.coeff.get(&pivot)?;
        if a <= 0 || b >= 0 {
            return None;
        }
        let b = b.checked_neg()?;
        let d = gcd(a, b);
        let mut result = Self::default();
        result.plus(self, b / d)?;
        result.plus(other, a / d)?;
        result.normalized()
    }
}

struct Context<'a> {
    pool: &'a Terms,
    rows: BTreeSet<Row>,
    fuel: &'a mut usize,
}

impl Context<'_> {
    fn affine(&mut self, x: Id, out: &mut Row, scale: i128, depth: usize) -> Option<()> {
        if depth > 64 {
            return None;
        }
        *self.fuel = self.fuel.checked_sub(1)?;
        let pool = self.pool;
        match &pool.nodes[x] {
            Number(n) => out.rhs = out.rhs.checked_sub(scale.checked_mul(*n)?)?,
            Call(op, args) if op == "+" || op == "-" => {
                self.affine(args[0], out, scale, depth + 1)?;
                let k = if op == "+" {
                    scale
                } else {
                    scale.checked_neg()?
                };
                self.affine(args[1], out, k, depth + 1)?;
            }
            Call(op, args) if op == "*" => {
                for i in 0..2 {
                    if let Number(n) = pool.nodes[args[i]] {
                        return self.affine(args[1 - i], out, scale.checked_mul(n)?, depth + 1);
                    }
                }
                out.add(x, scale)?;
            }
            Call(op, args) if op == "div" || op == "mod" => {
                let Number(d) = pool.nodes[args[1]] else {
                    return out.add(x, scale);
                };
                if d <= 0 {
                    return out.add(x, scale);
                }
                // 0 <= numerator - d*q <= d-1 exactly characterizes the
                // SMT integer quotient and remainder for positive d.
                let q = 8192 + x;
                let mut rem = Row::default();
                self.affine(args[0], &mut rem, 1, depth + 1)?;
                rem.add(q, -d)?;
                if op == "div" {
                    out.add(q, scale)?;
                } else {
                    out.plus(&rem, scale)?;
                }
                let mut lower = Row::default();
                lower.plus(&rem, -1)?;
                self.rows.insert(lower.normalized()?);
                rem.rhs = rem.rhs.checked_add(d - 1)?;
                self.rows.insert(rem.normalized()?);
            }
            _ => out.add(x, scale)?,
        }
        Some(())
    }
    fn bound(&mut self, x: Id, y: Id, strict: bool) -> Option<()> {
        let mut row = Row {
            rhs: if strict { -1 } else { 0 },
            ..Row::default()
        };
        self.affine(x, &mut row, 1, 0)?;
        self.affine(y, &mut row, -1, 0)?;
        self.rows.insert(row.normalized()?);
        Some(())
    }
}

// Split only on disjunctions. Each surviving branch is a conjunction of
// signed atoms. Unrelated Boolean atoms can be forgotten conservatively.
fn branches(pool: &Terms, root: Id) -> Option<Vec<Vec<Row>>> {
    let mut pending = vec![(
        vec![(root, true)],
        BTreeMap::new(),
        Vec::<(Id, Id, bool)>::new(),
    )];
    let mut result = Vec::new();
    let mut fuel: usize = 65536;
    'branch: while let Some((mut todo, mut seen, mut bounds)) = pending.pop() {
        while let Some((x, positive)) = todo.pop() {
            fuel = fuel.checked_sub(1)?;
            if let Some(old) = seen.insert(x, positive) {
                if old != positive {
                    continue 'branch;
                }
                continue;
            }
            match &pool.nodes[x] {
                Bool(b) => {
                    if positive != *b {
                        continue 'branch;
                    }
                }
                Symbol(_, true) => (),
                Not(y) => todo.push((*y, !positive)),
                And(xs) if positive => todo.extend(xs.iter().map(|&y| (y, true))),
                And(xs) => {
                    if pending.len() + xs.len() > 256 {
                        return None;
                    }
                    for &y in xs {
                        fuel = fuel.checked_sub(todo.len() + seen.len() + bounds.len() + 1)?;
                        let mut alt = todo.clone();
                        alt.push((y, false));
                        pending.push((alt, seen.clone(), bounds.clone()));
                    }
                    continue 'branch;
                }
                Less(a, b) => bounds.push(if positive {
                    (*a, *b, true)
                } else {
                    (*b, *a, false)
                }),
                Equal(a, b) if positive => bounds.extend([(*a, *b, false), (*b, *a, false)]),
                Equal(a, b) => {
                    if pending.len() >= 256 {
                        return None;
                    }
                    fuel = fuel.checked_sub(todo.len() + seen.len() + bounds.len() + 1)?;
                    let mut alt = bounds.clone();
                    alt.push((*a, *b, true));
                    pending.push((todo.clone(), seen.clone(), alt));
                    bounds.push((*b, *a, true));
                }
                _ => return None,
            }
            if todo.len() + seen.len() + bounds.len() > 512 {
                return None;
            }
        }
        let mut ctx = Context {
            pool,
            rows: BTreeSet::new(),
            fuel: &mut fuel,
        };
        for (x, y, strict) in bounds {
            ctx.bound(x, y, strict)?;
        }
        if ctx.rows.len() > 128 || result.len() >= 256 {
            return None;
        }
        result.push(ctx.rows.into_iter().collect());
    }
    Some(result)
}

// Each step adds two rows with positive multipliers cancelling the pivot,
// then divides by their coefficient gcd. References are backward only.
fn derive(mut rows: Vec<Row>, fuel: &mut usize) -> Option<Vec<u8>> {
    let mut current = (0..rows.len()).collect::<Vec<_>>();
    let mut proof = vec![0];
    loop {
        if let Some(i) = rows.iter().position(Row::contradiction) {
            proof.push(i as u8);
            return Some(proof);
        }
        let mut counts = BTreeMap::new();
        for &i in &current {
            for (&x, &k) in &rows[i].coeff {
                let pair = counts.entry(x).or_insert([0usize; 2]);
                pair[usize::from(k > 0)] += 1;
            }
        }
        let (&pivot, _) = counts
            .iter()
            .min_by_key(|(x, c)| (**x >= 8192, c[0] * c[1]))?;
        let mut next = BTreeSet::new();
        let mut indices = Vec::new();
        for &i in &current {
            let a = rows[i].coeff.get(&pivot).copied().unwrap_or(0);
            if a == 0 && next.insert(rows[i].clone()) {
                indices.push(i);
            }
            if a <= 0 {
                continue;
            }
            for &j in &current {
                *fuel = fuel.checked_sub(1)?;
                if rows[j].coeff.get(&pivot).copied().unwrap_or(0) >= 0 {
                    continue;
                }
                let r = rows[i].cut(&rows[j], pivot)?;
                if (r.coeff.is_empty() && !r.contradiction()) || !next.insert(r.clone()) {
                    continue;
                }
                if rows.len() >= 255 {
                    return None;
                }
                indices.push(rows.len());
                rows.push(r);
                proof[0] += 1;
                proof.extend([i as u8, j as u8]);
                proof.extend((pivot as u16).to_le_bytes());
            }
        }
        current = indices;
    }
}

pub(super) fn issue(pool: &Terms, claims: &[Id]) -> Option<Vec<u8>> {
    let mut fuel = 65536;
    for (i, &claim) in claims.iter().enumerate() {
        let Some(branches) = branches(pool, claim) else {
            continue;
        };
        let mut proof = vec![i as u8];
        if branches.into_iter().all(|rows| {
            let Some(steps) = derive(rows, &mut fuel) else {
                return false;
            };
            proof.extend(steps);
            true
        }) {
            return Some(proof);
        }
    }
    None
}

pub(super) fn check(pool: &Terms, claims: &[Id], proof: &[u8]) -> Option<()> {
    let mut bytes = proof.iter().copied();
    let root = *claims.get(usize::from(bytes.next()?))?;
    let mut budget: usize = 4096;
    for mut rows in branches(pool, root)? {
        let count = usize::from(bytes.next()?);
        budget = budget.checked_sub(count)?;
        if rows.len() + count > 255 {
            return None;
        }
        for _ in 0..count {
            let a = rows.get(usize::from(bytes.next()?))?;
            let b = rows.get(usize::from(bytes.next()?))?;
            let pivot = u16::from_le_bytes([bytes.next()?, bytes.next()?]);
            let row = a.cut(b, usize::from(pivot))?;
            rows.push(row);
        }
        if !rows.get(usize::from(bytes.next()?))?.contradiction() {
            return None;
        }
    }
    bytes.next().is_none().then_some(())
}

// A separate, closed Seq Int grammar. A certificate gives a common word
// over symbolic sequence variables and singleton bytes. Concatenation
// preserves order. Only the typed empty sequence may disappear.
fn word<'a>(
    tokens: &mut std::iter::Peekable<std::str::SplitAsciiWhitespace<'a>>,
    out: &mut Vec<u8>,
    depth: usize,
) -> Option<()> {
    if depth > 64 || out.len() > 1024 {
        return None;
    }
    match tokens.next()? {
        "x0" => out.push(0),
        "x1" => out.push(1),
        "(" => {
            match tokens.next()? {
                "seq.++" => {
                    let mut count = 0;
                    while *tokens.peek()? != ")" {
                        if count == 8 {
                            return None;
                        }
                        word(tokens, out, depth + 1)?;
                        count += 1;
                    }
                    if count < 2 {
                        return None;
                    }
                }
                "seq.unit" => {
                    let text = tokens.next()?;
                    let n = text.parse::<u8>().ok()?;
                    if n.to_string() != text {
                        return None;
                    }
                    out.extend([2, n]);
                }
                "as" => {
                    if [
                        tokens.next()?,
                        tokens.next()?,
                        tokens.next()?,
                        tokens.next()?,
                    ] != ["seq.empty", "(", "Seq", "Int"]
                        || tokens.next()? != ")"
                    {
                        return None;
                    }
                }
                _ => return None,
            }
            if tokens.next()? != ")" {
                return None;
            }
        }
        _ => return None,
    }
    Some(())
}

fn words(wire: &str) -> Option<(Vec<u8>, Vec<u8>)> {
    if wire.len() > 4096 || !wire.is_ascii() {
        return None;
    }
    let text = wire.replace('(', " ( ").replace(')', " ) ");
    let mut tokens = text.split_ascii_whitespace().peekable();
    for expected in
        "( declare-const x0 ( Seq Int ) ) ( declare-const x1 ( Seq Int ) ) ( assert ( distinct"
            .split_ascii_whitespace()
    {
        if tokens.next()? != expected {
            return None;
        }
    }
    let (mut left, mut right) = (Vec::new(), Vec::new());
    word(&mut tokens, &mut left, 0)?;
    word(&mut tokens, &mut right, 0)?;
    if tokens.next()? != ")" || tokens.next()? != ")" || tokens.next().is_some() {
        return None;
    }
    Some((left, right))
}

pub(super) fn certificate(wire: &str) -> Option<Vec<u8>> {
    if let Some(proof) = legacy_certificate(wire) {
        return Some(proof);
    }
    // Selectors 0..2 are the original arithmetic claims, 3 is a
    // common word, 4 is the bounded grounded case tree and 5 uses
    // unsigned lane normalization plus exhaustive Boolean valuation.
    // Selector 6 projects one quantified scan branch at a time and
    // uses the original integer proof rules for every resulting branch.
    // Selector 7 partitions the finite suffix scan and frame independently.
    if let Some(trace) = traversal::issue(wire) {
        let mut proof = vec![10];
        proof.extend(trace);
        return Some(proof);
    }
    if let Some(trace) = super::ground::cstring::derive(wire) {
        let mut proof = vec![9];
        proof.extend(trace);
        return Some(proof);
    }
    if let Some(trace) = super::ground::lane::issue(wire) {
        let mut proof = vec![8];
        proof.extend(trace);
        return Some(proof);
    }
    if let Some(trace) = super::ground::trim::issue(wire) {
        let mut proof = vec![7];
        proof.extend(trace);
        return Some(proof);
    }
    if let Some(trace) = super::ground::search::issue(wire) {
        let mut proof = vec![6];
        proof.extend(trace);
        return Some(proof);
    }
    if wire.contains("BitVec") {
        if let Some(trace) = super::ground::words::issue(wire) {
            let mut proof = vec![5];
            proof.extend(trace);
            return Some(proof);
        }
        let mut proof = vec![11];
        proof.extend(super::ground::signed::issue(wire)?);
        return Some(proof);
    }
    if let Some(trace) = super::ground::issue(wire) {
        let mut proof = vec![4];
        proof.extend(trace);
        return Some(proof);
    }
    if let Some(trace) = super::ground::segments::issue(wire) {
        let mut proof = vec![12];
        proof.extend(trace);
        return Some(proof);
    }
    if let Some(trace) = super::ground::cases::issue(wire) {
        let mut proof = vec![13];
        proof.extend(trace);
        return Some(proof);
    }
    if let Some(trace) = super::ground::induction::issue(wire) {
        let mut proof = vec![14];
        proof.extend(trace);
        return Some(proof);
    }
    let mut proof = vec![15];
    proof.extend(super::ground::windows::issue(wire)?);
    Some(proof)
}

pub(super) fn legacy_certificate(wire: &str) -> Option<Vec<u8>> {
    if let Some((left, right)) = words(wire) {
        if left != right {
            return None;
        }
        let mut proof = vec![3];
        proof.extend(left);
        return Some(proof);
    }
    let (pool, claims) = Terms::parse_mode(wire, true)?;
    issue(&pool, &claims)
}

pub(super) fn verify(wire: &str, proof: &[u8]) -> Option<()> {
    if let Some(trace) = proof.strip_prefix(&[15]) {
        return super::ground::windows::check(wire, trace);
    }
    if let Some(trace) = proof.strip_prefix(&[14]) {
        return super::ground::induction::check(wire, trace);
    }
    if let Some(trace) = proof.strip_prefix(&[12]) {
        return super::ground::segments::check(wire, trace);
    }
    if let Some(trace) = proof.strip_prefix(&[13]) {
        return super::ground::cases::check(wire, trace);
    }
    if let Some(trace) = proof.strip_prefix(&[11]) {
        return super::ground::signed::check(wire, trace);
    }
    if let Some(trace) = proof.strip_prefix(&[10]) {
        return traversal::check(wire, trace);
    }
    if let Some(trace) = proof.strip_prefix(&[9]) {
        return super::ground::cstring::check(wire, trace);
    }
    if let Some(trace) = proof.strip_prefix(&[8]) {
        return super::ground::lane::check(wire, trace);
    }
    if let Some(trace) = proof.strip_prefix(&[7]) {
        return super::ground::trim::check(wire, trace);
    }
    if let Some(trace) = proof.strip_prefix(&[6]) {
        return super::ground::search::check(wire, trace);
    }
    if let Some(bits) = proof.strip_prefix(&[5]) {
        return super::ground::words::check(wire, bits);
    }
    if let Some(tree) = proof.strip_prefix(&[4]) {
        return super::ground::check(wire, tree);
    }
    if let Some(common) = proof.strip_prefix(&[3]) {
        let (left, right) = words(wire)?;
        return (left == common && right == common).then_some(());
    }
    let (pool, claims) = Terms::parse_mode(wire, true)?;
    check(&pool, &claims, proof)
}

#[cfg(test)]
mod tests {
    use super::*;
    const DECL: &str = "(declare-const x Int)(declare-const y Int)(declare-fun at0 (Int) Int)";

    #[test]
    fn copy_bounds_require_the_actual_source_and_capacity() {
        // The two Linux stdlib wires differ only in the initial offset.
        let append = "(declare-const old_len Int)
         (declare-const source_len Int)
         (declare-const capacity Int)
         (declare-const index Int)
         (declare-fun before (Int) Int)
         (declare-fun source (Int) Int)
         (define-fun start () Int old_len)
         (define-fun end () Int (+ start source_len))
         (define-fun copied_len () Int (ite (<= source_len (- capacity start)) end start))
         (define-fun result () Int
           (ite (< index start) (before index)
             (ite (< index copied_len) (source (- index start)) 0)))
         (assert (and (<= 0 old_len) (<= 0 source_len) (<= end capacity)
                      (<= capacity 18446744073709551615)))
         (assert (or (distinct copied_len end)
             (and (<= 0 index) (< index start) (distinct (before index) result))
             (and (<= start index) (< index end) (distinct (source (- index start)) result))))";
        for offset in ["old_len", "0"] {
            let wire = append.replace("start () Int old_len", &format!("start () Int {offset}"));
            let proof = certificate(&wire).unwrap();
            verify(&wire, &proof).unwrap();
            // With initial length zero, one input element and capacity one,
            // a strict capacity test fails. An unrelated lookup may differ.
            for (from, to) in [
                ("(<= source_len (- capacity", "(< source_len (- capacity"),
                ("(source (- index start)) 0", "(before (- index start)) 0"),
                ("(source (- index start)) 0", "(source index) 0"),
                ("(Int) Int", "(Int) Bool"),
                ("(Int) Int", "(Int Int) Int"),
                ("before (Int)", "source (Int)"),
            ] {
                if offset == "0" && to == "(source index) 0" {
                    continue; // subtracting zero is equivalent
                }
                let changed = wire.replacen(from, to, 1);
                assert_ne!(changed, wire);
                assert!(certificate(&changed).is_none(), "{changed}");
                assert!(verify(&changed, &proof).is_none(), "{changed}");
            }
            let mut bad = proof;
            bad[1] = 255;
            assert!(verify(&wire, &bad).is_none());
        }
    }

    #[test]
    fn every_branch_needs_a_valid_backwards_derivation() {
        let wire = format!("{DECL}(assert (and (<= x y) (or (< (+ y 0) x) (< (+ y 1) x))))");
        let proof = certificate(&wire).unwrap();
        assert!(proof.len() > 8 && proof[1] > 0);
        verify(&wire, &proof).unwrap();
        for i in 0..proof.len() {
            let mut changed = proof.clone();
            changed[i] = 255;
            assert!(verify(&wire, &changed).is_none(), "{i}");
        }
        for n in 0..proof.len() {
            assert!(verify(&wire, &proof[..n]).is_none())
        }
        let mut longer = proof.clone();
        longer.push(0);
        assert!(verify(&wire, &longer).is_none());
        let satisfiable = wire.replace("(<= x y)", "(<= x (+ y 1))");
        assert!(certificate(&satisfiable).is_none());
        assert!(verify(&satisfiable, &proof).is_none());
    }

    #[test]
    fn exact_integer_rounding_and_positive_division_have_counterexamples_nearby() {
        for (query, from, to) in [
            ("(and (= (* 2 x) -3) (< x 1))", "-3", "-4"),
            (
                "(and (<= 0 x) (< x 70) (= (mod x 7) 0) (> (+ x 7) 70))",
                "< x 70",
                "<= x 70",
            ),
            (
                "(and (<= 0 (at0 x) 255) (> (div (at0 x) 16) 15))",
                "255",
                "256",
            ),
            ("(and (= x -7) (distinct (div x 3) -3))", "-3", "-2"),
            ("(and (= x -7) (distinct (mod x 3) 2))", "3) 2", "3) 1"),
            (
                "(and (<= 0 x y 18446744073709551615) (> (+ x 2 3) (+ y 5)))",
                "x 2",
                "x 3",
            ),
            (
                "(let ((next (+ x 1))) (and (< x y) (> next y)))",
                "x 1",
                "x 2",
            ),
        ] {
            let wire = format!("{DECL}(assert {query})");
            let proof = certificate(&wire).expect(query);
            verify(&wire, &proof).unwrap();
            let changed = wire.replacen(from, to, 1);
            assert!(certificate(&changed).is_none(), "{changed}");
            assert!(verify(&changed, &proof).is_none(), "{changed}");
        }
    }

    #[test]
    fn typed_aliases_and_unsupported_terms_fail_closed() {
        let wire =
            format!("{DECL}(define-fun a () Int (+ x 2))(assert (and (<= x y) (> a (+ y 2))))");
        let proof = certificate(&wire).unwrap();
        verify(&wire, &proof).unwrap();
        for alias in [
            "(define-fun a () Bool (+ x 2))",
            "(define-fun a () Int (+ a 2))",
            "(define-fun a () Int (+ x 3))",
            "(define-fun x () Int 1)",
        ] {
            let changed = wire.replace("(define-fun a () Int (+ x 2))", alias);
            assert!(certificate(&changed).is_none());
            assert!(verify(&changed, &proof).is_none());
        }
        for query in [
            "(> (div x 0) 100)",
            "(= (mod x y) 2)",
            "(> (* x y) 3)",
            "(< (+ x true) 4)",
            "(= (* 18446744073709551615 18446744073709551615) 0)",
            "(forall ((x Int)) false)",
            "(= (select x y) 0)",
        ] {
            assert!(certificate(&format!("{DECL}(assert {query})")).is_none());
        }
    }

    #[test]
    fn external_proofs_do_not_inherit_the_writer_cutoff() {
        let alternatives = (1..=12)
            .map(|i| format!("(and (<= x y) (< (+ y {i}) x))"))
            .collect::<String>();
        let wire = format!("{DECL}(assert (or {alternatives}))");
        let short = certificate(&wire).unwrap();
        assert_eq!(short.len(), 1 + 12 * 6);
        let mut long = vec![short[0]];
        for branch in short[1..].chunks_exact(6) {
            assert_eq!(branch[0], 1);
            // Redundant valid cuts are still independently checked.
            long.push(210);
            for _ in 0..210 {
                long.extend_from_slice(&branch[1..5]);
            }
            long.push(branch[5]);
        }
        assert!(long.len() > 10_000);
        verify(&wire, &long).unwrap();
        let end = long.len();
        long[end - 2] = 255;
        assert!(verify(&wire, &long).is_none());
    }

    #[test]
    fn common_word_checks_both_typed_operands_in_order() {
        let wire = "(declare-const x0 (Seq Int))(declare-const x1 (Seq Int))
            (assert (distinct (seq.++ x0 (seq.++ (seq.unit 1) x1))
                (seq.++ x0 (as seq.empty (Seq Int)) (seq.unit 1) x1)))";
        let proof = certificate(wire).unwrap();
        assert_eq!(proof, [3, 0, 2, 1, 1]);
        verify(wire, &proof).unwrap();
        for (from, to) in [
            ("unit 1", "unit 2"),
            ("Seq Int", "Seq Bool"),
            ("++ x0", "++ x1"),
            ("x1))", "x2))"),
        ] {
            let changed = wire.replacen(from, to, 1);
            assert!(certificate(&changed).is_none());
            assert!(verify(&changed, &proof).is_none());
        }
        assert!(verify(wire, &[3, 0, 2, 1, 0]).is_none());
    }
}
