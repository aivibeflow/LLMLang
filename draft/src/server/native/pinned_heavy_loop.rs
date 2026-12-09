//! Experimental checkpoint lowering for pinned scalar loops.

use super::{native_record::Function, source_symbol, validation, Package, Result};
use quote::{format_ident, quote, ToTokens};
use serde::Deserialize;
use std::{collections::BTreeMap, num::NonZeroU64};
use syn::{ext::IdentExt, parse_quote, visit_mut::{self, VisitMut}, BinOp, Block, Expr, ExprCall, ExprWhile, Ident, Lit, Local, Pat, Stmt};

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum PinnedHeavyPolicy {
    Fifo,
    Uniform,
    FairShare,
}

impl PinnedHeavyPolicy {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Fifo => "fifo",
            Self::Uniform => "uniform",
            Self::FairShare => "fair-share",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct PinnedHeavyLoop<'a> {
    pub(crate) export: &'a str,
    pub(crate) policy: Option<PinnedHeavyPolicy>,
    quantum_ns: Option<NonZeroU64>,
}

impl<'a> PinnedHeavyLoop<'a> {
    pub(crate) const DEFAULT_QUANTUM_NS: u64 = 200_000;

    pub(crate) fn new(
        export: &'a str,
        requested_quantum_ns: Option<u64>,
        policy: Option<PinnedHeavyPolicy>,
    ) -> Result<Self> {
        if policy == Some(PinnedHeavyPolicy::Fifo) {
            if requested_quantum_ns.is_some() {
                return Err(validation("fifo does not accept pinned_heavy_quantum_ns"));
            }
            return Ok(Self { export, policy, quantum_ns: None });
        }
        let quantum_ns = requested_quantum_ns.unwrap_or(Self::DEFAULT_QUANTUM_NS);
        if !matches!(quantum_ns, 100_000 | Self::DEFAULT_QUANTUM_NS) {
            return Err(validation("pinned_heavy_quantum_ns supports only 100000 or 200000 CPU nanoseconds"));
        }
        Ok(Self {
            export,
            policy,
            quantum_ns: NonZeroU64::new(quantum_ns),
        })
    }

    pub(crate) fn quantum_ns(self) -> Option<u64> {
        self.quantum_ns.map(NonZeroU64::get)
    }

