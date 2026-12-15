//! U018 evidence for the published ADR-049 integer additions, splats and shared loads.
//! Match the complete function emitted for the selected export before
//! constructing its reference tree. The other reader parses shipped source.
use super::{
    native,
    native_projection::{hashes, lower_leaves, PACKAGES},
    validation, Package, Result, Server,
};
use llmlang_spg::canonical_ast::{BodyType, Expression, ScalarBody, ScalarType, Statement};
use quote::{format_ident, quote, ToTokens};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Copy)]
enum Operation {
    Add(&'static str),
    Splat,
    Load,
}

use Operation::{Add, Load, Splat};
use ScalarType::{I16, I32, U8};

const OPERATIONS: [(&str, Operation, ScalarType, usize); 11] = [
    ("libm.simd_add_wrap_u8x16", Add("paddb"), U8, 16),
    ("libm.simd_add_sat_u8x16", Add("paddusb"), U8, 16),
    ("libm.simd_add_wrap_i16x8", Add("paddw"), I16, 8),
    ("libm.simd_add_sat_i16x8", Add("paddsw"), I16, 8),
    ("libm.simd_add_wrap_i32x4", Add("paddd"), I32, 4),
    ("libm.simd_splat_u8x16", Splat, U8, 16),
    ("libm.simd_splat_i16x8", Splat, I16, 8),
    ("libm.simd_splat_i32x4", Splat, I32, 4),
    ("libm.simd_load_u8x16", Load, U8, 16),
    ("libm.simd_load_i16x8", Load, I16, 8),
    ("libm.simd_load_i32x4", Load, I32, 4),
];

fn historical(
    function: &syn::ItemFn,
    op: Operation,
    lane: ScalarType,
    length: usize,
) -> Result<ScalarBody> {
    let symbol = &function.sig.ident;
    let scalar = match lane {
        U8 => format_ident!("u8"),
        I16 => format_ident!("i16"),
        I32 => format_ident!("i32"),
        _ => return Err(validation("unknown SIMD scalar")),
    };
    let vector = quote!(Vector<#scalar, #length>);
    // The Rust signature uses suffixed usize counts. The instruction
    // conversion and array source use unsuffixed counts.
    let count = syn::LitInt::new(&length.to_string(), proc_macro2::Span::call_site());
    let ty = BodyType::Vector {
        element: Box::new(BodyType::Scalar(lane)),
        length: length as u64,
    };
    let (expected, parameters, value) = match op {
        Add(instruction) => {
            let template = format!("{} {{dst}}, {{src}}", instruction);
            let reg = quote!(Vector<#scalar, #count>);
            let expected = quote! {
                #[inline]
                pub fn #symbol(a: #vector, b: #vector) -> #vector {{
                    let (left, right): (#reg, #reg) = (a, b);
                    unsafe {
                        let mut dst: core::arch::x86_64::__m128i = core::mem::transmute(left);
                        let src: core::arch::x86_64::__m128i = core::mem::transmute(right);
                        core::arch::asm!(
                            #template,
                            dst = inout(xmm_reg) dst,
                            src = in(xmm_reg) src,
                            options(nomem, nostack, preserves_flags),
                        );
                        core::mem::transmute::<core::arch::x86_64::__m128i, #reg>(dst)
                    }
                }}
            };
            let value = Expression::AsmXmmV128 {
                template,
                dst: Box::new(Expression::Binding { id: 0 }),
                src: Box::new(Expression::Binding { id: 1 }),
            };
            (expected, vec![ty.clone(), ty.clone()], value)
        }
        Load => {
            // Read the binding once and require the very same identifier
            // in the dereference. The canonical operand is always slot 0.
            let Some(syn::FnArg::Typed(argument)) = function.sig.inputs.first() else {
                return Err(validation("missing shared SIMD block parameter"));
            };
            let syn::Pat::Ident(binding) = argument.pat.as_ref() else {
                return Err(validation("expected a named shared SIMD block"));
            };
            let source = &binding.ident;
            let expected = quote! {
                #[inline]
                pub fn #symbol(#source: &[#scalar; #length]) -> #vector {
                    Vector::from_array(*#source)
                }
            };
            let block = BodyType::Array {
                element: Box::new(BodyType::Scalar(lane)),
                length: length as u64,
            };
            let value = Expression::SimdLoad {
                ty: ty.clone(), operand: Box::new(Expression::Binding { id: 0 }),
            };
            (expected, vec![block], value)
        }
        Splat => {
            // The native signature spells a scalar I32 using its runtime
            // alias while a vector's lane type uses the Rust primitive.
            let parameter = if lane == I32 {
                format_ident!("I32")
            } else {
                scalar
            };
            let expected = quote! {
                #[inline]
                pub fn #symbol(value: #parameter) -> #vector {
                    Vector::from_array([value; #count])
                }
            };
            let value = Expression::VectorFromArray {
                operand: Box::new(Expression::ArrayLiteral {
                    length: length as u64,
                    elements: vec![Expression::Binding { id: 0 }; length],
                }),
            };
            (expected, vec![BodyType::Scalar(lane)], value)
        }
    };
    let actual = function.to_token_stream().to_string();
    if actual != expected.to_string() {
        return Err(validation(format!(
            "historical SIMD lowering changed: {actual}"
        )));
    }
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters,
        result: ty,
        statements: vec![Statement::Return { value }],
    })
}

fn lower(package: &Package) -> Result<(BTreeMap<String, String>, native::Output)> {
    lower_leaves(
        "libm",
        package,
        native::LINUX_X86_64,
        OPERATIONS.map(|entry| entry.0),
        |_, _, _| Ok(()),
    )
}

pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (exports, output) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    if !file.items.iter().any(|item| {
        matches!(item, syn::Item::Type(alias)
        if alias.ident == "I32" && alias.ty.to_token_stream().to_string() == "i32")
    }) {
        return Err(validation("missing I32 runtime alias"));
    }
    let mut pairs = BTreeMap::new();
    for (name, op, lane, length) in OPERATIONS {
        let id = &exports[name];
        let symbol = native::source_symbol(id);
        let mut functions = file.items.iter().filter_map(|item| match item {
            syn::Item::Fn(item) if item.sig.ident == symbol => Some(item),
            _ => None,
        });
        let function = functions
            .next()
            .ok_or_else(|| validation(format!("missing emitted {name}")))?;
        if functions.next().is_some() {
            return Err(validation("duplicate emitted SIMD symbol"));
        }
        let old = historical(function, op, lane, length)?;
        let hashes = hashes(package, id, &old)?;
        if pairs.insert(id.clone(), hashes).is_some() {
            return Err(validation("duplicate SIMD implementation"));
        }
    }
    Ok(pairs)
}

