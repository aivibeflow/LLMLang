//! U018 comparison for archived SIMD dispatchers and their scalar fallbacks.
use super::{
    callable_source, changes,
    framing_projection::emitted,
    native,
    native_projection::shipped,
    obligations,
    simd_projection::{self, Operation},
    validation, Package, Result, Server,
};
use llmlang_spg::canonical_ast::{
    BodyType, CheckedArithmetic, Comparison, ConversionMode,
    Expression as E, LoopDirection, LoopMeasure, Place, ScalarBody,
    ScalarType::{self, I32, Usize, U8}, Statement as S, WordType,
};
use quote::{quote, ToTokens};
use std::{collections::BTreeMap, path::Path};
use syn::{Expr, Stmt};

struct Dispatch {
    export: (&'static str, &'static str),
    load: (&'static str, &'static str),
    store: (&'static str, &'static str),
    lane: ScalarType,
    lanes: usize,
}

const SHUFFLE: Dispatch = Dispatch {
    export: ("libm.simd_pshufb_u8x16", "eeedef72e2b30986167a46115aa9486adfcd339935e7ed7189d9b8eafb4a1f24"),
    store: ("libm.simd_store_u8x16", "3ae8314154968e778ad700a35d723fd57b3df06b918b84769360af2a23045ed4"),
    load: ("libm.simd_load_u8x16", "4af07ed55d3ef3ecb17ade7f5ef91d0496f9decd06bd65a9f63ce1e444f11b9b"),
    lane: U8,
    lanes: 16,
};

const MULTIPLY: Dispatch = Dispatch {
    export: ("libm.simd_mul_wrap_i32x4", "4e31404646e0bb12504918bfa75a45152afdd3dd224dafa9246850812d6680bd"),
    store: ("libm.simd_store_i32x4", "8d714f129e37cce91fdcf0e6c4854ac36a83684e3648a2cc61a54a34f6ff9db8"),
    load: ("libm.simd_load_i32x4", "23eba764b8cc11f46e7b414b8c196aca9ce2aa414426d126c2e809d551c80f68"),
    lane: I32,
    lanes: 4,
};

/// Resolve the published export and its two block providers under Linux x86-64.
fn lower(package: &Package, dispatch: &Dispatch) -> Result<native::Output> {
    let (name, implementation) = dispatch.export;
    let program = shipped("libm", package)?;
    let dir = super::tests::private_state_directory();
    let mut server = Server::open(dir.path())?;
    for name in program.manifest.dependencies.keys() {
        let (dependency, version) = Server::load_snapshot(&Path::new(super::native_projection::PACKAGES).join(name))?;
        server.state.snapshots.insert(version, dependency);
    }
    let linked = server.combined_package(&program)?;
    let catalogs = server.native_catalogs(&program)?;
    let owners = server.native_owners(&program, &linked)?;
    let catalog = Server::native_catalog(&program)?;
    let target = native::LINUX_X86_64;
    for (name, pin) in [dispatch.export, dispatch.load, dispatch.store] {
        let (scope, id) = catalog.get(name).ok_or_else(|| validation("missing SIMD dispatch binding"))?
            .select(target, &package.tables["functions"])?;
        let row = &package.tables["functions"][id];
        let sig = package.function_signature(row).map_err(validation)?;
        let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing SIMD dispatch contract"))?;
        if scope != target || id != pin || contract != catalog[name].pin.required_contract_hash
            || changes::function_identity(&sig.typed, &row["canonical_body"], contract, scope)? != id
        {
            return Err(validation("changed archived SIMD dispatch binding or implementation"));
        }
    }
    let output = native::lower("libm", &linked, &BTreeMap::from([(name.into(), implementation.into())]),
        &catalogs, &owners, target, None, None, None)?;
    let calls = output.calls.get(implementation).ok_or_else(|| validation("missing SIMD dispatch call edges"))?;
    if output.executable || !output.imports.is_empty()
        || output.exports != serde_json::json!({(name): native::source_symbol(implementation).to_string()})
        || output.calls.len() != 3 || calls.len() != 2
    {
        return Err(validation("changed archived SIMD dispatch emission closure"));
    }
    for (name, pin) in [dispatch.load, dispatch.store] {
        let interface = &catalog[name].pin;
        let seen = calls.iter().any(|call| call.callee_impl_hash == pin
            && call.required_contract_hash == interface.required_contract_hash
            && call.binding.as_ref().is_some_and(|binding|
                binding.interface == *interface
                && (binding.target_arch.as_str(), binding.target_os.as_str()) == target
                && (binding.binding_arch.as_str(), binding.binding_os.as_str()) == target
            ));
        if !seen || !output.calls.get(pin).is_some_and(|edges| edges.is_empty()) {
            return Err(validation("changed archived SIMD dispatch block call or requirement"));
        }
    }
    let stored = package.tables["verification_obligations"].iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation)
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if obligations::rows(package, &output.calls)? != stored {
        return Err(validation("changed archived SIMD dispatch obligations"));
    }
    Ok(output)
}

