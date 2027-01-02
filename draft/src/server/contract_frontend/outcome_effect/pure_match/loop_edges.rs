//! Structural paths for one synchronous counted loop. These are pending
//! guards and checked operations, not a replay, reachability or proof.
use llmlang_spg::canonical_ast::{
    AstEnvelope, BodyType, BorrowRole, CheckedArithmetic, Comparison, Expression as E,
    LoopDirection, LoopMeasure, Place, ScalarCallableForm, ScalarCallableKind,
    ScalarType::{U8, Usize}, Statement as S,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq)]
enum Event<'a> {
    Define(u32, &'a E),
    Read { region: u32, index: u32 },
    Guard(&'a E, bool),
    Update(u32, &'a E),
    Return(&'a E),
    Header,
}
use Event::*;
type Path<'a> = Vec<Event<'a>>;

#[derive(Debug, PartialEq)]
struct Loop<'a> {
    entry: Path<'a>,
    measure: &'a LoopMeasure,
    edges: Vec<Path<'a>>,
}

// Retain the actual expression on each guard. Record observations in
// operand order, before splitting control. No speculative arm reads.
fn observe<'a>(e: &'a E, path: &mut Path<'a>) -> Option<()> {
    match e {
        E::Binding { .. } | E::Integer { .. } => (),
        E::Index { base, index } => {
            let (E::Binding { id: region }, E::Binding { id: at }) =
                (&**base, &**index) else { return None };
            path.push(Read { region: *region, index: *at });
        }
        E::Compare { left, right, .. } => {
            observe(left, path)?;
            observe(right, path)?;
        }
        _ => return None,
    }
    Some(())
}

fn walk<'a>(block: &'a [S], mut live: Vec<Path<'a>>, ends: &mut Vec<Path<'a>>)
    -> Option<Vec<Path<'a>>>
{
    for stmt in block {
        if live.is_empty() { return None; }
        match stmt {
            S::If { condition, then_branch, else_branch } => {
                if live.len() * 2 + ends.len() > 32 { return None; }
                for path in &mut live { observe(condition, path)?; }
                let mut yes = live.clone();
                for path in &mut yes { path.push(Guard(condition, true)); }
                for path in &mut live { path.push(Guard(condition, false)); }
                let mut next = walk(then_branch, yes, ends)?;
                next.extend(walk(else_branch, live, ends)?);
                live = next;
            }
            S::Assign { place: Place::Local { id }, value: value @ E::CheckedArithmetic {
                operator: CheckedArithmetic::Add, left, right,
            }} if matches!(&**left, E::Binding { id: src } if src == id)
                && matches!(&**right, E::Integer { ty: Usize, .. }) => {
                for path in &mut live { path.push(Update(*id, value)); }
            }
            S::Return { value } => {
                for mut path in live.drain(..) {
                    match value {
                        E::SomeInteger { payload: Usize, operand } => observe(operand, &mut path)?,
                        E::OptionNone { payload: Usize } => (),
                        _ => return None,
                    }
                    path.push(Return(value));
                    ends.push(path);
                }
            }
            _ => return None,
        }
    }
    Some(live)
}

fn extract(ast: &AstEnvelope) -> Option<Loop<'_>> {
    ast.validate().ok()?;
    let body = &ast.body;
    if body.callable_form != ScalarCallableForm::Ordinary
        || body.callable_kind != ScalarCallableKind::Synchronous
        || !body.parameters.iter().all(|p| matches!(p, BodyType::Scalar(U8 | Usize))
            || matches!(p, BodyType::Sequence { role: BorrowRole::Shared, element }
                if **element == BodyType::Scalar(U8)))
        || body.result != BodyType::Option(Box::new(BodyType::Scalar(Usize)))
    {
        return None;
    }
    let mut stmts = body.statements.iter();
    let mut entry = vec![];
    let (condition, measure, block) = loop {
        match stmts.next()? {
            S::Let { id, ty: BodyType::Scalar(Usize), initializer } => {
                match initializer {
                    E::Integer { ty: Usize, .. } => (),
                    E::SliceLen { operand } if matches!(&**operand, E::Binding { .. }) => (),
                    _ => return None,
                }
                entry.push(Define(*id, initializer));
            }
            S::While { condition, measure, body }
                if measure.direction == LoopDirection::IncrementToBound =>
                break (condition, measure, body),
            _ => return None,
        }
    };
    entry.push(Header);
    let mut head = vec![];
    observe(condition, &mut head)?;
    let mut run = head.clone();
    run.push(Guard(condition, true));
    head.push(Guard(condition, false));
    let mut edges = vec![];
    for mut path in walk(block, vec![run], &mut edges)? {
        path.push(Header);
        edges.push(path);
    }
    if !walk(stmts.as_slice(), vec![head], &mut edges)?.is_empty() { return None; }
    Some(Loop { entry, measure, edges })
}

