//! Staged ADR-070 verification over typed call boundaries.
mod clause;
mod computations;
pub use clause::{SchedulingClause, EFFECTS};

use super::super::{
    check_hash, signature::resolve_linked_signature, CallableKind, FunctionSignature, Result,
    SchedulingEffectEvidence,
    SchedulingExclusionCheck, CALLABLE_EFFECTS_LANGUAGE_VERSION,
};
use super::{Graph, Row};
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use std::collections::{BTreeMap, BTreeSet};

/// The target of an invocation.
#[derive(Clone, Copy, Debug)]
pub enum SchedulingCall<'a> {
    /// A verified target identity, keyed in the supplied node map.
    Exact(&'a str),
    /// A binding or indirect invocation. Only the required contract enters
    /// this caller. Independently check selected providers against it.
    Public(&'a str, Option<SchedulingClause>),
    /// An unresolved invocation, labeled only for diagnostics.
    Unresolved(&'a str),
}

/// How an invocation relates to the execution interval being verified.
#[derive(Clone, Copy, Debug)]
pub enum SchedulingBoundary<'a> {
    /// The body runs in this interval, including an admitted inline activation.
    Inline(SchedulingCall<'a>),
    /// Only cold computation construction occurs in this interval.
    DeferredCold(SchedulingCall<'a>),
    /// Checked delegation guarantees that the body runs outside this interval.
    Offloaded(SchedulingCall<'a>),
    /// Compiler-selected cleanup runs in this interval.
    Cleanup(SchedulingCall<'a>),
    /// Execution placement is unproven, labeled for diagnostics.
    Unclassified(&'a str),
}

impl<'a> SchedulingBoundary<'a> {
    /// Classify an already admitted ordinary call using its typed callable kind.
    ///
    /// This is the native source rule for ordinary call occurrences. Polling,
    /// delegated submission, and inserted cleanup require separate evidence.
    pub fn ordinary(kind: CallableKind, target: SchedulingCall<'a>) -> Self {
        match kind {
            CallableKind::Async => Self::DeferredCold(target),
            CallableKind::Synchronous | CallableKind::Suspending => Self::Inline(target),
        }
    }

    fn inline_call(self) -> Option<SchedulingCall<'a>> {
        match self {
            Self::Inline(target) | Self::Cleanup(target) => Some(target),
            Self::DeferredCold(_) | Self::Offloaded(_) => None,
            Self::Unclassified(label) => Some(SchedulingCall::Unresolved(label)),
        }
    }
}

/// Evidence for an exact callable and the work it invokes inline.
#[derive(Clone, Copy, Debug)]
pub struct SchedulingNode<'edges, 'a> {
    /// Effects and unknowns from work at this node. Include argument and capture
    /// evaluation, submission, waits, and any caller-side failure handling
    /// whose effects are not represented by a separate edge.
    pub local_evidence: SchedulingEffectEvidence,
    /// All relevant invocations and implicit cleanup edges known to the caller.
    pub boundaries: &'edges [SchedulingBoundary<'a>],
}

/// Checked source facts for one exact implementation in a selected context.
#[derive(Clone, Copy, Debug)]
pub struct PinnedSchedulingBody<'a> {
    /// Local effects, including unknown for any unpinned execution the caller
    /// cannot account for (for example a dynamic call or unselected cleanup).
    pub local_evidence: SchedulingEffectEvidence,
    /// Pairs of implementation and required-contract hashes for which the
    /// caller proved that every relevant occurrence is an ordinary call.
    pub ordinary_calls: &'a [(&'a str, &'a str)],
    /// Implementation and required-contract pairs observed at admitted direct
    /// await occurrences in this body (the native resolver's `awaited_direct`).
    /// Supply these even when the same computation is also constructed cold.
    pub awaited_direct_calls: &'a [(&'a str, &'a str)],
}

impl Graph {
    /// Verify an exclusion using staged body evidence and the graph's linked call pins.
    ///
    /// Call references can come from compatibility obligations and only attest
    /// to the presence of a linked pair. They carry neither occurrence-level
    /// placement nor a checked effect bound. This entry point classifies
    /// caller-proven ordinary uses and admitted direct await occurrences using
    /// linked signatures. The graph can also derive a direct await from a body
    /// consisting solely of a zero-argument pinned call followed by `.await`.
    /// More complex bodies still need occurrence evidence from native resolution.
    /// Direct await conservatively includes a possible task wait. An unmatched pin in either direction is unresolved. Foreign
    /// functions and functions without checked bodies remain unresolved on
    /// execution.
    ///
    /// The caller must supply complete local evidence for the selected context,
    /// including the selected wait machinery and any opaque activation, offload
    /// or cleanup. The graph does not recover those facts from call links.
    pub fn check_pinned_scheduling_exclusions<'a>(
        &'a self,
        root: &'a str,
        bodies: &BTreeMap<&'a str, PinnedSchedulingBody<'a>>,
        requested: u32,
    ) -> Result<Option<SchedulingViolation<'a>>> {
        self.check_pinned_scheduling_bound(root, bodies, SchedulingClause::forbidding(requested)?)
    }

    /// Use the same exact call/occurrence checks for arbitrary normalized sets.
    pub fn check_pinned_scheduling_bound<'a>(
        &'a self,
        root: &'a str,
        bodies: &BTreeMap<&'a str, PinnedSchedulingBody<'a>>,
        bound: SchedulingClause,
    ) -> Result<Option<SchedulingViolation<'a>>> {
        let mut projected = Vec::new();
        for (&id, body) in bodies {
            let Some(caller) = self.get("functions", &[id]) else {
                continue;
            };
            let Row::Function(function) = &caller.object().row else {
                unreachable!("linked function row");
            };
            let Some(source) = &function.canonical_body else {
                continue;
            };
            if function.is_foreign() {
                continue;
            }

            let mut evidence = body.local_evidence;
            let mut ordinary: BTreeSet<_> = body.ordinary_calls.iter().copied().collect();
            let mut awaited: BTreeSet<_> = body.awaited_direct_calls.iter().copied().collect();
            let callable_profile = self.manifest.language_version == CALLABLE_EFFECTS_LANGUAGE_VERSION;
            let mut descriptor = source.as_str().filter(|_| callable_profile).and_then(direct_await_wrapper);
            let caller_signature = (callable_profile && (!awaited.is_empty() || descriptor.is_some()))
                .then(|| self.pinned_signature(&function.function_signature_hash))
                .transpose()?;
            let async_caller = caller_signature.as_ref()
                .is_some_and(|signature| signature.callable_kind() == CallableKind::Async);
            let mut boundaries = Vec::new();
            for (callee, required) in caller.calls() {
                let Row::Function(function) = &callee.object().row else {
                    unreachable!("linked callee row");
                };
                let impl_hash = function.impl_hash.as_str();
                let pair = (impl_hash, required.object().storage_key.as_str());
                let ordinary_use = ordinary.remove(&pair);
                let descriptor_use = descriptor.as_ref()
                    .is_some_and(|(implementation, contract)| (implementation.as_str(), contract.as_str()) == pair);
                if descriptor_use {
                    descriptor = None;
                }
                let awaited_use = awaited.remove(&pair) || descriptor_use;
                let boundary = if function.is_foreign() || !(ordinary_use || awaited_use) {
                    SchedulingBoundary::Unclassified(impl_hash)
                } else {
                    let signature = self.pinned_signature(&function.function_signature_hash)?;
                    let kind = signature.callable_kind();
                    let wrapper_signature_matches = !descriptor_use || caller_signature.as_ref()
                        .is_some_and(|caller| {
                            signature.typed["parameters"].as_array().is_some_and(Vec::is_empty)
                                && signature.typed.get("type_parameters").is_none()
                                && signature.typed["safety"] != "unsafe"
                                && caller.typed["result"] == signature.typed["result"]
                        });
                    let target = SchedulingCall::Exact(impl_hash);
                    if !awaited_use {
                        SchedulingBoundary::ordinary(kind, target)
                    } else if async_caller && kind == CallableKind::Async && wrapper_signature_matches {
                        evidence = evidence.merge(SchedulingEffectEvidence::POTENTIAL_COROUTINE_WAIT);
                        SchedulingBoundary::Inline(target)
                    } else {
                        SchedulingBoundary::Unclassified(impl_hash)
                    }
                };
                boundaries.push(boundary);
            }
            if descriptor.is_some() {
                boundaries.push(SchedulingBoundary::Unclassified("unlinked direct await"));
            }
            boundaries.extend(
                ordinary
                    .union(&awaited)
                    .map(|(id, _)| SchedulingBoundary::Unclassified(id)),
            );
            projected.push((id, evidence, boundaries));
        }

        let nodes = projected
            .iter()
            .map(|(id, local_evidence, boundaries)| {
                (*id, SchedulingNode { local_evidence: *local_evidence, boundaries })
            })
            .collect();
        check_scheduling_bound(root, &nodes, bound)
    }

    fn pinned_signature(&self, hash: &str) -> Result<FunctionSignature> {
        let signature = self.get("function_signatures", &[hash]).expect("linked function signature");
        let Row::SignatureRow(signature) = &signature.object().row else {
            unreachable!("linked signature row");
        };
        resolve_linked_signature(
            &self.manifest,
            self.legacy_signatures.contains(hash),
            hash,
            &signature.function_signature_content,
        )
    }
}

