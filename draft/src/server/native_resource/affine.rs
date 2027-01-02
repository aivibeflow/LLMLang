//! Checker bookkeeping for abstract resource contracts.
//!
//! The caller supplies admitted operations and reachable branch inputs. Source
//! admission, result matching, and reachability analysis are outside this model.

mod acquisition;
pub(crate) use acquisition::{check_acquisition_exits, AcquisitionAction};
pub(crate) mod application_descriptor;
pub(crate) mod checked_release;
pub(crate) mod cleanup_exit;
pub(super) mod file_close;
pub(crate) mod descriptor_transfer;
pub(crate) mod owned_close;
pub(crate) mod read_site;
pub(crate) mod release;
pub(super) mod stdio;
pub(crate) mod stdio_rust;
pub(crate) mod frame_io;
#[cfg(test)]
mod worker_tid;
#[cfg(test)]
pub(crate) mod pipe_pair;
#[cfg(test)]
pub(crate) mod stream_cleanup;

use llmlang_spg::structure::ReceiverMode;
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

/// Verify that paths borrowing an incoming resource return the same owner.
pub(crate) fn check_borrowed_exits(
    record: &str,
    paths: impl IntoIterator<Item = Option<ReceiverMode>>,
) -> crate::Result<()> {
    let rejected = |error| crate::validation(format!("invalid borrowed resource exit: {error:?}"));
    let mut entry = Checker::for_record(record)?;
    let boundary = AdmittedAcquisition { kind: "incoming owner" };
    entry.acquire(&boundary, AcquisitionOutcome::Acquired("owner")).map_err(rejected)?;
    let owner = entry.use_binding("owner").map_err(rejected)?;
    let joined = entry.join(paths, |state, mode| {
        if let Some(mode) = mode {
            state.enter_scope();
            state.borrow("owner", "loan", mode)?;
            if state.use_binding("loan")? != owner {
                return Err(Error::Unavailable);
            }
            state.exit_scope()?;
        }
        if state.unloaned_owner("owner")?.1 != owner {
            return Err(Error::Unavailable);
        }
        Ok(())
    }).map_err(rejected)?.ok_or_else(|| crate::validation("missing borrowed resource exits"))?;
    if joined.unloaned_owner("owner").map_err(rejected)?.1 != owner {
        return Err(crate::validation("borrowed resource changed across branches"));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Resource {
    kind: &'static str,
    acquisition: usize,
    record: Option<[u8; 64]>,
}

struct AdmittedAcquisition {
    kind: &'static str,
}

enum AcquisitionOutcome<'a> {
    Acquired(&'a str),
    Empty,
}

/// Every admitted outcome states where the original cleanup obligation ends up.
/// An unknown disposition is not permission to retry, return, or drop the owner.
#[derive(Clone, Copy)]
enum Disposition<'a> {
    Consumed,
    Retained(&'a str),
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Binding {
    Owner(Resource),
    Quarantined(Resource),
    Loan(Resource, ReceiverMode),
    #[cfg(test)]
    WorkerTid(Resource, worker_tid::Stage),
    Moved,
    Consumed,
}

// A binding is usable only if every reachable path has the same state here.
type BindingStates = Vec<Option<Binding>>;

#[derive(Clone, Default)]
struct Scope<'a> {
    identity: Rc<()>,
    bindings: BTreeMap<&'a str, BindingStates>,
}

#[derive(Debug, PartialEq, Eq)]
enum Error {
    UnknownBinding,
    DuplicateBinding,
    Unavailable,
    LoanIsNotOwner,
    InvalidLoanMode,
    ConflictingLoan,
    WrongResourceKind,
    #[cfg(test)]
    WrongWorkerCapability,
    DivergentBinding,
    MismatchedBranchScopes,
    OutstandingOwners(BTreeSet<Resource>),
}

#[derive(Clone, Default)]
struct Checker<'a> {
    scopes: Vec<Scope<'a>>,
    // A typed acquisition path is scoped to its admitted declaration.
    record: Option<[u8; 64]>,
    // Sibling and nested branches share the allocator, never the bindings.
    next_acquisition: Rc<Cell<usize>>,
    #[cfg(test)]
    next_worker_epoch: Rc<Cell<usize>>,
}

impl<'a> Checker<'a> {
    fn enter_scope(&mut self) {
        self.scopes.push(Scope::default());
    }

    fn exit_scope(&mut self) -> Result<(), Error> {
        let outstanding = self
            .scopes
            .last()
            .expect("active checker scope")
            .bindings
            .values()
            .flatten()
            .filter_map(|binding| match binding {
                Some(Binding::Owner(resource) | Binding::Quarantined(resource)) => Some(*resource),
                #[cfg(test)]
                Some(Binding::WorkerTid(resource, _)) => Some(*resource),
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        if !outstanding.is_empty() {
            return Err(Error::OutstandingOwners(outstanding));
        }
        self.scopes.pop();
        Ok(())
    }

    /// Analyze each reachable incoming arm from the same entry state.
    /// Arms must end in the entry's lexical scopes. The caller checks exits
    /// along any arms that leave this control-flow region before the join.
    fn join<T>(
        &self,
        reachable_arms: impl IntoIterator<Item = T>,
        mut analyze: impl FnMut(&mut Self, T) -> Result<(), Error>,
    ) -> Result<Option<Self>, Error> {
        let mut joined: Option<Self> = None;
        for arm in reachable_arms {
            let mut branch = self.clone();
            analyze(&mut branch, arm)?;
            if branch.scopes.len() != self.scopes.len()
                || branch.scopes.iter().zip(&self.scopes).any(|(end, entry)| {
                    !Rc::ptr_eq(&end.identity, &entry.identity)
                })
            {
                return Err(Error::MismatchedBranchScopes);
            }
            if let Some(joined) = &mut joined {
                for (joined, incoming) in joined.scopes.iter_mut().zip(branch.scopes) {
                    joined.merge(incoming);
                }
            } else {
                joined = Some(branch);
            }
        }
        Ok(joined)
    }

    fn acquire(
        &mut self,
        boundary: &AdmittedAcquisition,
        outcome: AcquisitionOutcome<'a>,
    ) -> Result<(), Error> {
        let AcquisitionOutcome::Acquired(name) = outcome else {
            return Ok(());
        };
        self.check_destination(name)?;
        let acquisition = self.next_acquisition.get();
        self.next_acquisition.set(acquisition + 1);
        let resource = Resource {
            kind: boundary.kind,
            acquisition,
            record: self.record,
        };
        self.bind(name, Binding::Owner(resource));
        Ok(())
    }

    fn move_to(&mut self, source: &str, destination: &'a str) -> Result<(), Error> {
        let (scope, resource) = self.unloaned_owner(source)?;
        self.check_destination(destination)?;
        self.scopes[scope].set(source, Binding::Moved);
        self.bind(destination, Binding::Owner(resource));
        Ok(())
    }

    /// Move an unborrowed owner out of the current function and into its return value.
    fn move_out(&mut self, source: &str) -> Result<Resource, Error> {
        let (scope, resource) = self.unloaned_owner(source)?;
        self.scopes[scope].set(source, Binding::Moved);
        Ok(resource)
    }

    fn borrow(
        &mut self, owner: &str, destination: &'a str, mode: ReceiverMode,
    ) -> Result<(), Error> {
        let (_, resource) = self.owner(owner)?;
        let conflicts = match mode {
            ReceiverMode::Owned => return Err(Error::InvalidLoanMode),
            ReceiverMode::Exclusive => self.loans(resource).next().is_some(),
            ReceiverMode::Shared => self.loans(resource).any(|mode| mode == ReceiverMode::Exclusive),
        };
        if conflicts {
            return Err(Error::ConflictingLoan);
        }
        self.check_destination(destination)?;
        self.bind(destination, Binding::Loan(resource, mode));
        Ok(())
    }

    fn use_binding(&self, name: &str) -> Result<Resource, Error> {
        match self.resolve(name)?.1 {
            Binding::Owner(resource) => {
                if self.loans(resource).any(|mode| mode == ReceiverMode::Exclusive) {
                    return Err(Error::ConflictingLoan);
                }
                Ok(resource)
            }
            Binding::Loan(resource, _) => Ok(resource),
            #[cfg(test)]
            Binding::WorkerTid(..) => Err(Error::Unavailable),
            Binding::Moved | Binding::Consumed | Binding::Quarantined(_) => Err(Error::Unavailable),
        }
    }

    /// Classify one outcome of an admitted operation on an exact acquisition.
    /// Retention may designate the original binding or a fresh returned owner.
    fn finish(
        &mut self,
        owner: &str,
        expected: Resource,
        outcome: Disposition<'a>,
    ) -> Result<(), Error> {
        let (scope, resource) = self.unloaned_owner(owner)?;
        if resource != expected {
            return Err(Error::Unavailable);
        }
        let binding = match outcome {
            Disposition::Consumed => Binding::Consumed,
            Disposition::Retained(name) if name == owner => return Ok(()),
            Disposition::Retained(name) => return self.move_to(owner, name),
            Disposition::Unknown => Binding::Quarantined(resource),
        };
        self.scopes[scope].set(owner, binding);
        Ok(())
    }

    /// Apply an already admitted consuming outcome for this resource kind.
    fn consume(&mut self, owner: &str, kind: &'static str) -> Result<(), Error> {
        let (_, resource) = self.unloaned_owner(owner)?;
        if resource.kind != kind {
            return Err(Error::WrongResourceKind);
        }
        self.finish(owner, resource, Disposition::Consumed)
    }

    fn resolve(&self, name: &str) -> Result<(usize, Binding), Error> {
        self.scopes
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, scope)| scope.bindings.get(name).map(|states| (index, states)))
            .ok_or(Error::UnknownBinding)
            .and_then(|(scope, states)| match states.as_slice() {
                [Some(binding)] => Ok((scope, *binding)),
                _ => Err(Error::DivergentBinding),
            })
    }

    fn owner(&self, name: &str) -> Result<(usize, Resource), Error> {
        let (scope, binding) = self.resolve(name)?;
        match binding {
            Binding::Owner(resource) => Ok((scope, resource)),
            Binding::Loan(..) => Err(Error::LoanIsNotOwner),
            #[cfg(test)]
            Binding::WorkerTid(..) => Err(Error::Unavailable),
            Binding::Moved | Binding::Consumed | Binding::Quarantined(_) => Err(Error::Unavailable),
        }
    }

    fn unloaned_owner(&self, name: &str) -> Result<(usize, Resource), Error> {
        let (scope, resource) = self.owner(name)?;
        if self.loans(resource).next().is_some() {
            return Err(Error::ConflictingLoan);
        }
        Ok((scope, resource))
    }

    fn loans(&self, resource: Resource) -> impl Iterator<Item = ReceiverMode> + '_ {
        self.scopes
            .iter()
            .flat_map(|scope| scope.bindings.values())
            .flatten()
            .filter_map(move |binding| match *binding {
                Some(Binding::Loan(loaned, mode)) if loaned == resource => Some(mode),
                _ => None,
            })
    }

    fn check_destination(&self, name: &str) -> Result<(), Error> {
        if self.scopes.last().expect("active checker scope").bindings.contains_key(name) {
            return Err(Error::DuplicateBinding);
        }
        Ok(())
    }

    fn bind(&mut self, name: &'a str, value: Binding) {
        self.scopes.last_mut().expect("active checker scope").bindings.insert(name, vec![Some(value)]);
    }
}

