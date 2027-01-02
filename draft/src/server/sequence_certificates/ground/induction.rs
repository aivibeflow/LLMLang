//! Fragment 14. Split a negated conjunction into all its possible
//! failing conjuncts. The source has a single non-recursive unary
//! definition, either byte classification or a scaled radix digit.
//! No formulas, scales or class boundaries come from the certificate.
use super::{cases, cuts, Expr, Terms};
use std::collections::BTreeMap;
use Expr::Atom as A;

fn nat(s: &str) -> Option<u32> {
    let n = s.parse::<u32>().ok()?;
    (s == n.to_string()).then_some(n)
}

// Deliberately limited to closed unary predicates. An occurrence outside
// this grammar must be handled separately, never assumed constant.
fn eval(e: &Expr, name: &str, b: u8) -> Option<bool> {
    let v = u32::from(b);
    match e.list()? {
        [A("or"), terms @ ..] if terms.len() >= 2 => {
            let mut value = false;
            for t in terms {
                value |= eval(t, name, b)?;
            }
            Some(value)
        }
        [A("<="), A(l), A(x), A(h)] if *x == name => Some(nat(l)? <= v && v <= nat(h)?),
        [A("="), A(x), A(y)] if *x == name => Some(v == nat(y)?),
        [A("<"), A(x), A(y)] if *x == name => Some(v < nat(y)?),
        _ => None,
    }
}

fn text(e: &Expr, sub: Option<(&str, &str)>) -> String {
    match e {
        A(x) => match sub {
            Some((k, v)) if k == *x => v.to_owned(),
            _ => x.to_string(),
        },
        Expr::List(xs) => format!(
            "({})",
            xs.iter()
                .map(|x| text(x, sub))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    }
}

enum Definition<'a> {
    Class(&'a str, &'a Expr<'a>),
    Digit(&'a str, u32),
}
impl Definition<'_> {
    fn expand(&self, e: &Expr, fuel: &mut usize) -> Option<String> {
        *fuel = fuel.checked_sub(1)?;
        if let A(x) = e {
            return (!matches!(*x, "word" | "octet" | "let")).then(|| x.to_string());
        }
        let xs = e.list()?;
        match xs {
            [A("word"), arg] => {
                let Self::Class(param, body) = self else {
                    return None;
                };
                let key = arg.name()?;
                if !matches!(key, "tail" | "next") {
                    return None;
                }
                Some(text(body, Some((param, key))))
            }
            [A("octet"), A(s)] => {
                let Self::Digit(input, radix) = self else {
                    return None;
                };
                let scale = nat(s).filter(|n| *n > 0)?;
                let product = u64::from(scale) * u64::from(*radix);
                // For positive s,r write x=q*(s*r)+t, 0<=t<s*r.
                // div(x,s)=q*r+div(t,s), 0<=div(t,s)<r. This
                // works for negative x as well (Euclidean division).
                Some(format!(
                    "(- (div {input} {scale}) (* {radix} (div {input} {product})))"
                ))
            }
            [A("+"), a, b, c, d] => Some(format!(
                "(+ (+ {} {} {}) {})",
                self.expand(a, fuel)?,
                self.expand(b, fuel)?,
                self.expand(c, fuel)?,
                self.expand(d, fuel)?
            )),
            _ => Some(format!(
                "({})",
                xs.iter()
                    .map(|x| self.expand(x, fuel))
                    .collect::<Option<Vec<_>>>()?
                    .join(" ")
            )),
        }
    }
}
fn parse(text: &str) -> Option<Vec<Expr<'_>>> {
    let mut t = text.split_ascii_whitespace().peekable();
    let mut xs = vec![];
    while t.peek().is_some() {
        xs.push(Expr::read(&mut t, 0)?);
    }
    Some(xs)
}
fn spaced(s: &str) -> String {
    s.replace('(', " ( ").replace(')', " ) ")
}
fn bounded(e: &Expr, name: &str) -> bool {
    match e.list() {
        Some([A("and"), args @ ..]) => args.iter().any(|arg| bounded(arg, name)),
        Some([A("<="), A("0"), A(key), A("255")]) => *key == name,
        _ => false,
    }
}
fn observations<'a>(e: &'a Expr<'a>, name: &str, tests: &mut Vec<&'a Expr<'a>>) -> Option<()> {
    if eval(e, name, 0).is_some() {
        tests.push(e);
        return Some(());
    }
    match e {
        A(s) => (*s != name).then_some(()),
        Expr::List(xs) => xs.iter().try_for_each(|x| observations(x, name, tests)),
    }
}
// Each variable is observed only through the collected predicates.
// Equality of their truth vectors is therefore a congruence for every
// remaining term. Enumerate the entire independently bounded domain.
fn representatives(cmds: &[Expr], name: &str) -> Option<Vec<u8>> {
    let mut tests = vec![];
    let mut bound = false;
    let mut declared = false;
    for cmd in cmds {
        match cmd.list()? {
            [A("declare-const"), A(n), A("Int")] if *n == name => {
                declared = true;
                continue;
            }
            [A("assert"), e] => bound |= bounded(e, name),
            _ => (),
        }
        observations(cmd, name, &mut tests)?;
    }
    if !declared || !bound || tests.len() > 64 {
        return None;
    }
    let mut reps = BTreeMap::new();
    for b in 0..=255 {
        let mut bits = 0u64;
        for t in &tests {
            bits = (bits << 1) | u64::from(eval(t, name, b)?);
        }
        reps.entry(bits).or_insert(b);
    }
    let mut values = reps.into_values().collect::<Vec<_>>();
    values.sort();
    Some(values)
}

