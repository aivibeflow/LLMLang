//! ADR-080 named integers and selected ABI conversion evidence.

use crate::{
    invalid,
    structure_layout::{AbiWordWidth as Width, TargetAbiProfile},
    Result,
};
use serde::{Deserialize, Serialize};

#[cfg(test)]
const LINUX_I686_SYSV: &str = "linux-i686-sysv";

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
enum WordInteger {
    IWord,
    UWord,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct WordInputs {
    integer: WordInteger,
    target_abi_profile: TargetAbiProfile,
    word_bits: u32,
    size_bytes: u32,
    alignment_bytes: u32,
}

#[derive(Debug, Eq, PartialEq)]
struct ResolvedWord {
    inputs: WordInputs,
    width: Width,
}

impl WordInteger {
    /// Resolve the exact ABI registry entry before asking for a layout or bound.
    fn resolve(self, abi: &TargetAbiProfile) -> Result<ResolvedWord> {
        let layout = abi.word_layout()?;
        let width = layout.width;
        let word_bits = width.bits();
        Ok(ResolvedWord {
            inputs: WordInputs {
                integer: self,
                target_abi_profile: abi.clone(),
                word_bits,
                size_bytes: layout.size_bytes(),
                alignment_bytes: layout.alignment_bytes,
            },
            width,
        })
    }

    /// Compare retained inputs with a fresh lookup under the current selection.
    fn replay(self, abi: &TargetAbiProfile, retained: &WordInputs) -> Result<ResolvedWord> {
        let resolved = self.resolve(abi)?;
        if resolved.inputs != *retained {
            return Err(invalid(
                "word integer inputs differ from the selected target ABI",
            ));
        }
        Ok(resolved)
    }
}

impl ResolvedWord {
    fn limits(&self) -> (i128, i128) {
        let bits = self.width.bits();
        match self.inputs.integer {
            WordInteger::IWord => {
                let half = 1_i128 << (bits - 1);
                (-half, half - 1)
            }
            WordInteger::UWord => (0, (1_i128 << bits) - 1),
        }
    }

    fn rust_type(&self) -> &'static str {
        match (self.inputs.integer, self.width) {
            (WordInteger::IWord, Width::Bits32) => "i32",
            (WordInteger::UWord, Width::Bits32) => "u32",
            (WordInteger::IWord, Width::Bits64) => "i64",
            (WordInteger::UWord, Width::Bits64) => "u64",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LINUX_X86_64_C_ABI;
    use serde_json::{json, Value};

    fn profile(abi: &str, version: u64) -> TargetAbiProfile {
        TargetAbiProfile {
            abi: abi.into(),
            version,
        }
    }

    #[test]
    fn named_types_and_fixed_layouts_are_distinct() {
        assert_eq!(json!(WordInteger::IWord), json!("IWord"));
        assert_eq!(json!(WordInteger::UWord), json!("UWord"));
        let fixed_size = crate::canonical_ast::ScalarType::Usize;
        assert_eq!(json!(fixed_size), json!("usize"));
        assert!(fixed_size.validate_integer("18446744073709551615").is_ok());
        assert!(fixed_size.validate_integer("18446744073709551616").is_err());
        for rejected in [
            "I32", "I64", "U32", "U64", "USize", "Usize", "iword", "uword",
        ] {
            assert!(serde_json::from_value::<WordInteger>(json!(rejected)).is_err());
        }
        for (abi, word_bits, size, signed, unsigned, signed_limits, unsigned_max) in [
            (
                LINUX_I686_SYSV,
                32,
                4,
                "i32",
                "u32",
                (-2_147_483_648, 2_147_483_647),
                4_294_967_295,
            ),
            (
                LINUX_X86_64_C_ABI,
                64,
                8,
                "i64",
                "u64",
                (-9_223_372_036_854_775_808, 9_223_372_036_854_775_807),
                18_446_744_073_709_551_615,
            ),
        ] {
            let abi = profile(abi, 1);
            // Preserve the versioned structure binding preimage.
            assert_eq!(json!(abi), json!({"abi":abi.abi,"version":1}));
            let left = WordInteger::IWord.resolve(&abi).unwrap();
            let right = WordInteger::UWord.resolve(&abi).unwrap();
            for resolved in [&left, &right] {
                assert_eq!(
                    (
                        resolved.inputs.word_bits,
                        resolved.inputs.size_bytes,
                        resolved.inputs.alignment_bytes
                    ),
                    (word_bits, size, size)
                );
            }
            assert_eq!(left.limits(), signed_limits);
            assert_eq!(right.limits(), (0, unsigned_max));
            assert_eq!(left.rust_type(), signed);
            assert_eq!(right.rust_type(), unsigned);
        }
    }

    #[test]
    fn ordinary_scalar_admission_preserves_signature_carriers() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = crate::Package::empty(manifest)
            .as_unified_profile()
            .unwrap();
        let mut hashes = std::collections::BTreeSet::new();
        for name in ["IWord", "UWord", "I32", "U32", "I64", "U64", "USize"] {
            let text = format!("() -> {name}");
            let signature = crate::parse_function_signature(&package.manifest, &text).unwrap();
            assert_eq!(signature.typed["result"], name);
            let hash = package.stage_function_signature(&signature.typed).unwrap();
            let restored =
                crate::resolve_function_signature(&package.manifest, &hash, &text).unwrap();
            assert!(hashes.insert(hash));
            if matches!(name, "IWord" | "UWord") {
                assert!(restored.clone().into_scalar().is_err());
                assert!(restored.into_unified_scalar().is_ok());
                assert!(crate::canonical_ast::parse_body_type_annotation(name).is_ok());
            } else {
                assert!(restored.into_unified_scalar().is_ok());
            }
        }
    }

