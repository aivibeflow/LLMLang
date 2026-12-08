//! Checker bookkeeping for one path of an abstract resource contract.
//!
//! The caller supplies already admitted contract operations. Source contract
//! admission, result matching, and control-flow joins are outside this model.

use llmlang_spg::structure::ReceiverMode;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Resource {
    kind: &'static str,
    acquisition: usize,
}

struct AdmittedAcquisition {
    kind: &'static str,
}

enum AcquisitionOutcome<'a> {
    Acquired(&'a str),
    Empty,
}

#[derive(Clone, Copy)]
enum Binding {
    Owner(Resource),
    Loan(Resource, ReceiverMode),
    Moved,
    Consumed,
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
    OutstandingOwner(Resource),
}

#[derive(Default)]
struct Checker<'a> {
    scopes: Vec<BTreeMap<&'a str, Binding>>,
    next_acquisition: usize,
}

impl<'a> Checker<'a> {
    fn enter_scope(&mut self) {
        self.scopes.push(BTreeMap::new());
    }

    fn exit_scope(&mut self) -> Result<(), Error> {
        let scope = self.scopes.last().expect("active checker scope");
        if let Some(resource) = scope.values().find_map(|binding| match binding {
            Binding::Owner(resource) => Some(*resource),
            _ => None,
        }) {
            return Err(Error::OutstandingOwner(resource));
        }
        self.scopes.pop();
        Ok(())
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
        let resource = Resource { kind: boundary.kind, acquisition: self.next_acquisition };
        self.next_acquisition += 1;
        self.bind(name, Binding::Owner(resource));
        Ok(())
    }

    fn move_to(&mut self, source: &str, destination: &'a str) -> Result<(), Error> {
        let (scope, resource) = self.unloaned_owner(source)?;
        self.check_destination(destination)?;
        *self.scopes[scope].get_mut(source).expect("resolved source") = Binding::Moved;
        self.bind(destination, Binding::Owner(resource));
        Ok(())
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
            Binding::Moved | Binding::Consumed => Err(Error::Unavailable),
        }
    }

    /// Apply an already admitted consuming outcome for this resource kind.
    fn consume(&mut self, owner: &str, kind: &'static str) -> Result<(), Error> {
        let (scope, resource) = self.unloaned_owner(owner)?;
        if resource.kind != kind {
            return Err(Error::WrongResourceKind);
        }
        *self.scopes[scope].get_mut(owner).expect("resolved owner") = Binding::Consumed;
        Ok(())
    }

    fn resolve(&self, name: &str) -> Result<(usize, Binding), Error> {
        self.scopes
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, scope)| scope.get(name).map(|binding| (index, *binding)))
            .ok_or(Error::UnknownBinding)
    }

    fn owner(&self, name: &str) -> Result<(usize, Resource), Error> {
        let (scope, binding) = self.resolve(name)?;
        match binding {
            Binding::Owner(resource) => Ok((scope, resource)),
            Binding::Loan(..) => Err(Error::LoanIsNotOwner),
            Binding::Moved | Binding::Consumed => Err(Error::Unavailable),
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
        self.scopes.iter().flat_map(|scope| scope.values()).filter_map(move |binding| {
            match *binding {
                Binding::Loan(loaned, mode) if loaned == resource => Some(mode),
                _ => None,
            }
        })
    }

    fn check_destination(&self, name: &str) -> Result<(), Error> {
        if self.scopes.last().expect("active checker scope").contains_key(name) {
            return Err(Error::DuplicateBinding);
        }
        Ok(())
    }

    fn bind(&mut self, name: &'a str, value: Binding) {
        self.scopes.last_mut().expect("active checker scope").insert(name, value);
    }
}

const CANVAS: AdmittedAcquisition = AdmittedAcquisition { kind: "CanvasHandle" };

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
    assert_eq!(checker.exit_scope(), Err(Error::OutstandingOwner(resource)));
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
    assert_eq!(checker.next_acquisition, 0);
    checker.exit_scope().unwrap();
}