/// Recognize the sole zero-argument direct await in a complete wrapper body.
///
/// Return its exact implementation and required-contract pins. Validation of
/// those pins and the surrounding caller and target belongs to the consumer.
pub fn direct_await_wrapper(source: &str) -> Option<(String, String)> {
    let mut tokens = source.parse::<TokenStream>().ok()?.into_iter();
    let (Some(TokenTree::Group(body)), None) = (tokens.next(), tokens.next()) else {
        return None;
    };
    if body.delimiter() != Delimiter::Brace {
        return None;
    }
    let expression: Vec<_> = body.stream().into_iter().collect();
    let [TokenTree::Ident(call), TokenTree::Group(arguments), TokenTree::Punct(dot), TokenTree::Ident(await_)] =
        expression.as_slice()
    else {
        return None;
    };
    if call != "call" || arguments.delimiter() != Delimiter::Parenthesis
        || dot.as_char() != '.' || await_ != "await"
    {
        return None;
    }
    let pins: Vec<_> = arguments.stream().into_iter().collect();
    let [TokenTree::Literal(implementation), TokenTree::Punct(comma), TokenTree::Literal(contract)] =
        pins.as_slice()
    else {
        return None;
    };
    if comma.as_char() != ',' {
        return None;
    }
    let hash = |literal: &proc_macro2::Literal| {
        let quoted = literal.to_string();
        let hash = quoted.strip_prefix('"')?.strip_suffix('"')?;
        check_hash(hash).ok()?;
        Some(hash.to_owned())
    };
    Some((hash(implementation)?, hash(contract)?))
}