/// Check the linked block functions before interpreting calls as canonical SIMD operations.
fn historical_providers(file: &syn::File, dispatch: &Dispatch) -> Result<()> {
    simd_projection::vector_runtime(&file.items)?;
    for (pin, operation) in [(dispatch.load.1, Operation::Load), (dispatch.store.1, Operation::Store)] {
        let symbol = native::source_symbol(pin);
        let mut dependency = emitted(file, symbol)?.clone();
        if !matches!(dependency.vis, syn::Visibility::Inherited) {
            return Err(validation("expected a private SIMD block provider"));
        }
        // The leaf checker reads the same implementation emitted as an export.
        dependency.vis = syn::parse_quote!(pub);
        simd_projection::historical(&dependency, operation, dispatch.lane, dispatch.lanes)?;
    }
    Ok(())
}

/// Check the complete historical byte shuffle dispatcher.
fn historical_shuffle(file: &syn::File) -> Result<ScalarBody> {
    historical_providers(file, &SHUFFLE)?;
    let [name, load, store] = [SHUFFLE.export.1, SHUFFLE.load.1, SHUFFLE.store.1].map(native::source_symbol);
    let function = emitted(file, name.clone())?;
    let expected: syn::ItemFn = syn::parse_quote! {
        #[inline]
        pub fn #name(value: Vector<u8, 16usize>, control: Vector<u8, 16usize>) -> Vector<u8, 16usize> {
            if llmlang_simd::cpu_supports(llmlang_simd::SSSE3) {
                {
                    let (left, right): (Vector<u8, 16>, Vector<u8, 16>) = (value, control);
                    unsafe {
                        let mut dst: core::arch::x86_64::__m128i = core::mem::transmute(left);
                        let src: core::arch::x86_64::__m128i = core::mem::transmute(right);
                        core::arch::asm!(
                            "pshufb {dst}, {src}",
                            dst = inout(xmm_reg) dst,
                            src = in(xmm_reg) src,
                            options(nomem, nostack, preserves_flags),
                        );
                        core::mem::transmute::<core::arch::x86_64::__m128i, Vector<u8, 16>>(dst)
                    }
                }
            } else {
                let mut input = [0u8; 16];
                let mut selectors = [0u8; 16];
                #store(&mut input, value);
                #store(&mut selectors, control);
                for lane in 0usize..16usize {
                    let selector = selectors[lane];
                    selectors[lane] = if selector & 128u8 == 0u8 { input[(selector & 15u8) as Usize] } else { 0u8 };
                }
                #load(&selectors)
            }
        }
    };
    if function.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived byte shuffle emission: {}", function.to_token_stream())));
    }
    Ok(reference_body())
}