impl Scope<'_> {
    fn set(&mut self, name: &str, binding: Binding) {
        self.bindings.get_mut(name).expect("resolved binding")[0] = Some(binding);
    }

    fn merge(&mut self, mut incoming: Self) {
        for (name, states) in &mut self.bindings {
            let alternatives = incoming.bindings.remove(name).unwrap_or_else(|| vec![None]);
            for alternative in alternatives {
                if !states.contains(&alternative) {
                    states.push(alternative);
                }
            }
        }
        for (name, mut states) in incoming.bindings {
            if !states.contains(&None) {
                states.push(None);
            }
            self.bindings.insert(name, states);
        }
    }
}

#[cfg(test)]
const CANVAS: AdmittedAcquisition = AdmittedAcquisition { kind: "CanvasHandle" };

#[cfg(test)]
fn canvas<'a>(checker: &mut Checker<'a>, name: &'a str, displayed: u32) -> (u32, Resource) {
    checker.acquire(&CANVAS, AcquisitionOutcome::Acquired(name)).unwrap();
    (displayed, checker.use_binding(name).unwrap())
}

#[test]
fn acquisition_move_and_consumption_preserve_one_obligation() {
    let mut checker = Checker::default();
    checker.enter_scope();
    let (_, resource) = canvas(&mut checker, "original", 7);

    assert_eq!(checker.move_to("original", "original"), Err(Error::DuplicateBinding));
    assert_eq!(checker.use_binding("original"), Ok(resource));

    checker.move_to("original", "moved").unwrap();
    assert_eq!(checker.use_binding("original"), Err(Error::Unavailable));
    assert_eq!(checker.move_to("original", "second_move"), Err(Error::Unavailable));
    assert_eq!(checker.consume("original", CANVAS.kind), Err(Error::Unavailable));
    assert_eq!(checker.use_binding("moved"), Ok(resource));
    assert_eq!(checker.exit_scope(), Err(Error::OutstandingOwners(BTreeSet::from([resource]))));
    assert_eq!(checker.consume("moved", "BrushHandle"), Err(Error::WrongResourceKind));

    checker.consume("moved", CANVAS.kind).unwrap();
    assert_eq!(checker.use_binding("moved"), Err(Error::Unavailable));
    assert_eq!(checker.consume("moved", CANVAS.kind), Err(Error::Unavailable));
    checker.exit_scope().unwrap();
}

