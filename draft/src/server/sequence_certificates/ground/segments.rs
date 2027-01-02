//! Fragment 12. A common ordered word of literals and ground applications
//! of the selected octet function. Its result sort is Int, so identical
//! applications agree for every interpretation, without assuming a range.
use super::Expr;
use Expr::Atom as A;

#[derive(PartialEq, Eq)]
pub(crate) enum Byte {
    Literal(u8),
    Lane(u32, u8),
}
fn number(x: &Expr) -> Option<u32> {
    let t = x.atom()?;
    let i = t.parse::<u32>().ok()?;
    (i.to_string() == t).then_some(i)
}
fn value(x: &Expr) -> Option<Byte> {
    if let Some([A("octet"), a, i]) = x.list() {
        let lane = number(i)?;
        if lane >= 4 {
            return None;
        }
        return Some(Byte::Lane(number(a)?, lane as u8));
    }
    Some(Byte::Literal(number(x)?.try_into().ok()?))
}
pub(crate) fn words(wire: &str) -> Option<(Vec<Byte>, Vec<Byte>)> {
    if wire.len() > 16384 || !wire.is_ascii() {
        return None;
    }
    let text = wire.replace('(', " ( ").replace(')', " ) ");
    let mut tokens = text.split_ascii_whitespace().peekable();
    let decl = Expr::read(&mut tokens, 0)?;
    let [A("declare-fun"), A("octet"), args, A("Int")] = decl.list()? else {
        return None;
    };
    if !matches!(args.list()?, [A("Int"), A("Int")])
        || !matches!(
            Expr::read(&mut tokens, 0)?.list()?,
            [A("declare-const"), A("op"), A("Int")]
        )
    {
        return None;
    }
    let mut actual = Vec::new();
    let mut spec = Vec::new();
    loop {
        let cmd = Expr::read(&mut tokens, 0)?;
        match cmd.list()? {
            [A("define-fun"), A(name), params, A("Int"), v]
                if params.list()?.is_empty()
                    && **name == format!("byte{}", actual.len())
                    && actual.len() < 254 =>
            {
                actual.push(value(v)?)
            }
            [A("assert"), expr] if tokens.next().is_none() && !actual.is_empty() => {
                let [A("or"), len, tests @ ..] = expr.list()? else {
                    return None;
                };
                let [A("distinct"), n, m] = len.list()? else {
                    return None;
                };
                if tests.len() != actual.len()
                    || number(n)? as usize != actual.len()
                    || number(m)? as usize != tests.len()
                {
                    return None;
                }
                for (i, test) in tests.iter().enumerate() {
                    let [A("distinct"), A(name), v] = test.list()? else {
                        return None;
                    };
                    if **name != format!("byte{i}") {
                        return None;
                    }
                    spec.push(value(v)?);
                }
                return Some((actual, spec));
            }
            _ => return None,
        }
    }
}
pub(in crate::sequence_certificates) fn issue(wire: &str) -> Option<Vec<u8>> {
    let (actual, spec) = words(wire)?;
    if actual != spec {
        return None;
    }
    let mut out = vec![actual.len() as u8];
    for byte in actual {
        match byte {
            Byte::Literal(n) => out.extend([0, n]),
            Byte::Lane(array, index) => {
                out.push(1);
                out.extend(array.to_le_bytes());
                out.push(index);
            }
        }
    }
    Some(out)
}
pub(in crate::sequence_certificates) fn check(wire: &str, trace: &[u8]) -> Option<()> {
    let (actual, spec) = words(wire)?;
    let mut bytes = trace.iter().copied();
    if bytes.next()? as usize != actual.len() {
        return None;
    }
    for (a, b) in actual.into_iter().zip(spec) {
        let decoded = match bytes.next()? {
            0 => Byte::Literal(bytes.next()?),
            1 => Byte::Lane(
                u32::from_le_bytes([bytes.next()?, bytes.next()?, bytes.next()?, bytes.next()?]),
                bytes.next()?,
            ),
            _ => return None,
        };
        if a != decoded || b != decoded {
            return None;
        }
    }
    bytes.next().is_none().then_some(())
}
