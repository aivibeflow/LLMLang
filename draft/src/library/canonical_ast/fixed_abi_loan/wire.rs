//! Comparison decoder for a derived fixed exclusive output operand.
//! A successful check establishes correspondence with previously resolved
//! call and layout facts. It conveys no authorization or provider semantics.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Schema {
    #[serde(rename = "llmlang-fixed-exclusive-abi-output/v1")]
    V1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum TargetAbi {
    #[serde(rename = "linux-x86_64-lp64-syscall")]
    LinuxX86_64Lp64Syscall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Register {
    Rdi,
    Rsi,
    Rdx,
    R10,
    R8,
    R9,
}

impl TargetAbi {
    pub(super) fn argument_register(self, index: usize) -> Option<Register> {
        use Register::{Rdi, Rdx, Rsi, R10, R8, R9};
        match self {
            Self::LinuxX86_64Lp64Syscall => [Rdi, Rsi, Rdx, R10, R8, R9].get(index).copied(),
        }
    }

    fn matches_layout(self, layout: &LayoutPin) -> bool {
        match self {
            Self::LinuxX86_64Lp64Syscall => {
                layout.abi == "linux-x86_64-sysv" && layout.version == 1
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CallPin {
    pub caller_body_hash: String,
    pub call_site: u32,
    pub wrapper_implementation_hash: String,
    pub wrapper_contract_hash: String,
    pub primitive_implementation_hash: String,
    pub primitive_interface_hash: String,
    pub primitive_provider_inputs_hash: String,
    pub primitive_obligation_hash: String,
}

impl CallPin {
    fn valid(&self) -> bool {
        [
            &self.caller_body_hash,
            &self.wrapper_implementation_hash,
            &self.wrapper_contract_hash,
            &self.primitive_implementation_hash,
            &self.primitive_interface_hash,
            &self.primitive_provider_inputs_hash,
            &self.primitive_obligation_hash,
        ]
        .into_iter()
        .all(|digest| is_digest(digest))
    }
}

fn is_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LayoutPin {
    pub abi: String,
    pub version: u64,
    pub layout_hash: String,
    pub size_bytes: u64,
    pub alignment_bytes: u64,
}

impl LayoutPin {
    fn valid(&self) -> bool {
        (1..=i64::MAX as u64).contains(&self.size_bytes)
            && self.alignment_bytes.is_power_of_two()
            && self.size_bytes % self.alignment_bytes == 0
            && is_digest(&self.layout_hash)
    }
}

/// Constructed from the checked exact target and ordered raw-argument plan.
pub(super) struct SelectedCall<'a> {
    pub pin: &'a CallPin,
    pub target: TargetAbi,
    pub syscall_number: u16,
    pub arguments: [SelectedArgument<'a>; 6],
}

/// Classification of the selected ABI word. A length-dependent slice, a
/// scalar word and zero padding are all distinct from the fixed output loan.
#[derive(Clone, Copy)]
pub(super) enum SelectedArgument<'a> {
    Other,
    FixedExclusiveOutput {
        parameter: u32,
        layout: &'a LayoutPin,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Requirement {
    schema: Schema,
    call: CallPin,
    target: TargetAbi,
    syscall_number: u16,
    raw_argument: u8,
    parameter: u32,
    layout: LayoutPin,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct CandidateOperand {
    pub register: Register,
    pub parameter: u32,
    pub minimum_writable_bytes: u64,
    pub required_alignment_bytes: u64,
}

impl Requirement {
    /// Replay claim geometry against the exact selected positional ABI plan.
    pub(super) fn check(
        &self,
        selected: &SelectedCall<'_>,
    ) -> Result<CandidateOperand, &'static str> {
        if !self.call.valid()
            || &self.call != selected.pin
            || self.target != selected.target
            || self.syscall_number != selected.syscall_number
        {
            return Err("fixed ABI output does not match the selected call");
        }
        let argument = usize::from(self.raw_argument);
        let register = selected
            .target
            .argument_register(argument)
            .ok_or("invalid raw ABI argument")?;
        let SelectedArgument::FixedExclusiveOutput { parameter, layout } =
            selected.arguments[argument]
        else {
            return Err("selected ABI argument is not a fixed exclusive output");
        };
        if self.parameter != parameter
            || &self.layout != layout
            || !layout.valid()
            || !self.target.matches_layout(layout)
        {
            return Err("fixed ABI output differs from the selected argument or target layout");
        }
        Ok(CandidateOperand {
            register,
            parameter,
            minimum_writable_bytes: layout.size_bytes,
            required_alignment_bytes: layout.alignment_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn pins() -> (CallPin, LayoutPin) {
        (
            CallPin {
                caller_body_hash: "01".repeat(32),
                call_site: 3,
                wrapper_implementation_hash: "02".repeat(32),
                wrapper_contract_hash: "03".repeat(32),
                primitive_implementation_hash: "04".repeat(32),
                primitive_interface_hash: "05".repeat(32),
                primitive_provider_inputs_hash: "06".repeat(32),
                primitive_obligation_hash: "07".repeat(32),
            },
            LayoutPin {
                abi: "linux-x86_64-sysv".into(),
                version: 1,
                layout_hash: "08".repeat(32),
                size_bytes: 144,
                alignment_bytes: 8,
            },
        )
    }

    fn wire(call: &CallPin, layout: &LayoutPin, syscall_number: u16, raw_argument: u8) -> Value {
        json!({
            "schema": "llmlang-fixed-exclusive-abi-output/v1",
            "call": call, "target": "linux-x86_64-lp64-syscall",
            "syscall_number": syscall_number, "raw_argument": raw_argument,
            "parameter": 1, "layout": layout
        })
    }

    fn selected<'a>(
        call: &'a CallPin,
        layout: &'a LayoutPin,
        syscall_number: u16,
        raw_argument: usize,
    ) -> SelectedCall<'a> {
        let mut arguments = [SelectedArgument::Other; 6];
        arguments[raw_argument] = SelectedArgument::FixedExclusiveOutput {
            parameter: 1,
            layout,
        };
        SelectedCall {
            pin: call,
            target: TargetAbi::LinuxX86_64Lp64Syscall,
            syscall_number,
            arguments,
        }
    }

    #[test]
    fn fstat_geometry_carries_no_count_word() {
        let (call, layout) = pins();
        let typed: Requirement = serde_json::from_value(wire(&call, &layout, 5, 1)).unwrap();
        assert_eq!(
            typed.check(&selected(&call, &layout, 5, 1)).unwrap(),
            CandidateOperand {
                register: Register::Rsi,
                parameter: 1,
                minimum_writable_bytes: 144,
                required_alignment_bytes: 8,
            }
        );
        assert!(typed.check(&selected(&call, &layout, 5, 2)).is_err());
        assert!(typed.check(&selected(&call, &layout, 4, 1)).is_err());
    }

    #[test]
    fn a_general_output_uses_the_selected_architecture_register_order() {
        let (call, mut layout) = pins();
        layout.size_bytes = 24;
        layout.alignment_bytes = 4;
        for (argument, register) in [
            Register::Rdi,
            Register::Rsi,
            Register::Rdx,
            Register::R10,
            Register::R8,
            Register::R9,
        ]
        .into_iter()
        .enumerate()
        {
            let packet = wire(&call, &layout, u16::MAX, argument as u8);
            let typed: Requirement = serde_json::from_value(packet.clone()).unwrap();
            assert_eq!(serde_json::to_value(&typed).unwrap(), packet);
            assert_eq!(
                typed
                    .check(&selected(&call, &layout, u16::MAX, argument))
                    .unwrap(),
                CandidateOperand {
                    register,
                    parameter: 1,
                    minimum_writable_bytes: 24,
                    required_alignment_bytes: 4,
                }
            );
        }
    }

    #[test]
    fn unsupported_schema_and_return_to_dynamic_count_refuse() {
        let (call, layout) = pins();
        let original = wire(&call, &layout, 5, 1);
        for (field, value) in [
            ("schema", json!("llmlang-fixed-exclusive-abi-output/v2")),
            ("target", json!("linux-i386-syscall")),
            ("extent_operand", json!(3)),
            ("register", json!("rsi")),
            ("offset_bytes", json!(0)),
            ("role", json!("shared")),
        ] {
            let mut changed = original.clone();
            changed[field] = value;
            assert!(
                serde_json::from_value::<Requirement>(changed).is_err(),
                "{field}"
            );
        }
        let duplicate = serde_json::to_string(&original).unwrap().replacen(
            "\"raw_argument\":1",
            "\"raw_argument\":1,\"raw_argument\":1",
            1,
        );
        assert!(serde_json::from_str::<Requirement>(&duplicate).is_err());
    }

    #[test]
    fn exact_call_and_layout_mismatch_refuse() {
        let (call, layout) = pins();
        let selected = selected(&call, &layout, 5, 1);
        let original = wire(&call, &layout, 5, 1);
        for (path, replacement) in [
            ("/call/call_site", json!(2)),
            ("/call/caller_body_hash", json!("09".repeat(32))),
            ("/call/wrapper_implementation_hash", json!("0a".repeat(32))),
            ("/call/wrapper_contract_hash", json!("0b".repeat(32))),
            ("/call/primitive_interface_hash", json!("0c".repeat(32))),
            (
                "/call/primitive_implementation_hash",
                json!("0d".repeat(32)),
            ),
            (
                "/call/primitive_provider_inputs_hash",
                json!("0e".repeat(32)),
            ),
            ("/call/primitive_obligation_hash", json!("0f".repeat(32))),
            ("/layout/abi", json!("linux-aarch64")),
            ("/layout/version", json!(2)),
            ("/layout/layout_hash", json!("10".repeat(32))),
            ("/layout/size_bytes", json!(143)),
            ("/layout/alignment_bytes", json!(4)),
            ("/raw_argument", json!(6)),
            ("/syscall_number", json!(4)),
            ("/parameter", json!(0)),
        ] {
            let mut changed = original.clone();
            *changed.pointer_mut(path).unwrap() = replacement;
            let decoded: Requirement = serde_json::from_value(changed).unwrap();
            assert!(decoded.check(&selected).is_err(), "{path}");
        }
    }

    #[test]
    fn self_consistent_invalid_resolved_layouts_refuse() {
        let (call, original) = pins();
        for (size, alignment, version, abi) in [
            (0, 8, 1, "linux-x86_64-sysv"),
            (144, 0, 1, "linux-x86_64-sysv"),
            (144, 3, 1, "linux-x86_64-sysv"),
            (143, 8, 1, "linux-x86_64-sysv"),
            (i64::MAX as u64 + 1, 8, 1, "linux-x86_64-sysv"),
            (144, 8, 2, "linux-x86_64-sysv"),
            (144, 8, 1, "macos-aarch64"),
        ] {
            let layout = LayoutPin {
                size_bytes: size,
                alignment_bytes: alignment,
                version,
                abi: abi.into(),
                ..original.clone()
            };
            let typed: Requirement = serde_json::from_value(wire(&call, &layout, 5, 1)).unwrap();
            assert!(typed.check(&selected(&call, &layout, 5, 1)).is_err());
        }
    }
}