// Exact inspect_spg(raw) of the two staged Memory declarations from
// a9261225. Check record inputs without reconstructing a template body.
#[cfg(test)]
pub(super) fn fixture() -> (AstEnvelope, AstEnvelope) {
    let raw = include_bytes!("memory_v3.json");
    assert_eq!(format!("{:x}", Sha256::digest(raw)),
        "3163316258ddd2715410847ab657ed92283b69b374dfca010b3d294461f84ecf");
    let tables: Value = serde_json::from_slice(raw).unwrap();
    let load = |key: &str| {
        let row = &tables["functions"][key];
        assert_eq!(row["implHash"], key);
        assert_eq!(row["arch"], "");
        assert_eq!(row["os"], "");
        let pin = row["functionSignatureHash"].as_str().unwrap();
        let text = tables["function_signatures"][pin]["functionSignatureContent"].as_str().unwrap();
        let sig = llmlang_spg::resolve_function_signature(&super::manifest(), pin, text).unwrap();
        let ast: AstEnvelope = serde_json::from_value(row["semanticBody"].clone()).unwrap();
        ast.validate().unwrap();
        assert_eq!(llmlang_spg::semantic_identity::body_hash(&row["semanticBody"]).unwrap(), row["bodyHash"]);
        let input = json!({
            "body_hash": row["bodyHash"],
            "canonical_body": {"text": row["canonicalBody"], "version": row["canonicalTextVersion"]},
            "function_signature_hash": pin,
            "provided_contract_hash": row["providedContractHash"]
        });
        let digest = Sha256::new().chain_update(b"llmlang-implementation/v3\0")
            .chain_update(serde_json::to_vec(&input).unwrap()).finalize();
        assert_eq!(format!("{digest:x}"), key);
        (ast, sig)
    };
    let (scan, sig) = load("c0f6d4f87b6d19f63a05e283d6eac71bfe4b099af82bf58c38dfc380eb4e7aab");
    assert_eq!(sig, super::first_byte());
    let (append, _) = load("c1e5ed7b85015e9e408f321ae8e62ae488cbdb2ea42cd75807bec2132e01bfaa");
    (scan, append)
}

#[test]
fn staged_loop_observes_only_on_active_paths() {
    let (ast, append) = fixture();
    assert!(extract(&append).is_none());
    let trace = extract(&ast).unwrap();
    assert_eq!(trace.measure.counter, 2);
    assert!(matches!(trace.measure.bound, E::Binding { id: 3 }));
    assert!(matches!(trace.entry.as_slice(),
        [Define(2, E::Integer { value, .. }), Define(3, E::SliceLen { operand }), Header]
        if value == "0" && matches!(&**operand, E::Binding { id: 0 })));
    let [hit, miss, exit] = trace.edges.as_slice() else { panic!() };
    let [Guard(head, true), Read { region: 0, index: 2 }, Guard(test, true),
         Return(E::SomeInteger { operand, .. })] = hit.as_slice() else { panic!() };
    assert!(matches!(&**operand, E::Binding { id: 2 }));
    assert!(matches!(head, E::Compare { operator: Comparison::Less, left, right }
        if matches!(&**left, E::Binding { id: 2 }) && matches!(&**right, E::Binding { id: 3 })));
    assert!(matches!(test, E::Compare { operator: Comparison::Equal, right, .. }
        if matches!(&**right, E::Binding { id: 1 })));
    assert!(matches!(miss.as_slice(), [Guard(h, true), Read { region: 0, index: 2 },
        Guard(t, false), Update(2, E::CheckedArithmetic { right, .. }), Header]
        if h == head && t == test && matches!(&**right, E::Integer { value, .. } if value == "1")));
    assert!(matches!(exit.as_slice(), [Guard(h, false), Return(E::OptionNone { .. })] if h == head));
}

#[test]
fn changed_typed_edges_remain_distinguishable() {
    let (original, _) = fixture();
    let mut ast = original.clone();
    let S::While { body, .. } = &mut ast.body.statements[2] else { panic!() };
    let S::If { condition: E::Compare { operator, .. }, .. } = &mut body[0] else { panic!() };
    *operator = Comparison::NotEqual;
    let changed = extract(&ast).unwrap();
    let before = extract(&original).unwrap();
    assert_ne!(changed.edges[0], before.edges[0]);
    assert_ne!(changed.edges[1], before.edges[1]);
    assert_eq!(changed.edges[2], before.edges[2]);
    let mut ast = original.clone();
    let S::While { body, .. } = &mut ast.body.statements[2] else { panic!() };
    let S::Assign { value: E::CheckedArithmetic { right, .. }, .. } = &mut body[1] else { panic!() };
    let E::Integer { value, .. } = &mut **right else { panic!() };
    *value = "2".into();
    // A changed step with the original unit-step measure is invalid.
    assert!(ast.validate().is_err());
    assert!(extract(&ast).is_none());

    let mut ast = original.clone();
    let S::While { body, .. } = &mut ast.body.statements[2] else { panic!() };
    let S::If { then_branch, .. } = &mut body[0] else { panic!() };
    let S::Return { value: E::SomeInteger { operand, .. } } = &mut then_branch[0] else { panic!() };
    **operand = E::Binding { id: 3 };
    let wrong_result = extract(&ast).unwrap();
    assert_ne!(wrong_result.edges[0], before.edges[0]);
    assert_eq!(wrong_result.edges[1..], before.edges[1..]);
    assert!(matches!(wrong_result.edges[0].last(), Some(Return(E::SomeInteger { operand, .. }))
        if matches!(&**operand, E::Binding { id: 3 })));
}

mod obligations;