/// A witness showing where an exclusion could not be satisfied.
#[derive(Debug, PartialEq, Eq)]
pub struct SchedulingViolation<'a> {
    /// Exact identities from the root, followed by a label for an unresolved edge, if any.
    pub path: Vec<&'a str>,
    /// The conflicting or unresolved effect bits at the end of the path.
    pub check: SchedulingExclusionCheck,
}

/// Check an exclusion along all reachable inline calls, including recursive calls.
///
/// The caller supplies exact identities, local evidence and complete boundary
/// coverage, including an unclassified edge when placement is unproven. Check
/// cold and offloaded bodies separately at their actual execution boundaries.
/// If an executor can run a body inline, include that path as well.
/// Missing nodes and unresolved inline targets leave every effect unknown.
/// A known conflict takes precedence over unresolved evidence. Within either
/// kind, the shortest witness wins, with ties in supplied edge order.
pub fn check_scheduling_exclusions<'a>(
    root: &'a str,
    nodes: &BTreeMap<&'a str, SchedulingNode<'_, 'a>>,
    requested: u32,
) -> Result<Option<SchedulingViolation<'a>>> {
    check_scheduling_bound(root, nodes, SchedulingClause::forbidding(requested)?)
}

/// Check a normalized bound directly. Its complement is not a new list of
/// shorthand exclusions (e.g. allowing just thread_block is valid).
pub fn check_scheduling_bound<'a>(
    root: &'a str,
    nodes: &BTreeMap<&'a str, SchedulingNode<'_, 'a>>,
    bound: SchedulingClause,
) -> Result<Option<SchedulingViolation<'a>>> {
    let unknown = bound.check(SchedulingEffectEvidence::UNRESOLVED);
    if unknown == SchedulingExclusionCheck::Satisfied {
        return Ok(None);
    }

    // Walk in breadth-first order and retain predecessors for the chosen witness.
    // Visiting each exact identity once also handles cycles with no local effects.
    let mut paths = vec![(SchedulingCall::Exact(root), None)];
    let mut visited = BTreeSet::new();
    let mut first_unresolved = None;
    let mut index = 0;
    while let Some(&(call, _)) = paths.get(index) {
        let current = index;
        index += 1;
        let node = match call {
            SchedulingCall::Exact(id) => {
                if !visited.insert(id) {
                    continue;
                }
                nodes.get(id)
            }
            SchedulingCall::Public(..) | SchedulingCall::Unresolved(_) => None,
        };
        let check = match node {
            Some(node) => {
                paths.extend(
                    node.boundaries
                        .iter()
                        .filter_map(|boundary| boundary.inline_call())
                        .map(|call| (call, Some(current))),
                );
                bound.check(node.local_evidence)
            }
            None => match call {
                SchedulingCall::Public(_, public) => bound.check_provider(public),
                _ => unknown,
            },
        };
        match check {
            SchedulingExclusionCheck::Satisfied => {}
            SchedulingExclusionCheck::Disallowed(_) => {
                return Ok(Some(reconstruct(&paths, current, check)));
            }
            SchedulingExclusionCheck::Unresolved(_) => {
                first_unresolved.get_or_insert((current, check));
            }
        }
    }
    Ok(first_unresolved.map(|(index, check)| reconstruct(&paths, index, check)))
}

