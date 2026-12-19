//! U018 comparison for the archived SSSE3 byte shuffle and its scalar fallback.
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
    ScalarType::{Usize, U8}, Statement as S,
};
use quote::{quote, ToTokens};
use std::{collections::BTreeMap, path::Path};
use syn::{Expr, Stmt};

const SHUFFLE: &str = "eeedef72e2b30986167a46115aa9486adfcd339935e7ed7189d9b8eafb4a1f24";
const NAME: &str = "libm.simd_pshufb_u8x16";
const STORE: &str = "3ae8314154968e778ad700a35d723fd57b3df06b918b84769360af2a23045ed4";
const LOAD: &str = "4af07ed55d3ef3ecb17ade7f5ef91d0496f9decd06bd65a9f63ce1e444f11b9b";

/// Resolve the actual exported shuffle and both block providers under Linux x86-64.
fn lower(package: &Package) -> Result<native::Output> {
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
    for (name, pin) in [(NAME, SHUFFLE), ("libm.simd_load_u8x16", LOAD), ("libm.simd_store_u8x16", STORE)] {
        let (scope, id) = catalog.get(name).ok_or_else(|| validation("missing shuffle binding"))?
            .select(target, &package.tables["functions"])?;
        let row = &package.tables["functions"][id];
        let sig = package.function_signature(row).map_err(validation)?;
        let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing shuffle contract"))?;
        if scope != target || id != pin || contract != catalog[name].pin.required_contract_hash
            || changes::function_identity(&sig.typed, &row["canonical_body"], contract, scope)? != id
        {
            return Err(validation("changed archived shuffle binding or implementation"));
        }
    }
    let output = native::lower("libm", &linked, &BTreeMap::from([(NAME.into(), SHUFFLE.into())]),
        &catalogs, &owners, target, None, None, None)?;
    let calls = output.calls.get(SHUFFLE).ok_or_else(|| validation("missing shuffle call edges"))?;
    if output.executable || !output.imports.is_empty()
        || output.exports != serde_json::json!({(NAME): native::source_symbol(SHUFFLE).to_string()})
        || output.calls.len() != 3 || calls.len() != 2
    {
        return Err(validation("changed archived shuffle emission closure"));
    }
    for (name, pin) in [("libm.simd_load_u8x16", LOAD), ("libm.simd_store_u8x16", STORE)] {
        let interface = &catalog[name].pin;
        let seen = calls.iter().any(|call| call.callee_impl_hash == pin
            && call.required_contract_hash == interface.required_contract_hash
            && call.binding.as_ref().is_some_and(|binding|
                binding.interface == *interface
                && (binding.target_arch.as_str(), binding.target_os.as_str()) == target
                && (binding.binding_arch.as_str(), binding.binding_os.as_str()) == target
            ));
        if !seen || !output.calls.get(pin).is_some_and(|edges| edges.is_empty()) {
            return Err(validation("changed archived shuffle block call or requirement"));
        }
    }
    let stored = package.tables["verification_obligations"].iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == SHUFFLE)
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if obligations::rows(package, &output.calls)? != stored {
        return Err(validation("changed archived shuffle obligations"));
    }
    Ok(output)
}

/// Check the historical dispatcher, registers, scalar lane expression and resolved providers.
fn historical(file: &syn::File) -> Result<ScalarBody> {
    simd_projection::vector_runtime(&file.items)?;
    let [name, load, store] = [SHUFFLE, LOAD, STORE].map(native::source_symbol);
    for (symbol, operation) in [(load.clone(), Operation::Load), (store.clone(), Operation::Store)] {
        let mut dependency = emitted(file, symbol)?.clone();
        if !matches!(dependency.vis, syn::Visibility::Inherited) {
            return Err(validation("expected a private linked shuffle provider"));
        }
        // The leaf checker reads the same implementation emitted as an export.
        dependency.vis = syn::parse_quote!(pub);
        simd_projection::historical(&dependency, operation, U8, 16)?;
    }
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
fn candidate(package: &Package, source: &str) -> Result<ScalarBody> {
    let signature = package.function_signature(&package.tables["functions"][SHUFFLE]).map_err(validation)?;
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

/// Compare the independently decoded native emission against the archived source.
pub(super) fn compare(package: &Package) -> Result<(String, (String, String))> {
    let output = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let reference = historical(&file)?;
    let source = package.tables["functions"][SHUFFLE]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived shuffle body"))?;
    let projected = candidate(package, source)?;
    if reference != projected {
        return Err(validation(format!("archived shuffle projection changed: {projected:#?}")));
    }
    Ok((SHUFFLE.into(), (reference.body_hash().map_err(validation)?, projected.body_hash().map_err(validation)?)))
}

/// Mutate the feature, zeroing bit and low selector mask without changing types.
#[test]
fn archived_byte_shuffle_keeps_cpu_guard_and_selector_masks() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(super::native_projection::PACKAGES).join("libm"))?.0.package();
    let (_, (old, new)) = compare(&package)?;
    assert_eq!(old, new);
    let source = package.tables["functions"][SHUFFLE]["canonical_body"].as_str().unwrap();
    for (before, after) in [("\"ssse3\"", "\"sse3\""), ("128u8", "64u8"), ("15u8", "7u8")] {
        let changed = source.replace(before, after);
        assert_ne!(changed, source);
        assert_ne!(candidate(&package, &changed)?.body_hash().map_err(validation)?, old, "{before}");
    }
    Ok(())
}

/// Observe the original dispatcher and exercise the emitted scalar arm on any x86-64 host.
#[test]
fn archived_byte_shuffle_observes_every_selector_in_every_lane() -> Result<()> {
    use std::process::Command;

    let package = Server::load_snapshot(&Path::new(super::native_projection::PACKAGES).join("libm"))?.0.package();
    let output = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    historical(&file)?;
    let [name, load, store] = [SHUFFLE, LOAD, STORE].map(native::source_symbol);
    let mut fallback = emitted(&file, name.clone())?.clone();
    fallback.sig.ident = syn::parse_quote!(checked_scalar_fallback);
    let [Stmt::Expr(Expr::If(branch), None)] = fallback.block.stmts.as_mut_slice() else {
        return Err(validation("missing emitted CPU guard"));
    };
    branch.cond = Box::new(syn::parse_quote!(false));
    let harness = quote! {
        #[test]
        fn shuffle_selectors() {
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
    let dir = super::tests::private_state_directory();
    let source = dir.path().join("shuffle.rs");
    let binary = dir.path().join("shuffle");
    std::fs::write(&source, format!("{}\n{}\n{}", output.source, fallback.to_token_stream(), harness))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).arg("shuffle_selectors").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
