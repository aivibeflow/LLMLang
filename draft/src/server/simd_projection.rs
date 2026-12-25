//! U018 evidence for the published ADR-049 additions, splats, block copies and shuffles.
//! Match the complete function emitted for the selected export before
//! constructing its reference tree. The other reader parses shipped source.
use super::{
    callable_source, framing_projection::emitted, native,
    native_projection::{hashes, lower_leaves, PACKAGES},
    stdlib_projection::{module, require_item},
    validation, Package, Result, Server,
};
use llmlang_spg::canonical_ast::{
    BodyType, ConversionMode, Expression, ScalarBody, ScalarType, Statement,
};
use quote::{format_ident, quote, ToTokens};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Copy)]
pub(super) enum Operation {
    Add(&'static str),
    Splat,
    Load,
    Store,
    Shuffle,
    Shufps,
}

use Operation::{Add, Load, Shuffle, Shufps, Splat, Store};
use ScalarType::{I16, I32, U8};

const OPERATIONS: [(&str, Operation, ScalarType, usize); 16] = [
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
    ("libm.simd_shuffle_i32x4", Shuffle, I32, 4),
    ("libm.simd_shufps_bits_i32x4", Shufps, I32, 4),
    ("libm.simd_store_u8x16", Store, U8, 16),
    ("libm.simd_store_i16x8", Store, I16, 8),
    ("libm.simd_store_i32x4", Store, I32, 4),
];

// Each output lane selects two bits of the original control byte. Preserve
// the unmasked final shift and the explicit widening on every array index.
fn shuffle_lane(array: u32, control: u32, shift: u32) -> Expression {
    let mut selector = Expression::Binding { id: control };
    if shift != 0 {
        selector = Expression::WordShift {
            left_shift: false, operand: Box::new(selector), count: shift,
        };
    }
    if shift != 6 {
        selector = Expression::BitwiseAnd {
            left: Box::new(selector),
            right: Box::new(Expression::Integer { ty: U8, value: "3".into() }),
        };
    }
    Expression::Index {
        base: Box::new(Expression::Binding { id: array }),
        index: Box::new(Expression::IntegerConversion {
            source: U8, target: ScalarType::Usize, mode: ConversionMode::Proof,
            operand: Box::new(selector),
        }),
    }
}

pub(super) fn historical(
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
    let mut statements = Vec::new();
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
        Store => {
            let expected = quote! {
                #[inline]
                pub fn #symbol(destination: &mut [#scalar; #length], value: #vector) -> () {
                    *destination = Vector::to_array(value);
                }
            };
            let block = BodyType::Array {
                element: Box::new(BodyType::Scalar(lane)),
                length: length as u64,
            };
            let value = Expression::SimdStore {
                ty: ty.clone(),
                destination: Box::new(Expression::Binding { id: 0 }),
                value: Box::new(Expression::Binding { id: 1 }),
            };
            (expected, vec![block, ty.clone()], value)
        }
        Shuffle | Shufps => {
            if (lane, length) != (I32, 4) {
                return Err(validation("unexpected SIMD shuffle shape"));
            }
            let (expected, control, arrays) = if matches!(op, Shuffle) {
                (quote! {
                    #[inline]
                    pub fn #symbol(value: #vector, control: u8) -> #vector {
                        let lanes = Vector::to_array(value);
                        Vector::from_array([
                            lanes[(control & 3u8) as Usize],
                            lanes[((control >> 2u8) & 3u8) as Usize],
                            lanes[((control >> 4u8) & 3u8) as Usize],
                            lanes[(control >> 6u8) as Usize],
                        ])
                    }
                }, 1, [2, 2, 2, 2])
            } else {
                (quote! {
                    #[inline]
                    pub fn #symbol(a: #vector, b: #vector, control: u8) -> #vector {
                        let left = Vector::to_array(a);
                        let right = Vector::to_array(b);
                        Vector::from_array([
                            left[(control & 3u8) as Usize],
                            left[((control >> 2u8) & 3u8) as Usize],
                            right[((control >> 4u8) & 3u8) as Usize],
                            right[(control >> 6u8) as Usize],
                        ])
                    }
                }, 2, [3, 3, 4, 4])
            };
            let mut parameters = vec![ty.clone(); control as usize];
            parameters.push(BodyType::Scalar(U8));
            for input in 0..control {
                statements.push(Statement::Let {
                    id: control + 1 + input,
                    ty: BodyType::Array { element: Box::new(BodyType::Scalar(I32)), length: 4 },
                    initializer: Expression::VectorToArray {
                        operand: Box::new(Expression::Binding { id: input }),
                    },
                });
            }
            let value = Expression::VectorFromArray {
                operand: Box::new(Expression::ArrayLiteral {
                    length: 4,
                    elements: arrays.into_iter().zip([0, 2, 4, 6])
                        .map(|(array, shift)| shuffle_lane(array, control, shift)).collect(),
                }),
            };
            (expected, parameters, value)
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
    let result = if matches!(op, Store) {
        statements.push(Statement::Discard { value });
        BodyType::Unit
    } else {
        statements.push(Statement::Return { value });
        ty
    };
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters,
        result,
        statements,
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

