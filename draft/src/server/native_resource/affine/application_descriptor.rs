//! ADR-065 D. Abstract path checker for rejected 0006/0008 frames only.
//! No constructor from a syscall return, memory image or user-provided token.
use super::{AcquisitionOutcome, AdmittedAcquisition, Checker, Error, Resource};
use llmlang_spg::structure::ReceiverMode;
use serde_json::{json, Value};
use std::{cell::Cell, collections::BTreeMap, rc::Rc};

const FD: AdmittedAcquisition = AdmittedAcquisition {
    kind: "conditional Linux slot",
};
type Check<T> = Result<T, Error>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Reader,
    Writer,
    Fresh,
    Bound,
    Listener,
    Client,
    Server,
    Cleanup,
    Quarantined,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Poll,
    Read,
    Write,
    Bind,
    Listen,
    Name,
    Connect,
    Accept,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Return {
    Success,
    Error,
    Unknown,
}

// A reference to a checker fact. Duplicating the reference never duplicates
// the unique owner binding. Cloned branch states share the fresh allocator.
#[derive(Clone)]
struct Place {
    table: Rc<Cell<usize>>,
    slot: i32,
    generation: Resource,
    name: &'static str,
}

// Abstract protected LinuxFileDescriptor fields, separate from the live
// table and from raw application locals. Cloning is confined to proof arms.
#[derive(Clone, PartialEq, Eq, Default)]
struct Storage(BTreeMap<&'static str, (i32, Resource)>);

impl Storage {
    fn take(&mut self, at: &Place) -> Check<()> {
        let cell = self.0.get_mut(at.name).ok_or(Error::Unavailable)?;
        if *cell != (at.slot, at.generation) || at.slot < 0 {
            return Err(Error::Unavailable);
        }
        cell.0 = -1;
        Ok(())
    }
}

struct Path<'a> {
    storage: Storage,
    state: &'a mut Checker<'static>,
    slots: BTreeMap<i32, (Resource, Role)>,
    failed: Vec<Resource>,
}

// These are premises in a conditional proof. Failed/uncertain results
// have no output fields. Only the issuing operation fixes the roles.
enum Outcome<T> {
    Issued(T),
    Failed,
    Uncertain,
}

impl<'a> Path<'a> {
    fn new(state: &'a mut Checker<'static>) -> Check<Self> {
        if state.scopes.len() != 1 || !state.scopes[0].bindings.is_empty() {
            return Err(Error::Unavailable);
        }
        Ok(Self {
            state,
            storage: Storage::default(),
            slots: BTreeMap::new(),
            failed: Vec::new(),
        })
    }

    fn vacant(&self, slot: i32, name: &str) -> Check<()> {
        if self.state.scopes.len() != 1 || slot < 0 || self.slots.contains_key(&slot) {
            return Err(Error::Unavailable);
        }
        self.state.check_destination(name)
    }

    fn install(&mut self, slot: i32, name: &'static str, role: Role) -> Check<Place> {
        self.vacant(slot, name)?;
        self.state
            .acquire(&FD, AcquisitionOutcome::Acquired(name))?;
        let generation = self.state.use_binding(name)?;
        self.slots.insert(slot, (generation, role));
        self.storage.0.insert(name, (slot, generation));
        Ok(Place {
            table: self.state.next_acquisition.clone(),
            slot,
            generation,
            name,
        })
    }

    fn pipe2(&mut self, outcome: Outcome<[i32; 2]>) -> Check<Option<[Place; 2]>> {
        let [read, write] = match outcome {
            Outcome::Issued(pair) => pair,
            Outcome::Failed => return Ok(None),
            Outcome::Uncertain => return Err(Error::Unavailable),
        };
        // Validate the entire pair before installing either endpoint.
        self.vacant(read, "reader")?;
        self.vacant(write, "writer")?;
        if read == write {
            return Err(Error::DuplicateBinding);
        }
        Ok(Some([
            self.install(read, "reader", Role::Reader)?,
            self.install(write, "writer", Role::Writer)?,
        ]))
    }

    fn socket(&mut self, name: &'static str, outcome: Outcome<i32>) -> Check<Option<Place>> {
        match outcome {
            Outcome::Issued(slot) => self.install(slot, name, Role::Fresh).map(Some),
            Outcome::Failed => Ok(None),
            Outcome::Uncertain => Err(Error::Unavailable),
        }
    }

    fn role(&self, at: &Place) -> Check<Role> {
        if self.state.scopes.len() != 1 {
            return Err(Error::ConflictingLoan);
        }
        let &(id, role) = self.slots.get(&at.slot).ok_or(Error::Unavailable)?;
        if !Rc::ptr_eq(&at.table, &self.state.next_acquisition)
            || self.storage.0.get(at.name) != Some(&(at.slot, id))
            || id != at.generation
            || self.state.unloaned_owner(at.name)?.1 != id
            || role == Role::Quarantined
        {
            return Err(Error::Unavailable);
        }
        Ok(role)
    }

