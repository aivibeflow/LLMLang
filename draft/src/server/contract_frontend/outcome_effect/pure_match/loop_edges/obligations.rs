//! Conditional VIR preparation only. Assumes a stable initialized shared
//! byte loan with exact entry length, lifetime, read permissions, no
//! conflicting aliases or concurrent mutation, and valid representable
//! physical addresses for in-range cells. Logical selects do not establish
//! those facts. No pointer is needed for the empty interval.
use super::*;
use super::super::entry_relation::cases;
use llmlang_spg::canonical_ast::verification_ir::terms::{Obligation, Sort::*, Term};
use llmlang_spg::FunctionSignature;

type Jobs = Vec<(usize, &'static str, Obligation)>;

fn op(name: &str, args: &[&Term]) -> Term {
    let sort = match name { "add" => Int, "store" => Ints, _ => Bool };
    Term::apply(name, sort, args.iter().map(|t| (*t).clone()).collect())
}

// Substitute only the free payload slot. Inserted terms are closed
// with respect to the lexical prefix binder.
fn instantiate(t: &Term, i: &Term) -> Term {
    if t.op == "symbol" && t.atom == "i" { return i.clone(); }
    let mut result = t.clone();
    result.args = t.args.iter().map(|a| instantiate(a, i)).collect();
    result
}

fn prepare(ast: &AstEnvelope, sig: &FunctionSignature) -> Option<Jobs> {
    let trace = extract(ast)?;
    if !matches!(ast.body.parameters.as_slice(), [BodyType::Sequence { .. }, BodyType::Scalar(U8)]) {
        return None;
    }
    let [some, none] = cases(sig)?;
    if some.premises() != none.premises() { return None; }
    let mut slots = none.declarations().to_vec();
    slots.extend([("cursor".into(), Int), ("count".into(), Int), ("history".into(), Ints)]);
    let mut jobs = Jobs::new();
    let mut emit = |edge, phase, path: &[Term], violation| -> Option<()> {
        let q = Obligation::new(slots.clone(), path.to_vec(), violation).ok()?;
        jobs.push((edge, phase, Obligation::decode(&q.encode().ok()?).ok()?));
        Some(())
    };

    let zero = Term::integer(0);
    let one = Term::integer(1);
    let n = Term::symbol("n", Int);
    let head = Term::symbol("cursor", Int);
    let count = Term::symbol("count", Int);
    let history = Term::symbol("history", Ints);
    let recorded = |h: &Term, j: &Term| op("eq", &[
        &Term::apply("select", Int, vec![h.clone(), j.clone()]), j,
    ]);
    // Extend the actual None relation's body with a distinct observation
    // requirement, sharing its bound index. Never assume the next prefix.
    let [absence] = none.violation().args.as_slice() else { return None };
    let [limit, miss] = absence.args.as_slice() else { return None };
    if none.violation().op != "not" || absence.op != "prefix" || limit != &n { return None; }
    let prefix = |h: &Term, k: &Term| {
        let j = Term::apply("bound", Int, vec![]);
        op("prefix", &[k, &op("and", &[&recorded(h, &j), miss])])
    };
    let inv = |x: &Term, k: &Term, h: &Term| op("and", &[
        &op("le", &[&zero, x]), &op("le", &[x, &n]), &op("eq", &[k, x]), &prefix(h, k),
    ]);
    let counter = trace.measure.counter;
    let E::Binding { id: end } = trace.measure.bound else { return None };
    let [Define(id, E::Integer { value, .. }), Define(len, E::SliceLen { operand }), Header]
        = trace.entry.as_slice() else { return None };
    if *id != counter || *len != end || !matches!(&**operand, E::Binding { id: 0 }) {
        return None;
    }
    let initial = Term::integer(value.parse().ok()?);
    emit(0, "init", none.premises(), op("not", &[&inv(&initial, &zero, &history)]))?;
    for (ordinal, path) in trace.edges.iter().enumerate() {
        let edge = ordinal + 1;
        let mut guards = none.premises().to_vec();
        guards.push(inv(&head, &count, &history));
        let mut cursor = head.clone();
        let mut k = count.clone();
        let mut h = history.clone();
        let mut pending = None;
        let mut finished = false;
        for event in path {
            if finished { return None; }
            let word = |expr: &E| match expr {
                E::Binding { id } if *id == counter => Some(cursor.clone()),
                E::Binding { id } if *id == end => Some(n.clone()),
                E::Integer { ty: Usize, value } => Some(Term::integer(value.parse().ok()?)),
                _ => None,
            };
            let mut require = |phase, claim: Term| emit(edge, phase, &guards, op("not", &[&claim]));
            match event {
                Read { region: 0, index } if pending.is_none() => {
                    let at = word(&E::Binding { id: *index })?;
                    require("read", op("and", &[&op("le", &[&zero, &at]), &op("lt", &[&at, &n])]))?;
                    h = op("store", &[&h, &k, &at]);
                    k = op("add", &[&k, &one]);
                    pending = Some((*index, at));
                }
                Guard(E::Compare { operator, left, right }, taken) => {
                    let test = match (&**left, &**right, operator) {
                        (E::Index { base, index }, E::Binding { id: 1 },
                            Comparison::Equal | Comparison::NotEqual) => {
                            let (id, at) = pending.take()?;
                            if !matches!(&**base, E::Binding { id: 0 })
                                || !matches!(&**index, E::Binding { id: i } if *i == id) { return None; }
                            let byte = Term::apply("select", BV8, vec![Term::symbol("tape", Bytes), at]);
                            let eq = op("eq", &[&byte, &Term::symbol("needle", BV8)]);
                            if *operator == Comparison::Equal { eq } else { op("not", &[&eq]) }
                        }
                        (_, _, Comparison::Less) if pending.is_none() =>
                            op("lt", &[&word(left)?, &word(right)?]),
                        _ => return None,
                    };
                    guards.push(if *taken { test } else { op("not", &[&test]) });
                }
                Update(dst, E::CheckedArithmetic { operator: CheckedArithmetic::Add, left, right })
                    if *dst == counter && pending.is_none() => {
                    let next = op("add", &[&word(left)?, &word(right)?]);
                    require("checked_add", op("le", &[&next, &Term::integer(u64::MAX)]))?;
                    cursor = next;
                }
                Header if pending.is_none() => {
                    require("preserve", inv(&cursor, &k, &h))?;
                    require("progress", op("gt", &[&cursor, &head]))?;
                    finished = true;
                }
                Return(E::SomeInteger { operand, .. }) if pending.is_none() => {
                    let pos = word(operand)?;
                    require("hit_trace", op("and", &[
                        &op("eq", &[&k, &op("add", &[&pos, &one])]),
                        &prefix(&h, &pos), &recorded(&h, &pos),
                    ]))?;
                    emit(edge, "some", &guards, instantiate(some.violation(), &pos))?;
                    finished = true;
                }
                Return(E::OptionNone { .. }) if pending.is_none() => {
                    require("exit_trace", op("and", &[&op("eq", &[&k, &n]), &prefix(&h, &n)]))?;
                    emit(edge, "none", &guards, none.violation().clone())?;
                    finished = true;
                }
                _ => return None,
            }
        }
        if !finished { return None; }
    }
    Some(jobs)
}

#[test]
fn memory_loop_vcs_are_derived_before_any_solver() {
    let (ast, append) = fixture();
    let sig = super::super::first_byte();
    let jobs = prepare(&ast, &sig).unwrap();
    assert!(prepare(&append, &sig).is_none());
    assert_eq!(jobs.iter().map(|(e, p, _)| (*e, *p)).collect::<Vec<_>>(), [
        (0,"init"), (1,"read"), (1,"hit_trace"), (1,"some"), (2,"read"),
        (2,"checked_add"), (2,"preserve"), (2,"progress"), (3,"exit_trace"), (3,"none"),
    ]);
    for (edge, phase, q) in &jobs {
        println!("VC {edge} {phase} {}", String::from_utf8(q.encode().unwrap()).unwrap());
    }
    assert_eq!(jobs[1].2, jobs[4].2); // Same read, before testing the byte.
    assert_eq!(jobs[1].2.premises().len(), 4);
    assert_eq!(jobs[3].2.premises().len(), 5);
    assert_eq!(jobs[5].2.premises().last().unwrap(),
        &op("not", &[jobs[3].2.premises().last().unwrap()]));
    let [some, none] = cases(&sig).unwrap();
    assert_eq!(jobs[3].2.violation(), &instantiate(some.violation(), &Term::symbol("cursor", Int)));
    assert_eq!(jobs[9].2.violation(), none.violation());
    assert_eq!(jobs[9].2.premises().last().unwrap(), &op("not", &[jobs[1].2.premises().last().unwrap()]));

    let mut changed = ast.clone();
    let S::While { body, .. } = &mut changed.body.statements[2] else { panic!() };
    let S::If { condition: E::Compare { operator, .. }, .. } = &mut body[0] else { panic!() };
    *operator = Comparison::NotEqual;
    let inverted = prepare(&changed, &sig).unwrap();
    assert_ne!(inverted[3], jobs[3]);
    assert_ne!(inverted[6], jobs[6]);
    assert_eq!(inverted[9], jobs[9]);

    let mut changed = ast.clone();
    let S::While { body, .. } = &mut changed.body.statements[2] else { panic!() };
    let S::If { then_branch, .. } = &mut body[0] else { panic!() };
    let S::Return { value: E::SomeInteger { operand, .. } } = &mut then_branch[0] else { panic!() };
    **operand = E::Binding { id: 3 };
    let wrong = prepare(&changed, &sig).unwrap();
    assert_ne!(wrong[2], jobs[2]);
    assert_eq!(wrong[3].2.violation(), &instantiate(some.violation(), &Term::symbol("n", Int)));
    assert_ne!(wrong[3], jobs[3]);
    assert_eq!(wrong[6], jobs[6]);

    let mut changed = ast.clone();
    let S::While { body, .. } = &mut changed.body.statements[2] else { panic!() };
    let S::Assign { value: E::CheckedArithmetic { right, .. }, .. } = &mut body[1] else { panic!() };
    let E::Integer { value, .. } = &mut **right else { panic!() };
    *value = "2".into();
    assert!(prepare(&changed, &sig).is_none());

    let mut changed = ast.clone();
    let S::While { body, .. } = &mut changed.body.statements[2] else { panic!() };
    let S::If { condition: E::Compare { left, .. }, .. } = &mut body[0] else { panic!() };
    let E::Index { index, .. } = &mut **left else { panic!() };
    **index = E::Binding { id: 3 };
    let past_end = prepare(&changed, &sig).unwrap();
    assert_ne!(past_end[1], jobs[1]);
    assert_ne!(past_end[6], jobs[6]);
    assert_eq!(past_end[9], jobs[9]);

    // New history is required only in the conclusion of preservation.
    let preserve = &jobs[6].2;
    let post = &preserve.violation().args[0];
    let extended = &post.args[3];
    assert_eq!(extended.op, "prefix");
    assert_eq!(extended.args[0], op("add", &[&Term::symbol("count", Int), &Term::integer(1)]));
    let selected = &extended.args[1].args[0].args[0];
    assert_eq!(selected.op, "select");
    assert_eq!(selected.args[0], op("store", &[
        &Term::symbol("history", Ints), &Term::symbol("count", Int), &Term::symbol("cursor", Int),
    ]));
    assert_eq!(selected.args[1], Term::apply("bound", Int, vec![]));
    assert_eq!(preserve.premises(), jobs[5].2.premises());
    assert_eq!(preserve.premises()[2].args[3].args[0], Term::symbol("count", Int));
}
