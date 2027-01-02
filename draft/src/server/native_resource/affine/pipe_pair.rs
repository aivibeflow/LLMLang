//! Conditional 0006 caller check. The two abstract inputs model a proposed
//! success postcondition, never a conversion from numeric descriptor words.
//! There is no production acquisition operation in this module.
use super::{AcquisitionOutcome, AdmittedAcquisition, Checker, Error, Resource};

const ENDS: [&str; 2] = ["reader", "writer"];
const HYPOTHETICAL: AdmittedAcquisition = AdmittedAcquisition {
    kind: "conditional-pipe-end",
};

fn settle(state: &mut Checker<'static>, name: &str, token: Resource) -> Result<(), Error> {
    if state.use_binding(name)? != token {
        return Err(Error::Unavailable);
    }
    // Linux consumes on either ordinary close result. No retry on EINTR.
    state.consume(name, HYPOTHETICAL.kind)
}

fn pair() -> Result<(Checker<'static>, [Resource; 2]), Error> {
    let mut state = Checker::default();
    state.enter_scope();
    for name in ENDS {
        state.acquire(&HYPOTHETICAL, AcquisitionOutcome::Acquired(name))?;
    }
    let tokens = [state.use_binding(ENDS[0])?, state.use_binding(ENDS[1])?];
    assert_ne!(tokens[0], tokens[1]);
    Ok((state, tokens))
}

#[test]
fn no_swapped_identity_reuse_or_missing_cleanup() {
    let (mut state, [reader, writer]) = pair().unwrap();
    assert_eq!(
        settle(&mut state, "writer", reader),
        Err(Error::Unavailable)
    );
    settle(&mut state, "writer", writer).unwrap();
    assert!(matches!(
        state.exit_scope(),
        Err(Error::OutstandingOwners(_))
    ));
    state
        .acquire(&HYPOTHETICAL, AcquisitionOutcome::Acquired("replacement"))
        .unwrap();
    assert_eq!(
        settle(&mut state, "replacement", writer),
        Err(Error::Unavailable)
    );
    let fresh = state.use_binding("replacement").unwrap();
    settle(&mut state, "replacement", fresh).unwrap();
    settle(&mut state, "reader", reader).unwrap();
    state.exit_scope().unwrap();
}