/// Encode the instruction branch and all sixteen scalar iterations independently.
fn reference_body() -> ScalarBody {
    let element = Box::new(BodyType::Scalar(U8));
    let vector = BodyType::Vector { element: element.clone(), length: 16 };
    let array = BodyType::Array { element, length: 16 };
    let binding = |id| E::Binding { id };
    let integer = |ty, n: u8| E::Integer { ty, value: n.to_string() };
    let byte = |n| integer(U8, n);
    let word = |n| integer(Usize, n);
    let index = |base, at| E::Index { base: Box::new(binding(base)), index: Box::new(at) };
    let mask = |n| E::BitwiseAnd { left: Box::new(binding(5)), right: Box::new(byte(n)) };
    let zeroed = |id| S::Let { id, ty: array.clone(), initializer: E::ArrayLiteral { length: 16, elements: vec![byte(0); 16] } };
    let store = |destination, value| S::Discard { value: E::SimdStore {
        ty: vector.clone(), destination: Box::new(binding(destination)), value: Box::new(binding(value)),
    }};
    let place = || Place::Element { base: Box::new(binding(3)), index: Box::new(binding(4)) };
    let read = E::IntegerConversion {
        source: U8, target: Usize, mode: ConversionMode::Proof, operand: Box::new(mask(15)),
    };
    let local_return = S::Return { value: E::SimdLoad { ty: vector.clone(), operand: Box::new(binding(3)) } };
    let fallback = vec![
        zeroed(2), zeroed(3), store(2, 0), store(3, 1),
        S::Let { id: 4, ty: BodyType::Scalar(Usize), initializer: word(0) },
        S::While {
            condition: E::Compare { operator: Comparison::Less, left: Box::new(binding(4)), right: Box::new(word(16)) },
            measure: LoopMeasure { counter: 4, bound: word(16), direction: LoopDirection::IncrementToBound },
            body: vec![
                S::Let { id: 5, ty: BodyType::Scalar(U8), initializer: index(3, binding(4)) },
                S::If {
                    condition: E::Compare { operator: Comparison::Equal, left: Box::new(mask(128)), right: Box::new(byte(0)) },
                    then_branch: vec![S::Assign { place: place(), value: index(2, read) }],
                    else_branch: vec![S::Assign { place: place(), value: byte(0) }],
                },
                S::Assign { place: Place::Local { id: 4 }, value: E::CheckedArithmetic {
                    operator: CheckedArithmetic::Add, left: Box::new(binding(4)), right: Box::new(word(1)),
                }},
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
            condition: E::CpuSupports { feature: "ssse3".into() },
            then_branch: vec![S::Return { value: E::AsmXmmV128 {
                template: "pshufb {dst}, {src}".into(), dst: Box::new(binding(0)), src: Box::new(binding(1)),
            }}],
            else_branch: fallback,
        }],
    }
}

/// Preserve the archived range and lazy assignment in the counted-loop fragment.
fn candidate_shuffle(package: &Package, source: &str) -> Result<ScalarBody> {
    let signature = package.function_signature(&package.tables["functions"][SHUFFLE.export.1]).map_err(validation)?;
    let block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [Stmt::Expr(Expr::If(dispatch), None)] = block.stmts.as_slice() else {
        return Err(validation("missing archived shuffle CPU dispatch"));
    };
    let Some((_, fallback)) = &dispatch.else_branch else {
        return Err(validation("missing archived shuffle fallback"));
    };
    let Expr::Block(fallback) = fallback.as_ref() else {
        return Err(validation("expected one fallback block"));
    };
    let [head @ .., Stmt::Expr(Expr::ForLoop(lanes), None), result] = fallback.block.stmts.as_slice() else {
        return Err(validation("missing archived shuffle lane loop"));
    };
    let (pattern, range) = (&lanes.pat, &lanes.expr);
    if !dispatch.attrs.is_empty() || !fallback.attrs.is_empty() || fallback.label.is_some()
        || !lanes.attrs.is_empty() || lanes.label.is_some()
        || pattern.to_token_stream().to_string() != "lane"
        || range.to_token_stream().to_string() != quote!(0usize..16usize).to_string()
    {
        return Err(validation("changed archived shuffle lane range or dispatch"));
    }
    let [selector, Stmt::Expr(Expr::Assign(write), Some(_))] = lanes.body.stmts.as_slice() else {
        return Err(validation("missing archived shuffle selector or lane write"));
    };
    let Expr::If(choice) = write.right.as_ref() else {
        return Err(validation("missing archived shuffle selector test"));
    };
    let Some((_, otherwise)) = &choice.else_branch else {
        return Err(validation("missing archived shuffle zero branch"));
    };
    let Expr::Block(otherwise) = otherwise.as_ref() else {
        return Err(validation("expected one zero branch"));
    };
    let ([Stmt::Expr(selected, None)], [Stmt::Expr(zero, None)]) =
        (choice.then_branch.stmts.as_slice(), otherwise.block.stmts.as_slice())
    else {
        return Err(validation("changed archived shuffle lane values"));
    };
    if !write.attrs.is_empty() || !choice.attrs.is_empty() || !otherwise.attrs.is_empty() || otherwise.label.is_some()
        || write.left.to_token_stream().to_string() != quote!(selectors[lane]).to_string()
    {
        return Err(validation("changed archived shuffle lane destination"));
    }
    let (test, feature, special) = (&choice.cond, &dispatch.cond, &dispatch.then_branch);
    let normalized = quote!({
        if #feature #special else {
            #(#head)*
            let mut lane: Usize = 0usize;
            while lane < 16usize {
                #selector
                if #test { selectors[lane] = #selected; }
                else { selectors[lane] = #zero; }
                lane += 1;
            }
            #result
        }
    });
    callable_source::project_callable_source(package, signature, &normalized.to_string())
}

