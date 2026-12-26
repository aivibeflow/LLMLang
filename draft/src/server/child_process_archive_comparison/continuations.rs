//! Conditional control edges for the exact archived caller only. No boundary
//! here certifies that the kernel supplied a child identity or a fresh store.
use serde_json::{json, Value};
use std::{num::NonZeroI32, rc::Rc};

#[derive(Debug, PartialEq)]
enum Fault {
    Domain,
    WrongChild,
    MissingStore,
    OutstandingLoan,
    LostWait,
}

// A number is not a child identity. Only this test context constructs
// hypothetical pending waits. Retrying must move the very same obligation.
#[derive(Debug)]
struct Pending {
    pid: NonZeroI32,
    identity: Rc<()>,
    attempt: Rc<()>,
}

enum Fork {
    Failed,
    Child,
    Parent(Pending),
}

fn fork_edge(word: i64) -> Result<Fork, Fault> {
    match word {
        -4095..=-1 => Ok(Fork::Failed),
        0 => Ok(Fork::Child),
        1..=2147483647 => Ok(Fork::Parent(Pending {
            pid: NonZeroI32::new(word as i32).unwrap(),
            identity: Rc::new(()),
            attempt: Rc::new(()),
        })),
        _ => Err(Fault::Domain),
    }
}

// Only the error edge accepts a returned word. Neither image replacement
// nor a terminal failure continues in this caller.
enum Exec {
    Replaced,
    Fatal,
    Returned(i64),
}

#[derive(Debug, PartialEq)]
enum ChildEnd {
    NoContinuation,
    ExitThread(u8),
}

impl Exec {
    fn edge(self) -> Result<ChildEnd, Fault> {
        match self {
            Self::Replaced | Self::Fatal => Ok(ChildEnd::NoContinuation),
            Self::Returned(-4095..=-1) => Ok(ChildEnd::ExitThread(127)),
            Self::Returned(_) => Err(Fault::Domain),
        }
    }
}

// The initialized zero local is not an observed wait result. A complete
// store needs independent evidence tied to this call and this child.
struct Report {
    identity: Rc<()>,
    attempt: Rc<()>,
    status: i32,
}

#[derive(Debug)]
enum Wait {
    Retry(Pending),
    Matched(i32),
    // An ordinary error has no status. Its child disposition cannot be
    // inferred from errno alone (e.g. EFAULT after do_wait).
    Failed(Pending),
}

impl Pending {
    fn wait(
        mut self,
        raw: i64,
        released: bool,
        still_pending: bool,
        report: Option<Report>,
    ) -> Result<Wait, Fault> {
        if !released {
            return Err(Fault::OutstandingLoan);
        }
        match raw {
            -4 if !still_pending => Err(Fault::LostWait),
            -4 => {
                self.attempt = Rc::new(());
                Ok(Wait::Retry(self))
            }
            -4095..=-1 => Ok(Wait::Failed(self)),
            n if n == i64::from(self.pid.get()) => {
                let report = report.ok_or(Fault::MissingStore)?;
                if !Rc::ptr_eq(&self.identity, &report.identity) {
                    return Err(Fault::WrongChild);
                }
                if still_pending {
                    return Err(Fault::LostWait);
                }
                if !Rc::ptr_eq(&self.attempt, &report.attempt) {
                    return Err(Fault::MissingStore);
                }
                Ok(Wait::Matched(report.status))
            }
            _ => Err(Fault::WrongChild),
        }
    }
}

impl Wait {
    fn settled_status(self) -> Result<i32, Fault> {
        match self {
            Self::Matched(status) if status & 127 == 0 => Ok((status >> 8) & 255),
            Self::Matched(_) => Ok(1),
            Self::Retry(_) | Self::Failed(_) => Err(Fault::LostWait),
        }
    }
}

fn parent() -> Pending {
    let Fork::Parent(wait) = fork_edge(71).unwrap() else {
        unreachable!()
    };
    wait
}

