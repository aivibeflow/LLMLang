//! Instantiation of the record grammar in the typed source's local state.
//! Every accepted fragment describes tests in order and exact effects.

use super::{
    super::Header, arithmetic, assign, binding, compare, constant, not_selected, ordered, read,
    reject, require, size, store, tag, Comparison, ConversionMode, Math, Record, ScalarType, State,
    E, S,
};
use crate::Result;

struct Grammar<'a> {
    header: &'a Header,
    state: &'a State,
    record: &'a Record,
}

impl Grammar<'_> {
    fn left(&self, kind: u8) -> E {
        equal(binding(self.record.left), constant(kind))
    }

    fn right(&self, kind: u8) -> E {
        equal(binding(self.record.right), constant(kind))
    }

    fn index_plus(&self, delta: u64) -> E {
        arithmetic(Math::Add, binding(self.state.index), size(delta))
    }

    fn prior(&self, index: u32) -> E {
        compare(Comparison::Less, binding(index), binding(self.state.index))
    }

    fn third_kind(&self, kind: u8) -> E {
        equal(
            read(self.state.kinds, binding(self.record.third)),
            constant(kind),
        )
    }

    fn inactive(&self) -> E {
        equal(binding(self.state.end), size(0))
    }

    fn open(&self, operand: u32, closer: u8) -> Vec<S> {
        vec![
            assign(self.state.start, self.index_plus(1)),
            assign(self.state.end, binding(operand)),
            assign(self.state.closer, constant(closer)),
        ]
    }

    fn opener_guard(&self, target: u32, minimum: u64) -> [E; 2] {
        [
            compare(
                Comparison::Greater,
                binding(target),
                self.index_plus(minimum),
            ),
            compare(Comparison::Less, binding(target), binding(self.state.count)),
        ]
    }

    fn register(&self) -> Vec<E> {
        let arity = E::IntegerConversion {
            source: ScalarType::U8,
            target: ScalarType::Usize,
            mode: ConversionMode::Proof,
            operand: Box::new(binding(self.header.input_arity)),
        };
        vec![
            compare(Comparison::Less, binding(self.record.first), arity),
            binding(self.record.unary),
        ]
    }
}

fn equal(left: E, right: E) -> E {
    compare(Comparison::Equal, left, right)
}