pub(super) fn vector_runtime(items: &[syn::Item]) -> Result<()> {
    require_item(items, quote!(type I32 = i32;))?;
    require_item(items, quote!(type Usize = usize;))?;
    require_item(items, quote!(pub use llmlang_simd::{ReadBlock, Vector, WriteBlock};))?;
    let simd = module(items, "llmlang_simd")?;
    require_item(simd, quote! {
        #[repr(transparent)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Vector<T, const N: usize>([T; N]);
    })?;
    require_item(simd, quote! {
        impl<T, const N: usize> Vector<T, N>
        where
            [T; N]: VectorLanes,
        {
            #[inline]
            pub(super) fn from_array(lanes: [T; N]) -> Self {
                Self(lanes)
            }

            #[inline]
            pub(super) fn to_array(self) -> [T; N] {
                self.0
            }
        }
    })
}

pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (exports, output) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    vector_runtime(&file.items)?;
    let mut pairs = BTreeMap::new();
    for (name, op, lane, length) in OPERATIONS {
        let id = &exports[name];
        let function = emitted(&file, native::source_symbol(id))?;
        let old = historical(function, op, lane, length)?;
        let hashes = if matches!(op, Store) {
            let row = &package.tables["functions"][id];
            let signature = package.function_signature(row).map_err(validation)?;
            let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing store source"))?;
            let (_, candidate) = llmlang_spg::named_function_text::NamedFunctionText::from_unit_simd_store(
                &package.manifest.language_version, &signature, source,
            ).map_err(validation)?;
            (
                old.body_hash().map_err(validation)?,
                candidate.body.body_hash().map_err(validation)?,
            )
        } else {
            hashes(package, id, &old)?
        };
        if pairs.insert(id.clone(), hashes).is_some() {
            return Err(validation("duplicate SIMD implementation"));
        }
    }
    for (id, projection) in super::simd_dispatch_comparison::compare(package)? {
        if pairs.insert(id, projection).is_some() {
            return Err(validation("duplicate SIMD dispatch implementation"));
        }
    }
    let (id, projection) = super::simd_horizontal_comparison::compare(package)?;
    if pairs.insert(id, projection).is_some() {
        return Err(validation("duplicate SIMD horizontal addition implementation"));
    }
    Ok(pairs)
}

