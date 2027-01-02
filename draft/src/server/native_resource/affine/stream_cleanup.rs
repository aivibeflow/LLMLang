//! Comparison only. Check settlement given one hypothetical owner per
//! successful acquisition. This never derives a capability from an fd.
use super::{AcquisitionOutcome, AdmittedAcquisition, Checker, Error, Resource};

const INPUT: AdmittedAcquisition = AdmittedAcquisition {
    kind: "conditional-stream-owner",
};

#[derive(Default)]
struct Path {
    state: Checker<'static>,
    live: Vec<(&'static str, Resource)>,
}

impl Path {
    fn start() -> Self {
        let mut path = Self::default();
        path.state.enter_scope();
        path
    }

    fn acquired(&mut self, name: &'static str) {
        self.state
            .acquire(&INPUT, AcquisitionOutcome::Acquired(name))
            .unwrap();
        let token = self.state.use_binding(name).unwrap();
        assert!(self.live.iter().all(|(_, other)| *other != token));
        self.live.push((name, token));
    }

    fn close(&mut self, name: &str) -> Result<(), Error> {
        let &(expected, identity) = self.live.last().ok_or(Error::Unavailable)?;
        if name != expected || self.state.use_binding(name)? != identity {
            return Err(Error::Unavailable);
        }
        self.state.consume(name, INPUT.kind)?;
        self.live.pop();
        for &(peer, token) in &self.live {
            assert_eq!(self.state.use_binding(peer)?, token);
        }
        Ok(())
    }

    fn finish(mut self, order: &[&str]) {
        for name in order {
            // Either returned close result consumes exactly one owner.
            self.close(name).unwrap();
            assert_eq!(
                self.state.consume(name, INPUT.kind),
                Err(Error::Unavailable)
            );
        }
        self.state.exit_scope().unwrap();
    }
}

#[test]
fn reject_skipped_or_reordered_close() {
    let mut path = Path::start();
    path.acquired("listener");
    path.acquired("client");
    assert_eq!(path.close("listener"), Err(Error::Unavailable));
    assert_eq!(path.close("server"), Err(Error::Unavailable));
    path.close("client").unwrap();
    assert!(matches!(
        path.state.exit_scope(),
        Err(Error::OutstandingOwners(_))
    ));
    path.finish(&["listener"]);
}
