//! Trace all successful exits for the three output commands. File
//! results and all data-dependent tests may refuse. An unclassified
//! branch is adversarial: both arms remain reachable. A success without
//! a write is permitted only outside these commands.
use super::*;
mod locations;
use crate::canonical_ast::byte_program::refusal::guarantees;

impl<'a> Node<'a> {
    fn binary(self, op: &str) -> Result<(Self, Self)> {
        require(matches!(self.op(),Op::Binary(s) if s==op))?;
        self.pair()
    }
    fn guarded_by(self) -> Result<Self> {
        let branch = self.parent()?;
        require(matches!(branch.op(), Op::Branch))?;
        let [test, yes] = *branch.args()?.as_slice() else {
            return Err(bad());
        };
        require(yes.1 == self.1)?;
        Ok(test)
    }
    fn assignment(self, slot: usize) -> Result<Self> {
        let mut writes = self
            .0
            .iter()
            .enumerate()
            .filter(|(_, step)| matches!(step.2,Op::Assign(i,_)if i==slot));
        let (index, write) = writes.next().ok_or_else(bad)?;
        require(writes.next().is_none() && matches!(write.2, Op::Assign(_, false)))?;
        Ok(Self(self.0, index, self.2))
    }
    fn rejection(self) -> Result<Self> {
        require(matches!(self.op(), Op::Branch))?;
        let (test, fail) = self.pair()?;
        require(fail.result()?.number()? == 1)?;
        Ok(test)
    }
}
// Track immutable selectors using their definitions, independent of
// alpha names. For resolve the source explicitly requires argc >= 3.
struct Flags {
    resolve: usize,
    export: usize,
    by_id: usize,
    either: usize,
    select: usize,
    snapshot: usize,
    other: Vec<usize>,
}
impl Flags {
    fn derive(root: Node) -> Result<Self> {
        let top = root.args()?;
        let [resolve, export, by_id, either, bundle, bindings, records, structures, verification, _, snapshot, select, ..] =
            top.as_slice()
        else {
            return Err(bad());
        };
        for flag in [
            resolve,
            export,
            by_id,
            either,
            bundle,
            bindings,
            records,
            structures,
            verification,
            snapshot,
            select,
        ] {
            require(matches!(flag.op(), Op::Local(_, false)))?;
        }
        let (argc, command) = resolve.one()?.binary("&&")?;
        let (n, min) = argc.binary(">=")?;
        require(n.slot()? == 0 && min.number()? == 3)?;
        command.eq_literal(1, b"resolve")?;
        for (node, name) in [
            (export, "selected-fields"),
            (by_id, "implementation-fields"),
            (bundle, "bundle-snapshot"),
        ] {
            node.one()?.eq_literal(1, name.as_bytes())?;
        }
        // These four disjoint command selectors share a namespace. It is
        // local to the checked dispatcher, independent of package imports.
        let (_, selector) = bindings.one()?.binary("==")?;
        let records_owner = member_name(
            selector
                .literal()?
                .strip_suffix(b"-bindings")
                .ok_or_else(bad)?,
        )?;
        for (node, suffix) in [
            (bindings, "bindings"),
            (records, "records"),
            (structures, "structures"),
            (verification, "verification"),
        ] {
            node.one()?
                .eq_literal(1, format!("{records_owner}-{suffix}").as_bytes())?;
        }
        let (a, b) = either.one()?.binary("||")?;
        require(a.slot()? == export.local()? && b.slot()? == by_id.local()?)?;
        let (a, b) = select.one()?.binary("||")?;
        require(a.slot()? == export.local()? && b.slot()? == resolve.local()?)?;
        let (special, ordinary) = snapshot.one()?.binary("||")?;
        let (outputs, group) = special.binary("||")?;
        require(outputs.slot()? == either.local()? && group.slot()? == bundle.local()?)?;
        ordinary.binary("&&")?.1.eq_literal(1, b"snapshot")?;
        Ok(Self {
            resolve: resolve.local()?,
            export: export.local()?,
            by_id: by_id.local()?,
            either: either.local()?,
            select: select.local()?,
            snapshot: snapshot.local()?,
            other: vec![
                bindings.local()?,
                records.local()?,
                structures.local()?,
                verification.local()?,
            ],
        })
    }
    fn viable(&self, mut n: Node, command: usize) -> Result<bool> {
        while n.1 + 1 < n.0.len() {
            let parent = n.parent()?;
            if matches!(parent.op(), Op::Branch) {
                let args = parent.args()?;
                let [test, yes, ..] = args.as_slice() else {
                    return Err(bad());
                };
                if n.1 != test.1 {
                    if let Op::Slot(i) = test.op() {
                        let flag = if self.other.contains(i) {
                            false
                        } else if *i == self.snapshot || *i == self.either {
                            command != self.resolve
                        } else if [self.export, self.by_id, self.resolve].contains(i) {
                            *i == command
                        } else {
                            n = parent;
                            continue;
                        };
                        if flag != (yes.1 == n.1) {
                            return Ok(false);
                        }
                    }
                }
            }
            n = parent;
        }
        Ok(true)
    }
}