#[test]
fn emitted_simd_leaves_preserve_shapes_instructions_and_operand_slots() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join("libm"))?
        .0
        .package();
    let pairs = compare(&package)?;
    assert_eq!(pairs.len(), OPERATIONS.len() + 3);
    for (id, (old, new)) in &pairs {
        assert_eq!(old, new, "{id}");
    }
    let (exports, output) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    // Mutate only the candidate reader's input. Even well-typed alternatives
    // must differ from the unchanged, independently emitted reference.
    for (name, before, after) in [
        ("libm.simd_shuffle_i32x4", "control >> 2u8", "control >> 4u8"),
        ("libm.simd_shuffle_i32x4", "control & 3u8", "control & 2u8"),
        ("libm.simd_shufps_bits_i32x4", "right[", "left["),
        ("libm.simd_shufps_bits_i32x4", "vector_to_array(b)", "vector_to_array(a)"),
    ] {
        let id = &exports[name];
        let row = &package.tables["functions"][id];
        let source = row["canonical_body"].as_str().unwrap();
        let changed = source.replacen(before, after, 1);
        assert_ne!(source, changed);
        let body = callable_source::project_callable_source(
            &package, package.function_signature(row).map_err(validation)?, &changed,
        )?;
        assert_ne!(body.body_hash().map_err(validation)?, pairs[id].0, "{before}");
    }
    for (before, after) in [
        ("type Usize = usize;", "type Usize = u64;"),
        ("Self(lanes)", "Self({ let mut x = lanes; x.reverse(); x })"),
        ("self.0", "{ let mut x = self.0; x.reverse(); x }"),
    ] {
        let changed = output.source.replace(before, after);
        assert_ne!(changed, output.source);
        let changed = syn::parse_file(&changed).map_err(validation)?;
        assert!(vector_runtime(&changed.items).is_err());
    }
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
        (11, "control >> 2u8", "control >> 3u8"),
        (11, "3u8", "2u8"),
        (11, "as Usize", "as u64"),
        (12, "right [", "left ["),
        (12, "to_array (b)", "to_array (a)"),
        (12, "control >> 6u8", "control >> 4u8"),
        (13, "& mut [u8", "& [u8"),
        (14, "i16 ; 8usize", "i16 ; 7usize"),
        (15, "* destination", "* other"),
    ] {
        let (name, op, lane, length) = OPERATIONS[index];
        let symbol = native::source_symbol(&exports[name]);
        let original = emitted(&file, symbol)?;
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

#[test]
fn libm_size_cast_restamp_preserves_bodies_and_leaves_unified_admission_closed() -> Result<()> {
    let (shipped, _) = Server::load_snapshot(&Path::new(PACKAGES).join("libm"))?;
    let package = shipped.package();
    let (exports, emitted_source) = lower(&package)?;
    let file = syn::parse_file(&emitted_source.source).map_err(validation)?;
    vector_runtime(&file.items)?;
    let store = super::tests::private_state_directory();
    let mut server = Server::open(store.path())?;
    let workspace = server.call("create_package", serde_json::json!({
        "name": "libm",
        "language_version": package.manifest.language_version,
        "unified": true,
    }))?;

    let catalog = Server::native_catalog(&shipped)?;
    for (name, op) in [
        ("libm.simd_shuffle_i32x4", Shuffle),
        ("libm.simd_shufps_bits_i32x4", Shufps),
    ] {
        let id = &exports[name];
        let row = &package.tables["functions"][id];
        let signature = package.function_signature(row).map_err(validation)?;
        let original = row["canonical_body"].as_str().unwrap();
        let restamped = super::size_spelling::restamp_source(original)?;
        assert_eq!(restamped.matches("as USize").count(), 4);
        assert!(!restamped.contains("Usize"));

        let function = emitted(&file, native::source_symbol(id))?;
        let reference = historical(function, op, I32, 4)?;
        let projected = callable_source::project_with_usize_index(
            &package, signature.clone(), &restamped,
        )?;
        assert_eq!(projected, reference, "{name}");
        let body_hash = reference.body_hash().map_err(validation)?;
        assert_eq!(projected.body_hash().map_err(validation)?, body_hash, "{name}");
        assert!(callable_source::project_callable_source(
            &package, signature.clone(), &restamped,
        ).is_err(), "the historical reader must not switch source spelling");
        for wrong in ["Usize", "U64", "ISize", "usize"] {
            assert!(callable_source::project_with_usize_index(
                &package, signature.clone(), &restamped.replacen("as USize", &format!("as {wrong}"), 1),
            ).is_err(), "{name}: {wrong}");
        }
        let changed = restamped.replacen("control >> 2u8", "control >> 4u8", 1);
        assert_ne!(changed, restamped);
        let changed = callable_source::project_with_usize_index(&package, signature, &changed)?;
        assert_ne!(changed.body_hash().map_err(validation)?, body_hash);

        let binding = &catalog[name];
        assert_eq!(binding.pin.required_contract_hash, row["provided_contract_hash"]);
        let signature_hash = row["function_signature_hash"].as_str().unwrap();
        let signature = &package.tables["function_signatures"][signature_hash]["function_signature_content"];
        let refused = server.call("apply_change_set", serde_json::json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0, "idempotency_key": name,
            "operations": [
                {"op":"put_contract","id":"plain","rules":[]},
                {"op":"put_function","id":"candidate","signature":signature,"canonical_body":restamped,
                 "arch":row["arch"],"os":row["os"],"provided_contract":{"local":"plain"}},
            ],
        })).unwrap_err();
        // The SIMD profile now recognizes the vector signature. Restamping
        // only its index casts still fails exact operation reconstruction.
        assert_eq!(refused.code, "ValidationFailed", "{refused}");
        assert_eq!(refused.message, "unsupported SIMD signature, guard or operation");
        println!("{name} {body_hash} {}", binding.pin.interface_hash);
    }
    let unchanged = server.call("inspect_workspace", serde_json::json!({
        "workspace_id": workspace["workspace_id"],
    }))?;
    assert_eq!(unchanged["revision"], 0);
    Ok(())
}
