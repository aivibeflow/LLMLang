use super::*;
use Outcome::{Failed, Issued, Uncertain};
use Return::{Error as CloseError, Success, Unknown};

fn entry() -> Checker<'static> {
    let mut state = Checker::default();
    state.enter_scope();
    state
}

#[test]
fn returning_prefixes_and_all_close_error_subsets() {
    assert_eq!(paths(false), Ok(21));
    assert_eq!(paths(true), Ok(57));
}

#[test]
fn malformed_pair_never_installs_half_an_owner() -> Check<()> {
    let mut state = entry();
    let mut p = Path::new(&mut state)?;
    assert!(p.pipe2(Failed)?.is_none());
    assert!(p.pipe2(Uncertain).is_err());
    for pair in [[-1, 5], [0, -1], [3, 3]] {
        assert!(p.pipe2(Issued(pair)).is_err());
        assert!(p.slots.is_empty());
    }
    assert!(p.socket("s", Failed)?.is_none());
    assert!(p.socket("s", Issued(-1)).is_err());
    let owner = p.socket("s", Issued(5))?.unwrap();
    assert!(p.pipe2(Issued([0, 5])).is_err());
    assert_eq!(p.slots.len(), 1);
    assert!(p.state.use_binding("reader").is_err());
    p.close(&owner, Success)?;
    state.exit_scope()
}

#[test]
fn generations_reject_recycling_aliases_and_foreign_tables() -> Check<()> {
    let mut state = entry();
    let mut other = entry();
    let mut p = Path::new(&mut state)?;
    let mut q = Path::new(&mut other)?;
    let first = p.socket("a", Issued(7))?.unwrap();
    let foreign = q.socket("a", Issued(7))?.unwrap();
    assert_eq!(first.generation, foreign.generation);
    assert!(p.close(&foreign, Success).is_err());
    assert!(p.socket("dup", Issued(7)).is_err());
    let moved = p.transfer(&first, "b")?;
    assert!(p.close(&first, Success).is_err());
    p.close(&moved, CloseError)?;
    assert!(p.close(&moved, Success).is_err());
    let next = p.socket("c", Issued(7))?.unwrap();
    assert_ne!(moved.generation, next.generation);
    let stale = Place { name: "c", ..moved };
    assert!(p.close(&stale, Success).is_err());
    p.close(&next, Success)?;
    q.close(&foreign, Success)?;
    state.exit_scope()?;
    other.exit_scope()
}

#[test]
fn loans_are_scoped_and_operation_specific() -> Check<()> {
    let mut state = entry();
    let mut p = Path::new(&mut state)?;
    let [r, w] = p.pipe2(Issued([0, 8]))?.unwrap();
    assert!(p.begin(&w, Op::Read).is_err());
    assert!(p.begin(&r, Op::Write).is_err());
    let loan = p.begin(&r, Op::Poll)?;
    assert!(p.begin(&r, Op::Read).is_err());
    assert!(p.transfer(&r, "copy").is_err());
    assert!(p.state.consume("operation", FD.kind).is_err());
    assert!(p.close(&r, Success).is_err());
    p.end(loan, Op::Poll, Success)?;
    assert!(p.state.use_binding("operation").is_err());
    let wrong = p.begin(&w, Op::Write)?;
    assert!(p.end(wrong, Op::Read, Success).is_err());
    assert!(p.close(&w, Success).is_err());
    Ok(())
}

#[test]
fn invalid_protocol_only_allows_cleanup() -> Check<()> {
    for op in [Op::Bind, Op::Listen, Op::Connect] {
        let mut state = entry();
        let mut p = Path::new(&mut state)?;
        let owner = p.socket("s", Issued(3))?.unwrap();
        if op == Op::Listen {
            p.call(&owner, Op::Bind, Success)?;
        }
        p.call(&owner, op, CloseError)?;
        for next in [
            Op::Bind,
            Op::Listen,
            Op::Connect,
            Op::Name,
            Op::Accept,
            Op::Read,
            Op::Write,
            Op::Poll,
        ] {
            assert!(p.begin(&owner, next).is_err());
        }
        p.close(&owner, CloseError)?;
        assert_eq!(p.failed, [owner.generation]);
        state.exit_scope()?;
    }
    Ok(())
}

#[test]
fn accept_requires_listener_and_preserves_peers_on_failure() -> Check<()> {
    let mut state = entry();
    let mut p = Path::new(&mut state)?;
    let l = p.socket("listener", Issued(3))?.unwrap();
    let c = p.socket("client", Issued(4))?.unwrap();
    p.call(&c, Op::Connect, Success)?;
    assert!(p.accept(&l, &c, Issued(5)).is_err());
    p.call(&l, Op::Bind, Success)?;
    p.call(&l, Op::Listen, Success)?;
    assert!(p.accept(&c, &l, Issued(5)).is_err());
    for slot in [3, 4, -1] {
        assert!(p.accept(&l, &c, Issued(slot)).is_err());
    }
    assert!(p.accept(&l, &c, Failed)?.is_none());
    assert_eq!(p.slots.len(), 2);
    assert!(p.state.use_binding("server").is_err());
    p.cleanup(&[&c, &l], 3)?;
    assert_eq!(p.failed, [c.generation, l.generation]);
    state.exit_scope()
}