/// Compare both independently decoded native emissions against their archived source.
pub(super) fn compare(package: &Package) -> Result<Vec<(String, (String, String))>> {
    [&SHUFFLE, &MULTIPLY].into_iter().map(|dispatch| {
        let id = dispatch.export.1;
        let output = lower(package, dispatch)?;
        let file = syn::parse_file(&output.source).map_err(validation)?;
        let source = package.tables["functions"][id]["canonical_body"].as_str()
            .ok_or_else(|| validation("missing archived SIMD dispatch body"))?;
        let (reference, projected) = if id == SHUFFLE.export.1 {
            (historical_shuffle(&file)?, candidate_shuffle(package, source)?)
        } else {
            (historical_multiply(&file)?, candidate_multiply(package, source)?)
        };
        if reference != projected {
            return Err(validation(format!("archived SIMD dispatch projection changed for {id}: {projected:#?}")));
        }
        Ok((id.into(), (reference.body_hash().map_err(validation)?, projected.body_hash().map_err(validation)?)))
    }).collect()
}

/// Mutate the feature, zeroing bit and low selector mask without changing types.
#[test]
fn archived_byte_shuffle_keeps_cpu_guard_and_selector_masks() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(super::native_projection::PACKAGES).join("libm"))?.0.package();
    let (_, (old, new)) = &compare(&package)?[0];
    assert_eq!(old, new);
    let source = package.tables["functions"][SHUFFLE.export.1]["canonical_body"].as_str().unwrap();
    for (before, after) in [("\"ssse3\"", "\"sse3\""), ("128u8", "64u8"), ("15u8", "7u8")] {
        let changed = source.replace(before, after);
        assert_ne!(changed, source);
        assert_ne!(candidate_shuffle(&package, &changed)?.body_hash().map_err(validation)?, *old, "{before}");
    }
    Ok(())
}

/// Observe the original dispatcher and exercise the emitted scalar arm on any x86-64 host.
#[test]
fn archived_byte_shuffle_observes_every_selector_in_every_lane() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(super::native_projection::PACKAGES).join("libm"))?.0.package();
    let output = lower(&package, &SHUFFLE)?;
    historical_shuffle(&syn::parse_file(&output.source).map_err(validation)?)?;
    let [name, load, store] = [SHUFFLE.export.1, SHUFFLE.load.1, SHUFFLE.store.1].map(native::source_symbol);
    let harness = quote! {
        #[test]
        fn dispatch_observations() {
            let input: [u8; 16] = std::array::from_fn(|lane| 239 - lane as u8 * 11);
            for offset in 0..=u8::MAX {
                let selectors: [u8; 16] = std::array::from_fn(|lane| offset.wrapping_add(lane as u8));
                let expected: [u8; 16] = selectors.map(|byte| {
                    if byte >= 128 { 0 } else { input[usize::from(byte % 16)] }
                });
                for dispatch in [#name, checked_scalar_fallback] {
                    let mut actual = [42; 16];
                    #store(&mut actual, dispatch(#load(&input), #load(&selectors)));
                    assert_eq!(actual, expected, "selector offset {offset}");
                }
            }
        }
    };
    observe(&output, &SHUFFLE, harness)
}

