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
