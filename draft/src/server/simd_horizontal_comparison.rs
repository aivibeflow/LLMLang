//! U018 comparison for the archived horizontal binary64 sum.
use super::{
    callable_source, framing_projection::emitted, native,
    native_projection::{lower_leaves, PACKAGES},
    simd_dispatch_comparison::observe_dispatch_and_fallback,
    simd_projection, validation, Package, Result, Server,
};
use llmlang_spg::canonical_ast::{
    BodyType, CheckedArithmetic, Comparison, Expression as E, Pattern, Place,
    ScalarBody, ScalarType::{I32, Usize}, Statement as S,
};
use quote::{quote, ToTokens};
use std::path::Path;
use syn::{Expr, Stmt};

const NAME: &str = "libm.simd_haddpd_bits_i32x4";
const HORIZONTAL: &str = "28572c2b8e56aa3e04bdb33a3180a21ef30690300485c2fe449ea12eb33e661c";

/// Lower the exact published Linux x86-64 leaf and verify that it has no calls.
fn lower(package: &Package) -> Result<native::Output> {
    let (exports, output) = lower_leaves("libm", package, native::LINUX_X86_64, [NAME], |_, _, _| Ok(()))?;
    if exports[NAME] != HORIZONTAL {
        return Err(validation("changed archived horizontal sum binding"));
    }
    Ok(output)
}

/// Match the complete emitted register operation and the floating-point environment scope.
fn register_op(instruction: &str, left: syn::Ident, right: syn::Ident, isolate_mxcsr: bool) -> Expr {
    let template = format!("{instruction} {{dst}}, {{src}}");
    let assembly = if isolate_mxcsr {
        quote! {
            let mut saved = 0u32;
            let control = 0x1f80u32;
            core::arch::asm!(
                "stmxcsr [{saved}]",
                "ldmxcsr [{control}]",
                #template,
                "ldmxcsr [{saved}]",
                dst = inout(xmm_reg) dst,
                src = in(xmm_reg) src,
                saved = in(reg) &mut saved,
                control = in(reg) &control,
                options(nostack, preserves_flags),
            );
        }
    } else {
        quote! {
            core::arch::asm!(
                #template,
                dst = inout(xmm_reg) dst,
                src = in(xmm_reg) src,
                options(nomem, nostack, preserves_flags),
            );
        }
    };
    syn::parse_quote!({
        let (left, right): (Vector<i32, 4>, Vector<i32, 4>) = (#left, #right);
        unsafe {
            let mut dst: core::arch::x86_64::__m128i = core::mem::transmute(left);
            let src: core::arch::x86_64::__m128i = core::mem::transmute(right);
            #assembly
            core::mem::transmute::<core::arch::x86_64::__m128i, Vector<i32, 4>>(dst)
        }
    })
}

/// Check both instruction paths and the exact NaN canonicalization in the complete Rust emission.
fn historical(file: &syn::File) -> Result<ScalarBody> {
    simd_projection::vector_runtime(&file.items)?;
    let name = native::source_symbol(HORIZONTAL);
    let pair = |instruction, scoped| register_op(instruction, syn::parse_quote!(a), syn::parse_quote!(b), scoped);
    let horizontal = pair("haddpd", true);
    let low = pair("unpcklpd", false);
    let high = pair("unpckhpd", false);
    let packed = register_op("addpd", syn::parse_quote!(low), syn::parse_quote!(high), true);
    let expected: syn::ItemFn = syn::parse_quote! {
        #[inline]
        pub fn #name(a: Vector<i32, 4usize>, b: Vector<i32, 4usize>) -> Vector<i32, 4usize> {
            let result = if llmlang_simd::cpu_supports(llmlang_simd::SSE3) {
                #horizontal
            } else {
                let low = #low;
                let high = #high;
                #packed
            };
            let mut lanes = Vector::to_array(result);
            for high in [1usize, 3usize] {
                let magnitude = lanes[high] & 0x7fff_ffffi32;
                if magnitude > 0x7ff0_0000i32 || (magnitude == 0x7ff0_0000i32 && lanes[high - 1usize] != 0i32) {
                    lanes[high - 1usize] = 0i32;
                    lanes[high] = 0x7ff8_0000i32;
                }
            }
            Vector::from_array(lanes)
        }
    };
    let actual = emitted(file, name)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived horizontal sum emission: {actual}")));
    }
    Ok(reference_body())
}