/// Build the original dispatcher and a copy that enters its scalar branch.
fn observe(output: &native::Output, dispatch: &Dispatch, harness: proc_macro2::TokenStream) -> Result<()> {
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let mut fallback = emitted(&file, native::source_symbol(dispatch.export.1))?.clone();
    fallback.sig.ident = syn::parse_quote!(checked_scalar_fallback);
    let [Stmt::Expr(Expr::If(branch), None)] = fallback.block.stmts.as_mut_slice() else {
        return Err(validation("missing emitted CPU guard"));
    };
    branch.cond = Box::new(syn::parse_quote!(false));
    observe_dispatch_and_fallback(output, &fallback, harness)
}

/// Run the unmodified export and the separately checked fallback at O0 and O3.
pub(super) fn observe_dispatch_and_fallback(
    output: &native::Output, fallback: &syn::ItemFn, harness: proc_macro2::TokenStream,
) -> Result<()> {
    use std::process::Command;

    let dir = super::tests::private_state_directory();
    let source = dir.path().join("dispatch.rs");
    let binary = dir.path().join("dispatch");
    std::fs::write(&source, format!("{}\n{}\n{}", output.source, fallback.to_token_stream(), harness))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).arg("dispatch_observations").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}

/// Check the emitted multiply dispatcher and independently encode the four signed products.
fn historical_multiply(file: &syn::File) -> Result<ScalarBody> {
    historical_providers(file, &MULTIPLY)?;
    let [name, load, store] = [MULTIPLY.export.1, MULTIPLY.load.1, MULTIPLY.store.1].map(native::source_symbol);
    let function = emitted(file, name.clone())?;
    let expected: syn::ItemFn = syn::parse_quote! {
        #[inline]
        pub fn #name(a: Vector<i32, 4usize>, b: Vector<i32, 4usize>) -> Vector<i32, 4usize> {
            if llmlang_simd::cpu_supports(llmlang_simd::SSE41) {
                {
                    let (left, right): (Vector<i32, 4>, Vector<i32, 4>) = (a, b);
                    unsafe {
                        let mut dst: core::arch::x86_64::__m128i = core::mem::transmute(left);
                        let src: core::arch::x86_64::__m128i = core::mem::transmute(right);
                        core::arch::asm!(
                            "pmulld {dst}, {src}",
                            dst = inout(xmm_reg) dst,
                            src = in(xmm_reg) src,
                            options(nomem, nostack, preserves_flags),
                        );
                        core::mem::transmute::<core::arch::x86_64::__m128i, Vector<i32, 4>>(dst)
                    }
                }
            } else {
                let mut left = [0i32; 4];
                let mut right = [0i32; 4];
                #store(&mut left, a);
                #store(&mut right, b);
                let product = [
                    ((left[0] as i64) * (right[0] as i64)) as i32,
                    ((left[1] as i64) * (right[1] as i64)) as i32,
                    ((left[2] as i64) * (right[2] as i64)) as i32,
                    ((left[3] as i64) * (right[3] as i64)) as i32,
                ];
                #load(&product)
            }
        }
    };
    if function.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived multiply emission: {}", function.to_token_stream())));
    }
    let element = Box::new(BodyType::Scalar(I32));
    let vector = BodyType::Vector { element: element.clone(), length: 4 };
    let array = BodyType::Array { element, length: 4 };
    let binding = |id| Box::new(E::Binding { id });
    let cast = |source, target, operand| E::WordCast { source, target, operand: Box::new(operand) };
    let wide_lane = |id, lane: u8| Box::new(cast(WordType::I32, WordType::I64, E::Index {
        base: binding(id),
        index: Box::new(E::Integer { ty: Usize, value: lane.to_string() }),
    }));
    // Every I32 product fits in I64. The final signed word cast keeps its low 32 bits.
    let products = (0..4).map(|lane| cast(WordType::I64, WordType::I32, E::CheckedArithmetic {
        operator: CheckedArithmetic::Multiply,
        left: wide_lane(2, lane),
        right: wide_lane(3, lane),
    })).collect();
    let zeroed = |id| S::Let { id, ty: array.clone(), initializer: E::ArrayLiteral {
        length: 4,
        elements: vec![E::Integer { ty: I32, value: "0".into() }; 4],
    }};
    let store = |destination, value| S::Discard { value: E::SimdStore {
        ty: vector.clone(), destination: binding(destination), value: binding(value),
    }};
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![vector.clone(); 2],
        result: vector.clone(),
        statements: vec![S::If {
            condition: E::CpuSupports { feature: "sse4.1".into() },
            then_branch: vec![S::Return { value: E::AsmXmmV128 {
                template: "pmulld {dst}, {src}".into(), dst: binding(0), src: binding(1),
            }}],
            else_branch: vec![
                zeroed(2), zeroed(3), store(2, 0), store(3, 1),
                S::Let { id: 4, ty: array, initializer: E::ArrayLiteral { length: 4, elements: products } },
                S::Return { value: E::SimdLoad { ty: vector, operand: binding(4) } },
            ],
        }],
    })
}

