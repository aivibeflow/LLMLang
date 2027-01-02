//! Typed projection of the bootstrap read emitter's fixed token table.
use crate::canonical_ast::{
    ArgumentRole, BodyType, BorrowRole, CheckedArithmetic, Comparison, DirectCall,
    DirectCallSignature, Expression as E, LoopDirection, LoopMeasure, OwnerBorrow, OwnerKind,
    PackageCall, PackageCallSignature, Place, ScalarBody, ScalarType as T, Statement as S,
    WordType,
};
use crate::Result;

pub(super) const SOURCE: &str = r#"{
    let __tokens = [
        &b"{"[..], &b"if"[..], &b"offset"[..], &b"<"[..], &b"0_i32"[..], &b"{"[..],
        &b"return"[..], &b"<fallback>"[..], &b";"[..], &b"}"[..],
        &b"let"[..], &b"index"[..], &b"="[..], &b"offset"[..], &b"as"[..], &b"USize"[..], &b";"[..],
        &b"if"[..], &b"index"[..], &b">="[..], &b"slice"[..], &b"::"[..], &b"len"[..],
        &b"("[..], &b"input"[..], &b")"[..], &b"{"[..],
        &b"return"[..], &b"<fallback>"[..], &b";"[..], &b"}"[..],
        &b"return"[..], &b"input"[..], &b"["[..], &b"index"[..], &b"]"[..],
        &b"as"[..], &b"I32"[..], &b";"[..], &b"}"[..], &b""[..],
    ];
    let __length = slice::len(__input);
    let mut __at: USize = 0;
    let mut __token: USize = 0;
    let mut __fallback = [0_u8; 4];
    let mut __seen_fallback = false;
    while __token < slice::len(__tokens) {
        let __expected = __tokens[__token];
        if __expected == b"<fallback>" {
            let __minus = call("__scanner", "__scan_contract", __input, __at, b"-");
            let __negative = __minus <= __length;
            let __start = if __negative { __minus } else { __at };
            let mut __value = [0_u8; 4];
            __at = call("__decimal", "__scan_contract", __input, __start, &mut __value[..]);
            if __negative {
                let __magnitude = ((__value[0] as I64) << 24) | ((__value[1] as I64) << 16)
                    | ((__value[2] as I64) << 8) | (__value[3] as I64);
                let __bits = (0_i64 - __magnitude) as U32;
                __value = [(__bits >> 24) as U8, (__bits >> 16) as U8, (__bits >> 8) as U8, __bits as U8];
            }
            if __seen_fallback && __fallback != __value {
                return __vector_clone_path(b"");
            }
            __fallback = __value;
            __seen_fallback = true;
        } else {
            __at = call("__scanner", "__scan_contract", __input, __at, __expected);
        }
        if __at > __length {
            return __vector_clone_path(b"");
        }
        __token += 1;
    }
    if __at != __length {
        return __vector_clone_path(b"");
    }

        let mut __frame = __vector_clone_path(b"LSR\x02p\x00\x00\x00\x00p\x01\x00\x00\x00");
    __vector_extend_path(__frame, &[b'c', __fallback[0], __fallback[1], __fallback[2], __fallback[3]]);
    __vector_extend_path(__frame, b"G\x00\x01\x02\x00");
    __frame
}"#;

pub fn tokens() -> &'static [Vec<u8>] {
    use proc_macro2::{Delimiter, TokenStream, TokenTree};
    static TOKENS: std::sync::OnceLock<Vec<Vec<u8>>> = std::sync::OnceLock::new();
    TOKENS.get_or_init(|| {
        let syntax: TokenStream = SOURCE.parse().expect("fixed read-emitter source");
        let Some(TokenTree::Group(body)) = syntax.into_iter().next() else {
            unreachable!("read-emitter source block")
        };
        let Some(TokenTree::Group(array)) = body.stream().into_iter().nth(3) else {
            unreachable!("read-emitter table initializer")
        };
        assert_eq!(array.delimiter(), Delimiter::Bracket);
        let mut items = array.stream().into_iter();
        let mut tokens = Vec::new();
        while let Some(reference) = items.next() {
            assert!(matches!(reference, TokenTree::Punct(ref p) if p.as_char() == '&'));
            let Some(TokenTree::Literal(literal)) = items.next() else {
                unreachable!("read-emitter byte sequence")
            };
            let Some(TokenTree::Group(window)) = items.next() else {
                unreachable!("read-emitter literal extent")
            };
            assert_eq!(window.delimiter(), Delimiter::Bracket);
            let endpoints: Vec<_> = window.stream().into_iter().collect();
            assert!(
                matches!(endpoints.as_slice(), [TokenTree::Punct(a), TokenTree::Punct(b)]
                if a.as_char() == '.' && b.as_char() == '.')
            );
            let bytes: syn::LitByteStr =
                syn::parse_str(&literal.to_string()).expect("read-emitter byte literal");
            tokens.push(bytes.value());
            match items.next() {
                Some(TokenTree::Punct(comma)) if comma.as_char() == ',' => {}
                None => break,
                _ => unreachable!("read-emitter token separator"),
            }
        }
        tokens
    })
}

