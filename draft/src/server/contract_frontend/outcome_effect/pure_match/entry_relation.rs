//! ADR-082 logical result only. The scan's observed-index history,
//! provider resolution and actual read permissions remain separate.
use llmlang_spg::canonical_ast::verification_ir::terms::{Obligation, Sort::*, Term};
use llmlang_spg::FunctionSignature;

fn pred(op: &str, args: Vec<Term>) -> Term {
    Term::apply(op, Bool, args)
}

// Positional logical slots, independent of source names and implementation
// exits. An initialized immutable entry slice supplies tape[0..n).
// VIR v3 has no Option sort. Each query asks for a violation in one case.
pub(super) fn cases(sig: &FunctionSignature) -> Option<[Obligation; 2]> {
    let [slice, byte] = sig.typed["parameters"].as_array()?.as_slice() else {
        return None;
    };
    if slice["type"] != "ByteSlice" || byte["type"] != "U8"
        || sig.typed["result"] != "Option<USize>"
        || sig.typed.get("type_parameters").is_some()
        || sig.typed.get("callable_kind").is_some()
    {
        return None;
    }
    let n = Term::symbol("n", Int);
    let i = Term::symbol("i", Int);
    let hit = |index| pred("eq", vec![
        Term::apply("select", BV8, vec![Term::symbol("tape", Bytes), index]),
        Term::symbol("needle", BV8),
    ]);
    let absent = |limit| pred("prefix", vec![
        limit, pred("not", vec![hit(Term::apply("bound", Int, vec![]))]),
    ]);
    let some = pred("and", vec![
        pred("le", vec![Term::integer(0), i.clone()]),
        pred("lt", vec![i.clone(), n.clone()]),
        hit(i.clone()),
        absent(i),
    ]);
    let none = absent(n.clone());
    let entry = vec![
        pred("le", vec![Term::integer(0), n.clone()]),
        pred("le", vec![n, Term::integer(u64::MAX)]),
    ];
    let query = |relation, payload| {
        let mut slots = vec![("tape".into(), Bytes), ("needle".into(), BV8), ("n".into(), Int)];
        if payload {
            slots.push(("i".into(), Int));
        }
        let q = Obligation::new(slots, entry.clone(), pred("not", vec![relation])).ok()?;
        Obligation::decode(&q.encode().ok()?).ok()
    };
    Some([query(some, true)?, query(none, false)?])
}

struct Entry<'a> {
    tape: &'a [u8],
    needle: u8,
    index: Option<i128>,
}

// Finite interpretation of the checked fragment. Refuse any demand for
// a logical cell outside the supplied entry extent, even in a prefix.
impl Entry<'_> {
    fn int(&self, t: &Term, j: Option<i128>) -> Option<i128> {
        match (t.op.as_str(), t.atom.as_str()) {
            ("int", _) => Some(i128::from(t.atom.as_u64()?)),
            ("symbol", Some("n")) => Some(self.tape.len() as i128),
            ("symbol", Some("i")) => self.index,
            ("bound", _) => j,
            _ => None,
        }
    }

    fn byte(&self, t: &Term, j: Option<i128>) -> Option<u8> {
        match (t.op.as_str(), t.args.as_slice()) {
            ("symbol", []) if t.atom == "needle" => Some(self.needle),
            ("select", [a, i]) if a.op == "symbol" && a.atom == "tape" => {
                self.tape.get(usize::try_from(self.int(i, j)?).ok()?).copied()
            }
            _ => None,
        }
    }

    fn boolean(&self, t: &Term, j: Option<i128>) -> Option<bool> {
        Some(match (t.op.as_str(), t.args.as_slice()) {
            ("le", [a, b]) => self.int(a, j)? <= self.int(b, j)?,
            ("lt", [a, b]) => self.int(a, j)? < self.int(b, j)?,
            ("eq", [a, b]) => self.byte(a, j)? == self.byte(b, j)?,
            ("not", [a]) => !self.boolean(a, j)?,
            ("and", args) => {
                for arg in args {
                    if !self.boolean(arg, j)? {
                        return Some(false);
                    }
                }
                true
            }
            ("prefix", [limit, body]) if j.is_none() => {
                let end = usize::try_from(self.int(limit, None)?).ok()?;
                if end > self.tape.len() {
                    return None;
                }
                let mut all = true;
                for k in 0..end {
                    all &= self.boolean(body, Some(k as i128))?;
                }
                all
            }
            _ => return None,
        })
    }

    fn satisfies(&self, pair: &[Obligation; 2]) -> Option<bool> {
        let q = &pair[usize::from(self.index.is_none())];
        for p in q.premises() {
            if !self.boolean(p, None)? {
                return None;
            }
        }
        Some(!self.boolean(q.violation(), None)?)
    }
}

#[test]
fn maintained_first_match_value_relation() {
    let sig = super::first_byte();
    let pair = cases(&sig).unwrap();
    // docs/lang.md first matching position. Enumerate all slices through
    // length five over three octets, including high bits and duplicates.
    for n in 0..=5 {
        for mut code in 0..3usize.pow(n) {
            let tape: Vec<_> = (0..n).map(|_| {
                let byte = [0, 128, 255][code % 3];
                code /= 3;
                byte
            }).collect();
            for needle in [0, 1, 128, 255] {
                let expected = tape.iter().position(|&b| b == needle).map(|i| i as i128);
                for index in [None, Some(u64::MAX as i128)].into_iter()
                    .chain((-1..=i128::from(n)).map(Some))
                {
                    let entry = Entry { tape: &tape, needle, index };
                    assert_eq!(entry.satisfies(&pair), Some(index == expected),
                        "{tape:?} needle={needle} index={index:?}");
                }
            }
        }
    }
}

#[test]
fn reject_wrong_sorts_scope_and_unavailable_cells() {
    let mut sig = super::first_byte();
    let [_, none] = cases(&sig).unwrap();
    sig.typed["parameters"][1]["type"] = "I32".into();
    assert!(cases(&sig).is_none());
    let validate = |term| Obligation::new(none.declarations().to_vec(), vec![], term);
    let prefix = none.violation().args[0].clone();
    let body = prefix.args[1].clone();
    assert!(validate(body.clone()).is_err());
    assert!(validate(pred("prefix", vec![Term::apply("bound", Int, vec![]), body.clone()])).is_err());
    assert!(validate(pred("prefix", vec![Term::integer(1), prefix])).is_err());
    let mut mixed = body.clone();
    mixed.args[0].args[1] = Term::integer(0);
    assert!(validate(pred("prefix", vec![Term::integer(1), mixed])).is_err());
    let empty = Entry { tape: &[], needle: 0, index: None };
    let too_long = validate(pred("prefix", vec![Term::integer(1), body.clone()])).unwrap();
    assert_eq!(empty.boolean(too_long.violation(), None), None);
    assert_eq!(empty.boolean(&body, Some(0)), None);
}
