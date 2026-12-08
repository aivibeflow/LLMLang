//! Experimental checkpoint lowering for pinned scalar loops.

use super::{native_record::Function, source_symbol, validation, Package, Result};
use quote::{format_ident, quote, ToTokens};
use serde::Deserialize;
use std::{collections::BTreeMap, num::NonZeroU64};
use syn::{parse_quote, visit_mut::{self, VisitMut}, BinOp, Block, Expr, ExprCall, Ident, Lit, Pat, Stmt};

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
    let implementation = exports.get(profile.export)
        .ok_or_else(|| validation("pinned heavy loop requires a selected provider export"))?;
    let row = &package.tables["functions"][implementation];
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
    let backedges = scalar_backedges(&mut heavy.item.block).ok_or_else(|| validation(
        "unsupported pinned heavy loop shape: expected one or two typed U64 countdowns or bounded unit-step count-ups and an I64 literal result",
    ))?;
    if profile.quantum_ns().is_some() {
        for (counter, loop_body) in backedges {
            // Only plain U64 locals can be live here. Each iteration changes its
            // counter by one without wrapping. A loop transition adds at most
            // 63 trailing iterations and the next counter's initialization to
            // the usual bound of 64 iterations before a check or exit.
            loop_body.stmts.push(parse_quote! {
                if #counter % 64u64 == 0u64 {
                    unsafe { crate::__llmlang_local_tasks::checked_cpu_checkpoint() };
                }
            });
        }
    }

    let main = functions.iter_mut().find(|function| function.name == "llmlang_main")
        .ok_or_else(|| validation("pinned heavy loop requires a native main"))?;
    let mut launch = Launch {
        provider: &provider,
        heavy_provider: &heavy_provider,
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

fn scalar_backedges(body: &mut Block) -> Option<Vec<(Ident, &mut Block)>> {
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
    loops.chunks_exact_mut(2).map(scalar_backedge).collect()
}

fn scalar_backedge(stmts: &mut [Stmt]) -> Option<(Ident, &mut Block)> {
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
    Some((counter, &mut loop_expr.body))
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

#[cfg(test)]
mod tests {
    use super::*;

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
            assert_eq!(scalar_backedges(&mut body).is_some(), admitted);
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
            assert_eq!(scalar_backedges(&mut body).map(|edges| edges.len()), expected);
        }
    }
}
