//! The versioned native ABI identities and the word layouts they declare.

use super::TargetAbiProfile;
use crate::c_abi::{import_target, LINUX_X86_64_C_ABI, MACOS_AARCH64_C_ABI};
use crate::{invalid, Result};

/// Supported integer widths declared by an ABI profile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AbiWordWidth {
    Bits32,
    Bits64,
}

impl AbiWordWidth {
    pub fn bits(self) -> u32 {
        match self {
            Self::Bits32 => 32,
            Self::Bits64 => 64,
        }
    }
}

/// Representation of one ABI word integer. Signedness does not affect its layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AbiWordLayout {
    pub width: AbiWordWidth,
    pub alignment_bytes: u32,
}

impl AbiWordLayout {
    pub fn size_bytes(self) -> u32 {
        self.width.bits() / 8
    }
}

struct AbiProfileSpec {
    abi: &'static str,
    version: u64,
    selected_for_native: bool,
    word: Option<AbiWordLayout>,
}

const ABI_PROFILES: &[AbiProfileSpec] = &[
    AbiProfileSpec {
        abi: LINUX_X86_64_C_ABI,
        version: 1,
        selected_for_native: true,
        word: Some(AbiWordLayout {
            width: AbiWordWidth::Bits64,
            alignment_bytes: 8,
        }),
    },
    AbiProfileSpec {
        abi: MACOS_AARCH64_C_ABI,
        version: 1,
        selected_for_native: true,
        // Apple arm64 LP64. Resolve ABI integers independently from
        // pointers and from the outgoing variadic argument slot size.
        word: Some(AbiWordLayout {
            width: AbiWordWidth::Bits64,
            alignment_bytes: 8,
        }),
    },
    AbiProfileSpec {
        // Pure scalar cross-builds only. C import support is independent.
        abi: "linux-i686-sysv",
        version: 1,
        selected_for_native: false,
        word: Some(AbiWordLayout {
            width: AbiWordWidth::Bits32,
            alignment_bytes: 4,
        }),
    },
];

impl TargetAbiProfile {
    /// Resolve the profile explicitly selected by the ordinary native target.
    pub fn for_native_target(target: (&str, &str)) -> Result<Self> {
        let mut matches = ABI_PROFILES.iter().filter(|profile| {
            profile.selected_for_native && import_target(profile.abi).ok() == Some(target)
        });
        let (Some(profile), None) = (matches.next(), matches.next()) else {
            return Err(invalid(
                "native target has no unique registered ABI profile",
            ));
        };
        Ok(Self {
            abi: profile.abi.into(),
            version: profile.version,
        })
    }

    /// Word-only builds do not imply a supported foreign calling convention.
    pub fn for_word_target(target: (&str, &str)) -> Result<Self> {
        let profile = match target {
            ("i686", "linux") => Self { abi: "linux-i686-sysv".into(), version: 1 },
            // Layout metadata alone cannot enable a new proof/lowering target.
            ("x86_64", "linux") => Self::for_native_target(target)?,
            _ => return Err(invalid("unsupported word verification target")),
        };
        profile.word_layout()?;
        Ok(profile)
    }

    /// Resolve word geometry from the exact profile identity, never the host.
    pub fn word_layout(&self) -> Result<AbiWordLayout> {
        ABI_PROFILES
            .iter()
            .find(|profile| profile.abi == self.abi && profile.version == self.version)
            .and_then(|profile| profile.word)
            .ok_or_else(|| invalid("target ABI has no supported word integer width"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normal_target_selection_preserves_identity_and_checks_word_support() {
        let native = TargetAbiProfile::for_native_target(("x86_64", "linux")).unwrap();
        assert_eq!(
            json!(native),
            json!({"abi": LINUX_X86_64_C_ABI, "version": 1})
        );
        let layout = native.word_layout().unwrap();
        assert_eq!(
            (
                layout.width.bits(),
                layout.size_bytes(),
                layout.alignment_bytes
            ),
            (64, 8, 8)
        );

        let detached = TargetAbiProfile {
            abi: "linux-i686-sysv".into(),
            version: 1,
        };
        let layout = detached.word_layout().unwrap();
        assert_eq!(
            (
                layout.width.bits(),
                layout.size_bytes(),
                layout.alignment_bytes
            ),
            (32, 4, 4)
        );

        let mac = TargetAbiProfile::for_native_target(("aarch64", "macos")).unwrap();
        assert_eq!(
            json!(mac),
            json!({"abi": MACOS_AARCH64_C_ABI, "version": 1})
        );
        let word = mac.word_layout().unwrap();
        assert_eq!((word.width.bits(), word.size_bytes(), word.alignment_bytes), (64, 8, 8));
        assert!(TargetAbiProfile::for_word_target(("aarch64", "macos")).is_err());
        assert!(TargetAbiProfile { version: 2, ..mac }.word_layout().is_err());
        for target in [("i686", "linux"), ("x86_64", "macos"), ("x86_64", "")] {
            assert!(TargetAbiProfile::for_native_target(target).is_err());
        }
        let wrong_version = TargetAbiProfile {
            version: 2,
            ..native
        };
        assert!(wrong_version.word_layout().is_err());
        assert!(serde_json::from_value::<TargetAbiProfile>(
            json!({"abi": LINUX_X86_64_C_ABI, "version": 1, "word_bits": 128})
        )
        .is_err());
    }
}
