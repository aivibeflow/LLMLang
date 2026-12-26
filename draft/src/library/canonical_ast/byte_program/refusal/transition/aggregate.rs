//! Schema-directed wire rendering. At field i the vector contains the
//! prefix and all earlier properties in schema order. The inner scan
//! decodes complete, ordered fields, advances to the first unread byte
//! and accounts for exactly the matched tags. Tags are distinct. The
//! final equality excludes both skipped and unrecognized payloads.
use super::*;
mod values;
pub(super) const PAIR: &str = "json_key_value()";
pub(super) const TEXT: &str = "sourced_text_json()";
pub(super) const CLAUSE: &str = "clause_json()";
pub(super) const OUTCOME: &str = "outcome_json()";
pub(super) const TRAP: &str = "trap_action_json()";
pub(super) const COMMANDS: &str = "command_declaration_json()";
pub(super) const DECLARATION: &str = "syscall_declaration_json()";
pub(super) const SYSCALL: &str = "syscall_json()";
pub(super) const SINGLE: &str = "syscall_wrapper_json()";
pub(super) const ENTRY: &str = "abi_entry_json()";
pub(super) const BOUNDARY: &str = "boundary_json()";
pub(super) const SCHEMAS: [&str; 10] = [
    TEXT,
    CLAUSE,
    OUTCOME,
    TRAP,
    COMMANDS,
    DECLARATION,
    SYSCALL,
    SINGLE,
    ENTRY,
    BOUNDARY,
];
const STRING: &str = "json_string_bytes()";
const DECIMAL: &str = "decimal_bytes()";
type Field = (&'static str, u8, u8, u8);
// Contract field order, wire tag, representation and presence policy.
// Presence: optional, required, array, optional array, default zero,
// or fixed "recorded". Equal adjacent names form a one-of group.
fn schema(name: &str) -> Result<&'static [Field]> {
    Ok(match name {
        TEXT => &[("sources", 18, 0, 2), ("text", 10, 0, 1)],
        CLAUSE => &[("clause", 18, 10, 1), ("kind", 10, 0, 1)],
        OUTCOME => &[
            ("conditions", 10, 10, 1),
            ("errors", 26, 11, 1),
            ("observable_effects", 34, 10, 1),
            ("qualifications", 42, 10, 3),
            ("success", 18, 10, 1),
        ],
        TRAP => &[("kind", 10, 0, 1), ("trap_implementation_hash", 18, 0, 0)],
        COMMANDS => &[("commands", 10, 6, 1), ("declaration", 18, 12, 1)],
        DECLARATION => &[
            ("availability", 122, 0, 0),
            ("buffer_access", 66, 0, 0),
            ("buffer_parameter", 58, 0, 0),
            ("can_fail", 40, 3, 0),
            ("count_parameter", 50, 0, 0),
            ("errno", 74, 4, 0),
            ("evidence", 130, 0, 3),
            ("groups", 98, 14, 3),
            ("kind", 10, 0, 1),
            ("max_success", 16, 2, 0),
            ("meaning", 34, 0, 0),
            ("min_success", 24, 2, 0),
            ("mode", 82, 0, 0),
            ("mode", 114, 13, 0),
            ("outside_profile", 106, 0, 0),
            ("selector", 90, 0, 0),
        ],
        SYSCALL => &[
            ("declaration", 66, 12, 1),
            ("effects", 50, 0, 2),
            ("number", 16, 1, 4),
            ("outcome", 42, 15, 1),
            ("primitive_implementation_hash", 34, 0, 1),
            ("provided_contract_hash", 26, 0, 1),
            ("sources", 58, 0, 2),
            ("state", 2, 0, 5),
            ("syscall", 10, 0, 1),
        ],
        SINGLE => &[("", 10, 16, 1)],
        ENTRY => &[
            ("abi_call_sources", 34, 0, 2),
            ("abi_error_sources", 42, 0, 2),
            ("assumptions", 26, 0, 2),
            ("entry", 58, 17, 1),
            ("implementation_hash", 10, 0, 1),
            ("kernel_commit", 18, 0, 1),
            ("legacy_builtin_implementations", 50, 5, 1),
        ],
        BOUNDARY => &[("syscall_boundary", 50, 18, 1)],
        _ => return Err(bad()),
    })
}
pub(super) fn array(op: &Op) -> Result<Vec<u8>> {
    let Array(false, a) = op else {
        return Err(bad());
    };
    a.iter()
        .map(|v| match v {
            N(U8, n) => u8::try_from(*n).map_err(|_| bad()),
            _ => Err(bad()),
        })
        .collect()
}
fn table(ops: &[Op], spec: &[Field]) -> Result<()> {
    let [keys, kinds, modes, bytes, offsets, ids] = ops else {
        return Err(bad());
    };
    let (keys, kinds, modes, bytes, offsets, ids) = (
        array(keys)?,
        array(kinds)?,
        array(modes)?,
        array(bytes)?,
        array(offsets)?,
        array(ids)?,
    );
    require(
        [keys.len(), kinds.len(), modes.len(), ids.len()]
            .iter()
            .all(|n| *n == spec.len())
            && offsets.len() == spec.len() + 1,
    )?;
    for (i, (name, tag, kind, mode)) in spec.iter().enumerate() {
        require(
            (keys[i], kinds[i], modes[i]) == (*tag, *kind, *mode)
                && ids[i] != 0
                && bytes.get(offsets[i] as usize..offsets[i + 1] as usize) == Some(name.as_bytes())
                && (0..i).all(|j| keys[i] != keys[j] && (ids[i] == ids[j]) == (spec[j].0 == *name)),
        )?;
    }
    Ok(())
}
fn when<'a>(q: &mut Proof, op: &'a Op, predicate: &str) -> Result<&'a [Op]> {
    let Branch(cond, yes, no) = op else {
        return Err(bad());
    };
    require(no.is_empty())?;
    q.check(cond, predicate)?;
    Ok(yes)
}
fn push(q: &mut Proof, op: &Op, byte: u8) -> Result<()> {
    let Push(2, v) = op else { return Err(bad()) };
    q.check(v, &byte.to_string())
}
fn optional(q: &mut Proof, op: &Op, test: &str, b: u8) -> Result<()> {
    let [action] = when(q, op, test)? else {
        return Err(bad());
    };
    push(q, action, b)
}
fn literal(op: &Op, b: &[u8]) -> Result<()> {
    require(matches!(op,Extend(2,Bytes::Literal(data)) if data==b))
}
fn append(q: &mut Proof, op: &Op, guard: &Op, src: usize, name: &str) -> Result<()> {
    let (Replace(2, call), ExitIf(test, R(2))) = (op, guard) else {
        return Err(bad());
    };
    pinned(call, name)?;
    require(
        matches!(call.arguments.as_slice(),[Arg::Shared(Bytes::Buffer(i)),Arg::Shared(Bytes::Buffer(2))] if *i==src),
    )?;
    q.check(test, "(= len2 0)")
}
const ARRAY: &str = "(or (= s17 2) (= s17 3))";
const MAP: &str = "(or (= s16 5) (= s16 6))";
fn property(q: &mut Proof, ops: &[Op]) -> Result<()> {
    let [comma, Set(13, wrote), Set(14, R(18)), key, guard, colon] = ops else {
        return Err(bad());
    };
    optional(q, comma, "s13", b',')?;
    q.check(wrote, "true")?;
    append(q, key, guard, 21, STRING)?;
    push(q, colon, b':')
}
fn finish(q: &mut Proof, op: &Op) -> Result<()> {
    let Branch(missing, no, yes) = op else {
        return Err(bad());
    };
    q.check(missing, "(= s23 0)")?;
    let ([required, default], [array, map]) = (no.as_slice(), yes.as_slice()) else {
        return Err(bad());
    };
    q.fail(required, "(= s17 1)")?;
    let [name @ .., Branch(list, empty, other)] =
        when(q, default, "(or (= s17 2) (= s17 4) (= s17 5))")?
    else {
        return Err(bad());
    };
    property(q, name)?;
    q.check(list, "(= s17 2)")?;
    let ([brackets], [Branch(zero, digit, state)]) = (empty.as_slice(), other.as_slice()) else {
        return Err(bad());
    };
    literal(brackets, b"[]")?;
    q.check(zero, "(= s17 4)")?;
    let ([n], [recorded]) = (digit.as_slice(), state.as_slice()) else {
        return Err(bad());
    };
    push(q, n, b'0')?;
    literal(recorded, b"\"recorded\"")?;
    optional(q, array, ARRAY, b']')?;
    optional(q, map, MAP, b'}')
}
fn scan(q: &mut Proof, ops: &[Op], spec: &[Field], wrapped: bool) -> Result<()> {
    let [done, Let(_, Expr::Shared(call)), guard, tag, order, Set(24, R(27)), start, n, end, bounds, selected, Set(22, R(30))] =
        ops
    else {
        return Err(bad());
    };
    q.check(stop(done)?, "(or (>= s22 s10) (= s17 5))")?;
    pinned(call, TAG)?;
    require(matches!(
        call.arguments.as_slice(),
        [Arg::Shared(Bytes::Buffer(0)), Arg::Value(R(22))]
    ))?;
    q.fail(guard, "(= s26 0)")?;
    q.start(tag, "(mod s26 256)")?;
    q.fail(order, "(< s27 s24)")?;
    q.start(start, "(mod (div s26 256) 65536)")?;
    q.start(n, "(div s26 16777216)")?;
    q.start(end, "(ite (= (mod s27 8) 2) (+ s28 s29) s28)")?;
    q.fail(bounds, "(not (and (< s22 s30) (<= s28 s30 len0)))")?;
    let [cap, Set(11, total), Branch(first, open, other), View(Bytes::Slice(0, a, b)), items @ .., limit, Set(23, inc)] =
        when(q, selected, "(= s27 s15)")?
    else {
        return Err(bad());
    };
    q.fail(cap, "(> s11 32768)")?;
    q.check(total, "(+ s11 (- s30 s22))")?;
    q.check(first, if wrapped { "(= s23 0)" } else { "false" })?;
    let [duplicate, name @ .., array, map] = open.as_slice() else {
        return Err(bad());
    };
    q.fail(duplicate, "(= s14 s18)")?;
    property(q, name)?;
    optional(q, array, ARRAY, b'[')?;
    optional(q, map, MAP, b'{')?;
    let [repeated] = other.as_slice() else {
        return Err(bad());
    };
    let [unique, comma] = when(q, repeated, "(distinct s23 0)")? else {
        return Err(bad());
    };
    q.fail(unique, &format!("(not (or {ARRAY} {MAP}))"))?;
    push(q, comma, b',')?;
    require(matches!((&**a, &**b), (R(28), R(30))))?;
    values::check(q, items, spec)?;
    q.fail(limit, "(>= s23 32768)")?;
    q.check(inc, "(+ s23 1)")
}
pub(super) fn render(q: &mut Proof, p: &Program, name: &str) -> Result<()> {
    let [CloneBytes(Bytes::Buffer(1)), guard, tables @ .., size, len, total, first, wrote, last, open, Count(12, R(9), 1, ops), close, accounted] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    let spec = schema(name)?;
    table(tables, spec)?;
    q.variables(38, &[13]);
    q.fail(guard, "(> len0 32768)")?;
    for (op, val) in [
        (size, "len3"),
        (len, "len0"),
        (total, "0"),
        (first, "0"),
        (wrote, "false"),
        (last, "0"),
    ] {
        q.start(op, val)?
    }
    let wrapped = name != SINGLE;
    optional(q, open, if wrapped { "true" } else { "false" }, b'{')?;
    optional(q, close, if wrapped { "true" } else { "false" }, b'}')?;
    q.fail(accounted, "(distinct s11 len0)")?;
    require(matches!(p.result, R(2)))?;
    let [key, kind, mode, id, lo, hi, valid, View(Bytes::Slice(6, a, b)), cursor, count, prev, initial, Count(25, R(10), 1, body), finish_op] =
        ops.as_slice()
    else {
        return Err(bad());
    };
    for (op, val) in [
        (key, "(at3 s12)"),
        (kind, "(at4 s12)"),
        (mode, "(at5 s12)"),
        (id, "(at8 s12)"),
        (lo, "(at7 s12)"),
        (hi, "(at7 (+ 1 s12))"),
        (cursor, "0"),
        (count, "0"),
        (prev, "0"),
        (initial, "0"),
    ] {
        q.start(op, val)?
    }
    q.fail(valid, "(not (<= s19 s20 len6))")?;
    require(matches!((&**a, &**b), (R(19), R(20))))?;
    scan(q, body, spec, wrapped)?;
    finish(q, finish_op)
}

pub(super) use values::pair;
