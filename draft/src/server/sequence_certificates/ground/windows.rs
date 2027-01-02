//! Fragment 15. Eliminate integer choices under exhaustive signed guards.
//! A unary definition is expanded by value with lexical bindings. Opaque
//! reads with different arguments remain unrelated (a relaxation).
use super::super::Node::*;
use super::{cuts, Expr, Id, Terms};
use Expr::Atom as A;

struct Path<'a> {
    p: Terms,
    def: Option<(&'a str, &'a str, Expr<'a>)>,
    mask: usize,
    choices: usize,
    facts: Vec<Id>,
}
fn name<'a>(x: &Expr<'a>) -> Option<&'a str> {
    let s = x.name()?;
    (!matches!(
        s,
        "xor" | "abs" | "assert" | "Int" | "Bool" | "Real" | "to_int" | "to_real" | "is_int"
    ))
    .then_some(s)
}
impl<'a> Path<'a> {
    fn term(&mut self, e: &Expr<'a>, local: Option<(&str, Id)>) -> Option<Id> {
        self.p.fuel = self.p.fuel.checked_sub(1)?;
        if let A(s) = e {
            if let Some((k, v)) = local {
                if k == *s {
                    return Some(v);
                }
            }
            if *s == "true" || *s == "false" {
                return self.p.intern(Bool(*s == "true"));
            }
            if let Some(v) = self.p.bindings.get(*s) {
                return Some(*v);
            }
            let n = s.parse::<u64>().ok()?;
            return if n.to_string() == *s {
                self.p.intern(Number(n.into()))
            } else {
                None
            };
        }
        let (head, args) = e.list()?.split_first()?;
        let op = head.atom()?;
        let xs = args
            .iter()
            .map(|x| self.term(x, local))
            .collect::<Option<Vec<_>>>()?;
        let ints = xs.iter().all(|x| !self.p.boolean(*x));
        match (op, xs.as_slice()) {
            ("ite", [c, x, y])
                if self.p.boolean(*c) && !self.p.boolean(*x) && !self.p.boolean(*y) =>
            {
                if self.choices >= 4 {
                    return None;
                }
                let yes = self.mask & (1 << self.choices) != 0;
                self.choices += 1;
                self.facts.push(if yes { *c } else { self.p.not(*c)? });
                Some(if yes { *x } else { *y })
            }
            ("xor", [a, b]) if self.p.boolean(*a) && self.p.boolean(*b) => {
                let eq = self.p.equal(*a, *b)?;
                self.p.not(eq)
            }
            ("<=", _) if ints && xs.len() >= 2 => {
                let bounds = xs
                    .windows(2)
                    .map(|w| self.p.apply("<=", w))
                    .collect::<Option<Vec<_>>>()?;
                self.p.and(&bounds)
            }
            ("-", [x, y]) if ints => {
                // Canonicalize the address before interning the opaque read.
                if let Call(f, ab) = &self.p.nodes[*x] {
                    if f == "+" && ab[0] == *y {
                        return Some(ab[1]);
                    }
                    if f == "+" && ab[1] == *y {
                        return Some(ab[0]);
                    }
                }
                self.p.apply(op, &xs)
            }
            (_, [x]) if ints && self.def.as_ref().is_some_and(|d| d.0 == op) => {
                let d = self.def.take()?;
                let v = self.term(&d.2, Some((d.1, *x)))?;
                self.def = Some(d);
                Some(v)
            }
            ("and" | "or" | "not" | "=>" | "=" | "<" | ">" | "+" | "*", _) => self.p.apply(op, &xs),
            (_, [_]) if self.p.functions.contains(op) => self.p.apply(op, &xs),
            _ => None,
        }
    }
    fn lower(cmds: &[Expr<'a>], mask: usize) -> Option<(Terms, usize, Id)> {
        let mut s = Self {
            p: Terms {
                extended: true,
                depths: Some(vec![]),
                fuel: 32768,
                ..Default::default()
            },
            mask,
            choices: 0,
            def: None,
            facts: vec![],
        };
        s.p.intern(Bool(false))?;
        s.p.intern(Bool(true))?;
        for cmd in cmds {
            let items = cmd.list()?;
            if let [A("assert"), x] = items {
                let id = s.term(x, None)?;
                if !s.p.boolean(id) {
                    return None;
                }
                s.facts.push(id);
                continue;
            }
            let k = name(items.get(1)?)?;
            if s.def.is_some() || s.p.bindings.contains_key(k) || s.p.functions.contains(k) {
                return None;
            }
            match items {
                [A("declare-const"), _, A("Int")] => {
                    let id = s.p.intern(Symbol(k.into(), false))?;
                    s.p.bindings.insert(k.into(), id);
                }
                [A("declare-fun"), _, inputs, A("Int")] if matches!(inputs.list()?, [A("Int")]) => {
                    s.p.functions.insert(k.into());
                }
                [A("define-fun"), _, inputs, A("Int"), body] if inputs.list()?.is_empty() => {
                    let v = s.term(body, None)?;
                    if s.p.boolean(v) {
                        return None;
                    }
                    s.p.bindings.insert(k.into(), v);
                }
                [A("define-fun"), _, inputs, A("Int"), body] => {
                    let [param] = inputs.list()? else { return None };
                    let [x, A("Int")] = param.list()? else {
                        return None;
                    };
                    let arg = name(x)?;
                    if arg == k || s.p.bindings.contains_key(arg) || s.p.functions.contains(arg) {
                        return None;
                    }
                    // Type-check even unused definitions. Discard the guards
                    // generated by this check. Only actual calls constrain paths.
                    let tmp = s.p.intern(Symbol(arg.into(), false))?;
                    let saved = (s.facts.len(), s.choices);
                    let v = s.term(body, Some((arg, tmp)))?;
                    if s.p.boolean(v) {
                        return None;
                    }
                    s.facts.truncate(saved.0);
                    s.choices = saved.1;
                    s.def = Some((k, arg, body.clone()));
                }
                _ => return None,
            }
        }
        let n = 1 << s.choices;
        if n == 1 {
            return None;
        }
        let root = s.p.and(&s.facts)?;
        Some((s.p, n, root))
    }
}
fn paths(wire: &str, mut visit: impl FnMut(&Terms, Id) -> Option<()>) -> Option<()> {
    if wire.len() > 4096 || !wire.is_ascii() || !wire.contains("(ite ") {
        return None;
    }
    let spaced = wire.replace('(', " ( ").replace(')', " ) ");
    let mut tokens = spaced.split_ascii_whitespace().peekable();
    let mut cmds = vec![];
    while tokens.peek().is_some() {
        cmds.push(Expr::read(&mut tokens, 0)?);
    }
    // Every argument and both arms are visited in source order, so
    // the bit count is independent of the values chosen.
    let (p, n, root) = Path::lower(&cmds, 0)?;
    visit(&p, root)?;
    for mask in 1..n {
        let (p, count, root) = Path::lower(&cmds, mask)?;
        if count != n {
            return None;
        }
        visit(&p, root)?;
    }
    Some(())
}
pub(in crate::sequence_certificates) fn issue(wire: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    paths(wire, |p, root| {
        let proof = cuts::issue(p, &[root])?;
        out.extend(u16::try_from(proof.len()).ok()?.to_le_bytes());
        out.extend(proof);
        (out.len() <= 9700).then_some(())
    })?;
    Some(out)
}
pub(in crate::sequence_certificates) fn check(wire: &str, mut trace: &[u8]) -> Option<()> {
    if trace.len() > 9700 {
        return None;
    }
    paths(wire, |p, root| {
        let n = u16::from_le_bytes(trace.get(..2)?.try_into().ok()?) as usize;
        cuts::check(p, &[root], trace.get(2..2 + n)?)?;
        trace = trace.get(2 + n..)?;
        Some(())
    })?;
    trace.is_empty().then_some(())
}
