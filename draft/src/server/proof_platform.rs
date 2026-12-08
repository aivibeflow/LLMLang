//! Admission of platform facts consumed by a function-body proof.

use super::{json, native, validation, Package, Result, Value};
use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
pub(super) enum Fact {
    LinuxX86_64RecordLayout,
    LinuxX86_64Syscall,
    MacosAarch64DescriptorRead,
    LinuxX86_64ErrnoStorage,
    LinuxX86_64GuardedFloating,
}

impl Fact {
    fn name(self) -> &'static str {
        match self {
            Self::LinuxX86_64RecordLayout => "Linux x86-64 System V record layout",
            Self::LinuxX86_64Syscall => "Linux x86-64 syscall semantics",
            Self::MacosAarch64DescriptorRead => "macOS aarch64 descriptor read semantics",
            Self::LinuxX86_64ErrnoStorage => "Linux x86-64 native errno storage",
            Self::LinuxX86_64GuardedFloating => {
                "Linux x86-64 guarded floating-point provider semantics"
            }
        }
    }

    fn applies_to(self, target: native::Target<'_>) -> bool {
        match self {
            Self::LinuxX86_64RecordLayout
            | Self::LinuxX86_64Syscall
            | Self::LinuxX86_64ErrnoStorage
            | Self::LinuxX86_64GuardedFloating => target == native::LINUX_X86_64,
            Self::MacosAarch64DescriptorRead => target == native::MACOS_AARCH64,
        }
    }

    pub fn gap(self, scope: native::Target<'_>) -> Option<String> {
        if !llmlang_spg::valid_binding_target(scope.0, scope.1) {
            return Some("body proof has an unregistered platform scope".into());
        }
        let uncovered = llmlang_spg::BUILD_TARGETS
            .iter()
            .copied()
            .find(|&target| llmlang_spg::target_matches(scope, target) && !self.applies_to(target));
        uncovered.map(|(arch, os)| format!(
            "body proof requires {} but declared scope (arch={:?}, os={:?}) also permits {arch}-{os}",
            self.name(), scope.0, scope.1,
        ))
    }
}

pub(super) struct Premise {
    pub implementation: String,
    pub contract: String,
    pub fact: Fact,
}

impl Premise {
    pub fn from_check(implementation: &str, check: &Value, fact: Fact) -> Option<Self> {
        match check["kind"].as_str()? {
            "body_conformance" | "callee_precondition" => Some(Self {
                implementation: implementation.into(),
                contract: check["contract_hash"].as_str()?.into(),
                fact,
            }),
            _ => None,
        }
    }

    pub fn refusal(&self, package: &Package) -> Result<Option<Value>> {
        let row = &package.tables["functions"][&self.implementation];
        let scope = llmlang_spg::target_scope(row).map_err(validation)?;
        Ok(self.fact.gap(scope).map(|reason| {
            json!({
                "kind": "platform_premise", "implementation_hash": self.implementation,
                "contract_hash": self.contract, "status": "UNSUPPORTED",
                "declared_scope": {"arch": scope.0, "os": scope.1},
                "platform_premise": self.fact, "reason": reason,
            })
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_only_and_arch_only_scopes_do_not_establish_the_sysv_record_layout() {
        let fact = Fact::LinuxX86_64RecordLayout;
        for scope in [
            ("", ""),
            ("", "linux"),
            ("x86_64", ""),
            ("aarch64", "linux"),
        ] {
            assert!(fact.gap(scope).is_some(), "{scope:?}");
        }
        assert!(fact.gap(native::LINUX_X86_64).is_none());
    }
}
