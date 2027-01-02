//! Linux x86-64 outcome constraints for ADR-059. These declarations
//! restrict approved records. They cannot grant a contract or a binding.
use super::{ContinuationProfile, ControlMode, Family, Outcome, ResourcePolicy, CONTINUATIONS};
use llmlang_spg::canonical_ast::scoped_syscall::operation_policies;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule<'a> {
    Value,
    Bytes,
    Commands(&'a str),
    Context(ControlMode),
    ReplaceImage,
    Fork,
    ErrorOnly,
    NoReturn,
    Dedicated(ContinuationProfile),
}

type Declaration<'a> = (u16, &'a str, Rule<'a>);

// Additional target constraints on the raw ABI beyond the scoped operations.
const RAW: &[Declaration<'static>] = {
    use ControlMode::*;
    use Rule::*;
    &[
        (16, "ioctl", Commands("cmd")),
        (34, "pause", ErrorOnly),
        (56, "clone", Context(CloneWithStackAndTlsConstraints)),
        (57, "fork", Fork),
        (59, "execve", ReplaceImage),
        (60, "exit", NoReturn),
        (101, "ptrace", Commands("request")),
        (130, "rt_sigsuspend", ErrorOnly),
        (157, "prctl", Commands("option")),
        (158, "arch_prctl", Commands("option")),
        (169, "reboot", Context(SystemOrNamespaceReboot)),
        (202, "futex", Commands("op")),
        (219, "restart_syscall", Context(KernelRestartBlock)),
        (231, "exit_group", NoReturn),
        (250, "keyctl", Commands("option")),
        (317, "seccomp", Commands("op")),
        (321, "bpf", Commands("cmd")),
        (322, "execveat", ReplaceImage),
        (324, "membarrier", Commands("cmd")),
        (427, "io_uring_register", Commands("opcode")),
        (435, "clone3", Context(CloneWithStackAndTlsConstraints)),
    ]
};

fn declarations() -> impl Iterator<Item = Declaration<'static>> {
    let scoped = operation_policies().map(|(number, role, family, policy)| {
        let rule = match (family, policy) {
            (_, Some(ResourcePolicy::DuplicateByCommand)) => Rule::Commands("cmd"),
            (Family::Transfer, _) => Rule::Bytes,
            _ => Rule::Value,
        };
        (number, role, rule)
    });
    let dedicated = CONTINUATIONS.iter().map(|&p| (p.number, p.name, Rule::Dedicated(p)));
    scoped.chain(dedicated).chain(RAW.iter().copied())
}

impl Rule<'_> {
    fn matches<'a>(self, role: &str, number: u16, rules: impl Iterator<Item = Declaration<'a>>) -> bool {
        // A partial match is a conflict, even for a plain returning call.
        let mut candidates = rules.filter(|&(n, name, _)| number == n || role == name);
        match candidates.next() {
            Some((n, name, rule)) => {
                n == number && name == role && self == rule && candidates.next().is_none()
            }
            // Other ordinary raw operations get their range or buffer model
            // from the independently approved catalog and signature checks.
            None => !role.is_empty() && matches!(self, Self::Value | Self::Bytes),
        }
    }
}

impl Outcome {
    pub(super) fn matches_operation(&self, role: &str, number: u16) -> bool {
        let rule = match self {
            Self::ValueRange { .. } => Rule::Value,
            Self::ByteCount { .. } => Rule::Bytes,
            Self::ProfiledCommands { selector, .. } => Rule::Commands(selector),
            Self::ContextualControl { mode } => Rule::Context(*mode),
            Self::ReplaceProcessImage => Rule::ReplaceImage,
            Self::ForkContinuations => Rule::Fork,
            Self::ErrorOnly { .. } => Rule::ErrorOnly,
            Self::NoNormalReturn => Rule::NoReturn,
            Self::DedicatedContinuation { mode, .. } => Rule::Dedicated(mode.profile()),
        };
        rule.matches(role, number, declarations())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Rule::*;

    #[test]
    fn operation_and_number_must_resolve_to_one_compatible_declaration() {
        let fresh = (830, "dispatch", Commands("action"));
        let rules = || declarations().chain([fresh]);
        assert!(Commands("action").matches("dispatch", 830, rules()));
        assert!(!Commands("cmd").matches("dispatch", 830, rules()));
        for (number, role) in [(830, "dispatch"), (830, "foreign"), (831, "dispatch")] {
            assert!(!Value.matches(role, number, rules()));
            assert!(!Bytes.matches(role, number, rules()));
        }
        for collision in [fresh, (830, "another", Value), (833, "dispatch", Bytes)] {
            assert!(!fresh.2.matches("dispatch", 830, rules().chain([collision])));
        }
        assert!(Value.matches("separate", 832, rules()));
        assert!(!Fork.matches("separate", 832, rules()));
    }

    #[test]
    fn target_rules_distinguish_effects_even_for_the_same_word_result() {
        for (number, role, rule) in declarations() {
            assert!(rule.matches(role, number, declarations()));
        }
        assert!(Commands("cmd").matches("fcntl", 72, declarations()));
        assert!(!Commands("cmd").matches("ptrace", 101, declarations()));
        assert!(!Value.matches("vfork", 58, declarations()));
        assert!(!Value.matches("read", 0, declarations()));
        assert!(!Bytes.matches("close", 3, declarations()));
        assert!(!Outcome::NoNormalReturn.matches_operation("exit", 231));
        assert!(Outcome::NoNormalReturn.matches_operation("exit_group", 231));
        assert!(!Outcome::ForkContinuations.matches_operation("execve", 59));
        assert!(!Context(ControlMode::KernelRestartBlock).matches("clone", 56, declarations()));
    }
}
