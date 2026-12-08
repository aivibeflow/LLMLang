//! Staged ADR-070 verification over selected inline call edges.

use super::super::{Result, SchedulingEffectEvidence, SchedulingExclusionCheck};
use std::collections::{BTreeMap, BTreeSet};

/// An inline invocation classified by the caller of the verifier.
#[derive(Clone, Copy, Debug)]
pub enum SchedulingCall<'a> {
    /// A verified target identity, keyed in the supplied node map.
    Exact(&'a str),
    /// An unresolved invocation, labeled only for diagnostics.
    Unresolved(&'a str),
}

/// Evidence for an exact callable and the work it invokes inline.
#[derive(Clone, Copy, Debug)]
pub struct SchedulingNode<'a> {
    /// Effects and unknowns from work at this node, excluding its listed calls.
    pub local_evidence: SchedulingEffectEvidence,
    /// Every inline invocation at this boundary, including unresolved ones.
    pub inline_calls: &'a [SchedulingCall<'a>],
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
/// The caller supplies exact identities, local evidence and a complete list of
/// inline edges for each node. It must classify activation and offload before
/// constructing the graph. Missing nodes and unresolved edges leave every effect
/// unknown. A known conflict takes precedence over unresolved evidence. Within
/// either kind, the shortest witness wins, with ties in supplied edge order.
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
                paths.extend(node.inline_calls.iter().map(|call| (*call, Some(current))));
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
    use super::{SchedulingCall::*, *};
    use SchedulingExclusionCheck::{Disallowed, Unresolved as UnknownEffects};

    const COROUTINE_SWITCH: u32 = 1 << 1;
    const COROUTINE_WAIT: u32 = 1 << 2;
    const THREAD_BLOCK: u32 = 1 << 4;

    fn node<'a>(effects: u32, calls: &'a [SchedulingCall<'a>]) -> SchedulingNode<'a> {
        SchedulingNode {
            local_evidence: SchedulingEffectEvidence::from_masks(effects, 0).unwrap(),
            inline_calls: calls,
        }
    }

    #[test]
    fn known_conflict_in_cycle_outranks_unknown_edge() {
        let entry = [Unresolved("dynamic"), Exact("bridge")];
        let bridge = [Exact("entry"), Exact("worker")];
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
        let entry = [Exact("bridge")];
        let bridge = [Exact("entry")];
        let nodes = BTreeMap::from([
            ("entry", node(0, &entry)),
            ("bridge", node(0, &bridge)),
            ("unreachable", node(THREAD_BLOCK, &[])),
        ]);
        assert_eq!(check_scheduling_exclusions("entry", &nodes, THREAD_BLOCK).unwrap(), None);
    }

    #[test]
    fn unresolved_label_cannot_borrow_exact_node_evidence() {
        let entry = [Exact("known"), Unresolved("known")];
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
        let entry = [Exact("missing")];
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
        let entry = [Exact("bridge"), Exact("z_first"), Exact("a_second")];
        let bridge = [Exact("deep")];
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
}