fn exits(root: Node, flags: &Flags, errors: &mut Vec<String>) -> Result<()> {
    let mut writers = BTreeSet::new();
    for (i, step) in root.0.iter().enumerate() {
        if !matches!(step.2, Op::Return) {
            continue;
        }
        let ret = Node(root.0, i, root.2);
        let value = ret.one()?;
        if matches!(value.op(), Op::Direct(_)) {
            let command = ret.parent()?.guarded_by()?.slot()?;
            require([flags.export, flags.by_id].contains(&command) && writers.insert(command))?;
            continue;
        }
        let Op::Number(status) = value.op() else {
            continue;
        };
        let parent = ret.parent()?;
        if matches!(parent.op(),Op::Arm(s) if s=="Ok (())") {
            let m = parent.parent()?;
            require(matches!(m.op(), Op::Match))?;
            m.args()?
                .first()
                .ok_or_else(bad)?
                .imported(Role::Io(IoOp::WriteAll))?;
            require(writers.insert(flags.resolve))?;
            continue;
        }
        for command in [flags.resolve, flags.export, flags.by_id] {
            if !flags.viable(ret, command)? {
                continue;
            }
            // The snapshot completion block has two terminal conditional
            // writes. Its last return is reachable only if both tests are false.
            let mut covered = false;
            if matches!(parent.op(), Op::Block) {
                let siblings = parent.args()?;
                for node in siblings.iter().take_while(|x| x.1 != ret.1) {
                    if !matches!(node.op(), Op::Branch) {
                        continue;
                    }
                    if let [test, body] = node.args()?.as_slice() {
                        if matches!(test.op(),Op::Slot(id)if *id==command)
                            && matches!(body.op(), Op::Block)
                        {
                            if let [guard, append, terminal] = body.args()?.as_slice() {
                                guard.rejection()?;
                                append.imported(Role::Vector(VectorOp::Extend))?;
                                require(
                                    matches!(terminal.op(), Op::Return)
                                        && matches!(terminal.one()?.op(), Op::Direct(_)),
                                )?;
                                covered = true;
                            }
                        }
                    }
                }
            }
            if !covered {
                errors.push(format!("(= {status} 0)"));
                break;
            }
        }
    }
    require(writers.len() == 3)
}