/// Project the archived source with its signed lane cast spelling enabled for comparison.
fn candidate_multiply(package: &Package, source: &str) -> Result<ScalarBody> {
    let row = &package.tables["functions"][MULTIPLY.export.1];
    let signature = package.function_signature(row).map_err(validation)?;
    callable_source::project_archived_simd_words(package, signature, source)
}

/// Check that changed lane pairings and arithmetic fail the exact projection comparison.
#[test]
fn archived_simd_multiply_keeps_widening_pairing_and_truncation() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(super::native_projection::PACKAGES).join("libm"))?.0.package();
    let (pin, (old, new)) = &compare(&package)?[1];
    assert_eq!(pin, MULTIPLY.export.1);
    assert_eq!(old, new);
    let row = &package.tables["functions"][MULTIPLY.export.1];
    let source = row["canonical_body"].as_str().unwrap();
    let signature = package.function_signature(row).map_err(validation)?;
    assert!(callable_source::project_callable_source(&package, signature, source).is_err());
    for (before, after) in [("right[1]", "right[2]"), (") * (", ") + ("), ("\"sse4.1\"", "\"ssse3\"")] {
        let changed = source.replacen(before, after, 1);
        assert_ne!(changed, source);
        assert_ne!(candidate_multiply(&package, &changed)?.body_hash().map_err(validation)?, *old, "{before}");
    }
    let wrong_width = source.replacen("as I64", "as I32", 1);
    assert!(candidate_multiply(&package, &wrong_width).is_err());
    Ok(())
}

/// Observe the dispatch and scalar path for signed products near width boundaries.
#[test]
fn archived_simd_multiply_observes_wrapping_products() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(super::native_projection::PACKAGES).join("libm"))?.0.package();
    let output = lower(&package, &MULTIPLY)?;
    historical_multiply(&syn::parse_file(&output.source).map_err(validation)?)?;
    let [name, load, store] = [MULTIPLY.export.1, MULTIPLY.load.1, MULTIPLY.store.1].map(native::source_symbol);
    let harness = quote! {
        #[test]
        fn dispatch_observations() {
            let operands = [i32::MIN, i32::MIN + 1, -65537, -3, -1, 0, 1, 17, 65536, i32::MAX];
            for i in 0..operands.len() {
                for j in 0..operands.len() {
                    let left = std::array::from_fn(|lane| operands[(i + lane) % operands.len()]);
                    let right = std::array::from_fn(|lane| operands[(j + 3 * lane) % operands.len()]);
                    let expected = std::array::from_fn(|lane| left[lane].wrapping_mul(right[lane]));
                    for dispatch in [#name, checked_scalar_fallback] {
                        let mut actual = [42; 4];
                        #store(&mut actual, dispatch(#load(&left), #load(&right)));
                        assert_eq!(actual, expected, "{left:?} * {right:?}");
                    }
                }
            }
        }
    };
    observe(&output, &MULTIPLY, harness)
}
