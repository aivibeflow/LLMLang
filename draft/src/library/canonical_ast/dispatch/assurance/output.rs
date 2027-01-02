//! Derive the write trace from the actual producer slots. The result is
//! conditional on the decoded records supplied to the selected calls
//! and on a successful transfer. It says nothing about kernel delivery.
use super::*;
use crate::canonical_ast::{byte_program::refusal::guarantees, file_buffer};

impl<'a> Node<'a> {
    pub(super) fn parent(self) -> Result<Self> {
        let i = (self.1 + 1..self.0.len())
            .find(|&i| self.0[i].0 <= self.1)
            .ok_or_else(bad)?;
        Ok(Self(self.0, i, self.2))
    }
    pub(super) fn local_for(self, id: usize) -> Result<Self> {
        let mut locals = self
            .0
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(s.2,Op::Local(i,_) if i==id));
        let (i, _) = locals.next().ok_or_else(bad)?;
        require(locals.next().is_none())?;
        Ok(Self(self.0, i, self.2))
    }
    pub(super) fn imported(self, role: Role) -> Result<Vec<Self>> {
        require(matches!(self.op(),Op::Import(s) if self.2.get(s) == Some(&role)))?;
        self.args()
    }
    pub(super) fn pair(self) -> Result<(Self, Self)> {
        let [a, b] = *self.args()?.as_slice() else {
            return Err(bad());
        };
        Ok((a, b))
    }
}
fn field_stream(
    providers: &Providers<'_>,
    root: Node<'_>,
    id: usize,
    count: u64,
    errors: &mut Vec<String>,
) -> Result<(usize, usize, usize)> {
    let init = root.local_for(id)?.one()?;
    let [empty] = *init.imported(Role::Vector(VectorOp::Clone))?.as_slice() else {
        return Err(bad());
    };
    require(empty.literal()?.is_empty())?;
    let mut result = None;
    for (i, s) in root.0.iter().enumerate() {
        if !matches!(s.2,Op::Assign(j,_) if j==id) {
            continue;
        }
        require(result.is_none() && matches!(s.2, Op::Assign(_, false)))?;
        let call = Node(root.0, i, root.2).one()?;
        let Op::Direct(pin) = call.op() else {
            return Err(bad());
        };
        let row = providers.0.get(pin).ok_or_else(bad)?;
        require(guarantees(
            row["provided_contract_hash"].as_str().ok_or_else(bad)?,
            "length_delimited_fields()",
        ))?;
        let [prefix, table, n] = *call.args()?.as_slice() else {
            return Err(bad());
        };
        require(matches!(prefix.op(), Op::Window(false, false, true)))?;
        let (raw, end) = prefix.pair()?;
        errors.push(format!("(distinct {} {count})", n.number()?));
        result = Some((raw.slot()?, end.slot()?, table.slot()?));
    }
    result.ok_or_else(bad)
}
// Follow a 64-byte source through the only writer. Each completed
// iteration copies the identical index, and no other store can change it.
fn key(
    root: Node<'_>,
    id: usize,
    providers: &Providers<'_>,
    selected: (usize, usize, usize),
    indirect: bool,
    errors: &mut Vec<String>,
) -> Result<()> {
    require(matches!(root.local_for(id)?.one()?.op(), Op::Zeroes(64)))?;
    let mut count = 0;
    for (i, op) in root.0.iter().enumerate() {
        require(!matches!(op.2,Op::Assign(j,_) if j==id))?;
        if !matches!(op.2,Op::Store(j) if j==id) {
            continue;
        }
        count += 1;
        let store = Node(root.0, i, root.2);
        let (value, dst) = store.pair()?;
        let j = dst.slot()?;
        require(matches!(value.op(), Op::At))?;
        let (base, index) = value.pair()?;
        let (raw, _, locations) = selected;
        let start = if indirect {
            let view = root.local_for(base.slot()?)?.one()?;
            let [source, start, end] = *view.args()?.as_slice() else {
                return Err(bad());
            };
            let (offset, width) = end.pair()?;
            require(
                matches!(view.op(), Op::Window(false, true, true))
                    && source.slot()? == raw
                    && index.slot()? == j
                    && matches!(end.op(),Op::Binary(op)if op=="+")
                    && offset.slot()? == start.slot()?
                    && width.number()? == 64,
            )?;
            start
        } else {
            let (start, byte) = index.pair()?;
            require(
                base.slot()? == raw
                    && matches!(index.op(),Op::Binary(op)if op=="+")
                    && byte.slot()? == j,
            )?;
            start
        };
        // Both descriptors use the third field. Its high 32 bits are
        // the start offset, while the low word holds the byte length.
        let cast = root.local_for(start.slot()?)?.one()?;
        require(matches!(cast.op(), Op::Cast))?;
        let shift = cast.one()?;
        let (location, bits) = shift.pair()?;
        require(matches!(shift.op(),Op::Binary(op) if op==">>"))?;
        let call = root.local_for(location.slot()?)?.one()?;
        let Op::Direct(pin) = call.op() else {
            return Err(bad());
        };
        let row = providers.0.get(pin).ok_or_else(bad)?;
        let (fields, column) = call.pair()?;
        require(
            fields.slot()? == locations
                && guarantees(
                    row["provided_contract_hash"].as_str().ok_or_else(bad)?,
                    "field_location_le()",
                ),
        )?;
        errors.push(format!(
            "(or (distinct {} 32) (distinct {} 2))",
            bits.number()?,
            column.number()?
        ));
        let block = store.parent()?;
        let cycle = block.parent()?;
        let (test, body) = cycle.pair()?;
        let (current, limit) = test.pair()?;
        let init = root.local_for(j)?;
        let args = cycle.parent()?.args()?;
        require(
            args.windows(2)
                .any(|pair| pair[0].1 == init.1 && pair[1].1 == cycle.1)
                && init.one()?.number()? == 0
                && matches!(cycle.op(), Op::While)
                && matches!(test.op(),Op::Binary(op) if op=="<")
                && current.slot()? == j
                && body.1 == block.1,
        )?;
        let steps = body.args()?;
        let (increment, writes) = steps.split_last().ok_or_else(bad)?;
        require(
            matches!(increment.op(),Op::Assign(k,true) if *k==j)
                && writes.iter().all(|x| matches!(x.op(), Op::Store(_))),
        )?;
        errors.push(format!(
            "(or (distinct {} 64) (distinct {} 1))",
            limit.number()?,
            increment.one()?.number()?
        ));
    }
    require(count == 1)
}
pub(super) fn check(
    providers: &Providers<'_>,
    root: Node<'_>,
    routes: bool,
    errors: &mut Vec<String>,
) -> Result<()> {
    let mut fields = None;
    let mut records = vec![];
    let mut output = None;
    let mut appends = BTreeSet::new();
    for (i, s) in root.0.iter().enumerate() {
        let node = Node(root.0, i, root.2);
        match &s.2 {
            Op::Direct(pin) => {
                let ast = &providers.0.get(pin).ok_or_else(bad)?["canonical_body"];
                require(ast["body"]["kind"] != KIND)?;
                if ast["body"]["kind"] != file_buffer::KIND
                    || file_buffer::decode(ast)?.0 != file_buffer::WRITE
                {
                    continue;
                }
                let receiver = node.one()?.slot()?;
                let ret = node.parent()?;
                let block = ret.parent()?;
                let [_, extend, last] = *block.args()?.as_slice() else {
                    return Err(bad());
                };
                require(
                    matches!(ret.op(), Op::Return)
                        && last.1 == ret.1
                        && matches!(block.op(), Op::Block),
                )?;
                let [to, suffix] = *extend.imported(Role::Vector(VectorOp::Extend))?.as_slice() else {
                    return Err(bad());
                };
                require(to.slot()? == receiver)?;
                records.push((receiver, suffix.slot()?));
                appends.insert(extend.1);
            }
            Op::Import(name) if root.2.get(name) == Some(&Role::Io(IoOp::WriteAll)) => {
                require(output.is_none())?;
                let (file, bytes) = node.pair()?;
                let owner = bytes.slot()?;
                let parent = node.parent()?;
                let [_, init, lf, extend, final_lf, stdout, write] =
                    *parent.parent()?.args()?.as_slice()
                else {
                    return Err(bad());
                };
                require(
                    write.1 == parent.1
                        && init.local()? == owner
                        && matches!(file.op(),Op::FileLoan(f) if *f==stdout.local()?),
                )?;
                let source = stdout.one()?.args()?;
                source
                    .first()
                    .ok_or_else(bad)?
                    .imported(Role::Io(IoOp::Stdout))?;
                let [implementation] = *init.one()?.imported(Role::Vector(VectorOp::Clone))?.as_slice() else {
                    return Err(bad());
                };
                let [to, contract] = *extend.imported(Role::Vector(VectorOp::Extend))?.as_slice()
                else {
                    return Err(bad());
                };
                require(to.slot()? == owner)?;
                for event in [lf, final_lf] {
                    let [dest, byte] = *event.imported(Role::Vector(VectorOp::Push))?.as_slice() else {
                        return Err(bad());
                    };
                    require(dest.slot()? == owner)?;
                    errors.push(format!("(distinct {} 10)", byte.number()?));
                }
                output = Some(owner);
                fields = Some((implementation.slot()?, contract.slot()?));
                appends.extend([lf.1, extend.1, final_lf.1]);
            }
            _ => (),
        }
    }
    let [(function, signature), other] = records.as_slice() else {
        return Err(bad());
    };
    require((*function, *signature) == *other && function != signature)?;
    let selected = field_stream(providers, root, *function, 6, errors)?;
    require(field_stream(providers, root, *signature, 2, errors)? == selected)?;
    let (implementation, contract) = fields.ok_or_else(bad)?;
    if routes {
        selection::check(
            providers,
            root,
            selected,
            [*function, *signature, implementation, contract],
            errors,
        )?;
    }
    key(root, implementation, providers, selected, false, errors)?;
    key(root, contract, providers, selected, true, errors)?;
    let owner = output.ok_or_else(bad)?;
    for (i, s) in root.0.iter().enumerate() {
        match &s.2 {
            Op::Import(name)
                if matches!(
                    root.2.get(name),
                    Some(Role::Vector(VectorOp::Push | VectorOp::Extend))
                ) =>
            {
                let (target, _) = Node(root.0, i, root.2).pair()?;
                if [owner, *function, *signature].contains(&target.slot()?) {
                    require(appends.contains(&i))?
                }
            }
            Op::Assign(j, _) if *j == owner => return Err(bad()),
            Op::Store(j) if [owner, *function, *signature].contains(j) => return Err(bad()),
            _ => (),
        }
    }
    Ok(())
}