#[test]
fn shared_borrows_end_at_their_own_scope_boundary() {
    let mut checker = Checker::default();
    checker.enter_scope();
    let (_, resource) = canvas(&mut checker, "owner", 7);

    checker.enter_scope();
    checker.borrow("owner", "outer_view", ReceiverMode::Shared).unwrap();
    checker.enter_scope();
    checker.borrow("owner", "inner_view", ReceiverMode::Shared).unwrap();
    assert_eq!(checker.use_binding("inner_view"), Ok(resource));
    assert_eq!(checker.use_binding("owner"), Ok(resource));
    assert_eq!(checker.move_to("inner_view", "copied"), Err(Error::LoanIsNotOwner));
    assert_eq!(checker.consume("inner_view", CANVAS.kind), Err(Error::LoanIsNotOwner));
    assert_eq!(checker.move_to("owner", "moved"), Err(Error::ConflictingLoan));
    assert_eq!(checker.borrow("owner", "exclusive", ReceiverMode::Exclusive), Err(Error::ConflictingLoan));
    checker.exit_scope().unwrap();

    assert_eq!(checker.use_binding("inner_view"), Err(Error::UnknownBinding));
    assert_eq!(checker.use_binding("outer_view"), Ok(resource));
    assert_eq!(checker.consume("owner", CANVAS.kind), Err(Error::ConflictingLoan));
    checker.exit_scope().unwrap();

    assert_eq!(checker.use_binding("outer_view"), Err(Error::UnknownBinding));
    checker.move_to("owner", "moved").unwrap();
    assert_eq!(checker.use_binding("moved"), Ok(resource));
    checker.consume("moved", CANVAS.kind).unwrap();
    checker.exit_scope().unwrap();
}

