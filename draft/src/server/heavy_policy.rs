//! Heavy-task selection and CPU service accounting for ADR-071.
//!
//! The dispatcher owns the ready queue and supplies its heavy-task snapshot
//! and available worker set. This module issues accounting tokens and has no
//! authority to stop a task. Only a checked handoff settles an issued token.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU32, NonZeroU64};

pub(crate) type GroupId = u64;
pub(crate) type WorkerId = usize;

#[derive(Clone, Copy)]
pub(crate) enum Policy {
    Fifo,
    Uniform(NonZeroU64),
    FairShare(NonZeroU64),
}

impl Policy {
    pub(crate) fn quantum(self) -> Option<u64> {
        match self {
            Self::Fifo => None,
            Self::Uniform(value) | Self::FairShare(value) => Some(value.get()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ReadyHeavy {
    pub task: usize,
    pub worker: WorkerId,
    pub group: GroupId,
    // The dispatcher gives each admission, wake, and requeue a new sequence.
    pub ready_sequence: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct GrantId(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Grant {
    pub id: GrantId,
    pub task: usize,
    worker: WorkerId,
    group: GroupId,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CpuCharge {
    pub measured_ns: u64,
    pub overrun_ns: Option<u64>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PolicyError {
    UnexpectedWeights,
    UnknownGroup(GroupId),
    UnknownGrant,
    GrantUnavailable,
    CounterOverflow,
}

pub(crate) struct HeavyPolicy {
    policy: Policy,
    max_running: NonZeroU32,
    last_grant: u64,
    live: BTreeMap<GrantId, Grant>,
    fair_share: Option<FairShare>,
}

impl HeavyPolicy {
    // For fair share, the caller registers group identities and supplies a
    // weight of one for groups without an explicit weight.
    pub(crate) fn new(
        policy: Policy,
        max_running: NonZeroU32,
        weights: BTreeMap<GroupId, NonZeroU32>,
    ) -> Result<Self, PolicyError> {
        let fair_share = match policy {
            Policy::FairShare(quantum) => Some(FairShare::new(quantum, weights)),
            _ if !weights.is_empty() => return Err(PolicyError::UnexpectedWeights),
            _ => None,
        };
        Ok(Self {
            policy,
            max_running,
            last_grant: 0,
            live: BTreeMap::new(),
            fair_share,
        })
    }

    /// Decide using the current ready and worker snapshot across the executor.
    /// Even a decision with no free permit updates fair-share activity.
    pub(crate) fn grant(
        &mut self,
        worker: WorkerId,
        available_workers: &BTreeSet<WorkerId>,
        ready: &[ReadyHeavy],
    ) -> Result<Option<Grant>, PolicyError> {
        self.choose(worker, available_workers, ready)?
            .map(|selected| self.reserve(selected))
            .transpose()
    }

    // The dispatcher can consider normal work after selection. Only reserve
    // a heavy grant if it actually removes that candidate from its queue.
    pub(crate) fn choose(
        &mut self,
        worker: WorkerId,
        available_workers: &BTreeSet<WorkerId>,
        ready: &[ReadyHeavy],
    ) -> Result<Option<ReadyHeavy>, PolicyError> {
        let mut running_tasks = BTreeSet::new();
        let mut busy_workers = BTreeSet::new();
        let mut outstanding = BTreeMap::<GroupId, u32>::new();
        for grant in self.live.values() {
            running_tasks.insert(grant.task);
            busy_workers.insert(grant.worker);
            *outstanding.entry(grant.group).or_default() += 1;
        }
        let eligible = ready.iter().filter(|task| {
            available_workers.contains(&task.worker)
                && !busy_workers.contains(&task.worker)
                && !running_tasks.contains(&task.task)
        });

        if let Some(fair) = &mut self.fair_share {
            let active = eligible
                .clone()
                .map(|task| task.group)
                .chain(outstanding.keys().copied())
                .collect();
            fair.refresh(active)?;
        }
        if self.live.len() >= self.max_running.get() as usize {
            return Ok(None);
        }

        let selected = eligible
            .filter(|task| task.worker == worker)
            .min_by(|left, right| {
                let service_order = self.fair_share.as_ref().map_or(Ordering::Equal, |fair| {
                    fair.score(left.group, &outstanding)
                        .compare(fair.score(right.group, &outstanding))
                });
                service_order
                    .then_with(|| left.ready_sequence.cmp(&right.ready_sequence))
                    .then_with(|| left.group.cmp(&right.group))
                    .then_with(|| left.task.cmp(&right.task))
            });
        Ok(selected.copied())
    }

    pub(crate) fn reserve(&mut self, selected: ReadyHeavy) -> Result<Grant, PolicyError> {
        if self.live.len() >= self.max_running.get() as usize
            || self
                .live
                .values()
                .any(|live| live.task == selected.task || live.worker == selected.worker)
        {
            return Err(PolicyError::GrantUnavailable);
        }
        if let Some(fair) = &self.fair_share {
            if !fair.active.contains(&selected.group) {
                return Err(PolicyError::UnknownGroup(selected.group));
            }
        }
        self.last_grant = self
            .last_grant
            .checked_add(1)
            .ok_or(PolicyError::CounterOverflow)?;
        let grant = Grant {
            id: GrantId(self.last_grant),
            task: selected.task,
            worker: selected.worker,
            group: selected.group,
        };
        self.live.insert(grant.id, grant);
        Ok(grant)
    }

    pub(crate) fn quantum_ns(&self) -> Option<u64> {
        self.policy.quantum()
    }

    // The native fault-drain path owns the validated handoff but has no
    // usable service observation. It must discard the estimate without a charge.
    pub(crate) fn discard_after_handoff(&mut self, id: GrantId) -> Result<(), PolicyError> {
        self.live
            .remove(&id)
            .map(|_| ())
            .ok_or(PolicyError::UnknownGrant)
    }

    pub(crate) fn committed_service(&self, id: GroupId) -> Option<u64> {
        Some(self.fair_share.as_ref()?.groups.get(&id)?.committed)
    }

    pub(crate) fn quantum_expired(
        &self,
        id: GrantId,
        elapsed_cpu_ns: u64,
    ) -> Result<bool, PolicyError> {
        if !self.live.contains_key(&id) {
            return Err(PolicyError::UnknownGrant);
        }
        Ok(self
            .policy
            .quantum()
            .is_some_and(|quantum| elapsed_cpu_ns >= quantum))
    }

    /// Charge the measured slice, including cleanup and any quantum overrun.
    /// The dispatcher calls this after validating the saved or terminal handoff.
    pub(crate) fn settle(
        &mut self,
        id: GrantId,
        measured_ns: u64,
    ) -> Result<CpuCharge, PolicyError> {
        let grant = self.live.get(&id).ok_or(PolicyError::UnknownGrant)?;
        if let Some(fair) = &mut self.fair_share {
            let group = fair
                .groups
                .get_mut(&grant.group)
                .expect("registered live group");
            group.committed = group
                .committed
                .checked_add(measured_ns)
                .ok_or(PolicyError::CounterOverflow)?;
        }
        self.live.remove(&id);
        Ok(CpuCharge {
            measured_ns,
            overrun_ns: self
                .policy
                .quantum()
                .map(|quantum| measured_ns.saturating_sub(quantum)),
        })
    }
}

struct GroupService {
    weight: NonZeroU32,
    committed: u64,
}

#[derive(Clone, Copy)]
struct ServiceRatio {
    nanoseconds: u128,
    weight: NonZeroU32,
}

impl ServiceRatio {
    fn compare(self, other: Self) -> Ordering {
        // A score includes at most U32::MAX U64 estimates and one U64
        // committed value. Its cross product with a U32 weight fits in U128.
        (self.nanoseconds * u128::from(other.weight.get()))
            .cmp(&(other.nanoseconds * u128::from(self.weight.get())))
    }

    fn lift(self, weight: NonZeroU32) -> Result<u64, PolicyError> {
        // The floor uses committed service only.
        let minimum =
            (self.nanoseconds * u128::from(weight.get())).div_ceil(u128::from(self.weight.get()));
        u64::try_from(minimum).map_err(|_| PolicyError::CounterOverflow)
    }
}

struct FairShare {
    quantum: NonZeroU64,
    groups: BTreeMap<GroupId, GroupService>,
    active: BTreeSet<GroupId>,
    floor: ServiceRatio,
}

impl FairShare {
    fn new(quantum: NonZeroU64, weights: BTreeMap<GroupId, NonZeroU32>) -> Self {
        let groups = weights
            .into_iter()
            .map(|(id, weight)| {
                (
                    id,
                    GroupService {
                        weight,
                        committed: 0,
                    },
                )
            })
            .collect();
        Self {
            quantum,
            groups,
            active: BTreeSet::new(),
            floor: ServiceRatio {
                nanoseconds: 0,
                weight: NonZeroU32::MIN,
            },
        }
    }

    fn refresh(&mut self, active: BTreeSet<GroupId>) -> Result<(), PolicyError> {
        let lowest_continuing = active
            .intersection(&self.active)
            .map(|id| {
                let group = &self.groups[id];
                ServiceRatio {
                    nanoseconds: u128::from(group.committed),
                    weight: group.weight,
                }
            })
            .min_by(|left, right| left.compare(*right));
        let floor = lowest_continuing
            .filter(|value| value.compare(self.floor).is_gt())
            .unwrap_or(self.floor);

        // Validate all lifts before publishing the new floor or active set.
        let lifts = active
            .difference(&self.active)
            .map(|id| {
                let group = self.groups.get(id).ok_or(PolicyError::UnknownGroup(*id))?;
                Ok((*id, group.committed.max(floor.lift(group.weight)?)))
            })
            .collect::<Result<Vec<_>, PolicyError>>()?;
        for (id, committed) in lifts {
            self.groups
                .get_mut(&id)
                .expect("validated entering group")
                .committed = committed;
        }
        self.floor = floor;
        self.active = active;
        Ok(())
    }

    fn score(&self, id: GroupId, outstanding: &BTreeMap<GroupId, u32>) -> ServiceRatio {
        let group = &self.groups[&id];
        let estimate = outstanding.get(&id).copied().unwrap_or(0);
        ServiceRatio {
            nanoseconds: u128::from(group.committed)
                + u128::from(self.quantum.get()) * u128::from(estimate),
            weight: group.weight,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workers(ids: &[WorkerId]) -> BTreeSet<WorkerId> {
        ids.iter().copied().collect()
    }

    fn ready(task: usize, worker: WorkerId, group: GroupId, ready_sequence: u64) -> ReadyHeavy {
        ReadyHeavy {
            task,
            worker,
            group,
            ready_sequence,
        }
    }

    fn weighted(permits: u32, weights: &[(GroupId, u32)]) -> HeavyPolicy {
        HeavyPolicy::new(
            Policy::FairShare(NonZeroU64::new(10).unwrap()),
            NonZeroU32::new(permits).unwrap(),
            weights
                .iter()
                .map(|&(group, weight)| (group, NonZeroU32::new(weight).unwrap()))
                .collect(),
        )
        .unwrap()
    }

    fn service(policy: &HeavyPolicy, group: GroupId) -> u64 {
        policy.fair_share.as_ref().unwrap().groups[&group].committed
    }

    #[test]
    fn fifo_skips_ineligible_head_and_never_requests_rotation() {
        let mut policy = HeavyPolicy::new(Policy::Fifo, NonZeroU32::MIN, BTreeMap::new()).unwrap();
        let available = workers(&[0]);
        let candidates = [ready(8, 1, 0, 1), ready(3, 0, 0, 5), ready(2, 0, 0, 4)];
        assert_eq!(policy.grant(1, &available, &candidates).unwrap(), None);
        let first = policy.grant(0, &available, &candidates).unwrap().unwrap();
        assert_eq!(first.task, 2);
        assert_eq!(policy.quantum_expired(first.id, u64::MAX), Ok(false));
        assert_eq!(policy.grant(0, &available, &candidates).unwrap(), None);
        assert_eq!(
            policy.settle(first.id, 50),
            Ok(CpuCharge {
                measured_ns: 50,
                overrun_ns: None
            })
        );

        let next = [candidates[0], candidates[1], ready(2, 0, 0, 6)];
        let second = policy.grant(0, &available, &next).unwrap().unwrap();
        assert_eq!(second.task, 3);
        assert_eq!(policy.settle(first.id, 50), Err(PolicyError::UnknownGrant));
        assert_eq!(
            policy.quantum_expired(first.id, 50),
            Err(PolicyError::UnknownGrant)
        );
    }

    #[test]
    fn uniform_requeues_each_task_at_the_tail_and_charges_overrun() {
        let quantum = NonZeroU64::new(10).unwrap();
        let mut policy =
            HeavyPolicy::new(Policy::Uniform(quantum), NonZeroU32::MIN, BTreeMap::new()).unwrap();
        let available = workers(&[0]);
        let mut candidates = [ready(0, 0, 0, 1), ready(1, 0, 0, 2), ready(2, 0, 1, 3)];
        for (step, expected) in [0, 1, 2, 0, 1, 2].into_iter().enumerate() {
            let selected = policy.grant(0, &available, &candidates).unwrap().unwrap();
            assert_eq!(selected.task, expected);
            assert_eq!(policy.quantum_expired(selected.id, 9), Ok(false));
            assert_eq!(policy.quantum_expired(selected.id, 10), Ok(true));
            assert_eq!(policy.grant(0, &available, &candidates).unwrap(), None);
            assert_eq!(
                policy.settle(selected.id, 17),
                Ok(CpuCharge {
                    measured_ns: 17,
                    overrun_ns: Some(7)
                })
            );
            candidates[expected].ready_sequence = (step + 4) as u64;
        }
    }

    #[test]
    fn fair_share_uses_group_weights_independent_of_task_count() {
        let mut policy = weighted(1, &[(0, 1), (1, 2)]);
        let available = workers(&[0]);
        let mut candidates = [
            ready(0, 0, 0, 1),
            ready(1, 0, 0, 2),
            ready(2, 0, 0, 3),
            ready(3, 0, 1, 4),
        ];
        let mut dispatches = [0; 4];
        for seq in 5..305 {
            candidates.reverse();
            let selected = policy.grant(0, &available, &candidates).unwrap().unwrap();
            policy.settle(selected.id, 10).unwrap();
            dispatches[selected.task] += 1;
            candidates
                .iter_mut()
                .find(|candidate| candidate.task == selected.task)
                .unwrap()
                .ready_sequence = seq;
        }
        assert_eq!(dispatches, [34, 33, 33, 200]);
        assert_eq!((service(&policy, 0), service(&policy, 1)), (1000, 2000));
    }

    #[test]
    fn fair_share_uses_outstanding_estimates_then_replaces_them_with_actuals() {
        let mut policy = weighted(2, &[(0, 1), (1, 1)]);
        let available = workers(&[0, 1]);
        let candidates = [ready(0, 0, 0, 1), ready(1, 1, 0, 2), ready(2, 1, 1, 3)];
        let first = policy.grant(0, &available, &candidates).unwrap().unwrap();
        let second = policy.grant(1, &available, &candidates).unwrap().unwrap();
        assert_eq!((first.task, second.task), (0, 2));
        assert_eq!((service(&policy, 0), service(&policy, 1)), (0, 0));
        assert_eq!(policy.quantum_expired(first.id, 15), Ok(true));
        assert_eq!(policy.grant(0, &available, &candidates).unwrap(), None);

        policy.settle(second.id, 3).unwrap();
        // Group 0 still owes one estimate of 10, so 3 wins over the older task.
        let third = policy
            .grant(1, &available, &candidates[1..])
            .unwrap()
            .unwrap();
        assert_eq!(third.task, 2);
        assert_eq!(
            policy.settle(first.id, 24),
            Ok(CpuCharge {
                measured_ns: 24,
                overrun_ns: Some(14)
            })
        );
        assert_eq!(policy.settle(first.id, 24), Err(PolicyError::UnknownGrant));
        policy.settle(third.id, 5).unwrap();
        assert_eq!((service(&policy, 0), service(&policy, 1)), (24, 8));
    }

    #[test]
    fn fair_share_breaks_exact_ties_by_ready_age_then_stable_id() {
        let mut policy = weighted(1, &[(2, 2), (3, 3)]);
        let available = workers(&[0]);
        let from_three = [ready(0, 0, 3, 1)];
        let from_two = [ready(1, 0, 2, 2)];
        let setup = [from_three[0], from_two[0]];
        let three = policy.grant(0, &available, &setup).unwrap().unwrap();
        policy.settle(three.id, 9).unwrap();
        let two = policy.grant(0, &available, &setup).unwrap().unwrap();
        policy.settle(two.id, 6).unwrap();
        let different_age = [ready(1, 0, 2, 12), ready(0, 0, 3, 11)];
        let older = policy
            .grant(0, &available, &different_age)
            .unwrap()
            .unwrap();
        assert_eq!(older.task, 0);
        policy.settle(older.id, 0).unwrap();
        let same_age = [ready(0, 0, 3, 20), ready(4, 0, 2, 20), ready(1, 0, 2, 20)];
        let stable = policy.grant(0, &available, &same_age).unwrap().unwrap();
        assert_eq!(stable.task, 1);
    }

    #[test]
    fn skewed_affinity_lifts_reentering_groups_without_erasing_debt() {
        let mut policy = weighted(1, &[(0, 1), (1, 3), (2, 3)]);
        let available = workers(&[0, 1]);
        let candidates = [ready(0, 0, 0, 5), ready(1, 1, 1, 1), ready(2, 1, 2, 2)];
        let debtor = policy.grant(1, &available, &candidates).unwrap().unwrap();
        assert_eq!(debtor.task, 1);
        policy.settle(debtor.id, 100).unwrap();
        let first = policy.grant(0, &available, &candidates).unwrap().unwrap();
        policy.settle(first.id, 10).unwrap();
        for _ in 0..2 {
            let continuing = policy
                .grant(0, &workers(&[0]), &candidates)
                .unwrap()
                .unwrap();
            assert_eq!(continuing.task, 0);
            policy.settle(continuing.id, 10).unwrap();
            assert_eq!(policy.grant(1, &workers(&[0]), &candidates).unwrap(), None);
        }
        assert_eq!((service(&policy, 1), service(&policy, 2)), (100, 0));
        let reentered = policy.grant(1, &available, &candidates).unwrap().unwrap();
        assert_eq!(reentered.task, 2);
        assert_eq!((service(&policy, 1), service(&policy, 2)), (100, 90));
    }

    #[test]
    fn floor_rounds_up_and_live_grants_keep_their_group_active() {
        let mut policy = weighted(2, &[(0, 3), (1, 2)]);
        let avail = workers(&[0, 1]);
        let opener = [ready(0, 0, 0, 1)];
        let first = policy.grant(0, &avail, &opener).unwrap().unwrap();
        policy.settle(first.id, 2).unwrap();
        let candidates = [opener[0], ready(1, 1, 1, 2)];
        let live = policy.grant(0, &avail, &candidates).unwrap().unwrap();
        // Group 1 entered at 2/3 and was raised to ceil(2/3 * 2).
        assert_eq!(service(&policy, 1), 2);
        let free = policy
            .grant(1, &workers(&[1]), &candidates)
            .unwrap()
            .unwrap();
        policy.settle(free.id, 50).unwrap();
        let next = policy
            .grant(1, &workers(&[1]), &candidates)
            .unwrap()
            .unwrap();
        let fair = policy.fair_share.as_ref().unwrap();
        assert!(fair.active.contains(&0));
        assert_eq!(fair.floor.nanoseconds, 2);
        assert_eq!(fair.floor.weight.get(), 3);

        policy.settle(live.id, 1).unwrap();
        policy.settle(next.id, 1).unwrap();
        assert_eq!(policy.grant(1, &workers(&[]), &candidates).unwrap(), None);
        let fair = policy.fair_share.as_ref().unwrap();
        assert!(fair.active.is_empty());
        assert_eq!(fair.floor.nanoseconds, 2);
    }

    #[test]
    fn full_permits_do_not_make_an_eligible_group_inactive() {
        let mut policy = weighted(1, &[(0, 1), (1, 1)]);
        let avail = workers(&[0, 1]);
        let candidates = [ready(0, 0, 0, 1), ready(1, 1, 1, 2)];
        let one = policy.grant(0, &avail, &candidates[..1]).unwrap().unwrap();
        assert_eq!(policy.grant(1, &avail, &candidates).unwrap(), None);
        assert_eq!(
            policy.fair_share.as_ref().unwrap().active,
            [0, 1].into_iter().collect()
        );
        policy.settle(one.id, 40).unwrap();
        let runnable = policy.grant(1, &avail, &candidates).unwrap().unwrap();
        assert_eq!(runnable.task, 1);
        assert_eq!(service(&policy, 1), 0);
    }

    #[test]
    fn overflow_preserves_accounting_and_stale_candidates_do_not_get_grants() {
        let mut policy = weighted(2, &[(0, 1), (1, 2)]);
        let avail = workers(&[0, 1]);
        let old = ready(0, 0, 0, 1);
        let first = policy.grant(0, &avail, &[old]).unwrap().unwrap();
        assert_eq!(policy.grant(1, &avail, &[ready(0, 1, 0, 2)]).unwrap(), None);
        policy.settle(first.id, u64::MAX).unwrap();

        let candidates = [old, ready(1, 1, 1, 3)];
        assert_eq!(
            policy.grant(1, &avail, &candidates),
            Err(PolicyError::CounterOverflow)
        );
        assert!(policy.live.is_empty());
        assert_eq!(service(&policy, 1), 0);
        assert_eq!(policy.fair_share.as_ref().unwrap().floor.nanoseconds, 0);

        let next = policy.grant(0, &avail, &[old]).unwrap().unwrap();
        assert_eq!(policy.settle(next.id, 1), Err(PolicyError::CounterOverflow));
        assert_eq!(policy.live.get(&next.id), Some(&next));
        assert_eq!(service(&policy, 0), u64::MAX);
        policy.settle(next.id, 0).unwrap();
    }

    #[test]
    fn failed_measurement_discards_only_the_checked_grant_estimate() {
        let mut policy = weighted(2, &[(0, 1), (1, 1)]);
        let available = workers(&[0, 1]);
        let candidates = [ready(0, 0, 0, 1), ready(1, 1, 0, 2), ready(2, 1, 1, 3)];
        let granted = policy.grant(0, &available, &candidates).unwrap().unwrap();
        assert_eq!(policy.quantum_ns(), Some(10));
        assert_eq!(
            policy
                .choose(1, &available, &candidates)
                .unwrap()
                .unwrap()
                .task,
            2
        );
        policy.discard_after_handoff(granted.id).unwrap();
        assert_eq!(
            policy.discard_after_handoff(granted.id),
            Err(PolicyError::UnknownGrant)
        );
        assert_eq!(policy.committed_service(0), Some(0));
        assert_eq!(
            policy
                .choose(1, &available, &candidates)
                .unwrap()
                .unwrap()
                .task,
            1
        );
    }

    #[test]
    fn weights_are_only_used_for_registered_eligible_fair_share_groups() {
        let weights = [(9, NonZeroU32::MIN)].into_iter().collect();
        assert!(matches!(
            HeavyPolicy::new(Policy::Fifo, NonZeroU32::MIN, weights),
            Err(PolicyError::UnexpectedWeights)
        ));
        let mut policy = weighted(1, &[(0, 1)]);
        let candidates = [ready(0, 0, 0, 3), ready(1, 1, 9, 1)];
        let first = policy
            .grant(0, &workers(&[0]), &candidates)
            .unwrap()
            .unwrap();
        policy.settle(first.id, 2).unwrap();
        assert_eq!(
            policy.grant(1, &workers(&[0, 1]), &candidates),
            Err(PolicyError::UnknownGroup(9))
        );
        assert!(policy.live.is_empty());
        assert_eq!(service(&policy, 0), 2);
    }
}