fn binding(id: u32) -> E {
    E::Binding { id }
}
fn number(ty: T, value: u8) -> E {
    E::Integer {
        ty,
        value: value.to_string(),
    }
}
fn bytes(value: &[u8]) -> E {
    E::ByteString {
        bytes: value.to_vec(),
        length: value.len() as u64,
    }
}
fn local(id: u32, ty: BodyType, initializer: E) -> S {
    S::Let {
        id,
        ty,
        initializer,
    }
}
fn assign(id: u32, value: E) -> S {
    S::Assign {
        place: Place::Local { id },
        value,
    }
}
fn array(elements: Vec<E>) -> E {
    E::ArrayLiteral {
        length: elements.len() as u64,
        elements,
    }
}
fn len(id: u32) -> E {
    E::SliceLen {
        operand: Box::new(binding(id)),
    }
}
fn index(id: u32, at: E) -> E {
    E::Index {
        base: Box::new(binding(id)),
        index: Box::new(at),
    }
}
fn compare(operator: Comparison, left: E, right: E) -> E {
    E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}
fn branch(condition: E, then_branch: Vec<S>, else_branch: Vec<S>) -> S {
    S::If {
        condition,
        then_branch,
        else_branch,
    }
}
fn cast(source: WordType, target: WordType, operand: E) -> E {
    E::WordCast {
        source,
        target,
        operand: Box::new(operand),
    }
}
fn shift(left_shift: bool, operand: E, count: u32) -> E {
    E::WordShift {
        left_shift,
        operand: Box::new(operand),
        count,
    }
}
fn arithmetic(operator: CheckedArithmetic, left: E, right: E) -> E {
    E::CheckedArithmetic {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

pub(super) fn body(
    scanner: &DirectCall,
    decimal: &DirectCall,
    clone: &PackageCall,
    append: &PackageCall,
    token_table: &[Vec<u8>],
) -> Result<ScalarBody> {
    use Comparison::{Equal, Greater, Less, LessOrEqual, NotEqual};
    let scalar = BodyType::Scalar;
    let size = scalar(T::Usize);
    let byte = Box::new(scalar(T::U8));
    let shared = BodyType::Sequence {
        element: byte.clone(),
        role: BorrowRole::Shared,
    };
    let exclusive = BodyType::Sequence {
        element: byte.clone(),
        role: BorrowRole::Exclusive,
    };
    let word = BodyType::Array {
        element: byte.clone(),
        length: 4,
    };
    let vector = BodyType::Owner {
        element: byte,
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    let table = BodyType::Array {
        element: Box::new(shared.clone()),
        length: token_table.len() as u64,
    };
    let scan = |token| E::DirectCall {
        reference: scanner.clone(),
        signature: DirectCallSignature::Borrowed {
            parameters: vec![shared.clone(), size.clone(), shared.clone()],
            argument_roles: vec![
                ArgumentRole::Shared,
                ArgumentRole::Value,
                ArgumentRole::Shared,
            ],
            result: size.clone(),
        },
        arguments: vec![binding(0), binding(3), token],
    };
    let decimal = E::DirectCall {
        reference: decimal.clone(),
        signature: DirectCallSignature::Borrowed {
            parameters: vec![shared.clone(), size.clone(), exclusive],
            argument_roles: vec![
                ArgumentRole::Shared,
                ArgumentRole::Value,
                ArgumentRole::Exclusive,
            ],
            result: size.clone(),
        },
        arguments: vec![binding(0), binding(10), binding(11)],
    };
    let clone_type = PackageCallSignature::byte_vector(clone)?;
    let append_type = PackageCallSignature::byte_vector(append)?;
    let clone_bytes = |value: &[u8]| E::PackageCall {
        reference: clone.clone(),
        signature: clone_type.clone(),
        arguments: vec![bytes(value)],
    };
    let append_bytes = |value| S::Discard {
        value: E::PackageCall {
            reference: append.clone(),
            signature: append_type.clone(),
            arguments: vec![binding(14), value],
        },
    };
    let reject = || S::Return {
        value: clone_bytes(b""),
    };
    let init_word = || array(vec![number(T::U8, 0); 4]);
    let read_word = |id, slot| index(id, number(T::Usize, slot));
    // Widen unsigned bytes before interpreting the equal-width word as
    // signed; negation is defined on I64, then the low U32 bits are kept.
    let bit_part = |slot| {
        cast(
            WordType::U64,
            WordType::I64,
            cast(WordType::U8, WordType::U64, read_word(11, slot)),
        )
    };
    let magnitude = (1..4).fold(shift(true, bit_part(0), 24), |left, slot| E::BitwiseOr {
        left: Box::new(left),
        right: Box::new(if slot == 3 {
            bit_part(slot)
        } else {
            shift(true, bit_part(slot), 24 - u32::from(slot) * 8)
        }),
    });
    let split_bits = array(
        (0..4)
            .map(|slot| {
                let value = if slot == 3 {
                    binding(13)
                } else {
                    shift(false, binding(13), 24 - slot * 8)
                };
                cast(WordType::U32, WordType::U8, value)
            })
            .collect(),
    );
    let join = |source| S::TempLet {
        id: 1 << 31,
        ty: size.clone(),
        initializer: binding(source),
    };
    let statements = vec![
        local(
            1,
            table,
            array(
                token_table
                    .iter()
                    .map(|token| E::RangeSlice {
                        base: Box::new(bytes(token)),
                        start: Box::new(number(T::Usize, 0)),
                        end: None,
                    })
                    .collect(),
            ),
        ),
        local(2, size.clone(), len(0)),
        local(3, size.clone(), number(T::Usize, 0)),
        local(4, size.clone(), number(T::Usize, 0)),
        local(5, word.clone(), init_word()),
        local(6, scalar(T::Bool), E::Bool { value: false }),
        S::While {
            condition: compare(Less, binding(4), len(1)),
            measure: LoopMeasure {
                counter: 4,
                bound: len(1),
                direction: LoopDirection::IncrementToBound,
            },
            body: vec![
                local(7, shared.clone(), index(1, binding(4))),
                branch(
                    compare(Equal, binding(7), bytes(b"<fallback>")),
                    vec![
                        local(8, size.clone(), scan(bytes(b"-"))),
                        local(
                            9,
                            scalar(T::Bool),
                            compare(LessOrEqual, binding(8), binding(2)),
                        ),
                        branch(binding(9), vec![join(8)], vec![join(3)]),
                        local(10, size.clone(), binding(1 << 31)),
                        local(11, word, init_word()),
                        assign(3, decimal),
                        branch(
                            binding(9),
                            vec![
                                local(12, scalar(T::I64), magnitude),
                                local(
                                    13,
                                    scalar(T::U32),
                                    cast(
                                        WordType::U64,
                                        WordType::U32,
                                        cast(
                                            WordType::I64,
                                            WordType::U64,
                                            arithmetic(
                                                CheckedArithmetic::Subtract,
                                                E::I64 { value: 0 },
                                                binding(12),
                                            ),
                                        ),
                                    ),
                                ),
                                assign(11, split_bits),
                            ],
                            vec![],
                        ),
                        branch(
                            E::LogicalAnd {
                                left: Box::new(binding(6)),
                                right: Box::new(compare(NotEqual, binding(5), binding(11))),
                            },
                            vec![reject()],
                            vec![],
                        ),
                        assign(5, binding(11)),
                        assign(6, E::Bool { value: true }),
                    ],
                    vec![assign(3, scan(binding(7)))],
                ),
                branch(
                    compare(Greater, binding(3), binding(2)),
                    vec![reject()],
                    vec![],
                ),
                assign(
                    4,
                    arithmetic(CheckedArithmetic::Add, binding(4), number(T::Usize, 1)),
                ),
            ],
        },
        branch(
            compare(NotEqual, binding(3), binding(2)),
            vec![reject()],
            vec![],
        ),
        local(
            14,
            vector.clone(),
            clone_bytes(b"LSR\x02p\x00\x00\x00\x00p\x01\x00\x00\x00"),
        ),
        append_bytes(array(
            std::iter::once(number(T::U8, b'c'))
                .chain((0..4).map(|slot| read_word(5, slot)))
                .collect(),
        )),
        append_bytes(bytes(b"G\x00\x01\x02\x00")),
        S::Return { value: binding(14) },
    ];
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![shared],
        result: vector,
        statements,
    })
}
