//! Fragment 13. Split integer-valued definitions exhaustively, retaining
//! each guard at its original lexical position. Both branches must type
//! check. Proof leaves use the existing linear elimination checker.
use super::{cuts, Expr, Terms};
use Expr::Atom as A;
fn print(x: &Expr) -> String {
    match x {
        A(s) => match *s {
            "prior" => "at0",
            "expected" => "at1",
            other => other,
        }
        .to_owned(),
        Expr::List(xs) => format!("({})", xs.iter().map(print).collect::<Vec<_>>().join(" ")),
    }
}
fn split(rhs: &Expr, guard: String, key: &str, arms: &mut Vec<String>) -> Option<()> {
    if arms.len() >= 16 {
        return None;
    }
    if let Some([A("ite"), test, t, e]) = rhs.list() {
        let cond = print(test);
        split(t, format!("{guard}(assert {cond})"), key, arms)?;
        split(e, format!("{guard}(assert (not {cond}))"), key, arms)?;
    } else {
        arms.push(format!("{guard}(define-fun {key} () Int {})", print(rhs)));
    }
    Some(())
}
fn leaves(wire: &str) -> Option<Vec<String>> {
    if wire.len() > 4096
        || !wire.is_ascii()
        || wire.contains(';')
        || wire.contains("at0")
        || wire.contains("at1")
    {
        return None;
    }
    let text = wire.replace('(', " ( ").replace(')', " ) ");
    let mut t = text.split_ascii_whitespace().peekable();
    let mut leaves = vec![String::new()];
    let mut original = String::new();
    while t.peek().is_some() {
        let cmd = Expr::read(&mut t, 0)?;
        original.push_str(&print(&cmd));
        let mut arms = vec![];
        match cmd.list()? {
            [A("define-fun"), id, args, A("Int"), rhs] if args.list()?.is_empty() => {
                id.name()?;
                split(rhs, String::new(), &print(id), &mut arms)?;
            }
            _ => arms.push(print(&cmd)),
        }
        if arms.len() * leaves.len() > 16 {
            return None;
        }
        leaves = leaves
            .iter()
            .flat_map(|x| arms.iter().map(move |arm| format!("{x}{arm}")))
            .collect();
    }
    // Type-check the complete formula as well as every path. The only
    // renamings are injective since neither destination occurs on input.
    if leaves.len() < 2 {
        return None;
    }
    Terms::parse_mode(&original, true)?;
    Some(leaves)
}
pub(in crate::sequence_certificates) fn issue(wire: &str) -> Option<Vec<u8>> {
    let mut bytes = vec![];
    for leaf in leaves(wire)? {
        let (pool, claims) = Terms::parse_mode(&leaf, true)?;
        let trace = cuts::issue(&pool, &claims)?;
        bytes.extend(u16::try_from(trace.len()).ok()?.to_le_bytes());
        bytes.extend(trace);
        if bytes.len() > 8192 {
            return None;
        }
    }
    Some(bytes)
}
pub(in crate::sequence_certificates) fn check(wire: &str, mut proof: &[u8]) -> Option<()> {
    if proof.len() > 8192 {
        return None;
    }
    for leaf in leaves(wire)? {
        let (pool, claims) = Terms::parse_mode(&leaf, true)?;
        let n = u16::from_le_bytes(proof.get(..2)?.try_into().ok()?) as usize;
        cuts::check(&pool, &claims, proof.get(2..2 + n)?)?;
        proof = proof.get(2 + n..)?;
    }
    proof.is_empty().then_some(())
}
