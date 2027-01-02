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

mod shuffle;

pub fn recognizes(prototype: &str, source: &str) -> bool {
    recognizes_with(prototype, |name| {
        source.contains(name)
            && super::dispatch_identifiers(source).is_ok_and(|dispatch| dispatch.calls.contains(name))
    })
}

/// Admission and replay both use the same token-level call markers.
pub fn recognizes_with(prototype: &str, has_call: impl Fn(&str) -> bool) -> bool {
    prototype.contains(") -> Vector<")
        && prototype
            .rsplit_once('<')
            .is_some_and(|(_, s)| s.contains(','))
        || (prototype.ends_with(") -> U32") && has_call("asm_reg_u32"))
        || (prototype.ends_with(") -> U64") && has_call("asm_xmm_u64"))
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

/// A closed block expression may mention one qualified namespace.
/// Collect it from actual call paths, never from comments or literals.
pub fn block_scope(syntax: &mut syn::Block) -> Result<Option<String>> {
    use syn::visit_mut::{self, VisitMut};
    #[derive(Default)]
    struct Scopes(std::collections::BTreeSet<String>);
    impl VisitMut for Scopes {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if let syn::Expr::Path(path) = &*call.func {
                if let Some(name) = super::plain_qualified_call(path) {
                    if let Some((scope, operation)) = name.rsplit_once('.') {
                        if operation.starts_with("simd_") {
                            self.0.insert(scope.replace('.', "::"));
                        }
                    }
                }
            }
            visit_mut::visit_expr_call_mut(self, call);
        }
    }
    let mut scopes = Scopes::default();
    scopes.visit_block_mut(syntax);
    if scopes.0.len() > 1 { return Err(invalid("mixed SIMD block namespaces")); }
    Ok(scopes.0.pop_first())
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
    let mut syntax: syn::Block = syn::parse_str(source).map_err(|e| invalid(e.to_string()))?;
    if let Some((text, body)) = shuffle::project(sig, &names, &syntax) {
        body.validate()?;
        return Ok((text, body));
    }
    let tokens = syntax.to_token_stream().to_string();
    // syn normalizes path spacing and discards comments. The entire
    // token stream must still match the selected operation below.
    let scope = block_scope(&mut syntax)?;
    if scope.as_deref().is_some_and(|path| path.split("::").any(|id| names.contains(&id))) {
        return Err(invalid("SIMD parameter shadows a block namespace"));
    }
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
            use proc_macro2::{TokenStream, TokenTree};
            let mut result = String::with_capacity(input.len());
            let mut rest = input;
            let mut stack = vec![input.parse::<TokenStream>().ok()?.into_iter()];
            while let Some(tokens) = stack.last_mut() {
                let Some(token) = tokens.next() else {
                    stack.pop();
                    continue;
                };
                let ident = match token {
                    TokenTree::Group(group) => {
                        stack.push(group.stream().into_iter());
                        continue;
                    }
                    TokenTree::Punct(_) => continue,
                    TokenTree::Literal(_) => false,
                    TokenTree::Ident(_) => true,
                };
                // These are the canonical forms below. Copy their original
                // separators and consume each literal as one indivisible token.
                let word = token.to_string();
                let (prefix, suffix) = rest.split_once(word.as_str())?;
                rest = suffix;
                result.push_str(prefix);
                if ident {
                    if let Some(i) = expected.iter().position(|e| *e == word) {
                        result.push_str(names[i]);
                        continue;
                    }
                    if names.contains(&word.as_str()) {
                        return None;
                    }
                }
                result.push_str(&word);
            }
            result.push_str(rest);
            Some(result)
        };
        if rename(shape).as_deref() != Some(&prototype) {
            return Ok(());
        }
        let Some(text) = rename(form) else {
            return Ok(());
        };
        let text = if text.contains("__scope::") {
            let Some(scope) = &scope else { return Ok(()) };
            text.replace("__scope::", &format!("{scope}::"))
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
        // Imported instructions use the separate typed forwarding form.
        if matches!(lane, U8 | I16) && scope.is_some() {
            let suffix = if lane == U8 { "u8x16" } else { "i16x8" };
            admit(
                &format!("(a: {vector}, b: {vector}) -> {vector}"),
                &format!("{{ __scope::simd_add_sat_{suffix}(a, b) }}"),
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
        __scope::simd_store_i32x4(&mut left, a);
        __scope::simd_store_i32x4(&mut right, b);
        let product = [
            ((left[0] as I64) * (right[0] as I64)) as I32,
            ((left[1] as I64) * (right[1] as I64)) as I32,
            ((left[2] as I64) * (right[2] as I64)) as I32,
            ((left[3] as I64) * (right[3] as I64)) as I32,
        ];
        __scope::simd_load_i32x4(&product)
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
        __scope::simd_store_u8x16(&mut input, value);
        __scope::simd_store_u8x16(&mut selectors, control);
        for lane in 0usize..16usize {
            let selector = selectors[lane];
            selectors[lane] = if selector & 128u8 == 0u8 { input[(selector & 15u8) as USize] } else { 0u8 };
        }
        __scope::simd_load_u8x16(&selectors)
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

#[test]
fn renamed_block_calls_keep_operand_order_and_one_namespace() {
    let mut syntax = syn::parse_str(
        "{ arithmetic::blocks::simd_store_u8x16(&mut dst, x); arithmetic::blocks::simd_load_u8x16(&dst) }"
    ).unwrap();
    assert_eq!(block_scope(&mut syntax).unwrap().as_deref(), Some("arithmetic::blocks"));
    let mut mixed = syn::parse_str(
        "{ blocks::simd_store_u8x16(&mut dst, x); other::simd_load_u8x16(&dst) }"
    ).unwrap();
    assert!(block_scope(&mut mixed).is_err());
    let prototype = "(a: Vector<U8,16>, b: Vector<U8,16>) -> Vector<U8,16>";
    let first = replay(prototype, "{ math::simd_add_sat_u8x16(a, b) }").unwrap();
    let renamed = replay(prototype, "{ arithmetic::blocks::simd_add_sat_u8x16(a, b) }").unwrap();
    assert_eq!(first, renamed);
    assert!(replay(prototype, "{ arithmetic::blocks::simd_add_sat_u8x16(b, a) }").is_err());

    let sum = replay(prototype, r#"{ asm_xmm_v128("paddb {dst}, {src}", a, b) }"#).unwrap();
    let renamed = "(dst: Vector<U8,16>, src: Vector<U8,16>) -> Vector<U8,16>";
    assert_eq!(replay(renamed, r#"{ asm_xmm_v128("paddb {dst}, {src}", dst, src) }"#).unwrap(), sum);
    assert!(replay(renamed, r#"{ asm_xmm_v128("paddb {dst}, {src}", src, dst) }"#).is_err());
}