fn reconstruct<'a>(
    paths: &[(SchedulingCall<'a>, Option<usize>)],
    index: usize,
    check: SchedulingExclusionCheck,
) -> SchedulingViolation<'a> {
    let mut path = Vec::new();
    let mut next = Some(index);
    while let Some(index) = next {
        let (call, parent) = paths[index];
        let label = match call {
            SchedulingCall::Exact(id) | SchedulingCall::Public(id, _) | SchedulingCall::Unresolved(id) => id,
        };
        path.push(label);
        next = parent;
    }
    path.reverse();
    SchedulingViolation { path, check }
}

#[cfg(test)]
mod tests {
    use super::{SchedulingBoundary::*, SchedulingCall::*, *};
    use SchedulingExclusionCheck::{Disallowed, Unresolved as UnknownEffects};

    const COROUTINE_SWITCH: u32 = 1 << 1;
    const COROUTINE_WAIT: u32 = 1 << 2;
    const THREAD_BLOCK: u32 = 1 << 4;

    fn node<'a>(effects: u32, calls: &'a [SchedulingBoundary<'a>]) -> SchedulingNode<'a, 'a> {
        SchedulingNode {
            local_evidence: SchedulingEffectEvidence::from_masks(effects, 0).unwrap(),
            boundaries: calls,
        }
    }

    #[test]
    fn known_conflict_in_cycle_outranks_unknown_edge() {
        let entry = [Inline(Unresolved("dynamic")), Inline(Exact("bridge"))];
        let bridge = [Inline(Exact("entry")), Inline(Exact("worker"))];
        let nodes = BTreeMap::from([
            ("entry", node(0, &entry)),
            ("bridge", node(0, &bridge)),
            ("worker", node(COROUTINE_WAIT, &[])),
        ]);
        assert_eq!(
            check_scheduling_exclusions("entry", &nodes, COROUTINE_SWITCH).unwrap(),
            Some(SchedulingViolation {
                path: vec!["entry", "bridge", "worker"],
                check: Disallowed(COROUTINE_SWITCH | COROUTINE_WAIT),
            }),
        );
    }

    #[test]
    fn closed_cycle_passes_with_only_unreachable_conflicts() {
        let entry = [Inline(Exact("bridge"))];
        let bridge = [Inline(Exact("entry"))];
        let nodes = BTreeMap::from([
            ("entry", node(0, &entry)),
            ("bridge", node(0, &bridge)),
            ("unreachable", node(THREAD_BLOCK, &[])),
        ]);
        assert_eq!(check_scheduling_exclusions("entry", &nodes, THREAD_BLOCK).unwrap(), None);
    }

    #[test]
    fn unresolved_label_cannot_borrow_exact_node_evidence() {
        let entry = [Inline(Exact("known")), Inline(Unresolved("known"))];
        let nodes = BTreeMap::from([("entry", node(0, &entry)), ("known", node(0, &[]))]);
        assert_eq!(
            check_scheduling_exclusions("entry", &nodes, THREAD_BLOCK).unwrap(),
            Some(SchedulingViolation {
                path: vec!["entry", "known"],
                check: UnknownEffects(THREAD_BLOCK),
            }),
        );
    }