#[test]
fn emitted_simd_leaves_preserve_shapes_instructions_and_operand_slots() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join("libm"))?
        .0
        .package();
    let pairs = compare(&package)?;
    assert_eq!(pairs.len(), OPERATIONS.len());
    for (id, (old, new)) in &pairs {
        assert_eq!(old, new, "{id}");
    }
    let (exports, output) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    for (index, before, after) in [
        (0, "paddb", "paddusb"),
        (0, "(a , b)", "(b , a)"),
        (0, "(a , b)", "(a , a)"),
        (0, "paddb", "paddw"),
        (5, "value ; 16", "value ; 8"),
        (5, "value ; 16", "0 ; 16"),
        (8, "& [u8", "& mut [u8"),
        (8, "& [u8", "[u8"),
        (9, "i16 ; 8usize", "i16 ; 7usize"),
        (10, "* source", "source"),
        (10, "* source", "* other"),
    ] {
        let (name, op, lane, length) = OPERATIONS[index];
        let symbol = native::source_symbol(&exports[name]);
        let original = file
            .items
            .iter()
            .find(|item| matches!(item, syn::Item::Fn(f) if f.sig.ident == symbol))
            .unwrap();
        let text = original.to_token_stream().to_string();
        if matches!(op, Load) {
            let renamed = text.replace("source", "renamed_block");
            assert_ne!(renamed, text);
            let item = syn::parse_str(&renamed).map_err(validation)?;
            let projection = historical(&item, op, lane, length)?;
            assert_eq!(projection.body_hash().map_err(validation)?, pairs[&exports[name]].0);
        }
        let changed = text.replace(before, after);
        assert_ne!(text, changed);
        let item = syn::parse_str(&changed).map_err(validation)?;
        assert!(historical(&item, op, lane, length).is_err());
    }
    Ok(())
}
