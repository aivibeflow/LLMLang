//! Synchronous verification and build requests can check many selected
//! providers. Share only a successful managed /version observation within
//! one request. Never carry it into the next verify, commit or build.
use serde_json::Value;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;

#[derive(Default)]
struct Request {
    scope: Option<(ProofInputs, String)>,
}

thread_local! {
    static CURRENT: RefCell<Option<Request>> = const { RefCell::new(None) };
}

pub(crate) struct Scope(Option<Request>, PhantomData<Rc<()>>);

impl Scope {
    pub(crate) fn start() -> Self {
        Self(CURRENT.replace(Some(Request::default())), PhantomData)
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        CURRENT.replace(self.0.take());
    }
}

// A fresh provider still resolves and probes its current tools and
// environment. Compare native bytes without expanding each byte into
// a JSON number. The tuple preserves the original v2 array preimage.
#[derive(PartialEq)]
pub(super) struct ProofInputs {
    pub server: Value,
    pub tools: Value,
    pub environment: Vec<(Vec<u8>, Vec<u8>)>,
}

pub(super) fn proof_scope(inputs: ProofInputs) -> Option<String> {
    CURRENT.with_borrow_mut(|request| {
        if let Some((previous, digest)) = request.as_ref().and_then(|r| r.scope.as_ref()) {
            if previous == &inputs {
                crate::ci_trace::backend(|b| b.fingerprint_reused += 1);
                return Some(digest.clone());
            }
        }
        crate::ci_trace::backend(|b| b.fingerprint_derived += 1);
        let digest = crate::hash(&(
            "llmlang-rust-boogie-proof/v2", &inputs.server,
            std::env::consts::ARCH, std::env::consts::OS, &inputs.tools,
            super::TIMEOUT_SECONDS, &inputs.environment,
        )).ok()?;
        if let Some(request) = request {
            request.scope = Some((inputs, digest.clone()));
        }
        Some(digest)
    })
}