#[test]
fn loans_and_consumption_follow_acquisition_identity() {
    let mut checker = Checker::default();
    checker.enter_scope();
    let (first_value, first) = canvas(&mut checker, "first", 7);
    let (second_value, second) = canvas(&mut checker, "second", 7);
    assert_eq!(first_value, second_value);
    assert_ne!(first, second);

    checker.enter_scope();
    checker.borrow("first", "view", ReceiverMode::Exclusive).unwrap();
    assert_eq!(checker.use_binding("view"), Ok(first));
    assert_eq!(checker.use_binding("first"), Err(Error::ConflictingLoan));
    assert_eq!(checker.borrow("first", "shared", ReceiverMode::Shared), Err(Error::ConflictingLoan));
    assert_eq!(checker.use_binding("second"), Ok(second));
    checker.consume("second", CANVAS.kind).unwrap();
    checker.exit_scope().unwrap();

    checker.consume("first", CANVAS.kind).unwrap();
    let (reused_value, replacement) = canvas(&mut checker, "replacement", 7);
    assert_eq!(first_value, reused_value);
    assert_ne!(first, replacement);
    assert_eq!(checker.use_binding("first"), Err(Error::Unavailable));
    checker.consume("replacement", CANVAS.kind).unwrap();
    checker.exit_scope().unwrap();
}

#[test]
fn empty_acquisition_outcome_adds_no_owner() {
    let mut checker = Checker::default();
    checker.enter_scope();
    checker.acquire(&CANVAS, AcquisitionOutcome::Empty).unwrap();
    assert_eq!(checker.next_acquisition.get(), 0);
    checker.exit_scope().unwrap();
}

