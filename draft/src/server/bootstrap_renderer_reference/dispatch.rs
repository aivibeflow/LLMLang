//! Independent renderer reference for record dispatch and expression headers.

use super::*;

/// Preserve the order of short-circuit opcode alternatives.
fn opcode_in(bytes: &[u8]) -> E {
    let mut tests = bytes.iter().map(|&opcode| eq("opcode", opcode));
    let first = tests.next().expect("nonempty opcode set");
    tests.fold(first, |left, right| E::LogicalOr {
        left: Box::new(left),
        right: Box::new(right),
    })
}

/// Choose the annotation for the expression before its operand is emitted.
fn annotation() -> E {
    let read_parameter = E::LogicalAnd {
        left: Box::new(var("reads")),
        right: Box::new(eq("first", 0)),
    };
    let slice_parameter = E::LogicalAnd {
        left: Box::new(eq("opcode", b'p')),
        right: Box::new(read_parameter),
    };
    let alternatives: [(E, &[u8]); 4] = [
        (slice_parameter, b": &[u8] = "),
        (opcode_in(b"tqn<="), b": bool = "),
        (opcode_in(b"ujR"), b": u8 = "),
        (opcode_in(b"aA"), b" = "),
    ];
    alternatives
        .into_iter()
        .rev()
        .fold(lit(b": i32 = "), |otherwise, (condition, value)| {
            choose(shared(), condition, lit(value), otherwise)
        })
}

/// Emit an assignment, preserving the different read paths of scalar and byte writes.
fn assignment(ops: &Ops) -> Vec<S> {
    let write = vec![
        let_(
            "value",
            scalar(Usize),
            widen(at(var("input"), bin(Arith::Add, var("offset"), size(3)))),
        ),
        let_(
            "byte",
            bits(3),
            arr(vec![
                byte(b'v'),
                at(var("hex"), bin(Arith::Divide, var("value"), size(16))),
                at(var("hex"), bin(Arith::Remainder, var("value"), size(16))),
            ]),
        ),
        ops.text(b"*"),
        ops.append(full("left", 3)),
        ops.text(b".get_mut(usize::try_from("),
        ops.append(full("right", 3)),
        ops.text(b").ok()?)? = "),
        ops.append(full("byte", 3)),
    ];
    let scalar = vec![
        ops.append(full("left", 3)),
        ops.text(b" = "),
        ops.append(full("right", 3)),
    ];
    vec![
        let_(
            "indentation",
            shared(),
            choose(shared(), var("in_block"), lit(b"        "), lit(b"    ")),
        ),
        ops.append(var("indentation")),
        branch(eq("opcode", b'W'), write, scalar),
        ops.text(b";\n"),
    ]
}

/// Emit the prefix and annotation for an expression record, then its payload.
fn expression(ops: &Ops) -> Vec<S> {
    vec![
        let_(
            "name",
            bits(3),
            arr(vec![
                byte(b'v'),
                at(var("hex"), bin(Arith::Divide, var("index"), size(16))),
                at(var("hex"), bin(Arith::Remainder, var("index"), size(16))),
            ]),
        ),
        branch(var("in_block"), vec![ops.text(b"    ")], vec![]),
        ops.text(b"    let "),
        branch(opcode_in(b"mnaA"), vec![ops.text(b"mut ")], vec![]),
        ops.append(full("name", 3)),
        let_("annotation", shared(), annotation()),
        ops.append(var("annotation")),
        super::expressions::expressions(ops),
        ops.text(b";\n"),
    ]
}

/// Derive the ordered branch chain for one record.
pub(super) fn dispatch(ops: &Ops) -> S {
    let cases = [
        (
            eq("opcode", b'b'),
            vec![
                ops.text(b"    if "),
                ops.append(full("left", 3)),
                ops.text(b" {\n"),
                set("in_block", E::Bool(true)),
            ],
        ),
        (
            eq("opcode", b'w'),
            vec![ops.text(b"    loop {\n"), set("in_block", E::Bool(true))],
        ),
        (
            opcode_in(b"re"),
            vec![
                branch(
                    eq("opcode", b'r'),
                    vec![
                        ops.text(b"        return Some("),
                        ops.append(full("left", 3)),
                        ops.text(b");\n"),
                    ],
                    vec![],
                ),
                ops.text(b"    }\n"),
                set("in_block", E::Bool(false)),
            ],
        ),
        (
            eq("opcode", b'x'),
            vec![
                ops.text(b"        if "),
                ops.append(full("left", 3)),
                ops.text(b" { break; }\n"),
            ],
        ),
        (opcode_in(b"sW"), assignment(ops)),
    ];
    let mut otherwise = expression(ops);
    for (condition, body) in cases.into_iter().rev() {
        otherwise = vec![branch(condition, body, otherwise)];
    }
    otherwise.pop().expect("renderer record dispatch")
}