pub(super) fn check(body: &Value) {
    assert_eq!(body["fork"]["zero"], "child");
    assert_eq!(body["fork"]["positive"], "parent");
    assert_eq!(body["fork"]["negative_status"], 1);
    let child = &body["child"];
    assert_eq!(child["after_exec_returns"]["arguments"], json!([127]));
    assert_eq!(child["after_exit_returns"]["result"], "never");
    let p = &body["parent"];
    assert_eq!(p["status_slot"], json!({"type":"i32","initial":0}));
    assert_eq!(p["wait"]["status"], "exclusive_status_slot");
    assert_eq!(p["wait"]["options"], 0);
    assert_eq!(p["wait"]["usage"], Value::Null);
    assert_eq!(p["repeat_on_signed_result"], -4);
    assert_eq!(
        p["reject_if"],
        json!({"wrong_pid":true,"status_and_mask":{"mask":127,"nonzero":true},"status":1})
    );
    assert_eq!(
        p["exit_status"],
        json!({"right_shift":8,"mask":255,"result_type":"ExitStatus"})
    );

    assert!(matches!(fork_edge(-11), Ok(Fork::Failed)));
    assert!(matches!(fork_edge(0), Ok(Fork::Child)));
    assert!(fork_edge(2147483648).is_err());
    assert_eq!(Exec::Replaced.edge(), Ok(ChildEnd::NoContinuation));
    assert_eq!(Exec::Fatal.edge(), Ok(ChildEnd::NoContinuation));
    assert_eq!(Exec::Returned(-2).edge(), Ok(ChildEnd::ExitThread(127)));
    assert_eq!(Exec::Returned(0).edge(), Err(Fault::Domain));

    let original = parent();
    let identity = original.identity.clone();
    let Wait::Retry(same) = original.wait(-4, true, true, None).unwrap() else {
        unreachable!()
    };
    assert!(Rc::ptr_eq(&identity, &same.identity));
    let report = Report {
        identity,
        attempt: same.attempt.clone(),
        status: 23 << 8,
    };
    assert_eq!(
        same.wait(71, true, false, Some(report))
            .unwrap()
            .settled_status(),
        Ok(23)
    );
}

#[test]
fn status_and_settlement_need_current_evidence() {
    assert_eq!(
        parent().wait(71, true, false, None).unwrap_err(),
        Fault::MissingStore
    );
    assert_eq!(
        parent().wait(-4, false, true, None).unwrap_err(),
        Fault::OutstandingLoan
    );
    assert_eq!(
        parent().wait(71, false, false, None).unwrap_err(),
        Fault::OutstandingLoan
    );
    let stale = Report {
        identity: parent().identity,
        attempt: parent().attempt,
        status: 0,
    };
    assert_eq!(
        parent().wait(71, true, false, Some(stale)).unwrap_err(),
        Fault::WrongChild
    );
    assert_eq!(
        parent().wait(72, true, false, None).unwrap_err(),
        Fault::WrongChild
    );
    assert_eq!(
        parent().wait(-4, true, false, None).unwrap_err(),
        Fault::LostWait
    );
    let before = parent();
    let interrupted = Report {
        identity: before.identity.clone(),
        attempt: before.attempt.clone(),
        status: 0,
    };
    let Wait::Retry(next) = before.wait(-4, true, true, None).unwrap() else {
        unreachable!()
    };
    assert_eq!(
        next.wait(71, true, false, Some(interrupted)).unwrap_err(),
        Fault::MissingStore
    );
    let lost = parent().wait(-4, true, true, None).unwrap();
    assert_eq!(lost.settled_status(), Err(Fault::LostWait));
    let failed = parent().wait(-14, true, false, None).unwrap();
    assert!(matches!(&failed,Wait::Failed(p) if p.pid.get()==71));
    assert_eq!(failed.settled_status(), Err(Fault::LostWait));
}
