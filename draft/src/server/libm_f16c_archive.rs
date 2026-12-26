//! Test-only F16C source and native correspondence.
//!
//! Compare the emitted instructions independently of the canonical F16C
//! projection. Only the separate float reader comparison issues a BodyHash.

use super::{
    changes,
    framing_projection::emitted,
    native,
    native_projection::{shipped, PACKAGES},
    obligations,
    stdlib_projection::module,
    validation, Package, Result, Server,
};
use llmlang_spg::canonical_ast::{
    parse_body_type_annotation, BodyType, FloatType, BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
};
use quote::{quote, ToTokens};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use syn::{parse_quote, Block, File, ItemFn};

mod typed_leaf {
    include!("libm_f16c_typed_leaf.rs");
}

const TARGET: native::Target<'_> = native::LINUX_X86_64;
const VERSION: &str = "d45369784d9aaeda503839f90687f7eb10ccafe2440cbf45cbbc9117cedbc516";
const SQRT: &str = "077ec430c0ec3bed86fe8dff1c5e39a05c96e60ca9c549beacdb29ed3a92ba3a";
const NARROW: &str = "35260d1187a32458e241c7f07d74e0863109d866ccca20150b16a6d079b1d32c";
const WIDEN: &str = "9b5bc77ce34094ae1a9c7aafb0f25e2f6a7e752f9a4594efc68bfb0f9085372a";
const SQRT_BASELINE: &str = "97dc9d7d3a2e4b22490b616ac7eb0fd04532dd4a8bc7eb389ea9ed2ba6bc331f";
const NARROW_BASELINE: &str = "684966313a46a300cb4bb5ee49ba2885c483ad659d0065198dce03281d45876f";
const WIDEN_BASELINE: &str = "cd1fc4b42b7003e0e244e8458c0a35459870d7cfa01ef8287a12c7184d672a1c";
const TO_BITS16: &str = "b145316b23862d39f67c4828469747d8ea42b863b095b6dd72ae26b4f12d9cc0";
const TO_BITS32: &str = "b24a4e4ce731004da1191abadeb139f9cd57327002385527dad61059a225b48a";
const FROM_BITS16: &str = "f992d7dfb371f92769929603842f36f7ef46eccb8d163ed5eb6ec4f5271b4af2";
const FROM_BITS32: &str = "3e1c114f1b552c1d033faf8aab5cd806d80c25289958363d1f8aacc9dc1a0ead";
const TO_BITS_CONTRACT: &str = "b0ebe7c62b44cd19309ebf7dd39ea34bca2ce176151ad328edd7ba5258fdff7b";
const FROM_BITS_CONTRACT: &str = "59403a9846ea731c9cadc041b02686009da8ee5c2d9002c8fb7fa74ce7952e46";
const SQRT_CONTRACT: &str = "bd3d019d29f6bca990af13288ca416cacebd41f850509d8b1b43e89e11b307ee";
const NARROW_CONTRACT: &str = "e0e50c8288cc25ed684c3a352ca88a81c0c81c2fa85a24afb90cd035e8a52e44";
const WIDEN_CONTRACT: &str = "0ddb172679b6c461edaefd7dc9771ca9362491f281ff2832fbe0855da0a19207";

#[derive(Clone, Copy)]
enum Operation {
    Sqrt,
    Narrow,
    Widen,
}

