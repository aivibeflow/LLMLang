//! Closed ADR-049 register forms. Check the complete syntax, including
//! each feature guard, fallback and operand, before expanding a typed tree.
//! No catalog names or hashes participate in operation selection.
use crate::{
    canonical_ast::{
        BodyType, CheckedArithmetic, Comparison, ConversionMode, Expression as E, LoopDirection,
        LoopMeasure, Pattern, Place, ScalarBody,
        ScalarType::{self, Usize, I16, I32, U32, U64, U8},
        Statement as S, WordType,
    },
    invalid, FunctionSignature, Result,
};
use quote::ToTokens;

pub fn recognizes(prototype: &str, source: &str) -> bool {
    prototype.contains(") -> Vector<")
        && prototype
            .rsplit_once('<')
            .is_some_and(|(_, s)| s.contains(','))
        || (prototype.ends_with(") -> U32") && source.contains("asm_reg_u32"))
        || (prototype.ends_with(") -> U64") && source.contains("asm_xmm_u64"))
}

pub(super) fn replay(prototype: &str, source: &str) -> Result<ScalarBody> {
    let manifest = crate::Manifest {
        language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let sig = crate::parse_function_signature(&manifest, prototype)?;
    let (printed, body) = project(&sig, source)?;
    if printed != source {
        return Err(invalid("noncanonical SIMD text"));
    }
    Ok(body)
}

pub(super) fn project(sig: &FunctionSignature, source: &str) -> Result<(String, ScalarBody)> {
    let prototype = crate::function_signature_text(&sig.typed)?;
    let params = sig.typed["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing SIMD parameters"))?;
    let names = params
        .iter()
        .map(|p| {
            p["name"]
                .as_str()
                .ok_or_else(|| invalid("missing SIMD name"))
        })
        .collect::<Result<Vec<_>>>()?;
    let syntax: syn::Block = syn::parse_str(source).map_err(|e| invalid(e.to_string()))?;
    let tokens = syntax.to_token_stream().to_string();
    let mut matched = None;
    // Substitute whole parameter identifiers only. A parameter may never
    // capture a local, primitive, type or module of the expansion.
    let mut admit = |shape: &str, form: &str, body: ScalarBody| -> Result<()> {
        let expected = shape.split_once(')').unwrap().0[1..]
            .split(", ")
            .map(|p| p.split_once(':').unwrap().0)
            .collect::<Vec<_>>();
        if names.len() != expected.len() {
            return Ok(());
        }
        let rename = |input: &str| {
            let mut result = String::new();
            for part in input.split_inclusive(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                let ident = part.trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_');
                if let Some(i) = expected.iter().position(|e| *e == ident) {
                    result.push_str(names[i]);
                    result.push_str(&part[ident.len()..]);
                } else {
                    if names.contains(&ident) {
                        return None;
                    }
                    result.push_str(part)
                }
            }
            Some(result)
        };
        if rename(shape).as_deref() != Some(&prototype) {
            return Ok(());
        }
        let Some(text) = rename(form) else {
            return Ok(());
        };
        // The closed block operations can also live alongside the
        // instruction provider in builtin. Both scopes require the same
        // exact lane helper implementation and contract at resolution.
        let text = if source.contains("builtin::simd_") {
            text.replace("libm::simd_", "builtin::simd_")
        } else { text };
        let pattern: syn::Block = syn::parse_str(&text).map_err(|e| invalid(e.to_string()))?;
        if tokens == pattern.to_token_stream().to_string() {
            body.validate()?;
            matched = Some((text, body))
        }
        Ok(())
    };
    for (lane, scalar, length, ops) in [
        (U8, "U8", 16, &["paddb", "paddusb"][..]),
        (I16, "I16", 8, &["paddw", "paddsw"][..]),
        (I32, "I32", 4, &["paddd"][..]),
    ] {
        let vector = format!("Vector<{scalar},{length}>");
        let element = Box::new(BodyType::Scalar(lane));
        let ty = BodyType::Vector {
            element: element.clone(),
            length,
        };
        let leaf = |parameters, value| ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters,
            result: ty.clone(),
            statements: vec![S::Return { value }],
        };
        let binding = |id| Box::new(E::Binding { id });
        // Keep builtin forwarding a typed package call. Only a local
        // libm call to that exact forwarder has this block-operation form.
        if matches!(lane, U8 | I16) && !source.contains("builtin::simd_") {
            let suffix = if lane == U8 { "u8x16" } else { "i16x8" };
            admit(
                &format!("(a: {vector}, b: {vector}) -> {vector}"),
                &format!("{{ libm::simd_add_sat_{suffix}(a, b) }}"),
                leaf(
                    vec![ty.clone(); 2],
                    E::SimdAddSat {
                        ty: ty.clone(),
                        left: binding(0),
                        right: binding(1),
                    },
                ),
            )?;
        }
        for op in ops {
            let template = format!("{op} {{dst}}, {{src}}");
            admit(
                &format!("(a: {vector}, b: {vector}) -> {vector}"),
                &format!("{{ asm_xmm_v128({template:?}, a, b) }}"),
                leaf(
                    vec![ty.clone(); 2],
                    E::AsmXmmV128 {
                        template,
                        dst: binding(0),
                        src: binding(1),
                    },
                ),
            )?;
        }
        admit(
            &format!("(source: ReadBlock<{scalar},{length}>) -> {vector}"),
            "{ vector_from_array(*source) }",
            leaf(
                vec![BodyType::Array { element, length }],
                E::SimdLoad {
                    ty: ty.clone(),
                    operand: binding(0),
                },
            ),
        )?;
        admit(
            &format!("(value: {scalar}) -> {vector}"),
            &format!("{{ vector_from_array([value; {length}]) }}"),
            leaf(
                vec![BodyType::Scalar(lane)],
                E::VectorFromArray {
                    operand: Box::new(E::ArrayLiteral {
                        length,
                        elements: vec![E::Binding { id: 0 }; length as usize],
                    }),
                },
            ),
        )?;
    }
    admit(
        "(value: Vector<I32,4>, control: U8) -> Vector<I32,4>",
        r#"{
    let lanes = vector_to_array(value);
    vector_from_array([
        lanes[(control & 3u8) as USize],
        lanes[((control >> 2u8) & 3u8) as USize],
        lanes[((control >> 4u8) & 3u8) as USize],
        lanes[(control >> 6u8) as USize],
    ])
}"#,
        shuffle(1, [2; 4]),
    )?;
    admit(
        "(a: Vector<I32,4>, b: Vector<I32,4>, control: U8) -> Vector<I32,4>",
        r#"{
    let left = vector_to_array(a);
    let right = vector_to_array(b);
    vector_from_array([
        left[(control & 3u8) as USize],
        left[((control >> 2u8) & 3u8) as USize],
        right[((control >> 4u8) & 3u8) as USize],
        right[(control >> 6u8) as USize],
    ])
}"#,
        shuffle(2, [3, 3, 4, 4]),
    )?;
    admit(
        "(a: Vector<I32,4>, b: Vector<I32,4>) -> Vector<I32,4>",
        r#"{
    let result = if cpu_supports("sse3") {
        asm_xmm_v128("haddpd {dst}, {src}", a, b)
    } else {
        let low = asm_xmm_v128("unpcklpd {dst}, {src}", a, b);
        let high = asm_xmm_v128("unpckhpd {dst}, {src}", a, b);
        asm_xmm_v128("addpd {dst}, {src}", low, high)
    };
    let mut lanes = vector_to_array(result);
    for high in [1usize, 3usize] {
        let magnitude = lanes[high] & 0x7fff_ffffi32;
        if magnitude > 0x7ff0_0000i32 || (magnitude == 0x7ff0_0000i32 && lanes[high - 1usize] != 0i32) {
            lanes[high - 1usize] = 0i32;
            lanes[high] = 0x7ff8_0000i32;
        }
    }
    vector_from_array(lanes)
}"#,
        horizontal(),
    )?;
    admit(
        "(a: Vector<I32,4>, b: Vector<I32,4>) -> Vector<I32,4>",
        r#"{
    if cpu_supports("sse4.1") {
        asm_xmm_v128("pmulld {dst}, {src}", a, b)
    } else {
        let mut left = [0i32; 4];
        let mut right = [0i32; 4];
        libm::simd_store_i32x4(&mut left, a);
        libm::simd_store_i32x4(&mut right, b);
        let product = [
            ((left[0] as I64) * (right[0] as I64)) as I32,
            ((left[1] as I64) * (right[1] as I64)) as I32,
            ((left[2] as I64) * (right[2] as I64)) as I32,
            ((left[3] as I64) * (right[3] as I64)) as I32,
        ];
        libm::simd_load_i32x4(&product)
    }
}"#,
        multiply(),
    )?;
    admit(
        "(value: Vector<U8,16>, control: Vector<U8,16>) -> Vector<U8,16>",
        r#"{
    if cpu_supports("ssse3") {
        asm_xmm_v128("pshufb {dst}, {src}", value, control)
    } else {
        let mut input = [0u8; 16];
        let mut selectors = [0u8; 16];
        libm::simd_store_u8x16(&mut input, value);
        libm::simd_store_u8x16(&mut selectors, control);
        for lane in 0usize..16usize {
            let selector = selectors[lane];
            selectors[lane] = if selector & 128u8 == 0u8 { input[(selector & 15u8) as USize] } else { 0u8 };
        }
        libm::simd_load_u8x16(&selectors)
    }
}"#,
        byte_shuffle(),
    )?;
    admit(
        "(word: U64, index: U8, length: U8) -> U64",
        r#"{
    let start = index & 63u8;
    let requested = length & 63u8;
    let requested = if requested == 0u8 { 64u8 } else { requested };
    let available = 64u8 - start;
    let width = if requested < available { requested } else { available };
    let control = ((start as U64) << 8u8) | ((width & 63u8) as U64);
    if cpu_supports("sse4a") {
        asm_xmm_u64("extrq {dst}, {src}", word, control)
    } else {
        (word >> start) & (!0u64 >> (64u8 - width))
    }
}"#,
        extract(),
    )?;
    admit(
        "(accumulator: U32, word: U32) -> U32",
        r#"{
    if cpu_supports("sse4.2") {
        asm_reg_u32("crc32 {dst:e}, {src:e}", accumulator, word)
    } else {
        let mut crc = accumulator ^ word;
        for _ in 0u32..32u32 {
            crc = (crc >> 1u32) ^ (if crc & 1u32 != 0u32 { 0x82f6_3b78u32 } else { 0u32 });
        }
        crc
    }
}"#,
        crc(),
    )?;
    matched.ok_or_else(|| invalid("unsupported SIMD signature, guard or operation"))
}
fn shuffle(control: u32, arrays: [u32; 4]) -> ScalarBody {
    let ty = BodyType::Vector {
        element: Box::new(BodyType::Scalar(I32)),
        length: 4,
    };
    let mut statements = Vec::new();
    let mut parameters = vec![ty.clone(); control as usize];
    parameters.push(BodyType::Scalar(U8));
    for input in 0..control {
        statements.push(S::Let {
            id: control + 1 + input,
            ty: BodyType::Array {
                element: Box::new(BodyType::Scalar(I32)),
                length: 4,
            },
            initializer: E::VectorToArray {
                operand: Box::new(E::Binding { id: input }),
            },
        });
    }
    let value = E::VectorFromArray {
        operand: Box::new(E::ArrayLiteral {
            length: 4,
            elements: arrays
                .into_iter()
                .zip([0, 2, 4, 6])
                .map(|(array, shift)| shuffle_lane(array, control, shift))
                .collect(),
        }),
    };

    statements.push(S::Return { value });
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters,
        result: ty,
        statements,
    }
}
fn shuffle_lane(array: u32, control: u32, shift: u32) -> E {
    let mut selector = E::Binding { id: control };
    if shift != 0 {
        selector = E::WordShift {
            left_shift: false,
            operand: Box::new(selector),
            count: shift,
        };
    }
    if shift != 6 {
        selector = E::BitwiseAnd {
            left: Box::new(selector),
            right: Box::new(E::Integer {
                ty: U8,
                value: "3".into(),
            }),
        };
    }
    E::Index {
        base: Box::new(E::Binding { id: array }),
        index: Box::new(E::IntegerConversion {
            source: U8,
            target: ScalarType::Usize,
            mode: ConversionMode::Proof,
            operand: Box::new(selector),
        }),
    }
}
fn horizontal() -> ScalarBody {
    let element = Box::new(BodyType::Scalar(I32));
    let vector = BodyType::Vector {
        element: element.clone(),
        length: 4,
    };
    let array = BodyType::Array { element, length: 4 };
    let binding = |id| Box::new(E::Binding { id });
    let integer = |ty, n: u32| E::Integer {
        ty,
        value: n.to_string(),
    };
    let word = |n| integer(Usize, n);
    let bits = |n| integer(I32, n);
    let asm = |instruction, dst, src| E::AsmXmmV128 {
        template: format!("{instruction} {{dst}}, {{src}}"),
        dst: binding(dst),
        src: binding(src),
    };
    let set_result = |value| S::Assign {
        place: Place::Local { id: 2 },
        value,
    };
    let low_index = || E::CheckedArithmetic {
        operator: CheckedArithmetic::Subtract,
        left: binding(6),
        right: Box::new(word(1)),
    };
    let indexed = |index: E| E::Index {
        base: binding(5),
        index: Box::new(index),
    };
    let compare = |operator, left, right| E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    };
    let infinity = |operator| compare(operator, E::Binding { id: 7 }, bits(0x7ff0_0000));
    let write_lane = |index, value| S::Assign {
        place: Place::Element {
            base: binding(5),
            index: Box::new(index),
        },
        value: bits(value),
    };
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![vector.clone(); 2],
        result: vector.clone(),
        statements: vec![
            S::Let {
                id: 2,
                ty: vector.clone(),
                initializer: E::Binding { id: 0 },
            },
            S::If {
                condition: E::CpuSupports {
                    feature: "sse3".into(),
                },
                then_branch: vec![set_result(asm("haddpd", 0, 1))],
                else_branch: vec![
                    S::Let {
                        id: 3,
                        ty: vector.clone(),
                        initializer: asm("unpcklpd", 0, 1),
                    },
                    S::Let {
                        id: 4,
                        ty: vector,
                        initializer: asm("unpckhpd", 0, 1),
                    },
                    set_result(asm("addpd", 3, 4)),
                ],
            },
            S::Let {
                id: 5,
                ty: array,
                initializer: E::VectorToArray {
                    operand: binding(2),
                },
            },
            S::For {
                iterator: E::ArrayLiteral {
                    length: 2,
                    elements: vec![word(1), word(3)],
                },
                pattern: Pattern::Binding { id: 6 },
                body: vec![
                    S::Let {
                        id: 7,
                        ty: BodyType::Scalar(I32),
                        initializer: E::BitwiseAnd {
                            left: Box::new(indexed(E::Binding { id: 6 })),
                            right: Box::new(bits(0x7fff_ffff)),
                        },
                    },
                    S::If {
                        condition: E::LogicalOr {
                            left: Box::new(infinity(Comparison::Greater)),
                            right: Box::new(E::LogicalAnd {
                                left: Box::new(infinity(Comparison::Equal)),
                                right: Box::new(compare(
                                    Comparison::NotEqual,
                                    indexed(low_index()),
                                    bits(0),
                                )),
                            }),
                        },
                        then_branch: vec![
                            write_lane(low_index(), 0),
                            write_lane(E::Binding { id: 6 }, 0x7ff8_0000),
                        ],
                        else_branch: vec![],
                    },
                ],
            },
            S::Return {
                value: E::VectorFromArray {
                    operand: binding(5),
                },
            },
        ],
    }
}
fn byte_shuffle() -> ScalarBody {
    let element = Box::new(BodyType::Scalar(U8));
    let vector = BodyType::Vector {
        element: element.clone(),
        length: 16,
    };
    let array = BodyType::Array {
        element,
        length: 16,
    };
    let binding = |id| E::Binding { id };
    let integer = |ty, n: u8| E::Integer {
        ty,
        value: n.to_string(),
    };
    let byte = |n| integer(U8, n);
    let word = |n| integer(Usize, n);
    let index = |base, at| E::Index {
        base: Box::new(binding(base)),
        index: Box::new(at),
    };
    let mask = |n| E::BitwiseAnd {
        left: Box::new(binding(5)),
        right: Box::new(byte(n)),
    };
    let zeroed = |id| S::Let {
        id,
        ty: array.clone(),
        initializer: E::ArrayLiteral {
            length: 16,
            elements: vec![byte(0); 16],
        },
    };
    let store = |destination, value| S::Discard {
        value: E::SimdStore {
            ty: vector.clone(),
            destination: Box::new(binding(destination)),
            value: Box::new(binding(value)),
        },
    };
    let place = || Place::Element {
        base: Box::new(binding(3)),
        index: Box::new(binding(4)),
    };
    let read = E::IntegerConversion {
        source: U8,
        target: Usize,
        mode: ConversionMode::Proof,
        operand: Box::new(mask(15)),
    };
    let local_return = S::Return {
        value: E::SimdLoad {
            ty: vector.clone(),
            operand: Box::new(binding(3)),
        },
    };
    let fallback = vec![
        zeroed(2),
        zeroed(3),
        store(2, 0),
        store(3, 1),
        S::Let {
            id: 4,
            ty: BodyType::Scalar(Usize),
            initializer: word(0),
        },
        S::While {
            condition: E::Compare {
                operator: Comparison::Less,
                left: Box::new(binding(4)),
                right: Box::new(word(16)),
            },
            measure: LoopMeasure {
                counter: 4,
                bound: word(16),
                direction: LoopDirection::IncrementToBound,
            },
            body: vec![
                S::Let {
                    id: 5,
                    ty: BodyType::Scalar(U8),
                    initializer: index(3, binding(4)),
                },
                S::If {
                    condition: E::Compare {
                        operator: Comparison::Equal,
                        left: Box::new(mask(128)),
                        right: Box::new(byte(0)),
                    },
                    then_branch: vec![S::Assign {
                        place: place(),
                        value: index(2, read),
                    }],
                    else_branch: vec![S::Assign {
                        place: place(),
                        value: byte(0),
                    }],
                },
                S::Assign {
                    place: Place::Local { id: 4 },
                    value: E::CheckedArithmetic {
                        operator: CheckedArithmetic::Add,
                        left: Box::new(binding(4)),
                        right: Box::new(word(1)),
                    },
                },
            ],
        },
        local_return,
    ];
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![vector.clone(); 2],
        result: vector,
        statements: vec![S::If {
            condition: E::CpuSupports {
                feature: "ssse3".into(),
            },
            then_branch: vec![S::Return {
                value: E::AsmXmmV128 {
                    template: "pshufb {dst}, {src}".into(),
                    dst: Box::new(binding(0)),
                    src: Box::new(binding(1)),
                },
            }],
            else_branch: fallback,
        }],
    }
}
fn multiply() -> ScalarBody {
    let element = Box::new(BodyType::Scalar(I32));
    let vector = BodyType::Vector {
        element: element.clone(),
        length: 4,
    };
    let array = BodyType::Array { element, length: 4 };
    let binding = |id| Box::new(E::Binding { id });
    let cast = |source, target, operand| E::WordCast {
        source,
        target,
        operand: Box::new(operand),
    };
    let wide_lane = |id, lane: u8| {
        Box::new(cast(
            WordType::I32,
            WordType::I64,
            E::Index {
                base: binding(id),
                index: Box::new(E::Integer {
                    ty: Usize,
                    value: lane.to_string(),
                }),
            },
        ))
    };
    // Every I32 product fits in I64. The final signed word cast keeps its low 32 bits.
    let products = (0..4)
        .map(|lane| {
            cast(
                WordType::I64,
                WordType::I32,
                E::CheckedArithmetic {
                    operator: CheckedArithmetic::Multiply,
                    left: wide_lane(2, lane),
                    right: wide_lane(3, lane),
                },
            )
        })
        .collect();
    let zeroed = |id| S::Let {
        id,
        ty: array.clone(),
        initializer: E::ArrayLiteral {
            length: 4,
            elements: vec![
                E::Integer {
                    ty: I32,
                    value: "0".into()
                };
                4
            ],
        },
    };
    let store = |destination, value| S::Discard {
        value: E::SimdStore {
            ty: vector.clone(),
            destination: binding(destination),
            value: binding(value),
        },
    };
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![vector.clone(); 2],
        result: vector.clone(),
        statements: vec![S::If {
            condition: E::CpuSupports {
                feature: "sse4.1".into(),
            },
            then_branch: vec![S::Return {
                value: E::AsmXmmV128 {
                    template: "pmulld {dst}, {src}".into(),
                    dst: binding(0),
                    src: binding(1),
                },
            }],
            else_branch: vec![
                zeroed(2),
                zeroed(3),
                store(2, 0),
                store(3, 1),
                S::Let {
                    id: 4,
                    ty: array,
                    initializer: E::ArrayLiteral {
                        length: 4,
                        elements: products,
                    },
                },
                S::Return {
                    value: E::SimdLoad {
                        ty: vector,
                        operand: binding(4),
                    },
                },
            ],
        }],
    }
}
fn extract() -> ScalarBody {
    let b = |id| Box::new(E::Binding { id });
    let byte = |value: u8| {
        Box::new(E::Integer {
            ty: U8,
            value: value.to_string(),
        })
    };
    let mask = |id| E::BitwiseAnd {
        left: b(id),
        right: byte(63),
    };
    let widen = |operand| {
        Box::new(E::WordCast {
            source: WordType::U8,
            target: WordType::U64,
            operand,
        })
    };
    let sub = |id| E::CheckedArithmetic {
        operator: CheckedArithmetic::Subtract,
        left: byte(64),
        right: b(id),
    };
    let temp = |id, initializer: Box<E>| S::TempLet {
        id,
        ty: BodyType::Scalar(U8),
        initializer: *initializer,
    };
    let local = |id, ty, initializer| S::Let {
        id,
        ty: BodyType::Scalar(ty),
        initializer,
    };
    let join = 1 << 31;
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![
            BodyType::Scalar(U64),
            BodyType::Scalar(U8),
            BodyType::Scalar(U8),
        ],
        result: BodyType::Scalar(U64),
        statements: vec![
            local(3, U8, mask(1)),
            local(4, U8, mask(2)),
            S::If {
                condition: E::Compare {
                    operator: Comparison::Equal,
                    left: b(4),
                    right: byte(0),
                },
                then_branch: vec![temp(join, byte(64))],
                else_branch: vec![temp(join, b(4))],
            },
            local(5, U8, *b(join)),
            local(6, U8, sub(3)),
            S::If {
                condition: E::Compare {
                    operator: Comparison::Less,
                    left: b(5),
                    right: b(6),
                },
                then_branch: vec![temp(join + 1, b(5))],
                else_branch: vec![temp(join + 1, b(6))],
            },
            local(7, U8, *b(join + 1)),
            local(
                8,
                U64,
                E::BitwiseOr {
                    left: Box::new(E::WordShift {
                        left_shift: true,
                        operand: widen(b(3)),
                        count: 8,
                    }),
                    right: widen(Box::new(mask(7))),
                },
            ),
            S::If {
                condition: E::CpuSupports {
                    feature: "sse4a".into(),
                },
                then_branch: vec![S::Return {
                    value: E::AsmXmmU64 {
                        template: "extrq {dst}, {src}".into(),
                        dst: b(0),
                        src: b(8),
                    },
                }],
                else_branch: vec![S::Return {
                    value: E::BitwiseAnd {
                        left: Box::new(E::DynamicWordShift {
                            left_shift: false,
                            operand: b(0),
                            count: b(3),
                        }),
                        right: Box::new(E::DynamicWordShift {
                            left_shift: false,
                            operand: Box::new(E::BitwiseNot {
                                operand: Box::new(E::Integer {
                                    ty: U64,
                                    value: "0".into(),
                                }),
                            }),
                            count: Box::new(sub(7)),
                        }),
                    },
                }],
            },
        ],
    }
}
fn crc() -> ScalarBody {
    let ty = BodyType::Scalar(U32);
    let number = |n: u32| E::Integer {
        ty: U32,
        value: n.to_string(),
    };
    let binding = |id| Box::new(E::Binding { id });
    let temporary = 1 << 31;
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![ty.clone(); 2],
        result: ty.clone(),
        statements: vec![S::If {
            condition: E::CpuSupports {
                feature: "sse4.2".into(),
            },
            then_branch: vec![S::Return {
                value: E::AsmRegU32 {
                    template: "crc32 {dst:e}, {src:e}".into(),
                    dst: binding(0),
                    src: binding(1),
                },
            }],
            else_branch: vec![
                S::Let {
                    id: 2,
                    ty: ty.clone(),
                    initializer: E::BitwiseXor {
                        left: binding(0),
                        right: binding(1),
                    },
                },
                S::Let {
                    id: 3,
                    ty: ty.clone(),
                    initializer: number(0),
                },
                S::While {
                    condition: E::Compare {
                        operator: Comparison::Less,
                        left: binding(3),
                        right: Box::new(number(32)),
                    },
                    measure: LoopMeasure {
                        counter: 3,
                        bound: number(32),
                        direction: LoopDirection::IncrementToBound,
                    },
                    body: vec![
                        S::If {
                            condition: E::Compare {
                                operator: Comparison::NotEqual,
                                left: Box::new(E::BitwiseAnd {
                                    left: binding(2),
                                    right: Box::new(number(1)),
                                }),
                                right: Box::new(number(0)),
                            },
                            then_branch: vec![S::TempLet {
                                id: temporary,
                                ty: ty.clone(),
                                initializer: number(0x82f6_3b78),
                            }],
                            else_branch: vec![S::TempLet {
                                id: temporary,
                                ty,
                                initializer: number(0),
                            }],
                        },
                        S::Assign {
                            place: Place::Local { id: 2 },
                            value: E::BitwiseXor {
                                left: Box::new(E::WordShift {
                                    left_shift: false,
                                    operand: binding(2),
                                    count: 1,
                                }),
                                right: binding(temporary),
                            },
                        },
                        S::Assign {
                            place: Place::Local { id: 3 },
                            value: E::CheckedArithmetic {
                                operator: CheckedArithmetic::Add,
                                left: binding(3),
                                right: Box::new(number(1)),
                            },
                        },
                    ],
                },
                S::Return { value: *binding(2) },
            ],
        }],
    }
}
