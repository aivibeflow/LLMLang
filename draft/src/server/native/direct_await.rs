//! Occurrence identity for the sole expression of an exact direct-await wrapper.

pub(super) struct WrapperOccurrence {
    caller: String,
    target: (String, String),
    pins: (String, String),
}

impl WrapperOccurrence {
    pub(super) fn new(caller: &str, target: (&str, &str), pins: (String, String)) -> Self {
        Self {
            caller: caller.into(),
            target: (target.0.into(), target.1.into()),
            pins,
        }
    }

    pub(super) fn matches(
        &self,
        caller: &str,
        target: (&str, &str),
        pins: Option<&(String, String)>,
    ) -> bool {
        self.caller == caller
            && (self.target.0.as_str(), self.target.1.as_str()) == target
            && pins == Some(&self.pins)
    }
}

#[cfg(test)]
mod tests {
    use super::WrapperOccurrence;

    #[test]
    fn direct_await_is_scoped_to_its_caller_target_and_exact_pins() {
        let pins = ("a".repeat(64), "b".repeat(64));
        let target = ("x86_64", "linux");
        let caller = "c".repeat(64);
        let occurrence = WrapperOccurrence::new(&caller, target, pins.clone());
        assert!(occurrence.matches(&caller, target, Some(&pins)));
        assert!(!occurrence.matches(&"d".repeat(64), target, Some(&pins)));
        assert!(!occurrence.matches(&caller, ("aarch64", "macos"), Some(&pins)));
        assert!(!occurrence.matches(&caller, target, None));
        assert!(!occurrence.matches(&caller, target, Some(&("d".repeat(64), pins.1))));
        assert!(!occurrence.matches(&caller, target, Some(&(pins.0, "d".repeat(64)))));
    }
}