    #[test]
    fn replay_requires_the_same_name_abi_version_width_and_geometry() {
        let selected = profile(LINUX_X86_64_C_ABI, 1);
        let retained = WordInteger::IWord.resolve(&selected).unwrap();
        let encoded = json!(retained.inputs);
        assert_eq!(
            WordInteger::IWord
                .replay(&selected, &serde_json::from_value(encoded.clone()).unwrap())
                .unwrap(),
            retained,
        );
        assert!(WordInteger::UWord
            .replay(&selected, &retained.inputs)
            .is_err());
        assert!(WordInteger::IWord
            .replay(&profile(LINUX_I686_SYSV, 1), &retained.inputs)
            .is_err());
        for abi in [
            profile(LINUX_X86_64_C_ABI, 2),
            profile("x86_64", 1),
            profile("future-abi", 1),
        ] {
            assert!(WordInteger::IWord.resolve(&abi).is_err());
        }
        for value in [json!(0), json!(16), json!(32), json!(128), Value::Null] {
            let mut changed = encoded.clone();
            changed["word_bits"] = value;
            if let Ok(changed) = serde_json::from_value(changed) {
                assert!(WordInteger::IWord.replay(&selected, &changed).is_err());
            }
        }
        let mut missing = encoded.clone();
        missing.as_object_mut().unwrap().remove("word_bits");
        assert!(serde_json::from_value::<WordInputs>(missing).is_err());
        let mut changed = encoded;
        changed["alignment_bytes"] = json!(4);
        assert!(WordInteger::IWord
            .replay(&selected, &serde_json::from_value(changed).unwrap())
            .is_err());
    }
}

#[cfg(test)]
mod leaf;
mod ordinary;
pub use ordinary::*;

/// Only the active edition admits these conversion spellings.
pub fn conversion_tag(name: &str) -> Option<&'static str> {
    match name {
        "IWord" => Some("iword"),
        "UWord" => Some("uword"),
        "USize" => Some("usize"),
        _ => crate::scalar_integer_kind(name),
    }
}

/// Select a storage/solver type only at a checked record boundary. Canonical
/// declarations and expression types retain the original word names.
pub fn record_scalar(abi: &TargetAbiProfile, kind: &str) -> Result<&'static str> {
    let word = match kind {
        "IWord" => WordInteger::IWord,
        "UWord" => WordInteger::UWord,
        _ => return Err(invalid("expected named word field")),
    };
    Ok(match word.resolve(abi)?.rust_type() {
        "i32" => "I32",
        "u32" => "U32",
        "i64" => "I64",
        "u64" => "U64",
        _ => return Err(invalid("unsupported ABI word storage")),
    })
}