struct Case {
    operation: Operation,
    implementation: &'static str,
    interface: &'static str,
    interface_hash: &'static str,
    signature: &'static str,
    template: &'static str,
    calls: [(&'static str, &'static str, Option<&'static str>); 3],
}

const CASES: [Case; 3] = [
    Case {
        operation: Operation::Sqrt,
        implementation: SQRT,
        interface: "libm.sqrt_f16",
        interface_hash: "dafc7c416c517ed19e5c99039c7ab7c4232d0c806d610b8fad156eeb73b7ff7e",
        signature: "3bba13a8893a37d140d8a0d0671780e4f2465afd7718b1acffd93bd5fbd12585",
        template: "vcvtph2ps; sqrtss; vcvtps2ph",
        calls: [
            (TO_BITS16, TO_BITS_CONTRACT, Some("libm.to_bits_f16")),
            (FROM_BITS16, FROM_BITS_CONTRACT, Some("libm.from_bits_f16")),
            (SQRT_BASELINE, SQRT_CONTRACT, None),
        ],
    },
    Case {
        operation: Operation::Narrow,
        implementation: NARROW,
        interface: "libm.from_f32_f16",
        interface_hash: "a9d184a68a6603b852348f9f93b319108a26f289fc051549d81b09d2f427b834",
        signature: "e77e597d39b9161fa7fc6c68b08b87562291a7e8da9604c0d85fd3ef573c2152",
        template: "vcvtps2ph",
        calls: [
            (TO_BITS32, TO_BITS_CONTRACT, Some("libm.to_bits_f32")),
            (FROM_BITS16, FROM_BITS_CONTRACT, Some("libm.from_bits_f16")),
            (NARROW_BASELINE, NARROW_CONTRACT, Some("libm.from_f64_f16")),
        ],
    },
    Case {
        operation: Operation::Widen,
        implementation: WIDEN,
        interface: "libm.to_f32_f16",
        interface_hash: "07a396480a709e6620814934de347788f97726c29f6a86fb79b5867cb4b8bb36",
        signature: "bed9b881dd1400641bac14268eeb6defc17382f9f1b86c988774e4c7a59d98d1",
        template: "vcvtph2ps",
        calls: [
            (TO_BITS16, TO_BITS_CONTRACT, Some("libm.to_bits_f16")),
            (FROM_BITS32, FROM_BITS_CONTRACT, Some("libm.from_bits_f32")),
            (WIDEN_BASELINE, WIDEN_CONTRACT, Some("libm.to_f64_f16")),
        ],
    },
];

fn lower(package: &Package) -> Result<native::Output> {
    let program = shipped("libm", package)?;
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    let (builtin, snapshot) = Server::load_snapshot(&Path::new(PACKAGES).join("builtin"))?;
    if snapshot != "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f" {
        return Err(validation("changed F16C archive builtin snapshot"));
    }
    server.state.snapshots.insert(snapshot, builtin);
    let linked = server.combined_package(&program)?;
    let catalogs = server.native_catalogs(&program)?;
    let owners = server.native_owners(&program, &linked)?;
    let catalog = Server::native_catalog(&program)?;
    let mut exports = BTreeMap::new();
    let mut closure = BTreeSet::new();
    for case in &CASES {
        let branch = &catalog[case.interface];
        let row = &package.tables["functions"][case.implementation];
        let signature = package.function_signature(row).map_err(validation)?;
        if branch.select(TARGET, &package.tables["functions"])? != (TARGET, case.implementation)
            || branch.pin.interface_hash != case.interface_hash
            || branch.pin.version_hash != VERSION
            || branch.pin.required_contract_hash != EMPTY
            || row["provided_contract_hash"] != EMPTY
            || row["function_signature_hash"] != case.signature
            || changes::function_identity(&signature.typed, &row["canonical_body"], EMPTY, TARGET)?
                != case.implementation
        {
            return Err(validation(format!(
                "changed F16C archive binding {}",
                case.interface
            )));
        }
        exports.insert(case.interface.to_owned(), case.implementation.to_owned());
        for (callee, contract, _) in case.calls {
            let row = &package.tables["functions"][callee];
            let signature = package.function_signature(row).map_err(validation)?;
            if llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
                || row["provided_contract_hash"] != contract
                || changes::function_identity(
                    &signature.typed,
                    &row["canonical_body"],
                    contract,
                    ("", ""),
                )? != callee
            {
                return Err(validation(format!(
                    "changed archived F16C provider {callee}"
                )));
            }
            closure.insert(callee);
        }
    }
    let alias = &catalog["libm.sqrtf16"];
    if alias.select(TARGET, &package.tables["functions"])? != (TARGET, SQRT)
        || alias.pin.interface_hash
            != "c303e451de97f2dedd960508d8100148e2198d7a6b85b0b750bc8fab8eac28e1"
    {
        return Err(validation("changed archived sqrtf16 alias"));
    }
    let output = native::lower(
        "libm", &linked, &exports, &catalogs, &owners, TARGET, None, None, None,
    )?;
    if output.executable
        || !output.imports.is_empty()
        || output.calls.len() != closure.len() + CASES.len()
    {
        return Err(validation(format!(
            "changed archived F16C closure: {:?}",
            output.calls.keys()
        )));
    }
    for case in &CASES {
        let edges = output
            .calls
            .get(case.implementation)
            .ok_or_else(|| validation("missing F16C archive edges"))?;
        if output.exports[case.interface] != native::source_symbol(case.implementation).to_string()
            || edges.len() != case.calls.len()
        {
            return Err(validation("changed F16C archive output or call count"));
        }
        for (callee, contract, name) in case.calls {
            let seen = edges.iter().any(|edge| {
                edge.callee_impl_hash == callee
                    && edge.required_contract_hash == contract
                    && match name {
                        Some(name) => edge.binding.as_ref().is_some_and(|binding| {
                            binding.interface == catalog[name].pin
                                && (binding.target_arch.as_str(), binding.target_os.as_str())
                                    == TARGET
                                && binding.binding_arch.is_empty()
                                && binding.binding_os.is_empty()
                        }),
                        None => edge.binding.is_none(),
                    }
            });
            if !seen {
                return Err(validation(format!(
                    "changed F16C archived call for {callee}: {edges:?}"
                )));
            }
        }
    }
    for callee in closure {
        if output
            .calls
            .get(callee)
            .is_none_or(|edges| !edges.is_empty())
        {
            return Err(validation(format!(
                "changed archived F16C provider closure for {callee}"
            )));
        }
    }
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility"
                && CASES
                    .iter()
                    .any(|case| row["caller_impl_hash"] == case.implementation)
        })
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    if obligations::rows(&linked, &output.calls)? != stored {
        return Err(validation("changed original F16C call obligations"));
    }
    Ok(output)
}

