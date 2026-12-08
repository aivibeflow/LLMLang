#[test]
fn managed_file_lease_handoff_and_terminal_cleanup() {
    use live_lease::managed::{Error as ManagedError, ManagedLease, TaskScope};
    use live_lease::{Admission, Error as LeaseError, LeaseLedger, Scope};
    use managed_executor::{
        task_cancel, task_cancel_new, task_completion, task_completion_wait,
        task_run_cancellable_pair_i64, task_yield,
    };
    use std::cell::{Cell, RefCell};
    use std::future::pending;

    struct Cleanup<'fixture, 'ledger> {
        held: &'fixture RefCell<Option<ManagedLease<'ledger, File>>>,
        ledger: &'ledger LeaseLedger,
        scope: &'fixture Scope,
        terminal_cleanup: &'fixture Cell<bool>,
        closes: &'fixture Cell<u32>,
    }

    impl Drop for Cleanup<'_, '_> {
        fn drop(&mut self) {
            self.terminal_cleanup.set(true);
            let mut held = self.held.borrow_mut();
            let Some(owner) = held.as_mut() else {
                return;
            };
            assert!(owner.is_current_owner());
            owner.cleanup(|file| {
                assert_eq!(self.ledger.claimed(self.scope), Ok(1));
                assert!(close(file).is_ok());
                assert_eq!(self.ledger.claimed(self.scope), Ok(1));
                self.closes.set(self.closes.get() + 1);
                true
            }).unwrap();
            assert_eq!(self.ledger.claimed(self.scope), Ok(0));
            assert_eq!(owner.cleanup(|_| panic!("cleanup repeated")), Err(ManagedError::NoResource));
            held.take();
        }
    }

    for cancel_before_accept in [false, true] {
        let (ledger, [source, destination]) = LeaseLedger::new(1, [1, 1]);
        let source_control = task_cancel_new();
        let destination_control = task_cancel_new();
        let source_lease = RefCell::new(None::<ManagedLease<'_, File>>);
        let destination_lease = RefCell::new(None::<ManagedLease<'_, File>>);
        let recipient = RefCell::new(None::<TaskScope<'_>>);
        let offered = Cell::new(false);
        let accepted = Cell::new(false);
        let refused = Cell::new(false);
        let checked_old_task = Cell::new(false);
        let source_cleanup = Cell::new(false);
        let destination_cleanup = Cell::new(false);
        let closes = Cell::new(0);

        let result = task_run_cancellable_pair_i64(
            &source_control,
            async {
                let binding = TaskScope::bind(&ledger, &source, task_completion(&source_control).unwrap()).unwrap();
                let Admission::Granted(hold) = ledger.reserve(&source, 1).unwrap() else {
                    panic!("source must be admitted");
                };
                let acquisition = ledger.start(&hold).unwrap();
                let lease = ManagedLease::acquired(&binding, &acquisition, open_input())
                    .unwrap_or_else(|(_, error)| panic!("acquisition settlement failed: {error:?}"));
                *source_lease.borrow_mut() = Some(lease);
                let _cleanup = Cleanup {
                    held: &source_lease, ledger: &ledger, scope: &source,
                    terminal_cleanup: &source_cleanup, closes: &closes,
                };
                while recipient.borrow().is_none() {
                    task_yield().await;
                }
                {
                    let mut slot = source_lease.borrow_mut();
                    let lease = slot.as_mut().unwrap();
                    let recipient = recipient.borrow();
                    lease.offer(recipient.as_ref().unwrap()).unwrap();
                    assert_eq!(lease.offer(recipient.as_ref().unwrap()), Err(ManagedError::OfferPending));
                    assert_eq!(lease.accept().unwrap_err(), ManagedError::WrongTask);
                }
                offered.set(true);
                if cancel_before_accept {
                    while !refused.get() {
                        task_yield().await;
                    }
                    task_completion_wait(&task_completion(&destination_control).unwrap()).await;
                    assert!(destination_cleanup.get());
                    assert_eq!((ledger.claimed(&source), ledger.claimed(&destination)), (Ok(1), Ok(0)));
                    assert_eq!(closes.get(), 0);
                    assert!(task_cancel(&source_control));
                } else {
                    while !accepted.get() {
                        task_yield().await;
                    }
                    let mut new_owner = destination_lease.borrow_mut();
                    assert_eq!(
                        new_owner.as_mut().unwrap().with_resource(|_| panic!("stale task used the resource")),
                        Err::<(), _>(ManagedError::WrongTask),
                    );
                    assert_eq!(
                        new_owner.as_mut().unwrap().cleanup(|_| panic!("stale task released the resource")),
                        Err(ManagedError::WrongTask),
                    );
                    checked_old_task.set(true);
                }
                pending::<i64>().await
            },
            &destination_control,
            async {
                let binding = TaskScope::bind(
                    &ledger, &destination, task_completion(&destination_control).unwrap(),
                ).unwrap();
                *recipient.borrow_mut() = Some(binding);
                let _cleanup = Cleanup {
                    held: &destination_lease, ledger: &ledger, scope: &destination,
                    terminal_cleanup: &destination_cleanup, closes: &closes,
                };
                while !offered.get() {
                    task_yield().await;
                }
                if cancel_before_accept {
                    assert!(task_cancel(&destination_control));
                    let mut slot = source_lease.borrow_mut();
                    assert_eq!(slot.as_mut().unwrap().accept().unwrap_err(), ManagedError::Cancelled);
                    refused.set(true);
                } else {
                    let stale = source_lease.borrow_mut().as_mut().unwrap().accept().unwrap();
                    let mut moved = source_lease.borrow_mut().take().unwrap();
                    assert_eq!(moved.accept().unwrap_err(), ManagedError::NoOffer);
                    assert_eq!(ledger.release(&stale), Err(LeaseError::StaleLease));
                    assert_eq!((ledger.claimed(&source), ledger.claimed(&destination)), (Ok(0), Ok(1)));
                    let mut bytes = [0; 5];
                    assert!(moved.with_resource(|file| read_exact(file, &mut bytes).is_ok()).unwrap());
                    assert_eq!(&bytes, b"\x00\xffABC");
                    *destination_lease.borrow_mut() = Some(moved);
                    accepted.set(true);
                    while !checked_old_task.get() {
                        task_yield().await;
                    }
                    assert!(task_cancel(&source_control));
                    task_completion_wait(&task_completion(&source_control).unwrap()).await;
                    assert!(source_cleanup.get());
                    assert_eq!(ledger.claimed(&destination), Ok(1));
                    assert_eq!(closes.get(), 0);
                    assert!(task_cancel(&destination_control));
                }
                pending::<i64>().await
            },
        ).unwrap();
        assert_eq!((result.first, result.second), (None, None));
        assert_eq!(accepted.get(), !cancel_before_accept);
        assert!(source_cleanup.get() && destination_cleanup.get());
        assert_eq!((ledger.claimed(&source), ledger.claimed(&destination)), (Ok(0), Ok(0)));
        assert_eq!(closes.get(), 1);
    }
}