    fn launch(self) -> (proc_macro2::TokenStream, proc_macro2::TokenStream) {
        let budget = self.quantum_ns().map(|ns| quote!(core::num::NonZeroU64::new(#ns).unwrap()));
        let policy = match self.policy {
            None => return (quote!(crate::__llmlang_local_tasks::run_checked_pinned_pair_i64),
                budget.expect("implicit rotating policy budget")),
            Some(PinnedHeavyPolicy::Fifo) => quote!(crate::heavy_policy::Policy::Fifo),
            Some(PinnedHeavyPolicy::Uniform) => quote!(crate::heavy_policy::Policy::Uniform(#budget)),
            Some(PinnedHeavyPolicy::FairShare) => quote!(crate::heavy_policy::Policy::FairShare(#budget)),
        };
        (quote!(crate::__llmlang_local_tasks::run_checked_pinned_pair_with_policy_i64), policy)
    }
}

pub(super) fn apply(
    package: &Package,
    exports: &BTreeMap<String, String>,
    profile: PinnedHeavyLoop<'_>,
    functions: &mut Vec<Function>,
) -> Result<()> {
    let implementation = selected_implementation(exports, profile.export)?;
    let (provider, heavy) = prepare_candidate(package, implementation, profile.quantum_ns().is_some(), functions)?;
    let heavy_provider = &heavy.name;

    let main = functions.iter_mut().find(|function| function.name == "llmlang_main")
        .ok_or_else(|| validation("pinned heavy loop requires a native main"))?;
    let mut launch = Launch {
        provider: &provider,
        heavy_provider,
        profile,
        matches: 0,
    };
    launch.visit_block_mut(&mut main.item.block);
    if launch.matches != 1 {
        return Err(validation("pinned heavy loop requires exactly one direct cancellable pinned launch in main"));
    }
    // Only this launch reaches the instrumented copy. Ordinary pinned callers
    // keep the original provider even within the experimental artifact.
    functions.push(heavy);
    Ok(())
}

fn selected_implementation<'a>(exports: &'a BTreeMap<String, String>, export: &str) -> Result<&'a str> {
    exports.get(export).map(String::as_str)
        .ok_or_else(|| validation("pinned heavy loop requires a selected provider export"))
}

fn prepare_candidate(
    package: &Package,
    implementation: &str,
    rotating: bool,
    functions: &[Function],
) -> Result<(Ident, Function)> {
    let row = package.tables["functions"].get(implementation)
        .ok_or_else(|| validation("pinned heavy loop provider has no function row"))?;
    let signature = package.function_signature(row).map_err(validation)?;
    if signature.callable_kind() != llmlang_spg::CallableKind::Suspending
        || signature.is_movable_fiber()
        || signature.typed["safety"] == "unsafe"
        || signature.typed.get("type_parameters").is_some()
        || !signature.typed["parameters"].as_array().is_some_and(Vec::is_empty)
        || signature.typed["result"] != "I64"
    {
        return Err(validation("pinned heavy loop requires a safe zero-argument pinned suspending I64 provider"));
    }

    let provider = source_symbol(implementation);
    let ordinary = functions.iter().find(|function| function.name == provider)
        .ok_or_else(|| validation("pinned heavy loop provider must have a native source body"))?;
    let heavy_provider = format_ident!("{provider}_pinned_heavy");
    let mut heavy = Function {
        owner: ordinary.owner.clone(),
        name: heavy_provider.clone(),
        public: false,
        item: ordinary.item.clone(),
    };
    heavy.item.sig.ident = heavy_provider.clone();
    // Certify all edges in the same copy that will be emitted before inserting any check.
    instrument_scalar_loops(&mut heavy.item.block, rotating)
        .map_err(|rejection| validation(format!(
            "unsupported pinned heavy loop shape: {}", rejection.detail(),
        )))?;

    Ok((provider, heavy))
}

// Return two distinct, independently proved continuations in experimental slot
// order. The serial permit belongs to the test runtime. This preparation has
// no launch rewrite or hosted build entry point.
#[cfg(test)]
pub(super) fn prepare_experimental_pair(
    package: &Package,
    exports: &BTreeMap<String, String>,
    [first, second]: [&str; 2],
    functions: &[Function],
) -> Result<[Function; 2]> {
    let first = selected_implementation(exports, first)?;
    let second = selected_implementation(exports, second)?;
    if first == second {
        return Err(validation("experimental pinned pair requires distinct provider implementations"));
    }
    let (_, first) = prepare_candidate(package, first, true, functions)?;
    let (_, second) = prepare_candidate(package, second, true, functions)?;
    Ok([first, second])
}

const CHECKPOINT_STRIDE: u64 = 64;

#[derive(Debug, Eq, PartialEq)]
enum LoopRejection {
    Shape,
    OuterBackedge,
    InnerBackedge,
    ShadowedCounter,
}

impl LoopRejection {
    fn detail(self) -> &'static str {
        match self {
            Self::Shape => "expected a typed U64 scalar loop, sequential pair or single nested pair with an I64 literal result",
            Self::OuterBackedge => "nested outer loop requires a literal-bounded unit step",
            Self::InnerBackedge => "nested inner loop requires a literal-bounded unit step",
            Self::ShadowedCounter => "nested inner counter shadows the outer counter",
        }
    }
}

fn scalar_loop_statements(body: &mut Block) -> Option<&mut [Stmt]> {
    // The normal lowering has already type-checked the provider's declared
    // effect boundary, resolved all calls and lowered LLMLang U64 to Rust u64.
    // Compare the complete lowered body against a closed scalar fragment.
    // This excludes even dead references, foreign calls, and drop-bearing
    // locals instead of assuming that their liveness can be reconstructed.
    let [Stmt::Expr(Expr::Call(wrapper), None)] = body.stmts.as_mut_slice() else { return None };
    let wrapped = wrapper.func.to_token_stream().to_string();
    if wrapped != quote::quote!(core::option::Option::Some).to_string() {
        return None;
    }
    if !wrapper.attrs.is_empty() || wrapper.args.len() != 1 {
        return None;
    }
    let Expr::Block(block) = wrapper.args.first_mut()? else { return None };
    if !block.attrs.is_empty() || block.label.is_some() {
        return None;
    }
    let [loops @ .., Stmt::Expr(Expr::Lit(result), None)] =
        block.block.stmts.as_mut_slice() else { return None };
    let Lit::Int(literal) = &result.lit else { return None };
    if !matches!(loops.len(), 2 | 4) || !result.attrs.is_empty()
        || literal.suffix() != "i64" || literal.base10_parse::<i64>().is_err()
    {
        return None;
    }
    Some(loops)
}

fn instrument_scalar_loops(body: &mut Block, rotating: bool) -> std::result::Result<(), LoopRejection> {
    let loops = scalar_loop_statements(body).ok_or(LoopRejection::Shape)?;
    if let [Stmt::Local(initial), Stmt::Expr(Expr::While(outer), None)] = loops {
        if outer.body.stmts.len() == 3 {
            return instrument_nested(initial, outer, rotating);
        }
    }
    let backedges = loops.chunks_exact_mut(2).map(scalar_backedge)
        .collect::<Option<Vec<_>>>().ok_or(LoopRejection::Shape)?;
    if rotating {
        for (counter, loop_body, _) in backedges {
            // At most 63 trailing iterations plus the next counter's
            // initialization precede the next loop's bounded interval.
            insert_checkpoint(loop_body, Some(&counter));
        }
    }
    Ok(())
}

fn instrument_nested(initial: &Local, outer: &mut ExprWhile, rotating: bool) -> std::result::Result<(), LoopRejection> {
    let [_, _, update] = outer.body.stmts.as_slice() else { return Err(LoopRejection::Shape) };
    // The outer loop must be a proven unit step once its inner loop is removed.
    // Certify that inner loop independently before touching the emitted body.
    let mut skeleton = outer.clone();
    skeleton.body.stmts = vec![update.clone()];
    let mut outer_pair = [Stmt::Local(initial.clone()), Stmt::Expr(Expr::While(skeleton), None)];
    let (outer_counter, _, _) = scalar_backedge(&mut outer_pair).ok_or(LoopRejection::OuterBackedge)?;
    let (inner_counter, inner_body, inner_steps) = scalar_backedge(&mut outer.body.stmts[..2])
        .ok_or(LoopRejection::InnerBackedge)?;
    if outer_counter.unraw().to_string() == inner_counter.unraw().to_string() {
        // A shadowing declaration would update the inner counter and could
        // leave the outer guard true forever.
        return Err(LoopRejection::ShadowedCounter);
    }
    if rotating {
        insert_checkpoint(inner_body, Some(&inner_counter));
        // A long inner loop reaches a checked residue on every outer pass.
        // A short one can miss that residue, so check every outer backedge
        // when the inner loop takes fewer than CHECKPOINT_STRIDE steps.
        insert_checkpoint(&mut outer.body, (inner_steps >= CHECKPOINT_STRIDE).then_some(&outer_counter));
    }
    Ok(())
}

fn insert_checkpoint(body: &mut Block, counter: Option<&Ident>) {
    let check = quote! { unsafe { crate::__llmlang_local_tasks::checked_cpu_checkpoint() }; };
    if let Some(counter) = counter {
        let stride = CHECKPOINT_STRIDE;
        body.stmts.push(parse_quote! {
            if #counter % #stride == 0u64 {
                #check
            }
        });
    } else {
        body.stmts.push(parse_quote!(#check));
    }
}

fn scalar_backedge(stmts: &mut [Stmt]) -> Option<(Ident, &mut Block, u64)> {
    let [Stmt::Local(local), Stmt::Expr(Expr::While(loop_expr), None)] =
        &*stmts else { return None };
    let Pat::Type(typed) = &local.pat else { return None };
    let Pat::Ident(binding) = typed.pat.as_ref() else { return None };
    let Expr::Lit(initial) = local.init.as_ref()?.expr.as_ref() else { return None };
    let Lit::Int(initial) = &initial.lit else { return None };
    let Expr::Binary(condition) = loop_expr.cond.as_ref() else { return None };
    let Expr::Lit(bound) = condition.right.as_ref() else { return None };
    let Lit::Int(bound) = &bound.lit else { return None };
    if initial.suffix() != "u64" || bound.suffix() != "u64" {
        return None;
    }
    let start = initial.base10_parse::<u64>().ok()?;
    let limit = bound.base10_parse::<u64>().ok()?;
    let comparison = &condition.op;
    let step = match comparison {
        // The guard establishes that decrementing cannot underflow.
        BinOp::Gt(_) if limit == 0 && start > 0 => quote!(-),
        // Even at U64::MAX the exclusive guard leaves room for one increment.
        BinOp::Lt(_) if start < limit => quote!(+),
        _ => return None,
    };
    let counter = binding.ident.clone();
    let expected: Block = parse_quote!({
        let mut #counter: u64 = #initial;
        while #counter #comparison #bound {
            #counter = #counter #step 1u64;
        }
    });
    let actual = &*stmts;
    let expected = &expected.stmts;
    if quote!(#(#expected)*).to_string() != quote!(#(#actual)*).to_string() {
        return None;
    }
    let Stmt::Expr(Expr::While(loop_expr), None) = &mut stmts[1] else { return None };
    Some((counter, &mut loop_expr.body, start.abs_diff(limit)))
}

struct Launch<'a> {
    provider: &'a Ident,
    heavy_provider: &'a Ident,
    profile: PinnedHeavyLoop<'a>,
    matches: usize,
}

impl VisitMut for Launch<'_> {
    fn visit_expr_closure_mut(&mut self, _: &mut syn::ExprClosure) {}
    fn visit_expr_async_mut(&mut self, _: &mut syn::ExprAsync) {}

    fn visit_expr_mut(&mut self, expression: &mut Expr) {
        visit_mut::visit_expr_mut(self, expression);
        let Expr::Call(call) = expression else { return };
        let Expr::Path(callee) = call.func.as_ref() else { return };
        let expected: syn::Path = parse_quote!(__llmlang_local_tasks::task_run_cancellable_fiber_pair_i64);
        if callee.qself.is_some() || callee.path.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return;
        }
        let arguments = call.args.iter().collect::<Vec<_>>();
        let [first_control, Expr::Closure(entry), peer_control, peer] =
            arguments.as_slice() else { return };
        let Expr::Call(ExprCall { func, args, .. }) = entry.body.as_ref() else { return };
        if !entry.inputs.is_empty() || !args.is_empty()
            || !matches!(func.as_ref(), Expr::Path(path) if path.qself.is_none() && path.path.is_ident(self.provider))
        {
            return;
        }
        self.matches += 1;
        let heavy_provider = self.heavy_provider;
        let (launch, budget_or_policy) = self.profile.launch();
        // Evaluate the admitted source arguments outside the generated unsafe block.
        *expression = parse_quote!({
            let (__llmlang_control, __llmlang_entry, __llmlang_peer_control, __llmlang_peer) =
                (#first_control, || #heavy_provider(), #peer_control, #peer);
            unsafe {
                #launch(#budget_or_policy, __llmlang_control, __llmlang_entry,
                    __llmlang_peer_control, __llmlang_peer)
            }
        });
    }
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
pub(crate) fn execute_experimental_pair([first, second]: [Function; 2]) {
    let first_name = first.name;
    let second_name = second.name;
    let first_item = first.item;
    let second_item = second.item;
    let source = quote! {
        mod native_fiber_stack;
        mod heavy_policy;
        include!("native_local_tasks.rs");

        #first_item
        #second_item

        #[test]
        fn generated_dual_pinned_pair() {
            use __llmlang_local_tasks::{
                run_checked_two_pinned_with_clock, task_cancel, task_cancel_new,
                task_completion, task_completion_is_ready, task_current_cancel_requested,
                task_fiber_cancel_current, FiberLocalError, FiberLocalKey, TaskCompletion,
                TaskPairOutcomeI64,
            };
            use std::cell::Cell;

            thread_local! {
                static CPU_NS: Cell<u64> = const { Cell::new(0) };
                static NEXT_CHECK_IS_DUE: Cell<bool> = const { Cell::new(false) };
                static CLEANUP_COUNT: Cell<usize> = const { Cell::new(0) };
            }
            fn clock() -> Option<u64> {
                if NEXT_CHECK_IS_DUE.replace(false) {
                    CPU_NS.set(11);
                }
                Some(CPU_NS.get())
            }

            #[derive(Default)]
            struct FrameLocal {
                value: i64,
                cleanup: Option<TerminalCleanup>,
            }
            static FRAME_LOCAL: FiberLocalKey<FrameLocal> = FiberLocalKey::new(FrameLocal::default);

            struct TerminalCleanup {
                task: TaskCompletion,
                owner: std::thread::ThreadId,
            }
            impl Drop for TerminalCleanup {
                fn drop(&mut self) {
                    assert_eq!(std::thread::current().id(), self.owner);
                    assert_eq!(self.task.matches_current_task(), Some(true));
                    assert_eq!(self.task.pinned_probe_grant_generation(), Some(2));
                    assert_eq!(task_current_cancel_requested(), Some(true));
                    assert!(!task_completion_is_ready(&self.task));
                    assert_eq!(FRAME_LOCAL.with(|_| ()), Err(FiberLocalError::TearingDown));
                    CLEANUP_COUNT.set(CLEANUP_COUNT.get() + 1);
                }
            }

            let left = task_cancel_new();
            let right = task_cancel_new();
            let owner = std::thread::current().id();
            let result = unsafe {
                run_checked_two_pinned_with_clock(10.try_into().unwrap(), clock, (&left, || {
                    let left_task = task_completion(&left).unwrap();
                    assert_eq!(left_task.pinned_probe_grant_generation(), Some(1));
                    assert_eq!(left_task.matches_current_task(), Some(true));
                    assert_eq!(std::thread::current().id(), owner);

                    // This private wrapper leaves the proved scalar provider
                    // unchanged. Scoped FLS access ends before the backedge.
                    let address = FRAME_LOCAL.with(|slot| {
                        assert!(slot.cleanup.is_none());
                        slot.value = 41;
                        slot.cleanup = Some(TerminalCleanup { task: left_task.clone(), owner });
                        std::ptr::from_ref(slot).addr()
                    }).unwrap();

                    // The generated backedge consumes this sample. The
                    // wrapper itself cannot hand off the worker.
                    NEXT_CHECK_IS_DUE.set(true);
                    let result = #first_name();
                    assert_eq!(result, Some(19));

                    assert_eq!(left_task.pinned_probe_grant_generation(), Some(2));
                    assert_eq!(left_task.matches_current_task(), Some(true));
                    assert_eq!(std::thread::current().id(), owner);
                    assert!(task_fiber_cancel_current());
                    assert_eq!(CLEANUP_COUNT.get(), 0);
                    FRAME_LOCAL.with(|slot| {
                        assert_eq!(slot.value, 41);
                        assert_eq!(std::ptr::from_ref(slot).addr(), address);
                    }).unwrap();
                    // A cancellation request still permits normal return.
                    result
                }), (&right, || {
                    let left_task = task_completion(&left).unwrap();
                    let right_task = task_completion(&right).unwrap();
                    assert!(!task_completion_is_ready(&left_task));
                    assert_eq!(left_task.matches_current_task(), Some(false));
                    assert_eq!(left_task.pinned_probe_grant_generation(), None);
                    assert_eq!(right_task.pinned_probe_grant_generation(), Some(1));
                    assert_eq!(right_task.matches_current_task(), Some(true));
                    assert_eq!(std::thread::current().id(), owner);

                    assert_eq!(CLEANUP_COUNT.get(), 0);
                    FRAME_LOCAL.with(|slot| {
                        assert_eq!(slot.value, 0);
                        assert!(slot.cleanup.is_none());
                        slot.value = 72;
                    }).unwrap();
                    let result = #second_name();
                    assert!(task_cancel(&left));
                    assert!(!task_cancel(&left));
                    result
                }))
            };
            assert_eq!(result, Some(TaskPairOutcomeI64 { first: Some(19), second: Some(19) }));
            assert_eq!(CLEANUP_COUNT.get(), 1);
            assert_eq!(FRAME_LOCAL.with(|_| ()), Err(FiberLocalError::NoTask));
            for control in [&left, &right] {
                let task = task_completion(control).unwrap();
                assert!(task_completion_is_ready(&task));
                assert_eq!(task.pinned_probe_grant_generation(), None);
            }
        }
    };
    run_generated_pinned_test(source, "generated_dual_pinned_pair");
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
fn run_generated_pinned_test(source: proc_macro2::TokenStream, test: &str) {
    use std::{env, fs, process::Command};

    let directory = tempfile::tempdir().unwrap();
    for (name, contents) in [
        ("native_fiber_stack.rs", include_str!("../native_fiber_stack.rs")),
        ("native_local_tasks.rs", include_str!("../native_local_tasks.rs")),
        ("heavy_policy.rs", include_str!("../heavy_policy.rs")),
    ] {
        fs::write(directory.path().join(name), contents).unwrap();
    }
    let input = directory.path().join("pinned_probe.rs");
    fs::write(&input, source.to_string()).unwrap();
    let output = directory.path().join("pinned-probe");
    let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimize in ["opt-level=0", "opt-level=3"] {
        let compilation = Command::new(&rustc)
            .args(["--edition=2021", "--test", "--cfg", "llmlang_stackful",
                "--cfg", "llmlang_heavy_policy_probe", "-C", optimize])
            .arg(&input).arg("-o").arg(&output).output().unwrap();
        assert!(compilation.status.success(), "{}", String::from_utf8_lossy(&compilation.stderr));
        let run = Command::new(&output).args(["--exact", test]).output().unwrap();
        assert!(run.status.success(), "{}\n{}", String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr));
        assert!(String::from_utf8_lossy(&run.stdout).contains("1 passed"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn experimental_pair_proves_both_exact_providers_before_returning_either() {
        use serde_json::json;

        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let mut exports = BTreeMap::new();
        let mut functions = Vec::new();
        for (export, implementation, callable_kind) in [
            ("first", "first_id", "suspending"),
            ("second", "second_id", "suspending"),
            ("movable", "movable_id", "movable_suspending"),
            ("synchronous", "synchronous_id", "sync"),
        ] {
            let mut typed = json!({"parameters": [], "result": "I64"});
            if callable_kind != "sync" {
                typed["callable_kind"] = json!(callable_kind);
            }
            let signature = package.stage_function_signature(&typed).unwrap();
            package.tables.get_mut("functions").unwrap().insert(
                implementation.into(), json!({"function_signature_hash": signature}),
            );
            exports.insert(export.into(), implementation.into());
            let name = source_symbol(implementation);
            let item = parse_quote!(fn #name() -> Option<i64> {
                core::option::Option::Some({
                    let mut remaining: u64 = 128u64;
                    while remaining > 0u64 {
                        remaining = remaining - 1u64;
                    }
                    19i64
                })
            });
            functions.push(Function { owner: None, name, public: false, item });
        }
        exports.insert("alias".into(), "first_id".into());
        exports.insert("missing_row".into(), "missing_id".into());
        let [first, second] =
            prepare_experimental_pair(&package, &exports, ["first", "second"], &functions).unwrap();
        assert_ne!(first.name, second.name);
        for (candidate, implementation) in [(&first, "first_id"), (&second, "second_id")] {
            assert_eq!(candidate.name, format_ident!("{}_pinned_heavy", source_symbol(implementation)));
            assert_eq!(candidate.item.sig.ident, candidate.name);
            assert!(!candidate.public);
            assert_eq!(candidate.item.to_token_stream().to_string().matches("checked_cpu_checkpoint").count(), 1);
        }

        for rejected in ["alias", "movable", "synchronous", "missing_row", "unknown"] {
            assert!(prepare_experimental_pair(&package, &exports, ["first", rejected], &functions).is_err());
        }
        let second = functions.iter_mut().find(|function| function.name == source_symbol("second_id")).unwrap();
        second.item.block = Box::new(parse_quote!({
            core::option::Option::Some({
                let mut remaining: u64 = 128u64;
                while remaining > 0u64 {
                    blocking_helper();
                    remaining = remaining - 1u64;
                }
                19i64
            })
        }));
        for pair in [["first", "second"], ["second", "first"]] {
            assert!(prepare_experimental_pair(&package, &exports, pair, &functions).is_err());
        }
        assert!(functions.iter().all(|function| {
            !function.item.to_token_stream().to_string().contains("checked_cpu_checkpoint")
        }));
    }

    #[test]
    fn scalar_count_up_requires_an_exclusive_bound() {
        for (comparison, admitted) in [(quote!(<), true), (quote!(<=), false)] {
            let mut body = parse_quote!({
                core::option::Option::Some({
                    let mut counter: u64 = 18_446_744_073_709_551_614u64;
                    while counter #comparison 18_446_744_073_709_551_615u64 {
                        counter = counter + 1u64;
                    }
                    19i64
                })
            });
            assert_eq!(instrument_scalar_loops(&mut body, false).is_ok(), admitted);
        }
    }

    #[test]
    fn scalar_loops_require_proof_for_each_backedge() {
        for (step, expected) in [(1u64, Some(2)), (2u64, None)] {
            let step = syn::LitInt::new(&format!("{step}u64"), proc_macro2::Span::call_site());
            let mut body = parse_quote!({
                core::option::Option::Some({
                    let mut first: u64 = 64u64;
                    while first > 0u64 {
                        first = first - 1u64;
                    }
                    let mut second: u64 = 1u64;
                    while second < 129u64 {
                        second = second + #step;
                    }
                    19i64
                })
            });
            let admitted = instrument_scalar_loops(&mut body, true);
            assert_eq!(admitted.ok().map(|()| body.to_token_stream().to_string().matches("checked_cpu_checkpoint").count()), expected);
        }
    }

    #[test]
    fn nested_loops_bound_handoffs_and_reject_a_shadowed_counter() {
        for (inner, bound, outer_periodic) in [
            ("inner", 64, Some(true)),
            ("inner", 1, Some(false)),
            ("r#outer", 64, None),
        ] {
            let counter: Ident = syn::parse_str(inner).unwrap();
            let bound = syn::LitInt::new(&format!("{bound}u64"), proc_macro2::Span::call_site());
            let mut body: Block = parse_quote!({
                core::option::Option::Some({
                    let mut outer: u64 = 0u64;
                    while outer < 1u64 {
                        let mut #counter: u64 = 0u64;
                        while #counter < #bound {
                            #counter = #counter + 1u64;
                        }
                        outer = outer + 1u64;
                    }
                    19i64
                })
            });
            let original = body.to_token_stream().to_string();
            let result = instrument_scalar_loops(&mut body, true);
            let emitted = body.to_token_stream().to_string();
            if let Some(periodic) = outer_periodic {
                assert_eq!(result, Ok(()));
                assert_eq!(emitted.matches("checked_cpu_checkpoint").count(), 2);
                assert_eq!(emitted.contains("outer % 64u64"), periodic);
            } else {
                assert_eq!(result, Err(LoopRejection::ShadowedCounter));
                assert_eq!(emitted, original);
            }
        }
    }

    #[test]
    fn nested_profile_rejects_uncertified_work_in_every_region() {
        for (name, work) in [
            ("live borrow", quote!(let borrowed = &mut state;)),
            ("cleanup guard", quote!(let cleanup = acquire_guard();)),
            ("foreign call", quote!(unsafe { foreign_call() };)),
            ("escaping control flow", quote!(return core::option::Option::Some(7i64);)),
            ("blocking helper", quote!(blocking_helper();)),
        ] {
            // All these regions execute with the same permit live. Include
            // entry and exit as well as the backedges reached after a resume.
            for (slot, region) in ["entry", "outer prefix", "inner edge", "outer edge", "exit"]
                .into_iter()
                .enumerate()
            {
                let [entry, outer_prefix, inner_edge, outer_edge, exit] =
                    std::array::from_fn(|index| if index == slot { work.clone() } else { quote!() });

                for rotating in [false, true] {
                    let mut body: Block = parse_quote!({
                        core::option::Option::Some({
                            #entry
                            let mut outer: u64 = 0u64;
                            while outer < 4u64 {
                                #outer_prefix
                                let mut inner: u64 = 64u64;
                                while inner > 0u64 {
                                    inner = inner - 1u64;
                                    #inner_edge
                                }
                                outer = outer + 1u64;
                                #outer_edge
                            }
                            #exit
                            19i64
                        })
                    });
                    let original = body.to_token_stream().to_string();
                    let case = format!("{name} in {region}, rotating={rotating}");
                    assert!(instrument_scalar_loops(&mut body, rotating).is_err(), "{case}");
                    assert_eq!(body.to_token_stream().to_string(), original, "{case}");
                }
            }
        }
    }

    #[test]
    fn nested_rejection_identifies_the_unproved_backedge_without_editing_the_body() {
        for (outer_step, inner_step, failed, detail) in [
            (2, 1, LoopRejection::OuterBackedge, "nested outer loop requires a literal-bounded unit step"),
            (1, 2, LoopRejection::InnerBackedge, "nested inner loop requires a literal-bounded unit step"),
        ] {
            let outer_step = syn::LitInt::new(&format!("{outer_step}u64"), proc_macro2::Span::call_site());
            let inner_step = syn::LitInt::new(&format!("{inner_step}u64"), proc_macro2::Span::call_site());
            let mut body: Block = parse_quote!({
                core::option::Option::Some({
                    let mut outer: u64 = 0u64;
                    while outer < 4u64 {
                        let mut inner: u64 = 64u64;
                        while inner > 0u64 {
                            inner = inner - #inner_step;
                        }
                        outer = outer + #outer_step;
                    }
                    19i64
                })
            });
            let original = body.to_token_stream().to_string();
            let rejection = instrument_scalar_loops(&mut body, true).unwrap_err();
            assert_eq!(rejection, failed);
            assert_eq!(rejection.detail(), detail);
            assert_eq!(body.to_token_stream().to_string(), original);
        }
    }
}

#[cfg(test)]
mod lifecycle_admission {
    use super::*;
    use syn::{File, Item};

    /// Exact symbols from the resolved native output of a verified snapshot.
    /// This private proof examines one closed normal-return cleanup shape.
    struct Pins<'a> {
        wrapper: &'a Ident,
        scalar: &'a Ident,
        owner: &'a Ident,
        dispose: &'a Ident,
        key: &'a str,
    }

    struct CheckedLifecycle {
        source: proc_macro2::TokenStream,
        entry: Ident,
        key: String,
    }

    impl Pins<'_> {
        fn prove(&self, file: &File, owner_module: &Ident) -> Result<CheckedLifecycle> {
            let Self { wrapper, scalar, owner, dispose, key } = *self;
            if key.len() != 64 || !key.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) {
                return Err(validation("lifecycle proof requires an exact constant key"));
            }
            let constant = format_ident!("Constant_{key}");
            if !file.items.iter().any(|item| matches!(item, Item::Const(item)
                if item.ident == constant
                    && item.ty.to_token_stream().to_string() == quote!(i64).to_string()
                    && item.expr.to_token_stream().to_string() == quote!(0).to_string()))
            {
                return Err(validation("lifecycle proof requires the selected I64 FLS key"));
            }
            let items = file.items.iter().find_map(|item| match item {
                Item::Mod(module) if module.ident == *owner_module => {
                    module.content.as_ref().map(|(_, items)| items)
                }
                _ => None,
            }).ok_or_else(|| validation("lifecycle proof requires the selected native owner module"))?;
            let function = |name: &Ident| items.iter().find_map(|item| match item {
                Item::Fn(function) if function.sig.ident == *name && function.attrs.is_empty() => Some(function),
                _ => None,
            }).ok_or_else(|| validation(format!("missing lifecycle function {name}")));

            let scalar_body = function(scalar)?;
            if scalar_body.sig.to_token_stream().to_string() !=
                quote!(fn #scalar() -> core::option::Option<i64>).to_string()
            {
                return Err(validation("lifecycle proof requires the exact scalar provider signature"));
            }
            // The scalar proof instruments its own copy, independently of
            // the lifecycle wrapper. The original lowered provider stays intact.
            let mut instrumented = scalar_body.clone();
            instrument_scalar_loops(&mut instrumented.block, true)
                .map_err(|error| validation(error.detail()))?;

            let record = items.iter().find(|item| matches!(item, Item::Struct(record)
                if record.ident == *owner && record.to_token_stream().to_string() ==
                    quote!(#[repr(C)] pub struct #owner { pub restore: i64, }).to_string()))
                .ok_or_else(|| validation("lifecycle proof requires one scalar owning record"))?;
            let drop = items.iter().find(|item| matches!(item, Item::Impl(drop) if drop.to_token_stream().to_string() ==
                quote!(impl core::ops::Drop for #owner { fn drop(&mut self) { #dispose(self); } }).to_string()))
                .ok_or_else(|| validation("lifecycle proof requires the exact emitted Drop provider"))?;
            let dispose = function(dispose)?;
            let dispose_name = &dispose.sig.ident;
            if dispose.sig.to_token_stream().to_string() !=
                quote!(fn #dispose_name(__llmlang_self: &mut #owner) -> ()).to_string()
                || dispose.block.to_token_stream().to_string() != quote!({
                    let restore = __llmlang_self.restore;
                    __llmlang_local_tasks::task_local_with_constant(#key, 0i64, |slot| {
                        *slot = restore;
                        *slot
                    });
                }).to_string()
            {
                return Err(validation("lifecycle teardown requires one bounded scoped I64 FLS write"));
            }

            let entry = function(wrapper)?;
            // The failure arm precedes owner creation. The success arm holds
            // one unmoved owner, and carries only an owned scalar out of the
            // FLS callback before calling the independently checked provider.
            // Normal Rust scope exit drops that owner before returning.
            if entry.sig.to_token_stream().to_string() !=
                quote!(fn #wrapper() -> core::option::Option<i64>).to_string()
                || entry.block.to_token_stream().to_string() != quote!({
                    core::option::Option::Some({
                        if __llmlang_local_tasks::task_local_with_constant(#key, 0i64, |slot| {
                            *slot = 41i64;
                            *slot
                        }) != Ok(41i64) {
                            return core::option::Option::Some(-1i64);
                        }
                        let owner = #owner { restore: 7i64 };
                        (#scalar())?
                    })
                }).to_string()
            {
                return Err(validation("lifecycle entry requires scoped FLS access and one normal scope exit"));
            }
            // Carry precisely the checked definitions into the test executable.
            // Other items from the lowered package have no route into this launch.
            Ok(CheckedLifecycle {
                source: quote!(#record #drop #dispose #instrumented #entry),
                entry: wrapper.clone(),
                key: key.to_owned(),
            })
        }
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    impl CheckedLifecycle {
        fn run(self) {
            let Self { source, entry, key } = self;
            let executable = quote! {
                mod native_fiber_stack;
                mod heavy_policy;
                include!("native_local_tasks.rs");
                #source

                #[test]
                fn generated_pinned_lifecycle() {
                    use __llmlang_local_tasks::{
                        run_checked_two_pinned_with_clock, task_cancel, task_cancel_new,
                        task_completion, task_completion_is_ready, task_fiber_cancel_current,
                        task_local_with_constant, TaskCompletion, TaskPairOutcomeI64,
                    };
                    use std::cell::{Cell, RefCell};

                    thread_local! {
                        static WATCH: RefCell<Option<TaskCompletion>> = const { RefCell::new(None) };
                        static CPU: Cell<u64> = const { Cell::new(0) };
                        static ADDRESS: Cell<usize> = const { Cell::new(0) };
                        static RESUMED: Cell<bool> = const { Cell::new(false) };
                    }
                    fn clock() -> Option<u64> {
                        WATCH.with_borrow(|watch| {
                            let Some(task) = watch else { return };
                            if task.matches_current_task() != Some(true) { return; }
                            let generation = task.pinned_probe_grant_generation().unwrap();
                            task_local_with_constant(#key, 0i64, |slot| {
                                assert_eq!(*slot, 41);
                                let address = std::ptr::from_ref(slot).addr();
                                if ADDRESS.get() == 0 {
                                    assert_eq!(generation, 1);
                                    ADDRESS.set(address);
                                    CPU.set(11);
                                } else {
                                    assert_eq!(ADDRESS.get(), address);
                                }
                                if generation == 2 { RESUMED.set(true); }
                                *slot
                            }).unwrap();
                        });
                        Some(CPU.get())
                    }

                    let left = task_cancel_new();
                    let peer = task_cancel_new();
                    let owner = std::thread::current().id();
                    let result = unsafe {
                        run_checked_two_pinned_with_clock(10.try_into().unwrap(), clock, (&left, || {
                            let task = task_completion(&left).unwrap();
                            WATCH.set(Some(task.clone()));
                            let result = #entry();
                            WATCH.set(None);
                            assert!(RESUMED.get());
                            assert_eq!(std::thread::current().id(), owner);
                            assert_eq!(task.matches_current_task(), Some(true));
                            assert_eq!(task.pinned_probe_grant_generation(), Some(2));
                            assert!(task_fiber_cancel_current());
                            assert!(!task_completion_is_ready(&task));
                            // The checked Drop has restored the same live slot.
                            // Read it before returning to terminal settlement.
                            assert_eq!(task_local_with_constant(#key, 0i64, |slot| {
                                assert_eq!(std::ptr::from_ref(slot).addr(), ADDRESS.get());
                                *slot
                            }), Ok(7));
                            result
                        }), (&peer, || {
                            let task = task_completion(&left).unwrap();
                            assert_ne!(ADDRESS.get(), 0);
                            assert!(!RESUMED.get());
                            assert_eq!(std::thread::current().id(), owner);
                            assert!(!task_completion_is_ready(&task));
                            assert_eq!(task.pinned_probe_grant_generation(), None);
                            assert_eq!(task_local_with_constant(#key, 0i64, |slot| *slot), Ok(0));
                            assert!(task_cancel(&left));
                            assert!(!task_cancel(&left));
                            Some(11)
                        }))
                    };
                    assert_eq!(result, Some(TaskPairOutcomeI64 { first: Some(19), second: Some(11) }));
                    let task = task_completion(&left).unwrap();
                    assert!(task_completion_is_ready(&task));
                    assert_eq!(task.pinned_probe_grant_generation(), None);
                }
            };
            run_generated_pinned_test(executable, "generated_pinned_lifecycle");
        }
    }

    #[test]
    fn normal_return_has_a_bounded_cleanup_for_the_exact_frame_owner() {
        let key = "a".repeat(64);
        let constant = format_ident!("Constant_{key}");
        let lowered = quote! {
            pub const #constant: i64 = 0;
            mod checked_package {
                #[repr(C)]
                pub struct Owner { pub restore: i64, }
                impl core::ops::Drop for Owner {
                    fn drop(&mut self) { dispose(self); }
                }
                pub fn dispose(__llmlang_self: &mut Owner) -> () {
                    let restore = __llmlang_self.restore;
                    __llmlang_local_tasks::task_local_with_constant(#key, 0i64, |slot| {
                        *slot = restore;
                        *slot
                    });
                }
                pub fn countdown() -> core::option::Option<i64> {
                    core::option::Option::Some({
                        let mut remaining: u64 = 128u64;
                        while remaining > 0u64 { remaining = remaining - 1u64; }
                        19i64
                    })
                }
                pub fn wrapped() -> core::option::Option<i64> {
                    core::option::Option::Some({
                        if __llmlang_local_tasks::task_local_with_constant(#key, 0i64, |slot| {
                            *slot = 41i64;
                            *slot
                        }) != Ok(41i64) {
                            return core::option::Option::Some(-1i64);
                        }
                        let owner = Owner { restore: 7i64 };
                        (countdown())?
                    })
                }
            }
        }.to_string();
        let pins = Pins {
            wrapper: &parse_quote!(wrapped),
            scalar: &parse_quote!(countdown),
            owner: &parse_quote!(Owner),
            dispose: &parse_quote!(dispose),
            key: &key,
        };
        let module = parse_quote!(checked_package);
        let checked = pins.prove(&syn::parse_file(&lowered).unwrap(), &module).unwrap();
        for (original, replacement) in [
            ("* slot = 41i64 ; * slot", "* slot = 41i64 ; slot"),
            ("let restore = __llmlang_self . restore", "thread_blocking_call () ; let restore = __llmlang_self . restore"),
            ("dispose (self) ;", "dispose (self) ; dispose (self) ;"),
            ("remaining = remaining - 1u64", "remaining = remaining - 2u64"),
        ] {
            assert!(lowered.contains(original));
            let mutation = lowered.replacen(original, replacement, 1);
            assert!(pins.prove(&syn::parse_file(&mutation).unwrap(), &module).is_err(), "{mutation}");
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        checked.run();
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        let _ = checked;
    }
}