// A selected function is copied only after checking two 64-byte pins
// using the high word of the little-endian field-location helper.
fn pin(
    providers: &Providers<'_>,
    source: (usize, usize, usize),
    nodes: &[Node],
    column: u64,
    expected: usize,
    errors: &mut Vec<String>,
) -> Result<()> {
    let [word, start, guard] = nodes else {
        return Err(bad());
    };
    require(matches!(word.op(), Op::Local(_, false)) && matches!(start.op(), Op::Local(_, false)))?;
    let call = word.one()?;
    let Op::Direct(id) = call.op() else {
        return Err(bad());
    };
    let row = providers.0.get(id).ok_or_else(bad)?;
    require(guarantees(
        row["provided_contract_hash"].as_str().ok_or_else(bad)?,
        "field_location_le()",
    ))?;
    let (fields, index) = call.pair()?;
    require(fields.slot()? == source.2)?;
    let cast = start.one()?;
    require(matches!(cast.op(), Op::Cast))?;
    let (v, bits) = cast.one()?.binary(">>")?;
    require(v.slot()? == word.local()?)?;
    let (view, wanted) = guard.rejection()?.binary("!=")?;
    require(wanted.slot()? == expected && matches!(view.op(), Op::Window(false, true, true)))?;
    let [raw, begin, end] = *view.args()?.as_slice() else {
        return Err(bad());
    };
    let (base, width) = end.binary("+")?;
    require(
        raw.slot()? == source.0
            && begin.slot()? == start.local()?
            && base.slot()? == start.local()?,
    )?;
    errors.push(format!(
        "(or (distinct {} {column}) (distinct {} 32) (distinct {} 64))",
        index.number()?,
        bits.number()?,
        width.number()?
    ));
    Ok(())
}

pub(super) fn check(
    providers: &Providers<'_>,
    root: Node,
    source: (usize, usize, usize),
    [function, signature, implementation, required]: [usize; 4],
    errors: &mut Vec<String>,
) -> Result<()> {
    let flags = Flags::derive(root)?;
    exits(root, &flags, errors)?;
    let sig = root.assignment(signature)?.parent()?;
    let (emit, matches) = sig.guarded_by()?.binary("&&")?;
    let (key, wanted) = matches.binary("==")?;
    require(emit.slot()? == flags.either && wanted.slot()? == 7)?;
    let key_id = key.slot()?;
    let key_view = root.local_for(key_id)?.one()?;
    let [raw, l, r] = *key_view.args()?.as_slice() else {
        return Err(bad());
    };
    require(matches!(key_view.op(), Op::Window(false, true, true)) && raw.slot()? == source.0)?;
    errors.push(format!(
        "(or (distinct {} 2) (distinct {} 66))",
        l.number()?,
        r.number()?
    ));
    let (_, table) = sig.parent()?.parent()?.guarded_by()?.binary("&&")?;
    let (mode, number) = table.binary("==")?;
    errors.push(format!("(distinct {} 2)", number.number()?));
    let store = root.assignment(function)?;
    let block = store.parent()?;
    require(block.guarded_by()?.slot()? == flags.either)?;
    let [location, start, guard, assign] = *block.args()?.as_slice() else {
        return Err(bad());
    };
    require(assign.1 == store.1)?;
    pin(providers, source, &[location, start, guard], 3, 7, errors)?;
    let selected = block.parent()?.parent()?;
    locations::check(
        providers,
        source,
        mode.slot()?,
        sig.parent()?.parent()?.parent()?,
        selected.parent()?,
    )?;
    let (table, eligible) = selected.guarded_by()?.binary("&&")?;
    let (m, n) = table.binary("==")?;
    require(m.slot()? == mode.slot()?)?;
    errors.push(format!("(distinct {} 1)", n.number()?));
    let (via_binding, direct) = eligible.binary("||")?;
    for (selector, flag, expected) in [
        (via_binding, flags.select, implementation),
        (direct, flags.by_id, 4),
    ] {
        let (active, equal) = selector.binary("&&")?;
        let (candidate, pin) = equal.binary("==")?;
        require(active.slot()? == flag && candidate.slot()? == key_id && pin.slot()? == expected)?;
    }
    let [location, start, contract, guard, copy, ..] = *selected.args()?.as_slice() else {
        return Err(bad());
    };
    require(copy.1 == block.parent()?.1 && matches!(contract.op(), Op::Local(_, false)))?;
    let choice = contract.one()?;
    require(matches!(choice.op(), Op::Branch))?;
    let [e, y, n] = *choice.args()?.as_slice() else {
        return Err(bad());
    };
    require(e.slot()? == flags.either && y.slot()? == 5 && n.slot()? == required)?;
    pin(
        providers,
        source,
        &[location, start, guard],
        2,
        contract.local()?,
        errors,
    )
}