#[test]
fn quarantine_blocks_recovery_and_peer_cleanup_still_runs() -> Check<()> {
    let mut state = entry();
    let mut p = Path::new(&mut state)?;
    let [r, w] = p.pipe2(Issued([5, 6]))?.unwrap();
    p.close(&w, Unknown)?;
    assert!(p.close(&w, Success).is_err());
    assert!(p.begin(&w, Op::Write).is_err());
    assert!(p.transfer(&w, "other").is_err());
    assert!(p.socket("new", Issued(6)).is_err());
    p.close(&r, CloseError)?;
    assert_eq!(p.failed, [w.generation, r.generation]);
    assert!(matches!(
        state.exit_scope(),
        Err(Error::OutstandingOwners(_))
    ));
    Ok(())
}

#[test]
fn joins_cannot_recover_rights_or_drop_cleanup() -> Check<()> {
    let mut state = entry();
    let mut p = Path::new(&mut state)?;
    let owner = p.socket("s", Issued(3))?.unwrap();
    assert_eq!(
        p.preserving_step(&owner, Op::Connect),
        Err(Error::DivergentBinding)
    );
    assert_eq!(p.cleanup(&[], 0), Err(Error::Unavailable));
    assert!(Path::new(p.state).is_err());
    let mut joined = state
        .join([true, false], |arm, release| {
            if release {
                arm.consume("s", FD.kind)?;
            }
            Ok(())
        })?
        .unwrap();
    assert_eq!(joined.use_binding("s"), Err(Error::DivergentBinding));
    assert!(matches!(
        joined.exit_scope(),
        Err(Error::OutstandingOwners(_))
    ));
    Ok(())
}

#[test]
fn protected_fields_follow_moves_and_are_taken_even_on_error() -> Check<()> {
    let mut state = entry();
    let mut p = Path::new(&mut state)?;
    let [r, w] = p.pipe2(Issued([0, 1]))?.unwrap();
    let moved = p.transfer(&r, "input")?;
    assert_eq!(p.storage.0["reader"].0, -1);
    assert_eq!(p.storage.0["input"], (0, r.generation));
    p.storage.0.insert("input", (1, r.generation));
    assert!(p.close(&moved, Success).is_err());
    p.storage.0.insert("input", (0, w.generation));
    assert!(p.begin(&moved, Op::Read).is_err());
    p.storage.0.insert("input", (0, r.generation));
    p.close(&w, CloseError)?;
    assert_eq!(p.storage.0["writer"].0, -1);
    p.close(&moved, Unknown)?;
    assert_eq!(p.storage.0["input"].0, -1);
    assert!(p.socket("recycled", Issued(0)).is_err());
    assert!(state.exit_scope().is_err());
    Ok(())
}

#[test]
fn direct_application_issuance_remains_unavailable() {
    use crate::native_resource::{direct_acquisition_exit, require_consuming_cleanup};
    for source in [
        "unsafe { syscalls::socket(2,524289,0) }",
        "unsafe { syscalls::accept(listener,null,null) }",
        "unsafe { syscalls::pipe2(&mut fds[0],524288) }",
        "fds[0]",
        "3",
    ] {
        // The syntax reader intentionally also recognizes arbitrary unsafe
        // calls. Test the protected acquisition exit checker itself.
        let pin = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
        let access = "04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b";
        let body = |raw: &str| {
            syn::parse_str(&format!("{{ match resource::acquire(Record_{pin} {{ access: Constant_{access}::ReadOnly }}, {raw}) {{ Ok(file) => return -37i32, Err(_) => return -9i32, }} }}")).unwrap()
        };
        assert!(direct_acquisition_exit(
            &body("unsafe { syscalls::fcntl(0u32,1030u32,3u64) }"),
            0,
            pin
        )
        .is_some());
        assert!(direct_acquisition_exit(&body(source), 0, pin).is_none());
    }
    let cleanup = |body: &str| require_consuming_cleanup(&json!({"canonical_body":body}));
    assert!(
        cleanup("{ let _ = resource::release(self, |fd| unsafe { syscalls::close(fd) }); }")
            .is_ok()
    );
    for body in [
        "{ }",
        "{ resource::release(self, |fd| unsafe { syscalls::close(other) }); }",
        "{ resource::release(other, |fd| unsafe { syscalls::close(fd) }); }",
        "{ resource::release(self, |fd| unsafe { syscalls::close(fd) }); retry(); }",
    ] {
        assert!(cleanup(body).is_err());
    }
}