/// Independently encode the register operands, lane traversal, masks and writes.
fn reference_body() -> ScalarBody {
    let element = Box::new(BodyType::Scalar(I32));
    let vector = BodyType::Vector { element: element.clone(), length: 4 };
    let array = BodyType::Array { element, length: 4 };
    let binding = |id| Box::new(E::Binding { id });
    let integer = |ty, n: u32| E::Integer { ty, value: n.to_string() };
    let word = |n| integer(Usize, n);
    let bits = |n| integer(I32, n);
    let asm = |instruction, dst, src| E::AsmXmmV128 {
        template: format!("{instruction} {{dst}}, {{src}}"), dst: binding(dst), src: binding(src),
    };
    let set_result = |value| S::Assign { place: Place::Local { id: 2 }, value };
    let low_index = || E::CheckedArithmetic { operator: CheckedArithmetic::Subtract, left: binding(6), right: Box::new(word(1)) };
    let indexed = |index: E| E::Index { base: binding(5), index: Box::new(index) };
    let compare = |operator, left, right| E::Compare { operator, left: Box::new(left), right: Box::new(right) };
    let infinity = |operator| compare(operator, E::Binding { id: 7 }, bits(0x7ff0_0000));
    let write_lane = |index, value| S::Assign {
        place: Place::Element { base: binding(5), index: Box::new(index) },
        value: bits(value),
    };
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![vector.clone(); 2],
        result: vector.clone(),
        statements: vec![
            S::Let { id: 2, ty: vector.clone(), initializer: E::Binding { id: 0 } },
            S::If {
                condition: E::CpuSupports { feature: "sse3".into() },
                then_branch: vec![set_result(asm("haddpd", 0, 1))],
                else_branch: vec![
                    S::Let { id: 3, ty: vector.clone(), initializer: asm("unpcklpd", 0, 1) },
                    S::Let { id: 4, ty: vector, initializer: asm("unpckhpd", 0, 1) },
                    set_result(asm("addpd", 3, 4)),
                ],
            },
            S::Let { id: 5, ty: array, initializer: E::VectorToArray { operand: binding(2) } },
            S::For {
                iterator: E::ArrayLiteral { length: 2, elements: vec![word(1), word(3)] },
                pattern: Pattern::Binding { id: 6 },
                body: vec![
                    S::Let { id: 7, ty: BodyType::Scalar(I32), initializer: E::BitwiseAnd {
                        left: Box::new(indexed(E::Binding { id: 6 })), right: Box::new(bits(0x7fff_ffff)),
                    }},
                    S::If {
                        condition: E::LogicalOr {
                            left: Box::new(infinity(Comparison::Greater)),
                            right: Box::new(E::LogicalAnd {
                                left: Box::new(infinity(Comparison::Equal)),
                                right: Box::new(compare(Comparison::NotEqual, indexed(low_index()), bits(0))),
                            }),
                        },
                        then_branch: vec![write_lane(low_index(), 0), write_lane(E::Binding { id: 6 }, 0x7ff8_0000)],
                        else_branch: vec![],
                    },
                ],
            },
            S::Return { value: E::VectorFromArray { operand: binding(5) } },
        ],
    }
}

/// Split the archived value conditional into two assignments to its local result.
fn candidate(package: &Package, source: &str) -> Result<ScalarBody> {
    let block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [Stmt::Local(result), rest @ ..] = block.stmts.as_slice() else {
        return Err(validation("missing archived SIMD result binding"));
    };
    if !result.attrs.is_empty() || result.pat.to_token_stream().to_string() != "result" {
        return Err(validation("changed archived SIMD result binding"));
    }
    let Some(init) = &result.init else { return Err(validation("missing archived SIMD dispatch")) };
    let Expr::If(choice) = init.expr.as_ref() else { return Err(validation("missing archived CPU guard")) };
    let Some((_, otherwise)) = &choice.else_branch else { return Err(validation("missing archived SSE2 branch")) };
    let Expr::Block(otherwise) = otherwise.as_ref() else { return Err(validation("expected an archived SSE2 block")) };
    let [Stmt::Expr(fast, None)] = choice.then_branch.stmts.as_slice() else {
        return Err(validation("expected the archived SSE3 operation"));
    };
    let [fallback @ .., Stmt::Expr(packed, None)] = otherwise.block.stmts.as_slice() else {
        return Err(validation("expected the archived SSE2 result"));
    };
    if init.diverge.is_some() || !choice.attrs.is_empty() || !otherwise.attrs.is_empty() || otherwise.label.is_some() {
        return Err(validation("changed archived SIMD dispatch scope"));
    }
    let feature = &choice.cond;
    let normalized = quote!({
        let mut result = a;
        if #feature { result = #fast; }
        else { #(#fallback)* result = #packed; }
        #(#rest)*
    });
    let signature = package.function_signature(&package.tables["functions"][HORIZONTAL]).map_err(validation)?;
    callable_source::project_archived_simd_words(package, signature, &normalized.to_string())
}

/// Compare the historical horizontal sum and its archived callable source.
pub(super) fn compare(package: &Package) -> Result<(String, (String, String))> {
    let output = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let reference = historical(&file)?;
    let source = package.tables["functions"][HORIZONTAL]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived horizontal sum body"))?;
    let projected = candidate(package, source)?;
    if reference != projected {
        return Err(validation(format!("archived horizontal sum projection changed: {projected:#?}")));
    }
    Ok((HORIZONTAL.into(), (reference.body_hash().map_err(validation)?, projected.body_hash().map_err(validation)?)))
}

/// Reject an altered CPU guard, lane selection, NaN bits, or machine-state restore.
#[test]
fn archived_horizontal_sum_keeps_lane_order_and_mxcsr_scope() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join("libm"))?.0.package();
    let (_, (old, new)) = compare(&package)?;
    assert_eq!(old, new);
    let source = package.tables["functions"][HORIZONTAL]["canonical_body"].as_str().unwrap();
    for (before, after) in [
        ("\"sse3\"", "\"ssse3\""), ("1usize, 3usize", "3usize, 1usize"), ("0x7ff8_0000i32", "0x7ffc_0000i32"),
    ] {
        let changed = source.replace(before, after);
        assert_ne!(changed, source);
        assert_ne!(candidate(&package, &changed)?.body_hash().map_err(validation)?, old);
    }
    let output = lower(&package)?;
    let changed = output.source.replace("ldmxcsr [{saved}]", "ldmxcsr [{control}]");
    assert_ne!(changed, output.source);
    assert!(historical(&syn::parse_file(&changed).map_err(validation)?).is_err());
    Ok(())
}

