//! Typed reference for the archived renderer's ordered expression arms.
use super::*;
use llmlang_spg::canonical_ast::{AuthoredMatchArm, AuthoredPattern, ByteRange, ScalarType};

fn arm(tags: &[u8], statements: Vec<S>) -> AuthoredMatchArm {
    let ranges = tags
        .iter()
        .map(|&tag| ByteRange {
            start: tag,
            end: tag,
        })
        .collect();
    AuthoredMatchArm {
        pattern: AuthoredPattern::ByteRanges(ranges),
        guard: None,
        statements,
    }
}

fn hex(index: E) -> E {
    at(var("hex"), index)
}

fn digits(name: &str, width: ScalarType) -> Vec<E> {
    let digit = |operator| {
        let index = bin(operator, var(name), num(width, 16));
        hex(if width == U8 { widen(index) } else { index })
    };
    vec![digit(Arith::Divide), digit(Arith::Remainder)]
}

fn register(name: &str) -> E {
    let mut elements = vec![byte(b'v')];
    elements.extend(digits(name, Usize));
    arr(elements)
}

fn record_byte(slot: E) -> E {
    widen(at(var("input"), bin(Arith::Add, var("offset"), slot)))
}

/// Reconstruct the ordered renderer operations and their exact vector effects.
pub(super) fn expressions(ops: &Ops) -> S {
    let empty = || S::Return(ops.clone(lit(b"")));
    let left = || ops.append(full("left", 3));
    let right = || ops.append(full("right", 3));

    let narrow = bin(Arith::Add, widen(var("first")), size(1));
    let wide = bin(
        Arith::Add,
        bin(Arith::Multiply, widen(var("first")), size(256)),
        widen(var("second")),
    );
    let allocation_digits = arr(vec![
        hex(bin(Arith::Divide, var("length"), size(256))),
        hex(bin(
            Arith::Remainder,
            bin(Arith::Divide, var("length"), size(16)),
            size(16),
        )),
        hex(bin(Arith::Remainder, var("length"), size(16))),
    ]);

    // Keep the internal return for a miss, even under the surrounding arm.
    let subtraction_or_multiplication = E::ValueIf {
        ty: shared(),
        condition: Box::new(eq("opcode", b'-')),
        then_statements: Vec::new(),
        then_value: Box::new(lit(b".checked_sub(")),
        else_statements: vec![branch(
            E::LogicalNot {
                operand: Box::new(eq("opcode", b'*')),
            },
            vec![empty()],
            Vec::new(),
        )],
        else_value: Box::new(lit(b".checked_mul(")),
    };
    let arithmetic = choose(
        shared(),
        eq("opcode", b'+'),
        lit(b".checked_add("),
        subtraction_or_multiplication,
    );

    S::Match {
        scrutinee: var("opcode"),
        arms: vec![
            arm(
                b"p",
                vec![
                    let_(
                        "parameter",
                        bits(2),
                        arr(vec![byte(b'p'), bin(Arith::Add, byte(b'0'), var("first"))]),
                    ),
                    ops.append(full("parameter", 2)),
                ],
            ),
            arm(
                b"c",
                vec![
                    ops.text(b"0x"),
                    let_("byte_offset", scalar(Usize), size(1)),
                    S::While {
                        condition: cmp(Cmp::LessOrEqual, var("byte_offset"), size(4)),
                        body: vec![
                            let_("byte", scalar(Usize), record_byte(var("byte_offset"))),
                            let_("digits", bits(2), arr(digits("byte", Usize))),
                            ops.append(full("digits", 2)),
                            set("byte_offset", bin(Arith::Add, var("byte_offset"), size(1))),
                        ],
                    },
                    ops.text(b"_u32 as i32"),
                ],
            ),
            arm(
                b"t",
                vec![
                    let_(
                        "literal",
                        shared(),
                        choose(shared(), eq("first", 0), lit(b"false"), lit(b"true")),
                    ),
                    ops.append(var("literal")),
                ],
            ),
            arm(b"iqmn", vec![left()]),
            arm(
                b"<=",
                vec![
                    let_(
                        "operator",
                        shared(),
                        choose(shared(), eq("opcode", b'<'), lit(b" < "), lit(b" == ")),
                    ),
                    left(),
                    ops.append(var("operator")),
                    right(),
                ],
            ),
            arm(
                b"aA",
                vec![
                    let_(
                        "length",
                        scalar(Usize),
                        choose(scalar(Usize), eq("opcode", b'A'), wide, narrow),
                    ),
                    let_("digits", bits(3), allocation_digits),
                    ops.text(b"[0_u8; 0x"),
                    ops.append(full("digits", 3)),
                    ops.text(b"]"),
                ],
            ),
            arm(
                b"u",
                vec![
                    let_("digits", bits(2), arr(digits("first", U8))),
                    ops.text(b"0x"),
                    ops.append(full("digits", 2)),
                    ops.text(b"_u8"),
                ],
            ),
            arm(
                b"j",
                vec![ops.text(b"u8::try_from("), left(), ops.text(b").ok()?")],
            ),
            arm(b"k", vec![ops.text(b"i32::from("), left(), ops.text(b")")]),
            arm(b"l", vec![left(), ops.text(b".len() as i32")]),
            arm(
                b"d",
                vec![
                    let_("step_index", scalar(Usize), record_byte(size(3))),
                    let_("step", bits(3), register("step_index")),
                    let_(
                        "inner",
                        shared(),
                        choose(
                            shared(),
                            var("in_block"),
                            lit(b"            "),
                            lit(b"        "),
                        ),
                    ),
                    let_(
                        "outer",
                        shared(),
                        choose(shared(), var("in_block"), lit(b"        "), lit(b"    ")),
                    ),
                    ops.text(b"{\n"),
                    ops.append(var("inner")),
                    ops.text(b"if "),
                    right(),
                    ops.text(b" < 0 || "),
                    ops.append(full("step", 3)),
                    ops.text(b" < 0 { return None; }\n"),
                    ops.append(var("inner")),
                    ops.text(b"let next = "),
                    right(),
                    ops.text(b".checked_add("),
                    ops.append(full("step", 3)),
                    ops.text(b")?;\n"),
                    ops.append(var("inner")),
                    ops.text(b"if next > "),
                    left(),
                    ops.text(b".len() as i32 { return None; }\n"),
                    ops.append(var("inner")),
                    ops.text(b"next\n"),
                    ops.append(var("outer")),
                    ops.text(b"}"),
                ],
            ),
            arm(
                b"C",
                vec![
                    ops.text(b"helper("),
                    branch(
                        cmp(Cmp::GreaterOrEqual, var("callee_arity"), byte(1)),
                        vec![right()],
                        Vec::new(),
                    ),
                    branch(
                        eq("callee_arity", 2),
                        vec![
                            let_("operand", scalar(Usize), record_byte(size(3))),
                            let_("argument", bits(3), register("operand")),
                            ops.text(b", "),
                            ops.append(full("argument", 3)),
                        ],
                        Vec::new(),
                    ),
                    ops.text(b")?"),
                ],
            ),
            arm(
                b"G",
                vec![
                    let_("third", scalar(Usize), record_byte(size(3))),
                    let_("fallback", bits(3), register("third")),
                    ops.text(b"usize::try_from("),
                    right(),
                    ops.text(b").ok().and_then(|index| "),
                    left(),
                    ops.text(b".get(index)).map_or("),
                    ops.append(full("fallback", 3)),
                    ops.text(b", |byte| i32::from(*byte))"),
                ],
            ),
            arm(
                b"R",
                vec![
                    ops.text(b"*"),
                    left(),
                    ops.text(b".get(usize::try_from("),
                    right(),
                    ops.text(b").ok()?)?"),
                ],
            ),
            arm(
                b"+-*",
                vec![
                    let_("operation", shared(), arithmetic),
                    left(),
                    ops.append(var("operation")),
                    right(),
                    ops.text(b")?"),
                ],
            ),
            AuthoredMatchArm {
                pattern: AuthoredPattern::Wildcard,
                guard: None,
                statements: vec![empty()],
            },
        ],
    }
}