#[test]
fn acquisition_outcomes_join_only_after_accounting_for_the_success_owner() {
    let mut entry = Checker::default();
    entry.enter_scope();

    for consume_success in [false, true] {
        let mut acquired = None;
        let mut joined = entry
            .join(
                [AcquisitionOutcome::Acquired("canvas"), AcquisitionOutcome::Empty],
                |arm, outcome| {
                    let succeeds = matches!(outcome, AcquisitionOutcome::Acquired(_));
                    arm.acquire(&CANVAS, outcome)?;
                    if succeeds {
                        acquired = Some(arm.use_binding("canvas")?);
                        if consume_success {
                            arm.consume("canvas", CANVAS.kind)?;
                        }
                    } else {
                        assert_eq!(arm.use_binding("canvas"), Err(Error::UnknownBinding));
                    }
                    Ok(())
                },
            )
            .unwrap()
            .unwrap();

        assert_eq!(joined.use_binding("canvas"), Err(Error::DivergentBinding));
        assert_eq!(joined.consume("canvas", CANVAS.kind), Err(Error::DivergentBinding));
        if consume_success {
            joined.exit_scope().unwrap();
        } else {
            assert_eq!(
                joined.exit_scope(),
                Err(Error::OutstandingOwners(BTreeSet::from([acquired.unwrap()]))),
            );
        }
    }
}

#[test]
fn join_preserves_distinct_acquisitions_with_equal_displayed_values() {
    let mut entry = Checker::default();
    entry.enter_scope();
    let (_, common) = canvas(&mut entry, "common", 7);
    let mut acquired = BTreeSet::new();
    let mut joined = entry
        .join([7, 7], |arm, displayed| {
            let (display, identity) = canvas(arm, "branch_canvas", displayed);
            assert_eq!(display, 7);
            assert!(acquired.insert(identity));
            Ok(())
        })
        .unwrap()
        .unwrap();

    assert_eq!(joined.use_binding("branch_canvas"), Err(Error::DivergentBinding));
    assert_eq!(joined.move_to("branch_canvas", "moved"), Err(Error::DivergentBinding));
    assert_eq!(joined.use_binding("common"), Ok(common));
    joined.move_to("common", "moved").unwrap();
    assert_eq!(joined.use_binding("moved"), Ok(common));
    joined.consume("moved", CANVAS.kind).unwrap();
    assert_eq!(joined.exit_scope(), Err(Error::OutstandingOwners(acquired)));
}

#[test]
fn join_retains_a_preexisting_owner_consumed_on_only_one_path() {
    let mut entry = Checker::default();
    entry.enter_scope();
    let (_, common) = canvas(&mut entry, "canvas", 7);

    let mut joined = entry
        .join([true, false], |arm, consume| {
            if consume {
                arm.consume("canvas", CANVAS.kind)?;
            }
            Ok(())
        })
        .unwrap()
        .unwrap();

    assert_eq!(joined.use_binding("canvas"), Err(Error::DivergentBinding));
    assert_eq!(
        joined.exit_scope(),
        Err(Error::OutstandingOwners(BTreeSet::from([common]))),
    );
}

#[test]
fn a_possible_loan_blocks_consumption_until_its_scope_ends() {
    let mut entry = Checker::default();
    entry.enter_scope();
    let (_, resource) = canvas(&mut entry, "owner", 7);
    entry.enter_scope();

    let mut joined = entry
        .join([true, false], |arm, borrow| {
            if borrow {
                arm.borrow("owner", "view", ReceiverMode::Shared)?;
            }
            Ok(())
        })
        .unwrap()
        .unwrap();

    assert_eq!(joined.use_binding("view"), Err(Error::DivergentBinding));
    assert_eq!(joined.use_binding("owner"), Ok(resource));
    assert_eq!(joined.consume("owner", CANVAS.kind), Err(Error::ConflictingLoan));
    joined.exit_scope().unwrap();
    assert_eq!(joined.use_binding("view"), Err(Error::UnknownBinding));
    joined.consume("owner", CANVAS.kind).unwrap();
    joined.exit_scope().unwrap();
}