fn and(left: E, right: E) -> E {
    E::LogicalAnd {
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn or(left: E, right: E) -> E {
    E::LogicalOr {
        left: Box::new(left),
        right: Box::new(right),
    }
}

enum Outcome {
    Direct(E, Vec<S>),
    Register,
    Allocate,
    Call,
}

/// This table expresses the frame relation on decoded record roles and
/// visible kinds. No source guard or source-reported effect is injected.
fn clause(opcodes: &[u8], g: &Grammar<'_>) -> Option<(Vec<E>, Outcome)> {
    let h = g.header;
    let s = g.state;
    let r = g.record;
    let plain = |kind| Outcome::Direct(constant(kind), Vec::new());
    let guards = || binding(h.guards);
    let loops = || binding(h.loops);
    let storage = || binding(h.storage);
    let wide = || binding(h.wide);
    let unary = || binding(r.unary);
    let trailing = || binding(r.trailing);
    let third = || g.prior(r.third);
    Some(match opcodes {
        b"p" => (g.register(), Outcome::Register),
        b"c" => (vec![], plain(b'i')),
        b"+-*" => (vec![g.left(b'i'), g.right(b'i'), trailing()], plain(b'i')),
        b"t" => (
            vec![
                guards(),
                compare(Comparison::LessOrEqual, binding(r.first), size(1)),
                unary(),
            ],
            plain(b'b'),
        ),
        b"i" => (vec![guards(), g.left(b'i'), unary()], plain(b'i')),
        b"q" => (vec![guards(), g.left(b'b'), unary()], plain(b'b')),
        b"<=" => (
            vec![guards(), g.left(b'i'), g.right(b'i'), trailing()],
            plain(b'b'),
        ),
        b"b" => {
            let mut tests = vec![guards(), g.inactive(), g.left(b'b'), trailing()];
            tests.extend(g.opener_guard(r.second, 1));
            (tests, Outcome::Direct(constant(0), g.open(r.second, b'r')))
        }
        b"r" => (vec![guards(), g.left(b'i'), unary()], plain(0)),
        b"mn" => {
            let kind_matches = or(
                and(tag(r.opcode, b'm'), g.left(b'i')),
                and(tag(r.opcode, b'n'), g.left(b'b')),
            );
            (
                vec![loops(), g.inactive(), unary(), kind_matches],
                Outcome::Direct(
                    binding(r.left),
                    vec![store(s.mutable, s.index, E::Bool { value: true })],
                ),
            )
        }
        b"s" => (
            vec![
                loops(),
                compare(Comparison::NotEqual, binding(r.left), constant(0)),
                equal(binding(r.left), binding(r.right)),
                read(s.mutable, binding(r.first)),
                trailing(),
            ],
            plain(0),
        ),
        b"w" => {
            let mut tests = vec![loops(), g.inactive(), unary()];
            tests.extend(g.opener_guard(r.first, 2));
            let mut writes = g.open(r.first, b'e');
            writes.push(assign(s.saw_exit, E::Bool { value: false }));
            (tests, Outcome::Direct(constant(0), writes))
        }
        b"x" => (
            vec![
                loops(),
                equal(binding(s.closer), constant(b'e')),
                g.left(b'b'),
                equal(binding(r.second), binding(s.end)),
                trailing(),
            ],
            Outcome::Direct(
                constant(0),
                vec![assign(s.saw_exit, E::Bool { value: true })],
            ),
        ),
        b"e" => (
            vec![
                loops(),
                binding(s.saw_exit),
                equal(
                    arithmetic(Math::Add, binding(r.first), size(1)),
                    binding(s.start),
                ),
                unary(),
            ],
            plain(0),
        ),
        b"a" => (vec![storage(), g.inactive(), unary()], plain(b'a')),
        b"A" => (vec![wide(), g.inactive(), trailing()], Outcome::Allocate),
        b"l" => (vec![wide(), g.left(b'a'), unary()], plain(b'i')),
        b"d" => (
            vec![
                wide(),
                g.left(b'a'),
                g.right(b'i'),
                binding(r.last_zero),
                third(),
                g.third_kind(b'i'),
            ],
            plain(b'i'),
        ),
        b"u" => (vec![storage(), unary()], plain(b'u')),
        b"j" => (vec![storage(), g.left(b'i'), unary()], plain(b'u')),
        b"k" => (vec![storage(), g.left(b'u'), unary()], plain(b'i')),
        b"R" => (
            vec![storage(), g.left(b'a'), g.right(b'i'), trailing()],
            plain(b'u'),
        ),
        b"G" => (
            vec![
                binding(h.reads),
                g.left(b'v'),
                g.right(b'i'),
                binding(r.last_zero),
                third(),
                g.third_kind(b'i'),
            ],
            plain(b'i'),
        ),
        b"W" => (
            vec![
                storage(),
                g.left(b'a'),
                g.right(b'i'),
                binding(r.last_zero),
                third(),
                g.third_kind(b'u'),
            ],
            plain(0),
        ),
        b"C" => (
            vec![
                wide(),
                equal(binding(r.first), size(0)),
                binding(r.last_zero),
            ],
            Outcome::Call,
        ),
        _ => return None,
    })
}

fn temp_value(stmts: &[S], ty: ScalarType, expected: &E) -> Option<u32> {
    match stmts {
        [S::TempLet {
            id,
            ty: super::BodyType::Scalar(actual),
            initializer,
        }] if *actual == ty && initializer == expected => Some(*id),
        _ => None,
    }
}

fn register_result(g: &Grammar<'_>, effects: &[S], result: &E) -> bool {
    let [S::If {
        condition,
        then_branch,
        else_branch,
    }] = effects
    else {
        return false;
    };
    let mut choice = Vec::new();
    ordered(condition, true, &mut choice);
    let first_zero = equal(binding(g.record.first), size(0));
    choice == [&binding(g.header.reads), &first_zero]
        && temp_value(then_branch, ScalarType::U8, &constant(b'v')).is_some_and(|id| {
            temp_value(else_branch, ScalarType::U8, &constant(b'i')) == Some(id)
                && *result == binding(id)
        })
}

fn allocate(g: &Grammar<'_>, effects: &[S], result: &E) -> bool {
    let [S::Let {
        id,
        ty: super::BodyType::Scalar(ScalarType::Usize),
        initializer,
    }, guard] = effects
    else {
        return false;
    };
    let wide = arithmetic(Math::Multiply, binding(g.record.first), size(256));
    *initializer == arithmetic(Math::Add, wide, binding(g.record.second))
        && reject(
            guard,
            or(
                equal(binding(*id), size(0)),
                compare(Comparison::Greater, binding(*id), size(1285)),
            ),
        )
        && *result == constant(b'a')
}

fn call(g: &Grammar<'_>, effects: &[S], result: &E) -> bool {
    let [decision, S::Let {
        id,
        ty: super::BodyType::Scalar(ScalarType::Bool),
        initializer,
    }, guard] = effects
    else {
        return false;
    };
    let r = g.record;
    let nothing_extra = equal(binding(r.third), size(0));
    let known_arity = [
        and(equal(binding(r.second), size(0)), nothing_extra.clone()),
        and(g.right(b'i'), nothing_extra),
        and(and(g.right(b'i'), g.prior(r.third)), g.third_kind(b'i')),
    ];
    // The named source lowers the arity cases to nested conditionals
    // with Bool join bindings. Each other arity supplies false.
    let Some(join) = arity_join(decision, &known_arity, 0) else {
        return false;
    };
    *initializer == binding(join) && reject(guard, not_selected(*id)) && *result == constant(b'i')
}

fn arity_join(decision: &S, cases: &[E], arity: u8) -> Option<u32> {
    let S::If {
        condition,
        then_branch,
        else_branch,
    } = decision
    else {
        return None;
    };
    let (expected, tail) = cases.split_first()?;
    // Binding 1 is the callee-arity parameter. The input arity is a
    // different binding derived from byte 3 of the header.
    if *condition != equal(binding(1), constant(arity)) {
        return None;
    }
    let selected = temp_value(then_branch, ScalarType::Bool, expected)?;
    let declined = if let [inner, join] = else_branch.as_slice() {
        let nested = arity_join(inner, tail, arity + 1)?;
        temp_value(
            std::slice::from_ref(join),
            ScalarType::Bool,
            &binding(nested),
        )
    } else if tail.is_empty() {
        temp_value(else_branch, ScalarType::Bool, &E::Bool { value: false })
    } else {
        None
    };
    (declined == Some(selected)).then_some(selected)
}

pub(super) fn check(
    opcodes: &[u8],
    tests: &[&E],
    effects: &[S],
    result: &E,
    header: &Header,
    state: &State,
    record: &Record,
    path: &str,
) -> Result<()> {
    let grammar = Grammar {
        header,
        state,
        record,
    };
    let (guard, outcome) = clause(opcodes, &grammar).ok_or_else(|| super::changed(path))?;
    require(tests.iter().copied().eq(guard.iter()), path)?;
    let matches = match outcome {
        Outcome::Direct(value, writes) => *result == value && effects == writes,
        Outcome::Register => register_result(&grammar, effects, result),
        Outcome::Allocate => allocate(&grammar, effects, result),
        Outcome::Call => call(&grammar, effects, result),
    };
    require(matches, path)
}