    fn transfer(&mut self, at: &Place, name: &'static str) -> Check<Place> {
        self.role(at)?;
        self.state.move_to(at.name, name)?;
        self.storage.take(at)?;
        self.storage.0.insert(name, (at.slot, at.generation));
        Ok(Place { name, ..at.clone() })
    }

    fn begin(&mut self, at: &Place, op: Op) -> Check<Loan> {
        use Role::*;
        let role = self.role(at)?;
        let next = match (role, op) {
            (Reader, Op::Read | Op::Poll)
            | (Writer, Op::Write)
            | (Client | Server, Op::Read | Op::Write)
            | (Listener, Op::Name | Op::Accept) => role,
            (Fresh, Op::Bind) => Bound,
            (Fresh, Op::Connect) => Client,
            (Bound, Op::Listen) => Listener,
            _ => return Err(Error::Unavailable),
        };
        self.state.enter_scope();
        self.state
            .borrow(at.name, "operation", ReceiverMode::Exclusive)?;
        Ok(Loan {
            owner: at.clone(),
            op,
            next,
        })
    }

    fn end(&mut self, loan: Loan, op: Op, result: Return) -> Check<()> {
        let at = loan.owner;
        if op != loan.op
            || !Rc::ptr_eq(&at.table, &self.state.next_acquisition)
            || self.state.use_binding("operation")? != at.generation
        {
            return Err(Error::Unavailable);
        }
        self.state.exit_scope()?;
        let old = self.role(&at)?;
        let role = match result {
            Return::Success => loan.next,
            Return::Unknown => Role::Quarantined,
            Return::Error if matches!(op, Op::Bind | Op::Listen | Op::Connect) => Role::Cleanup,
            Return::Error => old,
        };
        let outcome = if result == Return::Unknown {
            super::Disposition::Unknown
        } else {
            super::Disposition::Retained(at.name)
        };
        self.state.finish(at.name, at.generation, outcome)?;
        self.slots.insert(at.slot, (at.generation, role));
        Ok(())
    }

    fn call(&mut self, at: &Place, op: Op, result: Return) -> Check<()> {
        let loan = self.begin(at, op)?;
        self.end(loan, op, result)
    }

    // An interrupted iteration and a successful one must re-establish the
    // same entry invariant. A protocol-changing operation cannot use this join.
    fn preserving_step(&mut self, at: &Place, op: Op) -> Check<()> {
        let before = self.role(at)?;
        let joined = self
            .state
            .join([Return::Success, Return::Error], |state, outcome| {
                let mut arm = Path {
                    state,
                    storage: self.storage.clone(),
                    slots: self.slots.clone(),
                    failed: self.failed.clone(),
                };
                arm.call(at, op, outcome)?;
                if arm.role(at)? != before
                    || arm.storage != self.storage
                    || arm.slots != self.slots
                    || arm.failed != self.failed
                {
                    return Err(Error::DivergentBinding);
                }
                Ok(())
            })?
            .ok_or(Error::Unavailable)?;
        *self.state = joined;
        Ok(())
    }

    fn accept(
        &mut self,
        listener: &Place,
        client: &Place,
        outcome: Outcome<i32>,
    ) -> Check<Option<Place>> {
        if self.role(client)? != Role::Client {
            return Err(Error::Unavailable);
        }
        let loan = self.begin(listener, Op::Accept)?;
        match outcome {
            Outcome::Issued(slot) => {
                self.end(loan, Op::Accept, Return::Success)?;
                self.install(slot, "server", Role::Server).map(Some)
            }
            Outcome::Failed => {
                self.end(loan, Op::Accept, Return::Error)?;
                Ok(None)
            }
            Outcome::Uncertain => {
                self.end(loan, Op::Accept, Return::Unknown)?;
                Err(Error::Unavailable)
            }
        }
    }

    fn close(&mut self, at: &Place, result: Return) -> Check<()> {
        self.role(at)?;
        // Invalidate protected storage before dispatch. An unknown disposition
        // retains the separate quarantined table entry and its affine debt.
        self.storage.take(at)?;
        if result == Return::Unknown {
            self.state
                .finish(at.name, at.generation, super::Disposition::Unknown)?;
            self.slots
                .insert(at.slot, (at.generation, Role::Quarantined));
        } else {
            self.state
                .finish(at.name, at.generation, super::Disposition::Consumed)?;
            self.slots.remove(&at.slot);
        }
        if result != Return::Success {
            self.failed.push(at.generation);
        }
        Ok(())
    }

    fn cleanup(&mut self, order: &[&Place], errors: usize) -> Check<()> {
        for (index, owner) in order.iter().enumerate() {
            self.close(
                owner,
                if errors & (1 << index) == 0 {
                    Return::Success
                } else {
                    Return::Error
                },
            )?;
        }
        if self.storage.0.values().any(|(slot, _)| *slot != -1)
            || !self.slots.is_empty()
            || self.failed.len() != errors.count_ones() as usize
        {
            return Err(Error::Unavailable);
        }
        Ok(())
    }
}

struct Loan {
    owner: Place,
    op: Op,
    next: Role,
}