    #[test]
    fn missing_exact_target_refuses_nonempty_exclusion() {
        let entry = [Inline(Exact("missing"))];
        let nodes = BTreeMap::from([("entry", node(0, &entry))]);
        assert_eq!(
            check_scheduling_exclusions("entry", &nodes, THREAD_BLOCK).unwrap(),
            Some(SchedulingViolation {
                path: vec!["entry", "missing"],
                check: UnknownEffects(THREAD_BLOCK),
            }),
        );
        assert_eq!(check_scheduling_exclusions("entry", &nodes, 0).unwrap(), None);
        assert!(check_scheduling_exclusions("entry", &nodes, 1 << 5).is_err());
    }

    #[test]
    fn known_witness_prefers_fewer_edges_then_call_order() {
        let entry = [Inline(Exact("bridge")), Inline(Exact("z_first")), Inline(Exact("a_second"))];
        let bridge = [Inline(Exact("deep"))];
        let nodes = BTreeMap::from([
            ("entry", node(0, &entry)),
            ("bridge", node(0, &bridge)),
            ("deep", node(THREAD_BLOCK, &[])),
            ("z_first", node(THREAD_BLOCK, &[])),
            ("a_second", node(THREAD_BLOCK, &[])),
        ]);
        assert_eq!(
            check_scheduling_exclusions("entry", &nodes, THREAD_BLOCK).unwrap(),
            Some(SchedulingViolation {
                path: vec!["entry", "z_first"],
                check: Disallowed(THREAD_BLOCK),
            }),
        );
    }

    #[test]
    fn ordinary_call_follows_typed_sync_and_suspending_targets() {
        for (kind, follows_body) in [
            (CallableKind::Synchronous, true),
            (CallableKind::Suspending, true),
            (CallableKind::Async, false),
        ] {
            let boundaries = [SchedulingBoundary::ordinary(kind, Exact("body"))];
            let nodes = BTreeMap::from([
                ("entry", node(0, &boundaries)),
                ("body", node(THREAD_BLOCK, &[])),
            ]);
            let witness = check_scheduling_exclusions("entry", &nodes, THREAD_BLOCK).unwrap();
            assert_eq!(
                witness,
                follows_body.then_some(SchedulingViolation {
                    path: vec!["entry", "body"],
                    check: Disallowed(THREAD_BLOCK),
                }),
            );
        }
    }

    #[test]
    fn offload_ignores_worker_body_and_keeps_caller_wait() {
        let worker = Exact("worker");
        let boundaries = [Offloaded(worker), Offloaded(Unresolved("opaque worker"))];
        let fallback = [Offloaded(worker), Inline(worker)];
        let nodes = BTreeMap::from([
            ("entry", node(COROUTINE_WAIT, &boundaries)),
            ("fallback", node(COROUTINE_WAIT, &fallback)),
            ("worker", node(THREAD_BLOCK, &[])),
        ]);
        assert_eq!(
            check_scheduling_exclusions("entry", &nodes, THREAD_BLOCK).unwrap(),
            None,
        );
        assert_eq!(
            check_scheduling_exclusions("fallback", &nodes, THREAD_BLOCK).unwrap(),
            Some(SchedulingViolation {
                path: vec!["fallback", "worker"],
                check: Disallowed(THREAD_BLOCK),
            }),
        );
        assert_eq!(
            check_scheduling_exclusions("entry", &nodes, COROUTINE_WAIT).unwrap(),
            Some(SchedulingViolation {
                path: vec!["entry"],
                check: Disallowed(COROUTINE_WAIT),
            }),
        );
    }

    #[test]
    fn cleanup_and_unproven_placement_stay_on_the_checked_path() {
        let inline_cleanup = [DeferredCold(Exact("drop")), Cleanup(Exact("drop"))];
        let opaque_cleanup = [Cleanup(Unresolved("opaque drop"))];
        let unknown_executor = [Unclassified("executor")];
        let nodes = BTreeMap::from([
            ("exact", node(0, &inline_cleanup)),
            ("opaque", node(0, &opaque_cleanup)),
            ("unknown", node(0, &unknown_executor)),
            ("drop", node(THREAD_BLOCK, &[])),
        ]);
        for (root, target, check) in [
            ("exact", "drop", Disallowed(THREAD_BLOCK)),
            ("opaque", "opaque drop", UnknownEffects(THREAD_BLOCK)),
            ("unknown", "executor", UnknownEffects(THREAD_BLOCK)),
        ] {
            assert_eq!(
                check_scheduling_exclusions(root, &nodes, THREAD_BLOCK).unwrap(),
                Some(SchedulingViolation {
                    path: vec![root, target],
                    check,
                }),
            );
        }
    }

