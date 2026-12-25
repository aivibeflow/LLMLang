//! Show that the record recognizer dominates both selected vector
//! assignments. On tables 1 and 2 neither bypass flag can be true,
//! and the mode translation leaves the table number unchanged.
use super::*;

fn mode_is(test: Node, mode: usize, expected: u64) -> Result<()> {
    let (id, n) = test.binary("==")?;
    require(id.slot()? == mode && n.number()? == expected)
}
fn either(test: Node, mode: usize, a: u64, b: u64) -> Result<()> {
    let (l, r) = test.binary("||")?;
    mode_is(l, mode, a)?;
    mode_is(r, mode, b)
}
fn flag(local: Node) -> Result<Node> {
    require(matches!(local.op(), Op::Local(_, false)))?;
    Ok(local.one()?.binary("&&")?.1)
}
fn negated(v: Node) -> Result<Node> {
    require(matches!(v.op(), Op::Unary))?;
    v.one()
}
pub(super) fn check(
    package: &crate::Package,
    source: (usize, usize, usize),
    mode: usize,
    signature: Node,
    function: Node,
) -> Result<()> {
    let frame = function.parent()?;
    require(signature.parent()?.1 == frame.1 && matches!(frame.op(), Op::Block))?;
    let [rule, structure, refusal, ..] = *frame.args()?.as_slice() else {
        return Err(bad());
    };
    require(refusal.1 < signature.1 && refusal.1 < function.1)?;
    mode_is(flag(rule)?, mode, 7)?;
    either(flag(structure)?, mode, 12, 13)?;
    let (_, fallback) = refusal.rejection()?.binary("||")?;
    let (normal, failed) = fallback.binary("&&")?;
    let (a, b) = normal.binary("&&")?;
    require(negated(a)?.slot()? == rule.local()? && negated(b)?.slot()? == structure.local()?)?;
    let parser = negated(failed)?;
    let Op::Direct(pin) = parser.op() else {
        return Err(bad());
    };
    let row = package.tables["functions"].get(pin).ok_or_else(bad)?;
    require(guarantees(
        row["provided_contract_hash"].as_str().ok_or_else(bad)?,
        "recognize_record()",
    ))?;
    let [bytes, wire, fields] = *parser.args()?.as_slice() else {
        return Err(bad());
    };
    let (raw, end) = bytes.pair()?;
    require(
        matches!(bytes.op(), Op::Window(false, false, true))
            && matches!(fields.op(), Op::Window(true, false, false))
            && (raw.slot()?, end.slot()?, fields.one()?.slot()?) == source,
    )?;
    let wire = frame.local_for(wire.slot()?)?;
    require(matches!(wire.op(), Op::Local(_, false)))?;
    let choice = wire.one()?;
    let [special, _, rest] = *choice.args()?.as_slice() else {
        return Err(bad());
    };
    require(matches!(choice.op(), Op::Branch) && matches!(rest.op(), Op::Branch))?;
    mode_is(special.binary("&&")?.1, mode, 7)?;
    let [run, _, identity] = *rest.args()?.as_slice() else {
        return Err(bad());
    };
    let run = frame.local_for(run.slot()?)?;
    either(flag(run)?, mode, 14, 15)?;
    require(identity.slot()? == mode)?;
    // The locations belong to this raw frame until the consumer runs.
    // No new exclusive loan, direct write, or change of length can
    // intervene. Also rule out changing the table after translating it.
    let last = signature.1.max(function.1);
    require(run.1 < wire.1 && wire.1 < parser.1 && parser.1 < last)?;
    for i in run.1 + 1..=last {
        let node = Node(frame.0, i);
        match node.op() {
            Op::Assign(id, _) if *id == mode => return Err(bad()),
            Op::Assign(id, _) | Op::Store(id)
                if i > parser.1 && [source.0, source.1, source.2].contains(id) =>
            {
                return Err(bad())
            }
            Op::Window(true, _, _) if i > parser.1 => {
                let args = node.args()?;
                let target = args.first().ok_or_else(bad)?.slot()?;
                require(target != source.0 && target != source.2)?;
            }
            _ => (),
        }
    }
    Ok(())
}