// Prefixes model the ownership-relevant short circuits of the exact frames.
// Abstract slots are representatives of distinct symbolic locations.
// The step for read/write checks one iteration and preserves the role,
// including on pre-progress interruption. No progress assumption is used.
fn pipe(path: &mut Path<'_>, stop: usize, mask: usize) -> Check<()> {
    if stop == 0 {
        path.pipe2(Outcome::Failed)?;
        return path.cleanup(&[], mask);
    }
    let [reader, writer] = path
        .pipe2(Outcome::Issued([0, 1]))?
        .ok_or(Error::Unavailable)?;
    for (i, (owner, op)) in [
        (&reader, Op::Poll),
        (&writer, Op::Write),
        (&reader, Op::Poll),
        (&reader, Op::Read),
    ]
    .into_iter()
    .enumerate()
    {
        if stop == i + 1 {
            path.call(owner, op, Return::Error)?;
            break;
        }
        path.preserving_step(owner, op)?;
    }
    path.cleanup(&[&writer, &reader], mask)
}

fn socket(path: &mut Path<'_>, stop: usize, mask: usize) -> Check<()> {
    if stop == 0 {
        path.socket("listener", Outcome::Failed)?;
        return path.cleanup(&[], mask);
    }
    let result = path
        .socket("socket_result", Outcome::Issued(3))?
        .ok_or(Error::Unavailable)?;
    let listener = path.transfer(&result, "listener")?;
    for (i, op) in [Op::Bind, Op::Listen, Op::Name].into_iter().enumerate() {
        if stop == i + 1 {
            path.call(&listener, op, Return::Error)?;
            return path.cleanup(&[&listener], mask);
        }
        path.call(&listener, op, Return::Success)?;
    }
    if stop == 4 {
        path.socket("client", Outcome::Failed)?;
        return path.cleanup(&[&listener], mask);
    }
    let client = path
        .socket("client", Outcome::Issued(4))?
        .ok_or(Error::Unavailable)?;
    if stop == 5 {
        path.call(&client, Op::Connect, Return::Error)?;
        return path.cleanup(&[&client, &listener], mask);
    }
    path.call(&client, Op::Connect, Return::Success)?;
    if stop == 6 {
        path.accept(&listener, &client, Outcome::Failed)?;
        return path.cleanup(&[&client, &listener], mask);
    }
    let server = path
        .accept(&listener, &client, Outcome::Issued(5))?
        .ok_or(Error::Unavailable)?;
    for (i, (owner, op)) in [
        (&client, Op::Write),
        (&server, Op::Read),
        (&server, Op::Write),
        (&client, Op::Read),
    ]
    .into_iter()
    .enumerate()
    {
        if stop == i + 7 {
            path.call(owner, op, Return::Error)?;
            break;
        }
        path.preserving_step(owner, op)?;
    }
    path.cleanup(&[&server, &client, &listener], mask)
}

fn paths(network: bool) -> Check<usize> {
    let mut state = Checker::default();
    state.enter_scope();
    // An uncertain issuance has no returning arm that can justify
    // a usable owner or discharge a cleanup obligation.
    let mut ambiguous = state.clone();
    let mut rejected = Path::new(&mut ambiguous)?;
    let refusal = if network {
        rejected.socket("listener", Outcome::Uncertain).map(|_| ())
    } else {
        rejected.pipe2(Outcome::Uncertain).map(|_| ())
    };
    if refusal != Err(Error::Unavailable) || !rejected.slots.is_empty() {
        return Err(Error::Unavailable);
    }
    let counts: &[usize] = if network {
        &[0, 1, 1, 1, 1, 2, 2, 3, 3, 3, 3, 3]
    } else {
        &[0, 2, 2, 2, 2, 2]
    };
    let arms = counts
        .iter()
        .enumerate()
        .flat_map(|(stop, count)| (0..(1 << count)).map(move |mask| (stop, mask)));
    let mut joined = state
        .join(arms.clone(), |branch, (stop, mask)| {
            let mut path = Path::new(branch)?;
            if network {
                socket(&mut path, stop, mask)
            } else {
                pipe(&mut path, stop, mask)
            }
        })?
        .ok_or(Error::Unavailable)?;
    joined.exit_scope()?;
    Ok(arms.count())
}

/// Only attached to a rejected, whole-source-matched diagnostic. No
/// verification run, primitive assumption or publication is produced.
pub(crate) fn conditional(network: bool) -> crate::Result<Value> {
    let count = paths(network)
        .map_err(|_| crate::validation("invalid conditional descriptor lifecycle"))?;
    Ok(json!({
        "scope":"ADR-065/D", "conditional_paths":count,
        "issuers":if network { json!(["socket","accept"]) } else { json!(["pipe2"]) },
        "assumed_inputs":"abstract_success_or_failure_and_exclusive_table_slots",
        "kernel_issuance_checked":false, "foreign_memory_checked":false,
        "protected_storage_checked":false, "native_correspondence_checked":false
    }))
}

#[cfg(test)]
mod tests;