/// Observe binary64 edge results and caller-state restoration on both instruction paths.
#[test]
fn archived_horizontal_sum_observes_binary64_edges_and_restoration() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join("libm"))?.0.package();
    let output = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    historical(&file)?;
    let name = native::source_symbol(HORIZONTAL);
    let mut fallback = emitted(&file, name.clone())?.clone();
    fallback.sig.ident = syn::parse_quote!(checked_scalar_fallback);
    let Some(Stmt::Local(result)) = fallback.block.stmts.first_mut() else {
        return Err(validation("missing emitted horizontal sum result"));
    };
    let Some(init) = &mut result.init else { return Err(validation("missing emitted CPU guard")) };
    let Expr::If(branch) = init.expr.as_mut() else { return Err(validation("expected an emitted CPU guard")) };
    branch.cond = Box::new(syn::parse_quote!(false));
    let harness = quote! {
        fn transport(words: [u64; 2]) -> Vector<i32, 4> {
            Vector::from_array(std::array::from_fn(|i| (words[i / 2] >> ((i % 2) * 32)) as i32))
        }

        #[test]
        fn dispatch_observations() {
            for (a, b, expected) in [
                ([1.0f64.to_bits(), 2.0f64.to_bits()], [3.0f64.to_bits(), 4.0f64.to_bits()],
                 [3.0f64.to_bits(), 7.0f64.to_bits()]),
                ([(-0.0f64).to_bits(); 2], [1, 1], [(-0.0f64).to_bits(), 2]),
                ([f64::INFINITY.to_bits(), f64::NEG_INFINITY.to_bits()], [0xfff0_0000_0000_0001, 0],
                 [0x7ff8_0000_0000_0000; 2]),
                ([1.0f64.to_bits(), (2.0f64).powi(-53).to_bits()], [0x7ff8_0000_0000_0000, 0],
                 [1.0f64.to_bits(), 0x7ff8_0000_0000_0000]),
                ([f64::INFINITY.to_bits(), 1.0f64.to_bits()], [f64::NEG_INFINITY.to_bits(), 0],
                 [f64::INFINITY.to_bits(), f64::NEG_INFINITY.to_bits()]),
            ] {
                for dispatch in [#name, checked_scalar_fallback] {
                    let mut original = 0u32;
                    let mut observed = 0u32;
                    // Round upward with DAZ, FTZ and the invalid sticky flag set.
                    let caller = 0xdfc1u32;
                    unsafe {
                        core::arch::asm!("stmxcsr [{}]", in(reg) &mut original);
                        core::arch::asm!("ldmxcsr [{}]", in(reg) &caller);
                    }
                    let actual = dispatch(transport(std::hint::black_box(a)), transport(std::hint::black_box(b)));
                    unsafe {
                        core::arch::asm!("stmxcsr [{}]", in(reg) &mut observed);
                        core::arch::asm!("ldmxcsr [{}]", in(reg) &original);
                    }
                    assert_eq!(observed, caller);
                    assert_eq!(actual, transport(expected));
                }
            }
        }
    };
    observe_dispatch_and_fallback(&output, &fallback, harness)
}