#[test]
fn nested_joins_keep_identity_and_skip_unreachable_arms() {
    let mut entry = Checker::default();
    entry.enter_scope();
    let mut acquired = BTreeSet::new();

    let mut joined = entry
        .join([Some(7), None].into_iter().flatten(), |outer, displayed| {
            *outer = outer
                .join([displayed, displayed], |inner, displayed| {
                    let (_, identity) = canvas(inner, "canvas", displayed);
                    assert!(acquired.insert(identity));
                    Ok(())
                })?
                .unwrap();
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert_eq!(acquired.len(), 2);
    assert_eq!(joined.exit_scope(), Err(Error::OutstandingOwners(acquired)));
    assert!(entry.join([], |_, _: ()| unreachable!()).unwrap().is_none());
}

#[test]
fn join_rejects_replaced_lexical_scope() {
    let mut entry = Checker::default();
    entry.enter_scope();
    let result = entry.join([()], |arm, ()| {
        arm.exit_scope()?;
        arm.enter_scope();
        Ok(())
    });
    assert!(matches!(result, Err(Error::MismatchedBranchScopes)));
}

#[test]
fn join_retains_one_owner_only_when_all_moves_agree() {
    let mut entry = Checker::default();
    entry.enter_scope();
    let (_, resource) = canvas(&mut entry, "source", 7);

    let mut agreed = entry
        .join(["moved", "moved"], |arm, destination| {
            arm.move_to("source", destination)
        })
        .unwrap()
        .unwrap();
    assert_eq!(agreed.use_binding("source"), Err(Error::Unavailable));
    assert_eq!(agreed.use_binding("moved"), Ok(resource));
    agreed.consume("moved", CANVAS.kind).unwrap();
    agreed.exit_scope().unwrap();

    let mut diverged = entry
        .join(["left", "right"], |arm, destination| {
            arm.move_to("source", destination)
        })
        .unwrap()
        .unwrap();
    assert_eq!(diverged.use_binding("left"), Err(Error::DivergentBinding));
    assert_eq!(diverged.use_binding("right"), Err(Error::DivergentBinding));
    assert_eq!(
        diverged.exit_scope(),
        Err(Error::OutstandingOwners(BTreeSet::from([resource]))),
    );
}

#[test]
fn disposition_follows_exact_acquisition_and_returned_owner() {
    use Disposition::*;
    let mut state = Checker::default();
    state.enter_scope();
    let (_, first) = canvas(&mut state, "first", 7);
    state.finish("first", first, Consumed).unwrap();
    let (_, next) = canvas(&mut state, "next", 7);
    assert_eq!(
        state.finish("next", first, Consumed),
        Err(Error::Unavailable)
    );
    for mode in [ReceiverMode::Shared, ReceiverMode::Exclusive] {
        state.enter_scope();
        state.borrow("next", "loan", mode).unwrap();
        for outcome in [Retained("returned"), Consumed, Unknown] {
            assert_eq!(
                state.finish("next", next, outcome),
                Err(Error::ConflictingLoan)
            );
            assert_eq!(
                state.finish("loan", next, outcome),
                Err(Error::LoanIsNotOwner)
            );
        }
        state.exit_scope().unwrap();
    }
    state.finish("next", next, Retained("returned")).unwrap();
    assert_eq!(state.use_binding("next"), Err(Error::Unavailable));
    assert_eq!(state.use_binding("returned"), Ok(next));
    state.finish("returned", next, Consumed).unwrap();
    state.exit_scope().unwrap();
}

#[test]
fn unknown_outcome_quarantines_owner_and_preserves_debt_at_join() {
    use Disposition::*;
    let mut state = Checker::default();
    state.enter_scope();
    let (_, id) = canvas(&mut state, "owner", 8);
    let mut joined = state
        .join([Consumed, Unknown], |arm, outcome| {
            arm.finish("owner", id, outcome)
        })
        .unwrap()
        .unwrap();
    assert_eq!(joined.use_binding("owner"), Err(Error::DivergentBinding));
    state.finish("owner", id, Unknown).unwrap();
    assert_eq!(state.finish("owner", id, Consumed), Err(Error::Unavailable));
    assert_eq!(
        state.borrow("owner", "loan", ReceiverMode::Shared),
        Err(Error::Unavailable)
    );
    assert_eq!(state.move_out("owner"), Err(Error::Unavailable));
    for path in [&mut state, &mut joined] {
        assert_eq!(
            path.exit_scope(),
            Err(Error::OutstandingOwners(BTreeSet::from([id])))
        );
    }
}