fn source(case: &Case, actual: &str) -> Result<()> {
    let template = case.template;
    let expected: Block = match case.operation {
        Operation::Sqrt => parse_quote!({
            if cpu_supports("f16c") {
                let bits = libm::to_bits_f16(value);
                if bits & 0x7fffu16 == 0u16 { value }
                else if bits > 0x7c00u16 { libm::from_bits_f16(0x7e00u16) }
                else { asm_xmm_f16c(#template, value) }
            } else { call(#SQRT_BASELINE, #SQRT_CONTRACT, value) }
        }),
        Operation::Narrow => parse_quote!({
            if cpu_supports("f16c") {
                if libm::to_bits_f32(value) & 0x7fff_ffffu32 > 0x7f80_0000u32 {
                    libm::from_bits_f16(0x7e00u16)
                } else { asm_xmm_f16c(#template, value) }
            } else { libm::from_f64_f16(value as F64) }
        }),
        Operation::Widen => parse_quote!({
            if cpu_supports("f16c") {
                let bits = libm::to_bits_f16(value);
                if bits & 0x7fffu16 > 0x7c00u16 {
                    libm::from_bits_f32(0x7fc0_0000u32 | (((bits & 0x8000u16) as U32) << 16u32))
                } else if bits & 0x7fffu16 < 0x0400u16 {
                    libm::to_f64_f16(value) as F32
                } else { asm_xmm_f16c(#template, value) }
            } else { libm::to_f64_f16(value) as F32 }
        }),
    };
    let actual: Block = syn::parse_str(actual).map_err(validation)?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed F16C source paths for {}",
            case.interface
        )));
    }
    Ok(())
}

fn result_block(setup: proc_macro2::TokenStream, instructions: proc_macro2::TokenStream) -> Block {
    parse_quote!({
        #setup
        let mut saved = 0u32;
        let control = 0x1f80u32;
        let result:u32;
        unsafe {
            core::arch::asm!(
                "stmxcsr [{saved}]", "ldmxcsr [{control}]",
                #instructions
                "vmovd {result:e}, {input}", "ldmxcsr [{saved}]",
                input = inout(xmm_reg) input => _,
                result = out(reg) result,
                saved = in(reg) &mut saved,
                control = in(reg) &control,
                options(nostack, preserves_flags),
            );
        }
        F16::from_bits(result as u16)
    })
}

fn native_item(case: &Case, function: &ItemFn) -> Result<()> {
    let symbol = native::source_symbol(case.implementation);
    let [bits, from_bits, baseline] = case.calls.map(|(pin, _, _)| native::source_symbol(pin));
    let expected: ItemFn = match case.operation {
        Operation::Sqrt => {
            let result = result_block(
                quote!(let input = f32::from_bits(u32::from(F16::to_bits(value)));),
                quote!(
                    "vcvtph2ps {input}, {input}",
                    "sqrtss {input}, {input}",
                    "vcvtps2ph {input}, {input}, 0",
                ),
            );
            parse_quote! {
                #[inline]
                pub fn #symbol(value:F16)->F16 {
                    if llmlang_simd::cpu_supports(llmlang_simd::F16C) {
                        let bits = #bits(value);
                        if bits & 0x7fffu16 == 0u16 { value }
                        else if bits > 0x7c00u16 { #from_bits(0x7e00u16) }
                        else { #result }
                    } else { #baseline(value) }
                }
            }
        }
        Operation::Narrow => {
            let result = result_block(
                quote!(let input:f32 = value;),
                quote!("vcvtps2ph {input}, {input}, 0",),
            );
            parse_quote! {
                #[inline]
                pub fn #symbol(value:f32)->F16 {
                    if llmlang_simd::cpu_supports(llmlang_simd::F16C) {
                        if #bits(value) & 0x7fff_ffffu32 > 0x7f80_0000u32 { #from_bits(0x7e00u16) }
                        else { #result }
                    } else { #baseline(value as f64) }
                }
            }
        }
        Operation::Widen => parse_quote! {
            #[inline]
            pub fn #symbol(value:F16)->f32 {
                if llmlang_simd::cpu_supports(llmlang_simd::F16C) {
                    let bits = #bits(value);
                    if bits & 0x7fffu16 > 0x7c00u16 {
                        #from_bits(0x7fc0_0000u32 | (((bits & 0x8000u16) as u32) << 16u32))
                    } else if bits & 0x7fffu16 < 0x0400u16 { #baseline(value) as f32 }
                    else {
                        {
                            let operand:F16 = value;
                            let bits = u32::from(operand.to_bits());
                            let result:f32;
                            unsafe {
                                core::arch::asm!(
                                    "vmovd {result}, {bits:e}", "vcvtph2ps {result}, {result}",
                                    result = out(xmm_reg) result,
                                    bits = in(reg) bits,
                                    options(nomem, nostack, preserves_flags),
                                );
                            }
                            result
                        }
                    }
                } else { #baseline(value) as f32 }
            }
        },
    };
    if function.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted F16C paths for {}: {}",
            case.interface,
            function.to_token_stream()
        )));
    }
    Ok(())
}

fn runtime(file: &File) -> Result<()> {
    for (name, reference) in [
        ("llmlang_simd", include_str!("native_simd.rs")),
        ("llmlang_small_float", include_str!("native_small_float.rs")),
    ] {
        let actual = module(&file.items, name)?;
        let reference = syn::parse_file(reference).map_err(validation)?;
        let items = module(&reference.items, name)?;
        if quote!(#(#actual)*).to_string() != quote!(#(#items)*).to_string() {
            return Err(validation(format!("changed archived F16C runtime {name}")));
        }
    }
    Ok(())
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_f16c_preserves_exact_paths_and_binary16_observations() -> Result<()> {
    use std::{fs, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join("libm"))?
        .0
        .package();
    let output = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    runtime(&file)?;
    for case in &CASES {
        let body = package.tables["functions"][case.implementation]["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("missing archived F16C authored source"))?;
        source(case, body)?;
        let signature = package
            .function_signature(&package.tables["functions"][case.implementation])
            .map_err(validation)?;
        let float = |spelling: Option<&str>| match spelling
            .and_then(|spelling| parse_body_type_annotation(spelling).ok())
        {
            Some(BodyType::Float(kind)) => Ok(kind),
            _ => Err(validation("missing exact archived F16C float surface")),
        };
        let input = float(signature.typed["parameters"][0]["type"].as_str())?;
        let result = float(signature.typed["result"].as_str())?;
        let syntax = syn::parse_str(body).map_err(validation)?;
        let authored = typed_leaf::authored(&syntax, (input, result)).map_err(validation)?;
        let named = super::named_catalog::round_trip(case.implementation, body);
        source(case, &named)?;
        let restored = syn::parse_str(&named).map_err(validation)?;
        assert_eq!(authored, typed_leaf::authored(&restored, (input, result)).map_err(validation)?);
        assert!(typed_leaf::authored(&syntax, (FloatType::F64, result)).is_err());
        for (before, after) in [
            ("\"f16c\"", "\"sse4a\""),
            (case.template, "vcvtps2ph altered"),
        ] {
            let changed = body.replacen(before, after, 1);
            assert_ne!(changed, body);
            assert!(source(case, &changed).is_err());
            let syntax = syn::parse_str(&changed).map_err(validation)?;
            assert!(typed_leaf::authored(&syntax, (input, result)).is_err());
        }
        let item = emitted(&file, native::source_symbol(case.implementation))?;
        native_item(case, item)?;
        assert_eq!(authored, typed_leaf::emitted(item).map_err(validation)?);
        let item_text = item.to_token_stream().to_string();
        let changed_instruction = match case.operation {
            Operation::Sqrt | Operation::Narrow => item_text.replacen(
                "vcvtps2ph {input}, {input}, 0",
                "vcvtps2ph {input}, {input}, 1",
                1,
            ),
            Operation::Widen => item_text.replacen(
                "vcvtph2ps {result}, {result}",
                "vcvtps2ph {result}, {result}, 0",
                1,
            ),
        };
        assert_ne!(item_text, changed_instruction);
        assert!(
            typed_leaf::emitted(&syn::parse_str(&changed_instruction).map_err(validation)?)
                .is_err()
        );
        let mut changed = item.clone();
        let original = changed.block.to_token_stream().to_string();
        let edited = match case.operation {
            Operation::Sqrt | Operation::Narrow => original.replacen("0x1f80u32", "0x3f80u32", 1),
            Operation::Widen => original.replacen("0x0400u16", "0x0200u16", 1),
        };
        assert_ne!(edited, original);
        changed.block = Box::new(syn::parse_str(&edited).map_err(validation)?);
        assert!(native_item(case, &changed).is_err());
    }
    let mut baseline = file.clone();
    let items = baseline
        .items
        .iter_mut()
        .find_map(|item| match item {
            syn::Item::Mod(module) if module.ident == "llmlang_simd" => {
                module.content.as_mut().map(|(_, items)| items)
            }
            _ => None,
        })
        .ok_or_else(|| validation("missing isolated F16C feature runtime"))?;
    let query = items
        .iter_mut()
        .find_map(|item| match item {
            syn::Item::Fn(function) if function.sig.ident == "cpu_supports" => Some(function),
            _ => None,
        })
        .ok_or_else(|| validation("missing isolated F16C feature query"))?;
    query.block = Box::new(parse_quote!({
        assert_eq!(feature, F16C);
        false
    }));

    let [sqrt, narrow, widen] = [SQRT, NARROW, WIDEN].map(native::source_symbol);
    let harness = quote! {
        fn half_magnitude(bits:u16)->f64 {
            let fraction=f64::from(bits & 1023);
            let exponent=i32::from((bits>>10)&31);
            if exponent==0 {fraction*2_f64.powi(-24)}
            else {(1024.0+fraction)*2_f64.powi(exponent-25)}
        }
        fn nearest_half(value:f64,square_threshold:bool)->u16 {
            let (mut lower,mut upper)=(0u16,0x7bffu16);
            while lower<upper {
                let middle=lower+(upper-lower)/2;
                let midpoint=(half_magnitude(middle)+half_magnitude(middle+1))/2.0;
                // In sqrt comparisons the midpoint is a binary rational of
                // small enough precision that its square is exact in f64.
                let threshold=if square_threshold {midpoint*midpoint} else {midpoint};
                if value>threshold || (value==threshold && middle%2!=0) {lower=middle+1;}
                else {upper=middle;}
            }
            lower
        }
        fn reference_sqrt(bits:u16)->u16 {
            match bits {
                0x0000|0x8000|0x7c00 => bits,
                0x0001..=0x7bff => nearest_half(half_magnitude(bits),true),
                _=>0x7e00,
            }
        }
        fn reference_widen(bits:u16)->u32 {
            let sign=u32::from(bits&0x8000)<<16;
            match bits&0x7fff {
                0x7c00=>sign|0x7f80_0000,
                0x7c01..=0x7fff=>sign|0x7fc0_0000,
                other=>sign|(half_magnitude(other) as f32).to_bits(),
            }
        }
        fn reference_narrow(bits:u32)->u16 {
            let absolute=bits&0x7fff_ffff;
            if absolute>0x7f80_0000 {return 0x7e00;}
            let sign=((bits>>16)&0x8000) as u16;
            if absolute>=65520f32.to_bits() {return sign|0x7c00;}
            let exponent=(absolute>>23) as i32;
            let fraction=f64::from(absolute&0x7f_ffff);
            let value=if exponent==0 {fraction*2_f64.powi(-149)}
                else {(fraction+8_388_608.0)*2_f64.powi(exponent-150)};
            sign|nearest_half(value,false)
        }
        fn check_narrow(bits:u32) {
            let actual=#narrow(std::hint::black_box(f32::from_bits(bits))).to_bits();
            assert_eq!(actual,reference_narrow(bits),"narrow input {bits:08x}");
        }
        fn main() {
            let forced=std::env::args().nth(1).as_deref()==Some("forced-baseline");
            assert_eq!(llmlang_simd::cpu_supports(llmlang_simd::F16C),
                !forced && std::is_x86_feature_detected!("f16c"));

            for bits in 0..=u16::MAX {
                let input=std::hint::black_box(F16::from_bits(bits));
                assert_eq!(#sqrt(input).to_bits(),reference_sqrt(bits),"sqrt input {bits:04x}");
                assert_eq!(#widen(input).to_bits(),reference_widen(bits),"widen input {bits:04x}");
            }
            for lower in 0..0x7bff {
                let midpoint=((half_magnitude(lower)+half_magnitude(lower+1))/2.0) as f32;
                let bits=midpoint.to_bits();
                for candidate in [bits-1,bits,bits+1] {
                    check_narrow(candidate);
                    check_narrow(candidate|0x8000_0000);
                }
            }
            for bits in [0,1,0x007f_ffff,0x0080_0000,65520f32.to_bits()-1,
                65520f32.to_bits(),65520f32.to_bits()+1,0x7f7f_ffff,0x7f80_0000,
                0x7f80_0001,0x7fbf_ffff,0x7fc0_0000,0x7fff_ffff] {
                check_narrow(bits);
                check_narrow(bits|0x8000_0000);
            }

            // A finite inexact narrowing and root, plus an F16 subnormal
            // widening, under non-default rounding, DAZ, and FTZ.
            let mut original=0u32;
            let mut observed=0u32;
            let host=0xbfc1u32;
            unsafe {
                core::arch::asm!("stmxcsr [{}]",in(reg)&mut original);
                core::arch::asm!("ldmxcsr [{}]",in(reg)&host);
            }
            let narrowed=#narrow(std::hint::black_box(f32::from_bits(0x3f801000))).to_bits();
            let widened=#widen(std::hint::black_box(F16::from_bits(1))).to_bits();
            let rooted=#sqrt(std::hint::black_box(F16::from_bits(0x4000))).to_bits();
            unsafe {
                core::arch::asm!("stmxcsr [{}]",in(reg)&mut observed);
                core::arch::asm!("ldmxcsr [{}]",in(reg)&original);
            }
            assert_eq!(observed,host);
            assert_eq!((narrowed,widened,rooted),(0x3c00,0x33800000,0x3da8));
        }
    };
    let directory = super::tests::private_state_directory();
    let source_file = directory.path().join("f16c.rs");
    let executable = directory.path().join("f16c");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let natural = format!("{}\n{harness}", output.source);
    let forced = format!("{}\n{harness}", baseline.to_token_stream());
    for (mode, rust) in [("natural", natural), ("forced-baseline", forced)] {
        fs::write(&source_file, rust)?;
        for level in ["opt-level=0", "opt-level=3"] {
            let compiled = Command::new(&rustc)
                .args(["--edition=2021", "-C", "overflow-checks=yes", "-C", level])
                .arg(&source_file)
                .arg("-o")
                .arg(&executable)
                .output()?;
            assert!(
                compiled.status.success(),
                "{}",
                String::from_utf8_lossy(&compiled.stderr)
            );
            let observed = Command::new(&executable).arg(mode).output()?;
            assert!(
                observed.status.success(),
                "{}",
                String::from_utf8_lossy(&observed.stderr)
            );
        }
    }
    Ok(())
}
