//! Staged ADR-070 verification over typed call boundaries.

use super::super::{CallableKind, Result, SchedulingEffectEvidence, SchedulingExclusionCheck};
use std::collections::{BTreeMap, BTreeSet};

/// The target of an invocation.
#[derive(Clone, Copy, Debug)]
pub enum SchedulingCall<'a> {
    /// A verified target identity, keyed in the supplied node map.
    Exact(&'a str),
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
pub struct SchedulingNode<'a> {
    /// Effects and unknowns from work at this node. Include argument and capture
    /// evaluation, submission, waits, and any caller-side failure handling
    /// whose effects are not represented by a separate edge.
    pub local_evidence: SchedulingEffectEvidence,
    /// All relevant invocations and implicit cleanup edges known to the caller.
    pub boundaries: &'a [SchedulingBoundary<'a>],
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
    nodes: &BTreeMap<&'a str, SchedulingNode<'a>>,
    requested: u32,
) -> Result<Option<SchedulingViolation<'a>>> {
    let unknown = SchedulingEffectEvidence::UNRESOLVED.check_exclusions(requested)?;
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
            SchedulingCall::Unresolved(_) => None,
        };
        let check = match node {
            Some(node) => {
                paths.extend(
                    node.boundaries
                        .iter()
                        .filter_map(|boundary| boundary.inline_call())
                        .map(|call| (call, Some(current))),
                );
                node.local_evidence.check_exclusions(requested)?
            }
            None => unknown,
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
            SchedulingCall::Exact(id) | SchedulingCall::Unresolved(id) => id,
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

    fn node<'a>(effects: u32, calls: &'a [SchedulingBoundary<'a>]) -> SchedulingNode<'a> {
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
}
