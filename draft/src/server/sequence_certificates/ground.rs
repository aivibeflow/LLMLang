//! Ground typed definitions. A model on the finite set of observed
//! Element and Array values can give them integer codes preserving
//! equality. No arithmetic observes those values.
pub(super) mod cstring;
pub(super) mod lane;
pub(super) mod search;
pub(super) mod segments;
pub(super) mod cases;
pub(super) mod induction;
pub(super) mod windows;
pub(super) mod signed;
pub(super) mod trim;
pub(super) mod words;
use super::{cuts, Id, Node::*, Terms};
use std::collections::BTreeMap;
#[derive(Clone, PartialEq, Eq)]
enum Expr<'a> {
    Atom(&'a str),
    List(Vec<Self>),
}
impl<'a> Expr<'a> {
    fn atom(&self) -> Option<&'a str> {
        if let Self::Atom(n) = self {
            Some(n)
        } else {
            None
        }
    }
    fn list(&self) -> Option<&[Self]> {
        if let Self::List(xs) = self {
            Some(xs)
        } else {
            None
        }
    }
    fn read(
        t: &mut std::iter::Peekable<std::str::SplitAsciiWhitespace<'a>>,
        depth: usize,
    ) -> Option<Self> {
        if depth > 48 {
            return None;
        }
        match t.next()? {
            "(" => {
                let mut xs = Vec::new();
                while *t.peek()? != ")" {
                    if xs.len() >= 256 {
                        return None;
                    }
                    xs.push(Self::read(t, depth + 1)?)
                }
                t.next()?;
                Some(Self::List(xs))
            }
            ")" => None,
            x => Some(Self::Atom(x)),
        }
    }
    fn name(&self) -> Option<&'a str> {
        let n = self.atom()?;
        (n.len() <= 64
            && n.as_bytes().first()?.is_ascii_alphabetic()
            && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            && !matches!(
                n,
                "Int"
                    | "Bool"
                    | "Element"
                    | "Array"
                    | "true"
                    | "false"
                    | "let"
                    | "forall"
                    | "exists"
                    | "as"
                    | "match"
                    | "par"
                    | "ite"
                    | "div"
                    | "mod"
                    | "and"
                    | "or"
                    | "not"
                    | "distinct"
                    | "store"
                    | "select"
            ))
        .then_some(n)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Int,
    Boolean,
    Element,
    Array,
}
use Sort::*;
type Value = (Id, Sort);
type Env<'a> = BTreeMap<&'a str, Value>;
struct Definition<'a> {
    params: Vec<&'a str>,
    body: std::rc::Rc<Expr<'a>>,
    sort: Sort,
}
#[derive(Default)]
struct Model<'a> {
    pool: Terms,
    values: Env<'a>,
    functions: BTreeMap<&'a str, (Vec<Sort>, Sort)>,
    definitions: BTreeMap<&'a str, Definition<'a>>,
    has_store: bool,
    element: bool,
    mask: usize,
    nbools: usize,
    partition: Option<usize>,
}
impl<'a> Model<'a> {
    fn sort(&self, e: &Expr) -> Option<Sort> {
        match e.atom() {
            Some("Int") => Some(Int),
            Some("Bool") => Some(Boolean),
            Some("Element") if self.element => Some(Element),
            None if matches!(
                e.list()?,
                [Expr::Atom("Array"), Expr::Atom("Int"), Expr::Atom("Int")]
            ) =>
            {
                Some(Array)
            }
            _ => None,
        }
    }
    fn term(&mut self, e: &Expr<'a>, env: &Env<'a>, depth: usize) -> Option<Value> {
        if depth > 64 {
            return None;
        }
        self.pool.fuel = self.pool.fuel.checked_sub(1)?;
        if let Some(x) = e.atom() {
            if let Some(v) = env.get(x).or(self.values.get(x)) {
                return Some(*v);
            }
            return match x {
                "true" => Some((1, Boolean)),
                "false" => Some((0, Boolean)),
                _ => {
                    let n = x.parse::<u64>().ok()?;
                    if n.to_string() != x {
                        return None;
                    }
                    Some((self.pool.intern(Number(n.into()))?, Int))
                }
            };
        }
        let (head, args) = e.list()?.split_first()?;
        let op = head.atom()?;
        let vals = args
            .iter()
            .map(|a| self.term(a, env, depth + 1))
            .collect::<Option<Vec<_>>>()?;
        let ids = vals.iter().map(|v| v.0).collect::<Vec<_>>();
        let sorts = vals.iter().map(|v| v.1).collect::<Vec<_>>();
        if let Some(def) = self.definitions.get(op) {
            if sorts.len() != def.params.len() || !sorts.iter().all(|s| *s == Int) {
                return None;
            }
            let locals = def.params.iter().copied().zip(vals).collect();
            let sort = def.sort;
            let body = def.body.clone();
            let result = self.term(&body, &locals, depth + 1)?;
            return (result.1 == sort).then_some(result);
        }
        if let Some((expected, sort)) = self.functions.get(op) {
            if *expected != sorts {
                return None;
            }
            return Some((self.pool.intern(Call(format!("@{op}"), ids))?, *sort));
        }
        // The residual discriminator case excludes every enumerated tag.
        if self.partition == Some(19)
            && op == "="
            && ids.len() == 2
            && matches!(&self.pool.nodes[ids[0]],Symbol(n,false) if n=="x1")
            && matches!(self.pool.nodes[ids[1]], Number(0..=18))
        {
            return Some((0, Boolean));
        }
        let sort = match (op, sorts.as_slice()) {
            ("store", [Array, Int, Int]) => {
                self.has_store = true;
                return Some((self.pool.intern(Call("@store".into(), ids))?, Array));
            }
            ("ite", [Boolean, a, b]) if a == b => *a,
            ("=" | "distinct", [a, rest @ ..]) if rest.iter().all(|b| a == b) => Boolean,
            ("+" | "-" | "*" | "div" | "mod", _) if sorts.iter().all(|s| *s == Int) => Int,
            ("<" | "<=" | ">" | ">=", _) if sorts.iter().all(|s| *s == Int) => Boolean,
            ("and" | "or" | "not" | "=>", _) if sorts.iter().all(|s| *s == Boolean) => Boolean,
            _ => return None,
        };
        let value = if matches!(op, "+" | "-" | "*" | "<" | "<=" | ">" | ">=") {
            self.distribute(op, &ids, 0)?
        } else {
            self.pool.apply(op, &ids)?
        };
        Some((value, sort))
    }
    fn distribute(&mut self, op: &str, ids: &[Id], depth: usize) -> Option<Id> {
        if depth > 40 || ids.len() > 4 {
            return None;
        }
        self.pool.fuel = self.pool.fuel.checked_sub(1)?;
        for (i, &id) in ids.iter().enumerate() {
            if let Choice(c, l, r) = self.pool.nodes[id] {
                let mut xs = ids.to_vec();
                xs[i] = l;
                let yes = self.distribute(op, &xs, depth + 1)?;
                xs[i] = r;
                let no = self.distribute(op, &xs, depth + 1)?;
                return self.pool.choice(c, yes, no);
            }
        }
        self.pool.apply(op, ids)
    }
    fn declaration(&mut self, op: &str, args: &[Expr<'a>]) -> Option<()> {
        let n = args.first()?.name()?;
        if self.values.contains_key(n)
            || self.functions.contains_key(n)
            || self.definitions.contains_key(n)
        {
            return None;
        }
        match (op, args) {
            ("declare-const", [_, s]) => {
                let sort = self.sort(s)?;
                let id = if sort == Boolean && self.partition.is_some() {
                    self.pool.intern(Symbol(n.into(), true))?
                } else if sort == Boolean {
                    if self.nbools >= 2 {
                        return None;
                    }
                    self.nbools += 1;
                    (self.mask >> (self.nbools - 1)) & 1
                } else if let ("x1", Int, Some(tag @ 0..=18)) = (n, sort, self.partition) {
                    self.pool.intern(Number(tag as i128))?
                } else {
                    self.pool.intern(Symbol(n.into(), false))?
                };
                self.values.insert(n, (id, sort));
            }
            ("declare-fun", [_, xs, s]) => {
                let params = xs
                    .list()?
                    .iter()
                    .map(|x| self.sort(x))
                    .collect::<Option<Vec<_>>>()?;
                let sort = self.sort(s)?;
                if !matches!(params.as_slice(), [Int] | [Int, Element])
                    || !matches!(sort, Int | Element)
                {
                    return None;
                }
                self.functions.insert(n, (params, sort));
            }
            ("define-fun", [_, xs, s, body]) => {
                let sort = self.sort(s)?;
                let mut params = Vec::new();
                let mut locals = Env::new();
                for p in xs.list()? {
                    let [key, Expr::Atom("Int")] = p.list()? else {
                        return None;
                    };
                    let k = key.name()?;
                    if params.len() == 2
                        || locals.contains_key(k)
                        || self.functions.contains_key(k)
                        || self.definitions.contains_key(k)
                    {
                        return None;
                    }
                    params.push(k);
                    locals.insert(
                        k,
                        (self.pool.intern(Symbol(format!("#{n}.{k}"), false))?, Int),
                    );
                }
                let v = self.term(body, &locals, 0)?;
                if v.1 != sort {
                    return None;
                }
                if params.is_empty() {
                    self.values.insert(n, v);
                } else {
                    if self.definitions.len() >= 8 {
                        return None;
                    }
                    self.definitions.insert(
                        n,
                        Definition {
                            params,
                            sort,
                            body: std::rc::Rc::new(body.clone()),
                        },
                    );
                }
            }
            _ => return None,
        }
        Some(())
    }
}
fn parse(wire: &str, mask: usize, partition: Option<usize>) -> Option<(Terms, Vec<Id>, usize)> {
    if !wire.is_ascii() || wire.len() > 16384 {
        return None;
    }
    let text = wire.replace('(', " ( ").replace(')', " ) ");
    let mut t = text.split_ascii_whitespace().peekable();
    let mut m = Model {
        mask,
        partition,
        ..Model::default()
    };
    m.pool.fuel = 65536;
    m.pool.depths = Some(Vec::new());
    m.pool.extended = true;
    m.pool.intern(Bool(false))?;
    m.pool.intern(Bool(true))?;
    let mut assertions = Vec::new();
    while t.peek().is_some() {
        let e = Expr::read(&mut t, 0)?;
        let (op, args) = e.list()?.split_first()?;
        match (op.atom()?, args) {
            ("declare-sort", [Expr::Atom("Element"), Expr::Atom("0")]) if !m.element => {
                m.element = true
            }
            ("assert", [x]) => {
                // Under an asserted equality reuse its right side in later terms.
                // Every model of the original script satisfies the resulting terms.
                if partition.is_some() && t.clone().nth(1).is_some() {
                    if let Some([Expr::Atom("="), Expr::Atom(n), rhs]) = x.list() {
                        if n.starts_with('v') && m.values.get(n)?.1 == Int {
                            let v = m.term(rhs, &Env::new(), 0)?;
                            if v.1 != Int {
                                return None;
                            }
                            m.values.insert(n, v);
                            continue;
                        }
                    }
                }
                let (id, Boolean) = m.term(x, &Env::new(), 0)? else {
                    return None;
                };
                if assertions.len() >= 64 {
                    return None;
                }
                assertions.push(id);
            }
            (op, args) => m.declaration(op, args)?,
        }
    }
    if !m.has_store && m.definitions.is_empty() && partition.is_none() {
        return None;
    }
    let goal = assertions.pop()?;
    let mut pool = m.pool;
    let first = *assertions.first().unwrap_or(&1);
    let full = pool.and(&assertions)?;
    assertions.push(goal);
    let root = pool.and(&assertions)?;
    let mut claims = vec![goal, first, full];
    // Every pair of reachable applications of the same function with
    // equal arguments has equal results. No injectivity is assumed.
    let mut reachable = vec![false; pool.nodes.len()];
    reachable[root] = true;
    assertions.pop();
    let mut axioms = vec![];
    let mut apps = Vec::new();
    for i in (0..reachable.len()).rev() {
        if !reachable[i] {
            continue;
        }
        match &pool.nodes[i] {
            Call(op, args) => {
                if op.starts_with('@') {
                    apps.push((i, op.clone(), args.clone()));
                }
                for &j in args {
                    reachable[j] = true;
                }
            }
            Choice(x, y, z) => {
                reachable[*x] = true;
                reachable[*y] = true;
                reachable[*z] = true;
            }
            Not(x) => reachable[*x] = true,
            Equal(x, y) | Less(x, y) => {
                reachable[*x] = true;
                reachable[*y] = true;
            }
            And(xs) => {
                for &x in xs {
                    reachable[x] = true
                }
            }
            _ => (),
        }
    }
    if apps.len() > 32 {
        return None;
    }
    for (i, (a, f, xs)) in apps.iter().enumerate() {
        for (b, g, ys) in &apps[..i] {
            if f != g {
                continue;
            }
            let mut cond = Vec::new();
            for (&x, &y) in xs.iter().zip(ys) {
                cond.push(pool.equal(x, y)?)
            }
            let premise = pool.and(&cond)?;
            let conclusion = pool.equal(*a, *b)?;
            let fact = pool.apply("=>", &[premise, conclusion])?;
            axioms.push(fact);
            assertions.push(fact);
        }
    }
    claims.push(pool.and(&axioms)?);
    claims.push(pool.and(&assertions)?);
    Some((pool, claims, m.nbools))
}
fn splittable(pool: &Terms, x: Id) -> bool {
    let parts = match &pool.nodes[x] {
        And(xs) => xs.as_slice(),
        _ => std::slice::from_ref(&x),
    };
    parts
        .iter()
        .any(|&part| matches!(pool.nodes[part],Not(y) if matches!(pool.nodes[y],And(_))))
}
fn split(pool: &mut Terms, x: Id) -> Option<Vec<Id>> {
    let parts = match &pool.nodes[x] {
        And(xs) => xs.clone(),
        _ => vec![x],
    };
    for &p in &parts {
        if let Not(y) = pool.nodes[p] {
            if let And(ys) = pool.nodes[y].clone() {
                let mut options = Vec::new();
                for z in ys {
                    let mut rest = parts.clone();
                    let i = rest.iter().position(|&v| v == p)?;
                    rest[i] = pool.not(z)?;
                    let r = pool.and(&rest)?;
                    if r != 0 {
                        options.push(r)
                    }
                }
                return Some(options);
            }
        }
    }
    None
}

// 0 splits a negated conjunction into all alternatives. Other bytes
// select a necessary premise set. A leaf carries an ordinary cut proof.
fn walk(wire: &str, mut input: Option<&[u8]>) -> Option<Vec<u8>> {
    let mut output = Vec::new();
    let mut cases = 1;
    let mut case = 0;
    // Large discriminator scripts use x1 as a tag. Cover 0..18 and
    // an unrestricted residual value except for explicit equality tests
    // against those literals. Small scripts exhaust all Boolean inputs.
    let tags = if wire.len() > 8192 { 20 } else { 1 };
    let mut budget = 1024usize;
    while case < cases {
        let (mut pool, claims, nbools) =
            parse(wire, case / tags, (tags > 1).then_some(case % tags))?;
        cases = tags << nbools;
        if cases > 20 {
            return None;
        }
        case += 1;
        // Omitting premises is a relaxation. Never import a premise
        // from the proof. Indices address only the current script.
        let mut assumptions = vec![vec![]];
        if let And(xs) = &pool.nodes[claims[2]] {
            for &x in xs {
                assumptions.push(vec![x]);
                assumptions.push(vec![x, claims[3]])
            }
        }
        for &c in &claims[1..] {
            assumptions.push(vec![c]);
        }
        if assumptions.len() > 255 {
            return None;
        }
        let mut todo = vec![claims[0]];
        let mut first = true;
        while let Some(g) = todo.pop() {
            budget = budget.checked_sub(1)?;
            if let Some(bytes) = input {
                let (&tag, rest) = bytes.split_first()?;
                if tag == 0 {
                    todo.extend(split(&mut pool, g)?);
                    input = Some(rest);
                } else {
                    let mut v = assumptions.get(usize::from(tag) - 1)?.clone();
                    v.push(g);
                    let root = pool.and(&v)?;
                    let len = u16::from_le_bytes(rest.get(..2)?.try_into().ok()?) as usize;
                    let (proof, remaining) = rest[2..].split_at_checked(len)?;
                    cuts::check(&pool, &[root], proof)?;
                    input = Some(remaining);
                }
                continue;
            }
            let mut success = false;
            for (i, xs) in assumptions.iter().enumerate() {
                if (i > 0 || first) && splittable(&pool, g) {
                    break;
                }
                budget = budget.checked_sub(1)?;
                let mut v = xs.clone();
                v.push(g);
                let root = pool.and(&v)?;
                if let Some(proof) = cuts::issue(&pool, &[root]) {
                    let len = u16::try_from(proof.len()).ok()?;
                    output.push((i + 1) as u8);
                    output.extend(len.to_le_bytes());
                    output.extend(proof);
                    success = true;
                    break;
                }
            }
            first = false;
            if !success {
                output.push(0);
                todo.extend(split(&mut pool, g)?)
            }
            if output.len() > 65536 {
                return None;
            }
        }
    }
    if input.is_some_and(|x| !x.is_empty()) {
        return None;
    }
    Some(output)
}
pub(super) fn issue(wire: &str) -> Option<Vec<u8>> {
    walk(wire, None)
}
pub(super) fn check(wire: &str, proof: &[u8]) -> Option<()> {
    walk(wire, Some(proof)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cases() -> Vec<(String, String)> {
        let captured: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/ground_cases.json"
        )))
        .unwrap();
        captured["cases"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                let wire = row["wire"].as_str().unwrap();
                assert_eq!(
                    crate::boolean_certificates::key(&captured["manifest"], wire).unwrap(),
                    row["key"]
                );
                let changed = wire.replacen(
                    row["old"].as_str().unwrap(),
                    row["new"].as_str().unwrap(),
                    1,
                );
                assert_ne!(wire, changed);
                (wire.to_owned(), changed)
            })
            .collect()
    }

    #[test]
    fn every_real_tree_needs_its_current_claim_and_all_branches() {
        for (wire, other) in cases() {
            let mut proof = cuts::certificate(&wire).unwrap();
            assert_eq!(proof[0], 4);
            assert!(cuts::legacy_certificate(&wire).is_none());
            assert!(64 + proof.len() < 10000);
            cuts::verify(&wire, &proof).unwrap();
            assert!(cuts::verify(&other, &proof).is_none());
            assert!(cuts::certificate(&other).is_none());
            assert!(cuts::verify(&wire, &proof[..proof.len() - 1]).is_none());
            proof.push(0);
            assert!(cuts::verify(&wire, &proof).is_none());
            proof.pop();
            proof[1] = 255;
            assert!(cuts::verify(&wire, &proof).is_none());
        }
    }

    #[test]
    #[ignore = "requires Z3 as a separate oracle"]
    fn every_mutation_has_a_countermodel() {
        use crate::z3_solver::{Outcome, Solver};
        use std::time::{Duration, Instant};
        let mut solver = Solver::spawn().unwrap();
        for (wire, mutation) in cases() {
            let mut solve = |input: &str| {
                solver
                    .check(input, &[], false, Instant::now() + Duration::from_secs(5))
                    .unwrap()
            };
            assert!(matches!(solve(&wire), Outcome::Unsat(_)));
            assert!(matches!(solve(&mutation), Outcome::Sat(_)));
        }
    }

    #[test]
    fn function_scope_and_sort_boundaries() {
        let prefix = "(declare-sort Element 0)(declare-const a Element)(declare-const b Element)
           (declare-fun f (Int Element) Element)(declare-const x Int)
           (define-fun g ((x Int)) Element (f x a))";
        let wire = format!("{prefix}(assert (distinct (g 3) (f 3 a)))");
        let proof = issue(&wire).unwrap();
        check(&wire, &proof).unwrap();
        for q in [
            "(distinct (g 3) (f x a))",
            "(distinct (g 3) (f 3 b))",
            "(= (g 0) (g 1))",
            "(= (g a) a)",
            "(< a b)",
            "(= (f 3 3) a)",
            "(= (+ a b) a)",
            "(= (g 3) 0)",
            "(= (g 0 1) a)",
            "(forall ((y Int)) (= (g y) a))",
        ] {
            let changed = format!("{prefix}(assert {q})");
            assert!(issue(&changed).is_none(), "{q}");
            assert!(check(&changed, &proof).is_none());
        }
        for bad in [
            "(define-fun bad ((x Int)) Int (bad x))",
            "(define-fun rec ((x Int)(x Int)) Int x)",
            "(declare-const a Int)",
            "(define-fun h ((i Int)) Int (g i))",
        ] {
            assert!(issue(&format!("{prefix}{bad}(assert false)")).is_none());
        }
    }

    #[test]
    fn residual_tags_and_boolean_masks_cannot_be_omitted() {
        let pad = " ".repeat(8192);
        let wire=format!("{pad}(declare-const x1 Int)(declare-const v0 Int)(assert (= v0 (ite (= x1 18) 1 0)))(assert (= v0 2))");
        let proof = issue(&wire).unwrap();
        check(&wire, &proof).unwrap();
        for changed in [
            wire.replace("v0 2", "v0 1"),
            wire.replace("v0 2", "v0 0"),
            wire.replace("v0 2", "x1 19"),
        ] {
            assert!(issue(&changed).is_none());
            assert!(check(&changed, &proof).is_none());
        }
        let flag="(declare-const f Bool)(define-fun k ((i Int)) Bool (ite f true false))(assert (distinct f (k 1)))";
        let proof = issue(flag).unwrap();
        assert!(check(flag, &proof[..proof.len() / 2]).is_none());
        assert!(issue(&flag.replace("true false", "false false")).is_none());
        assert!(issue(&flag.replace("true false", "true true")).is_none());
    }
}
