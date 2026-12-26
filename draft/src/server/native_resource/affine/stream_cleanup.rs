//! Comparison only. Check settlement given one hypothetical owner per
//! successful acquisition. This never derives a capability from an fd.
use super::{AcquisitionOutcome, AdmittedAcquisition, Checker, Error, Resource};
use llmlang_spg::structure::ReceiverMode;
use serde_json::{json, Value};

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

    fn borrowed(&mut self, name: &str) {
        self.state.enter_scope();
        self.state
            .borrow(name, "arg", ReceiverMode::Shared)
            .unwrap();
        assert_eq!(self.state.use_binding("arg"), self.state.use_binding(name));
        assert_eq!(
            self.state.consume(name, INPUT.kind),
            Err(Error::ConflictingLoan)
        );
        self.state.exit_scope().unwrap();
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

pub(crate) fn copy(body: &Value) {
    assert_eq!(
        body["acquisition"]["output"]["failure"],
        json!(["close_input_discard_result", "return_signed_output_error"])
    );
    assert_eq!(body["cleanup"]["order"], json!(["output", "input"]));
    // No opens (including conversion failure), second open failed, or both
    // succeeded. Transfer errors take the same cleanup edge as EOF.
    Path::start().finish(&[]);
    let mut first = Path::start();
    first.acquired("input");
    first.finish(&["input"]);
    let mut both = Path::start();
    both.acquired("input");
    both.acquired("output");
    both.borrowed("input");
    both.borrowed("output");
    both.finish(&["output", "input"]);
}

pub(crate) fn tcp(body: &Value) {
    let setup = body["setup"].as_array().unwrap();
    assert_eq!(setup.len(), 6);
    assert_eq!(body["setup_negative"], "exit_exchange");
    assert_eq!(
        body["cleanup"]["ordered_descriptors"],
        json!(["nonnegative_server", "nonnegative_client", "listener"])
    );
    assert_eq!(body["cleanup"]["always_check_remaining"], true);
    assert_eq!(
        body["descriptor_initialization"]["listener_negative_returns"],
        1
    );
    Path::start().finish(&[]);
    // With a listener, stop at each first failing step or transfer both ways.
    for completed in 0..=setup.len() {
        let mut path = Path::start();
        path.acquired("listener");
        for (i, step) in setup.iter().enumerate() {
            match i {
                0..=2 => path.borrowed("listener"),
                3 => assert_eq!(step["assign_client"]["arguments"], json!([2, 524289, 0])),
                4 => path.borrowed("client"),
                5 => {
                    assert_eq!(
                        step["assign_server"]["inputs"],
                        json!(["listener", null, null])
                    );
                    path.borrowed("listener");
                }
                _ => unreachable!(),
            }
            if i == completed {
                break;
            }
            if i == 3 {
                path.acquired("client");
            }
            if i == 5 {
                path.acquired("server");
            }
        }
        if completed == setup.len() {
            for route in body["transfer"]["routes"].as_array().unwrap() {
                path.borrowed(route[0].as_str().unwrap());
                path.borrowed(route[1].as_str().unwrap());
            }
        }
        let order = ["server", "client", "listener"];
        let start = match completed {
            0..=3 => 2,
            4..=5 => 1,
            _ => 0,
        };
        path.finish(&order[start..]);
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
