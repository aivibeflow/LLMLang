//! Replay the failure formula on a finite valid-request domain. The
//! generator supplies the input roles and cap from the resolved contract.
//! No expression, path, address or result is taken from a witness row.
use super::{Id, Node::*, Terms};

/// The typed parser distinguishes Booleans from integers. Encode false and
/// true as 0 and 1 here. Unknown values over-approximate unobserved cells
/// independently, even when two calls could denote the same value.
fn refuted(terms: &Terms, root: Id, length: Id, request: Id, read: &str, cap: u64) -> Option<u64> {
    let mut values = Vec::<Option<i128>>::with_capacity(terms.nodes.len());
    let mut count = 0;
    for len in 1..=i128::from(cap) {
        for pos in 0..len {
            for byte in 0..=u8::MAX {
                values.clear();
                for (id, node) in terms.nodes.iter().enumerate() {
                    let value = match node {
                        Bool(b) => Some(i128::from(*b)),
                        Number(n) => Some(*n),
                        Symbol(_, false) if id == length => Some(len),
                        Symbol(_, false) if id == request => Some(pos),
                        Call(op, args) => match (op.as_str(), args.as_slice()) {
                            (name, [k]) if name == read => {
                                (values[*k] == Some(pos)).then_some(i128::from(byte))
                            }
                            ("+" | "-" | "*", [x, y]) => match values[*x].zip(values[*y]) {
                                Some((a, b)) => Some(match op.as_str() {
                                    "+" => a.checked_add(b)?,
                                    "-" => a.checked_sub(b)?,
                                    "*" => a.checked_mul(b)?,
                                    _ => return None,
                                }),
                                None => None,
                            },
                            _ => return None,
                        },
                        Not(x) => values[*x].map(|v| i128::from(v == 0)),
                        And(xs) => {
                            if xs.iter().any(|x| values[*x] == Some(0)) {
                                Some(0)
                            } else if xs.iter().all(|x| values[*x] == Some(1)) {
                                Some(1)
                            } else {
                                None
                            }
                        }
                        Equal(a, b) => values[*a].zip(values[*b]).map(|(a, b)| i128::from(a == b)),
                        Less(a, b) => values[*a].zip(values[*b]).map(|(a, b)| i128::from(a < b)),
                        Choice(c, a, b) => match values[*c] {
                            Some(1) => values[*a],
                            Some(0) => values[*b],
                            _ if values[*a] == values[*b] => values[*a],
                            _ => None,
                        },
                        _ => return None,
                    };
                    values.push(value);
                }
                if values[root] != Some(0) {
                    return None;
                }
                count += 1;
            }
        }
    }
    Some(count)
}

/// Only for a freshly generated conditional VC. This checks the negated
/// claim under the stated domain. It cannot establish the domain itself.
pub(crate) fn valid_requests(
    wire: &str,
    cap: u64,
    length: &str,
    request: &str,
    read: &str,
) -> Option<u64> {
    if !(1..=8).contains(&cap) || length == request {
        return None;
    }
    let (terms, assertions) = Terms::parse_mode(wire, true)?;
    if terms.bindings.len() != 2 || terms.functions.len() != 1 || !terms.functions.contains(read) {
        return None;
    }
    let input = |name: &str| {
        let id = *terms.bindings.get(name)?;
        matches!(&terms.nodes[id],Symbol(s,false) if s==name).then_some(id)
    };
    refuted(
        &terms,
        *assertions.last()?,
        input(length)?,
        input(request)?,
        read,
        cap,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_requires_the_entire_domain_and_the_selected_cell() {
        let check = |claim: &str, cap: u64| {
            let wire=format!("(declare-const width Int) (declare-const cursor Int) (declare-fun at2 (Int) Int) (assert {claim})");
            valid_requests(&wire, cap, "width", "cursor", "at2")
        };
        assert_eq!(
            check(
                "(or (< cursor 0) (>= cursor width) (> (at2 cursor) 255))",
                3
            ),
            Some(1536)
        );
        assert_eq!(
            check("(and (= width 3) (= cursor 2) (= (at2 cursor) 255))", 3),
            None
        );
        assert_eq!(check("(> (at2 (+ cursor 1)) 255)", 2), None);
        assert_eq!(
            check("(and (< width 0) (> (at2 (+ cursor 1)) 255))", 1),
            Some(256)
        );
        assert_eq!(check("false", 0), None);
        assert_eq!(check("false", 9), None);
        assert_eq!(check("(= (+ cursor true) 1)", 2), None);
        assert_eq!(check("(= (div cursor 2) 3)", 2), None);
        assert_eq!(
            check(
                "(= (* (* 18446744073709551615 width) 18446744073709551615) 0)",
                2
            ),
            None
        );
    }
}