fn reduce(wire: &str) -> Option<Vec<String>> {
    if wire.len() > 4096
        || !wire.is_ascii()
        || !wire.contains("define-fun")
        || wire.contains(['\r', '|', '"'])
        || wire.contains("leading_zero")
        || wire.contains("max_size")
    {
        return None;
    }
    let normalized = wire
        .split('\n')
        .map(|line| line.split(';').next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    // Injective spelling changes for the integer checker's identifiers.
    let input = spaced(
        &normalized
            .replace("max-size", "max_size")
            .replace("leading-zero", "leading_zero"),
    );
    let commands = parse(&input)?;
    let (last, base) = commands.split_last()?;
    let [A("assert"), bad] = last.list()? else {
        return None;
    };
    let [A("not"), all] = bad.list()? else {
        return None;
    };
    let [A("and"), goals @ ..] = all.list()? else {
        return None;
    };
    if !(2..=12).contains(&goals.len()) {
        return None;
    }
    let mut ints = vec![];
    let mut def = None;
    let mut pre = String::new();
    let mut fuel = 2048;
    for cmd in base {
        match cmd.list()? {
            [A("declare-const"), id, A("Int")] => ints.push(id.name()?),
            [A("define-fun"), id, params, ty, body] if !params.list()?.is_empty() => {
                if def.is_some() {
                    return None;
                }
                let [param] = params.list()? else { return None };
                let [key, A("Int")] = param.list()? else {
                    return None;
                };
                let key = key.name()?;
                def = Some(match (id.atom()?, ty.atom()?) {
                    ("word", "Bool") => {
                        eval(body, key, 0)?;
                        Definition::Class(key, body)
                    }
                    ("octet", "Int") => {
                        let [A("mod"), q, A(r)] = body.list()? else {
                            return None;
                        };
                        let [A("div"), A(x), A(s)] = q.list()? else {
                            return None;
                        };
                        if *s != key || *x == key || !ints.contains(x) {
                            return None;
                        }
                        Definition::Digit(x, nat(r).filter(|n| *n > 0)?)
                    }
                    _ => return None,
                });
                continue;
            }
            _ => (),
        }
        if let Some(d) = &def {
            pre.push_str(&d.expand(cmd, &mut fuel)?);
        } else {
            let raw = text(cmd, None);
            if raw.contains("word") || raw.contains("octet") || raw.contains("let") {
                return None;
            }
            pre.push_str(&raw)
        }
        if pre.len() > 8192 {
            return None;
        }
    }
    let d = def?;
    let mut result = vec![];
    for goal in goals {
        let leaf = format!("{pre}(assert (not {}))", d.expand(goal, &mut fuel)?);
        Terms::parse_mode(&leaf, true)?;
        if matches!(d, Definition::Class(..)) {
            let input = spaced(&leaf);
            let cmds = parse(&input)?;
            let a = representatives(&cmds, "tail")?;
            let b = representatives(&cmds, "next")?;
            if a.len() * b.len() > 16 {
                return None;
            }
            for x in a {
                for y in &b {
                    let mut concrete = String::new();
                    for cmd in &cmds {
                        if matches!(cmd.list()?, [A("declare-const"), ..]) {
                            concrete.push_str(&text(cmd, None));
                        } else {
                            let updated = spaced(&text(cmd, Some(("tail", &x.to_string()))));
                            concrete.push_str(&text(
                                parse(&updated)?.first()?,
                                Some(("next", &y.to_string())),
                            ));
                        }
                    }
                    result.push(concrete);
                }
            }
        } else {
            result.push(leaf)
        }
    }
    Some(result)
}
pub(in crate::sequence_certificates) fn issue(wire: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    for leaf in reduce(wire)? {
        let (pool, claims) = Terms::parse_mode(&leaf, true)?;
        let (kind, proof) = if let Some(p) = cuts::issue(&pool, &claims) {
            (0, p)
        } else {
            (1, cases::issue(&leaf)?)
        };
        out.push(kind);
        out.extend(u16::try_from(proof.len()).ok()?.to_le_bytes());
        out.extend(proof);
        if out.len() > 9700 {
            return None;
        }
    }
    Some(out)
}
pub(in crate::sequence_certificates) fn check(wire: &str, mut proof: &[u8]) -> Option<()> {
    if proof.len() > 9700 {
        return None;
    }
    for leaf in reduce(wire)? {
        let (&kind, rest) = proof.split_first()?;
        let n = u16::from_le_bytes(rest.get(..2)?.try_into().ok()?) as usize;
        let p = rest.get(2..2 + n)?;
        match kind {
            0 => {
                let (pool, claims) = Terms::parse_mode(&leaf, true)?;
                cuts::check(&pool, &claims, p)?;
            }
            1 => cases::check(&leaf, p)?,
            _ => return None,
        }
        proof = rest.get(2 + n..)?;
    }
    proof.is_empty().then_some(())
}
