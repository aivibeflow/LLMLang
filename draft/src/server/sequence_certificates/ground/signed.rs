//! Fragment 11: finite Boolean and word definitions. The certificate
//! partitions all inputs. Each leaf identifies one original assertion
//! reduced to false under the preceding choices. Node identities and
//! expansions are local to replay and never supplied by the producer.
use super::Expr;
use std::collections::BTreeMap;
use Expr::Atom as A;

type Id = usize;
const END: u16 = u16::MAX;
#[derive(Default)]
struct Diagram {
    nodes: Vec<(u16, Id, Id)>,
    unique: BTreeMap<(u16, Id, Id), Id>,
    cache: BTreeMap<(Id, Id, Id), Id>,
    fuel: usize,
}
impl Diagram {
    fn branch(&mut self, var: u16, lo: Id, hi: Id) -> Option<Id> {
        if lo == hi {
            return Some(lo);
        }
        if var >= self.nodes[lo].0.min(self.nodes[hi].0) || self.nodes.len() >= 65536 {
            return None;
        }
        let key = (var, lo, hi);
        Some(*self.unique.entry(key).or_insert_with(|| {
            self.nodes.push(key);
            self.nodes.len() - 1
        }))
    }
    fn side(&self, x: Id, var: u16, high: bool) -> Id {
        let (v, l, h) = self.nodes[x];
        if v != var {
            x
        } else if high {
            h
        } else {
            l
        }
    }
    // Shannon expansion on the first variable in the union. Variable
    // order places Booleans before interleaved most-significant lanes.
    fn ite(&mut self, c: Id, t: Id, e: Id) -> Option<Id> {
        self.fuel = self.fuel.checked_sub(1)?;
        if c == 0 {
            return Some(e);
        }
        if c == 1 || t == e {
            return Some(t);
        }
        if (t, e) == (1, 0) {
            return Some(c);
        }
        if let Some(x) = self.cache.get(&(c, t, e)) {
            return Some(*x);
        }
        let var = self.nodes[c].0.min(self.nodes[t].0).min(self.nodes[e].0);
        let mut sides = [0; 2];
        for (i, s) in sides.iter_mut().enumerate() {
            let [a, b, d] = [c, t, e].map(|x| self.side(x, var, i == 1));
            *s = self.ite(a, b, d)?;
        }
        let result = self.branch(var, sides[0], sides[1])?;
        self.cache.insert((c, t, e), result);
        Some(result)
    }
    fn xor(&mut self, a: Id, b: Id) -> Option<Id> {
        let inv = self.ite(b, 0, 1)?;
        self.ite(a, inv, b)
    }
}
#[derive(Clone)]
enum Value {
    Bool(Id),
    Word(Vec<Id>),
}
use Value::*;
impl Value {
    fn width(&self) -> usize {
        match self {
            Bool(_) => 0,
            Word(v) => v.len(),
        }
    }
    fn flag(&self) -> Option<Id> {
        if let Bool(x) = self {
            Some(*x)
        } else {
            None
        }
    }
    fn word(&self) -> Option<&[Id]> {
        if let Word(x) = self {
            Some(x)
        } else {
            None
        }
    }
    fn lanes(&self) -> &[Id] {
        match self {
            Bool(x) => std::slice::from_ref(x),
            Word(v) => v,
        }
    }
}
fn nat(s: &str) -> Option<usize> {
    let n = s.parse::<usize>().ok()?;
    (n.to_string() == s).then_some(n)
}
// Zero denotes Bool, distinct even from a one-bit word.
fn sort(e: &Expr) -> Option<usize> {
    if e.atom() == Some("Bool") {
        return Some(0);
    }
    let [A("_"), A("BitVec"), A(w)] = e.list()? else {
        return None;
    };
    nat(w).filter(|w| (1..=64).contains(w))
}
fn name<'a>(e: &Expr<'a>) -> Option<&'a str> {
    let s = e.name()?;
    (!s.starts_with("bv")
        && !matches!(
            s,
            "concat"
                | "BitVec"
                | "extract"
                | "zero_extend"
                | "sign_extend"
                | "define-fun"
                | "declare-const"
                | "assert"
        ))
    .then_some(s)
}
type Env<'a> = BTreeMap<&'a str, Value>;
struct Definition<'a> {
    params: Vec<(&'a str, usize)>,
    width: usize,
    body: &'a Expr<'a>,
}
#[derive(Default)]
struct Context<'a> {
    global: Env<'a>,
    functions: BTreeMap<&'a str, Definition<'a>>,
}
impl<'a> Context<'a> {
    fn eval(&self, d: &mut Diagram, env: &Env<'a>, e: &Expr<'a>, depth: usize) -> Option<Value> {
        let next = depth.checked_sub(1)?;
        d.fuel = d.fuel.checked_sub(1)?;
        if let A(s) = e {
            if let Some(h) = s.strip_prefix("#x") {
                if h.is_empty() || h.len() > 16 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                let v = u64::from_str_radix(h, 16).ok()?;
                return Some(Word(
                    (0..h.len() * 4).map(|i| ((v >> i) & 1) as Id).collect(),
                ));
            }
            return env.get(s).or_else(|| self.global.get(s)).cloned();
        }
        let (op, args) = e.list()?.split_first()?;
        if let (Some("_"), [A(raw), A(w)]) = (op.atom(), args) {
            let width = nat(w).filter(|w| (1..=64).contains(w))?;
            let value = nat(raw.strip_prefix("bv")?)? as u64;
            if width < 64 && (value >> width) != 0 {
                return None;
            }
            return Some(Word((0..width).map(|i| ((value >> i) & 1) as Id).collect()));
        }
        let vals = args
            .iter()
            .map(|x| self.eval(d, env, x, next))
            .collect::<Option<Vec<_>>>()?;
        if let Some(indexed) = op.list() {
            let [v] = vals.as_slice() else { return None };
            let w = v.word()?;
            return match indexed {
                [A("_"), A("extract"), A(h), A(l)] => {
                    let (lo, hi) = (nat(l)?, nat(h)?);
                    (lo <= hi && hi < w.len()).then(|| Word(w[lo..=hi].to_vec()))
                }
                [A("_"), A(kind @ ("zero_extend" | "sign_extend")), A(n)] => {
                    let total = w.len().checked_add(nat(n)?)?;
                    if total > 64 {
                        return None;
                    }
                    let mut v = w.to_vec();
                    v.resize(
                        total,
                        if *kind == "sign_extend" {
                            *w.last()?
                        } else {
                            0
                        },
                    );
                    Some(Word(v))
                }
                _ => None,
            };
        }
        // Reject mixed widths before bitwise traversal. Lanes are LSB first.
        let op = op.atom()?;
        match (op, vals.as_slice()) {
            ("not", [x]) => Some(Bool(d.ite(x.flag()?, 0, 1)?)),
            ("and", xs) if xs.len() >= 2 => {
                let mut a = 1;
                for x in xs {
                    a = d.ite(a, x.flag()?, 0)?
                }
                Some(Bool(a))
            }
            ("=", [x, y]) if x.width() == y.width() => {
                let mut eq = 1;
                for (&a, &b) in x.lanes().iter().zip(y.lanes()) {
                    let diff = d.xor(a, b)?;
                    eq = d.ite(diff, 0, eq)?;
                }
                Some(Bool(eq))
            }
            ("ite", [cond, x, y]) if x.width() == y.width() => {
                let c = cond.flag()?;
                let bits = x
                    .lanes()
                    .iter()
                    .zip(y.lanes())
                    .map(|(&a, &b)| d.ite(c, a, b))
                    .collect::<Option<Vec<_>>>()?;
                Some(if x.width() == 0 {
                    Bool(bits[0])
                } else {
                    Word(bits)
                })
            }
            ("bvule", [Word(x), Word(y)]) if x.len() == y.len() => {
                let mut le = 1;
                for (&a, &b) in x.iter().zip(y) {
                    let diff = d.xor(a, b)?;
                    le = d.ite(diff, b, le)?;
                }
                Some(Bool(le))
            }
            ("bvshl", [Word(x), Word(y)]) if x.len() == y.len() => {
                let mut result = x.clone();
                for (i, &bit) in y.iter().enumerate() {
                    if bit > 1 {
                        return None;
                    }
                    if bit == 1 {
                        let shift = 1usize << i.min(6);
                        for k in (0..result.len()).rev() {
                            result[k] = k.checked_sub(shift).map_or(0, |j| result[j]);
                        }
                    }
                }
                Some(Word(result))
            }
            ("bvor", xs) if xs.len() >= 2 => {
                let mut result = xs[0].word()?.to_vec();
                for x in &xs[1..] {
                    if x.width() != result.len() {
                        return None;
                    }
                    for (a, &b) in result.iter_mut().zip(x.word()?) {
                        *a = d.ite(*a, 1, b)?
                    }
                }
                Some(Word(result))
            }
            ("concat", xs) if xs.len() >= 2 => {
                let mut bits = vec![];
                for x in xs.iter().rev() {
                    bits.extend_from_slice(x.word()?);
                    if bits.len() > 64 {
                        return None;
                    }
                }
                Some(Word(bits))
            }
            ("bvneg", [Word(x)]) | ("bvsub", [Word(_), Word(x)]) => {
                // Only 0-x. The borrow into lane i is OR of all lower bits.
                if let [Word(z), _] = vals.as_slice() {
                    if z.len() != x.len() || z.iter().any(|b| *b != 0) {
                        return None;
                    }
                }
                let mut borrow = 0;
                let mut result = vec![];
                for &a in x {
                    result.push(d.xor(a, borrow)?);
                    borrow = d.ite(a, 1, borrow)?;
                }
                Some(Word(result))
            }
            _ => {
                let f = self.functions.get(op)?;
                if vals.len() != f.params.len() {
                    return None;
                }
                // Simultaneous substitution. No caller locals are visible
                // inside the callee except through evaluated arguments.
                let mut local = Env::new();
                for ((key, w), v) in f.params.iter().zip(vals) {
                    if v.width() != *w {
                        return None;
                    }
                    local.insert(*key, v);
                }
                let result = self.eval(d, &local, f.body, next)?;
                (result.width() == f.width).then_some(result)
            }
        }
    }
}
fn parse(wire: &str) -> Option<(Diagram, Vec<Id>)> {
    if wire.len() > 8192 || !wire.is_ascii() {
        return None;
    }
    let text = wire.replace('(', " ( ").replace(')', " ) ");
    let mut tokens = text.split_ascii_whitespace().peekable();
    let mut commands = vec![];
    while tokens.peek().is_some() {
        commands.push(Expr::read(&mut tokens, 0)?)
    }
    let mut ctx = Context::default();
    let mut d = Diagram {
        nodes: vec![(END, 0, 0), (END, 1, 1)],
        fuel: 400_000,
        ..Default::default()
    };
    let mut roots = vec![];
    let (mut booleans, mut words, mut variables) = (0u16, 0u16, 0usize);
    for command in &commands {
        let cmd = command.list()?;
        if let [A("assert"), expr] = cmd {
            roots.push(ctx.eval(&mut d, &Env::new(), expr, 32)?.flag()?);
            if roots.len() > 64 {
                return None;
            }
            continue;
        }
        let key = name(cmd.get(1)?)?;
        if ctx.global.contains_key(key) || ctx.functions.contains_key(key) {
            return None;
        }
        match cmd {
            [A("declare-const"), _, ty] => {
                let width = sort(ty)?;
                variables += width.max(1);
                if variables > 96 {
                    return None;
                }
                let val = if width == 0 {
                    booleans += 1;
                    Bool(d.branch(booleans, 0, 1)?)
                } else {
                    words += 1;
                    let bits = (0..width)
                        .map(|i| d.branch(128 + (63 - i as u16) * 128 + words, 0, 1))
                        .collect::<Option<_>>()?;
                    Word(bits)
                };
                ctx.global.insert(key, val);
            }
            [A("define-fun"), _, params, ty, body] => {
                let width = sort(ty)?;
                let mut bindings = vec![];
                let mut local = Env::new();
                for param in params.list()? {
                    let [id, t] = param.list()? else { return None };
                    let k = name(id)?;
                    let w = sort(t)?;
                    if k == key
                        || ctx.global.contains_key(k)
                        || ctx.functions.contains_key(k)
                        || local.contains_key(k)
                    {
                        return None;
                    }
                    local.insert(k, if w == 0 { Bool(0) } else { Word(vec![0; w]) });
                    bindings.push((k, w));
                }
                // Type-check even unused bodies against lexical scope, before
                // registering this definition. Recursion/forward refs fail.
                if bindings.is_empty() || ctx.eval(&mut d, &local, body, 32)?.width() != width {
                    return None;
                }
                ctx.functions.insert(
                    key,
                    Definition {
                        params: bindings,
                        width,
                        body,
                    },
                );
            }
            _ => return None,
        }
    }
    (!ctx.functions.is_empty() && !roots.is_empty()).then_some((d, roots))
}
fn pivot(d: &Diagram, roots: &[Id]) -> Option<u16> {
    roots
        .iter()
        .map(|&x| d.nodes[x].0)
        .min()
        .filter(|&v| v != END)
}
fn child(d: &Diagram, roots: &[Id], var: u16, b: bool) -> Vec<Id> {
    roots.iter().map(|&x| d.side(x, var, b)).collect()
}
// A leaf byte is an assertion index. 255 followed by a little-endian
// variable index introduces both subtrees in low then high order.
fn cover(d: &Diagram, roots: &[Id], bytes: &mut Vec<u8>) -> Option<()> {
    if bytes.len() > 4092 {
        return None;
    }
    if let Some(i) = roots.iter().position(|&x| x == 0) {
        bytes.push(i as u8);
        return Some(());
    }
    let v = pivot(d, roots)?;
    bytes.push(255);
    bytes.extend(v.to_le_bytes());
    for b in [false, true] {
        cover(d, &child(d, roots, v, b), bytes)?
    }
    Some(())
}
pub(in crate::sequence_certificates) fn issue(wire: &str) -> Option<Vec<u8>> {
    let (d, roots) = parse(wire)?;
    let mut bytes = vec![];
    cover(&d, &roots, &mut bytes)?;
    Some(bytes)
}
pub(in crate::sequence_certificates) fn check(wire: &str, proof: &[u8]) -> Option<()> {
    if proof.len() > 4096 {
        return None;
    }
    let (d, roots) = parse(wire)?;
    let mut pending = vec![roots];
    let mut bytes = proof.iter().copied();
    while let Some(row) = pending.pop() {
        match bytes.next()? {
            255 => {
                let var = u16::from_le_bytes([bytes.next()?, bytes.next()?]);
                if pivot(&d, &row)? != var {
                    return None;
                }
                pending.push(child(&d, &row, var, true));
                pending.push(child(&d, &row, var, false));
            }
            i => {
                if *row.get(i as usize)? != 0 {
                    return None;
                }
            }
        }
    }
    bytes.next().is_none().then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign() -> &'static str {
        include_str!("../../sequence_proof/returned/decimal.rs")
            .split_once("const SIGN: &str = r#\"")
            .unwrap()
            .1
            .split_once("\"#;")
            .unwrap()
            .0
    }

    #[test]
    fn decimal_sign_requires_coverage_and_original_claims() {
        let proof = issue(sign()).expect("signed decimal certificate");
        eprintln!("exact signed decimal coverage {proof:?}");
        assert_eq!(proof[0], 255);
        assert_eq!(check(sign(), &proof), Some(()));
        for n in 0..proof.len() {
            assert!(check(sign(), &proof[..n]).is_none());
            let mut corrupt = proof.clone();
            corrupt[n] ^= 128;
            assert!(check(sign(), &corrupt).is_none());
        }
        let mut extra = proof.clone();
        extra.push(0);
        assert!(check(sign(), &extra).is_none());
        for (from, to) in [
            ("sign_extend 32", "zero_extend 32"),
            ("actual b negB", "actual b negA"),
            ("extract 31 24", "extract 23 16"),
            ("bv24 64", "bv23 64"),
            ("(_ bv0 64)", "(_ bv1 64)"),
            ("#x7fffffff", "#xffffffff"),
            ("zero_extend 56", "zero_extend 55"),
            ("(x (_ BitVec 8))", "(x (_ BitVec 9))"),
            ("(neg Bool)", "(x Bool)"),
            ("(actual b negB)", "(actual negB b)"),
            ("(signed64 b negB)", "(signed64 b)"),
            ("(packed x)", "(actual x neg)"),
            ("(widen ((_ extract 7 0) x))", "(widen ((_ extract 8 0) x))"),
        ] {
            let changed = sign().replacen(from, to, 1);
            assert_ne!(changed, sign());
            assert!(check(&changed, &proof).is_none(), "replay {to}");
            assert!(issue(&changed).is_none(), "issue {to}");
        }
    }
}