    #[test]
    fn graph_check_requires_the_exact_ordinary_pair_and_linked_callable_kind() {
        use crate::{language_component_registry_digest, Manifest, Package, CALLABLE_EFFECTS_LANGUAGE_VERSION};
        use serde_json::json;

        let root = "a".repeat(64);
        let worker = "b".repeat(64);
        let required = "c".repeat(64);
        let other = "d".repeat(64);
        let obligation = "e".repeat(64);
        let context = "f".repeat(64);
        let empty = SchedulingEffectEvidence::from_masks(0, 0).unwrap();
        let blocking = SchedulingEffectEvidence::from_masks(THREAD_BLOCK, 0).unwrap();

        for kind in [None, Some("async")] {
            let mut package = Package::empty(Manifest {
                language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
                language_component_registry_digest: language_component_registry_digest(),
                dependencies: Default::default(),
            });
            let synchronous = json!({"parameters": [], "result": "I64"});
            let root_signature = package.stage_function_signature(&synchronous).unwrap();
            let mut signature = synchronous.clone();
            if let Some(kind) = kind {
                signature["callable_kind"] = json!(kind);
            }
            let worker_signature = package.stage_function_signature(&signature).unwrap();
            for hash in [&required, &other] {
                package.tables.get_mut("contracts").unwrap().insert(hash.clone(), json!({
                    "contract_hash": hash, "contract_kind": "function",
                    "user_request_texts": [], "review_records": [],
                }));
            }
            for (id, signature, body) in [
                (&root, root_signature, "{ work() }"),
                (&worker, worker_signature, "{ 1 }"),
            ] {
                package.tables.get_mut("functions").unwrap().insert(id.clone(), json!({
                    "impl_hash": id, "function_signature_hash": signature,
                    "canonical_body": body, "provided_contract_hash": required,
                    "arch": "", "os": "",
                }));
            }
            package.tables.get_mut("verification_obligations").unwrap().insert(obligation.clone(), json!({
                "obligation_hash": obligation, "kind": "call_compatibility",
                "caller_impl_hash": root, "callee_impl_hash": worker,
                "caller_required_contract_hash": required, "verification_context_hash": context,
            }));
            let graph = Graph::from_package(&package).unwrap();

            let exact = [(worker.as_str(), required.as_str())];
            let wrong_contract = [(worker.as_str(), other.as_str())];
            let wrong_target = [(root.as_str(), required.as_str())];
            for (pins, verdict) in [
                (exact.as_slice(), kind.is_none().then_some(Disallowed(THREAD_BLOCK))),
                (wrong_contract.as_slice(), Some(UnknownEffects(THREAD_BLOCK))),
                (wrong_target.as_slice(), Some(UnknownEffects(THREAD_BLOCK))),
                (&[][..], Some(UnknownEffects(THREAD_BLOCK))),
            ] {
                let bodies = BTreeMap::from([
                    (root.as_str(), PinnedSchedulingBody { local_evidence: empty, ordinary_calls: pins, awaited_direct_calls: &[] }),
                    (worker.as_str(), PinnedSchedulingBody { local_evidence: blocking, ordinary_calls: &[], awaited_direct_calls: &[] }),
                ]);
                let violation = graph.check_pinned_scheduling_exclusions(&root, &bodies, THREAD_BLOCK).unwrap();
                assert_eq!(violation, verdict.map(|check| SchedulingViolation {
                    path: vec![root.as_str(), worker.as_str()],
                    check,
                }));
            }

            // The graph contains the worker but has no body evidence for it.
            let bodies = BTreeMap::from([
                (root.as_str(), PinnedSchedulingBody { local_evidence: empty, ordinary_calls: &exact, awaited_direct_calls: &[] }),
            ]);
            let violation = graph.check_pinned_scheduling_exclusions(&root, &bodies, THREAD_BLOCK).unwrap();
            assert_eq!(violation.map(|witness| witness.check), kind.is_none().then_some(UnknownEffects(THREAD_BLOCK)));
        }
    }
    #[test]
    fn linked_direct_await_activates_only_the_exact_async_provider() {
        use crate::{language_component_registry_digest, Manifest, Package};
        use serde_json::json;

        let root = "1".repeat(64);
        let worker = "2".repeat(64);
        let required = "3".repeat(64);
        let other = "4".repeat(64);
        let obligation = "5".repeat(64);
        let context = "6".repeat(64);
        let mut package = Package::empty(Manifest {
            language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let synchronous = package.stage_function_signature(
            &json!({"parameters": [], "result": "I64"}),
        ).unwrap();
        let asynchronous = package.stage_function_signature(
            &json!({"parameters": [], "result": "I64", "callable_kind": "async"}),
        ).unwrap();
        for contract in [&required, &other] {
            package.tables.get_mut("contracts").unwrap().insert(contract.clone(), json!({
                "contract_hash": contract, "contract_kind": "function",
                "user_request_texts": [], "review_records": [],
            }));
        }
        for (id, body) in [(&root, "{ 0 }"), (&worker, "{ 1 }")] {
            package.tables.get_mut("functions").unwrap().insert(id.clone(), json!({
                "impl_hash": id, "function_signature_hash": asynchronous,
                "canonical_body": body, "provided_contract_hash": required,
                "arch": "", "os": "",
            }));
        }
        package.tables.get_mut("verification_obligations").unwrap().insert(obligation.clone(), json!({
            "obligation_hash": obligation, "kind": "call_compatibility",
            "caller_impl_hash": root, "callee_impl_hash": worker,
            "caller_required_contract_hash": required, "verification_context_hash": context,
        }));
        let pinned_call = format!("call({worker:?}, {required:?})");
        let exact = [(worker.as_str(), required.as_str())];
        let wrong_provider = [(root.as_str(), required.as_str())];
        let wrong_contract = [(worker.as_str(), other.as_str())];
        let empty = SchedulingEffectEvidence::from_masks(0, 0).unwrap();
        let blocking = SchedulingEffectEvidence::from_masks(THREAD_BLOCK, 0).unwrap();
        let check = |graph: &Graph, ordinary, awaited, provider, requested| {
            let bodies = BTreeMap::from([
                (root.as_str(), PinnedSchedulingBody {
                    local_evidence: empty, ordinary_calls: ordinary, awaited_direct_calls: awaited,
                }),
                (worker.as_str(), PinnedSchedulingBody {
                    local_evidence: provider, ordinary_calls: &[], awaited_direct_calls: &[],
                }),
            ]);
            graph.check_pinned_scheduling_exclusions(&root, &bodies, requested)
                .unwrap()
                .map(|witness| (witness.path.join(" -> "), witness.check))
        };

        package.tables.get_mut("functions").unwrap().get_mut(&root).unwrap()["canonical_body"]
            = json!(format!("{{ let cold = {pinned_call}; 0 }}"));
        let cold = Graph::from_package(&package).unwrap();
        assert_eq!(check(&cold, &exact, &[], blocking, THREAD_BLOCK), None);
        assert_eq!(check(&cold, &exact, &[], blocking, COROUTINE_WAIT), None);

        package.tables.get_mut("functions").unwrap().get_mut(&root).unwrap()["canonical_body"]
            = json!(format!("{{ let cold = {pinned_call}; {pinned_call}.await }}"));
        let active = Graph::from_package(&package).unwrap();
        assert_eq!(
            check(&active, &exact, &exact, blocking, THREAD_BLOCK),
            Some((format!("{root} -> {worker}"), Disallowed(THREAD_BLOCK))),
        );
        assert_eq!(check(&active, &exact, &exact, empty, THREAD_BLOCK), None);
        assert_eq!(
            check(&active, &exact, &exact, empty, COROUTINE_WAIT),
            Some((root.clone(), Disallowed(COROUTINE_WAIT))),
        );
        for awaited in [&wrong_provider[..], &wrong_contract[..], &[][..]] {
            assert_eq!(
                check(&active, &[], awaited, blocking, THREAD_BLOCK)
                    .map(|(_, check)| check),
                Some(UnknownEffects(THREAD_BLOCK)),
            );
        }

        // The complete zero-argument wrapper supplies its own occurrence evidence.
        let mut wrapper = package.clone();
        let set_root_source = |package: &mut Package, source: String| {
            package.tables.get_mut("functions").unwrap().get_mut(&root).unwrap()["canonical_body"]
                = json!(source);
        };
        set_root_source(&mut wrapper, format!("{{ {pinned_call}.await }}"));
        let graph = Graph::from_package(&wrapper).unwrap();
        assert_eq!(
            check(&graph, &[], &[], blocking, THREAD_BLOCK),
            Some((format!("{root} -> {worker}"), Disallowed(THREAD_BLOCK))),
        );
        // The other caller links the same pair without activating the computation.
        let cold_caller = "7".repeat(64);
        let cold_obligation = "8".repeat(64);
        let mut caller_row = wrapper.tables["functions"][&root].clone();
        caller_row["impl_hash"] = json!(cold_caller);
        caller_row["canonical_body"] = json!(format!("{{ let cold = {pinned_call}; 0 }}"));
        wrapper.tables.get_mut("functions").unwrap().insert(cold_caller.clone(), caller_row);
        let mut obligation_row = wrapper.tables["verification_obligations"][&obligation].clone();
        obligation_row["obligation_hash"] = json!(cold_obligation);
        obligation_row["caller_impl_hash"] = json!(cold_caller);
        wrapper.tables.get_mut("verification_obligations").unwrap()
            .insert(cold_obligation, obligation_row);
        let both = Graph::from_package(&wrapper).unwrap();
        let cold_body = PinnedSchedulingBody {
            local_evidence: empty,
            ordinary_calls: &exact,
            awaited_direct_calls: &[],
        };
        let bodies = BTreeMap::from([
            (root.as_str(), PinnedSchedulingBody {
                local_evidence: empty, ordinary_calls: &[], awaited_direct_calls: &[],
            }),
            (cold_caller.as_str(), cold_body),
            (worker.as_str(), PinnedSchedulingBody {
                local_evidence: blocking, ordinary_calls: &[], awaited_direct_calls: &[],
            }),
        ]);
        assert_eq!(
            both.check_pinned_scheduling_exclusions(&root, &bodies, THREAD_BLOCK).unwrap(),
            Some(SchedulingViolation {
                path: vec![root.as_str(), worker.as_str()],
                check: Disallowed(THREAD_BLOCK),
            }),
        );
        assert_eq!(
            both.check_pinned_scheduling_exclusions(&cold_caller, &bodies, THREAD_BLOCK).unwrap(),
            None,
        );
        let mut bodies = bodies;
        bodies.get_mut(cold_caller.as_str()).unwrap().ordinary_calls = &[];
        assert_eq!(
            both.check_pinned_scheduling_exclusions(&cold_caller, &bodies, THREAD_BLOCK).unwrap(),
            Some(SchedulingViolation {
                path: vec![cold_caller.as_str(), worker.as_str()],
                check: UnknownEffects(THREAD_BLOCK),
            }),
        );

        for source in [
            format!("{{ {pinned_call} }}"),
            format!("{{ call({worker:?}, {other:?}).await }}"),
            format!("{{ call({worker:?}, {required:?}, 0i64).await }}"),
        ] {
            set_root_source(&mut wrapper, source);
            let graph = Graph::from_package(&wrapper).unwrap();
            assert_eq!(
                check(&graph, &[], &[], blocking, THREAD_BLOCK).map(|(_, check)| check),
                Some(UnknownEffects(THREAD_BLOCK)),
            );
        }

        set_root_source(&mut wrapper, format!("{{ {pinned_call}.await }}"));
        let takes_argument = wrapper.stage_function_signature(&json!({
            "parameters": [{"name": "input", "type": "I64"}], "result": "I64", "callable_kind": "async",
        })).unwrap();
        wrapper.tables.get_mut("functions").unwrap().get_mut(&worker).unwrap()["function_signature_hash"]
            = json!(takes_argument);
        let wrong_arity = Graph::from_package(&wrapper).unwrap();
        assert_eq!(
            check(&wrong_arity, &[], &[], blocking, THREAD_BLOCK).map(|(_, check)| check),
            Some(UnknownEffects(THREAD_BLOCK)),
        );
        wrapper.tables.get_mut("verification_obligations").unwrap().clear();
        let unlinked = Graph::from_package(&wrapper).unwrap();
        assert_eq!(
            check(&unlinked, &[], &[], blocking, THREAD_BLOCK),
            Some((format!("{root} -> unlinked direct await"), UnknownEffects(THREAD_BLOCK))),
        );

        for id in [&root, &worker] {
            let functions = package.tables.get_mut("functions").unwrap();
            functions.get_mut(id).unwrap()["function_signature_hash"] = json!(synchronous);
            let incompatible = Graph::from_package(&package).unwrap();
            assert_eq!(
                check(&incompatible, &exact, &exact, blocking, THREAD_BLOCK)
                    .map(|(_, check)| check),
                Some(UnknownEffects(THREAD_BLOCK)),
            );
            package.tables.get_mut("functions").unwrap().get_mut(id).unwrap()["function_signature_hash"]
                = json!(asynchronous);
        }
    }

}
