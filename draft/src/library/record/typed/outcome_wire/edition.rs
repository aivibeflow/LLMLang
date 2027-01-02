//! Test-only ADR-091 delta. The existing table codec owns every other arm.
//! Structural selection neither registers an edition nor proves an effect.
use super::*;
use crate::{language_version, storage, Manifest, SUPPORTED_LANGUAGE_VERSIONS};

#[derive(Debug, PartialEq, Eq)]
enum Edition {
    Current(WireProfile),
    UnifiedOutcomeEffects,
}

impl Edition {
    fn classify(profile: WireProfile, manifest: &Manifest) -> Result<Self> {
        let version = manifest.language_version.as_str();
        if profile == WireProfile::Unified && !manifest.dependencies.is_empty() {
            return Err(invalid("unified dependencies belong in imports"));
        }
        if version == OUTCOME_EFFECTS_CANDIDATE {
            // Never infer the historical default from an unfamiliar version.
            if profile != WireProfile::Unified
                || manifest.language_component_registry_digest != crate::language_component_registry_digest()
            {
                return Err(invalid("unsupported outcome effect edition pair"));
            }
            return Ok(Self::UnifiedOutcomeEffects);
        }
        language_version::check_manifest(manifest, SUPPORTED_LANGUAGE_VERSIONS)?;
        if profile != WireProfile::Unified && WireProfile::historical(profile.name(), version)? != profile {
            return Err(invalid("profile and edition disagree"));
        }
        Ok(Self::Current(profile))
    }

    // Only select a predicate codec, not the validity of an entire rule.
    // Match both discriminants so a mixed pair cannot use the ordinary arm.
    fn predicate(&self, contract_kind: &str, rule: &Value) -> Result<Option<RulePredicate>> {
        if rule["kind"] != "outcome_effect" && rule["predicate"].get("outcome_effect").is_none() {
            let unified = matches!(self, Self::UnifiedOutcomeEffects | Self::Current(WireProfile::Unified));
            crate::record::check_current_contract_rule(rule, unified)?;
            return rule
                .get("predicate")
                .map(|value| RulePredicate::read(Some(value)))
                .transpose();
        }
        if *self != Self::UnifiedOutcomeEffects || contract_kind != "function" {
            return Err(invalid("outcome_effect requires a candidate function contract"));
        }
        encode(rule).map(Some)
    }
}

fn manifest(version: &str) -> Manifest {
    Manifest {
        language_version: version.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    }
}

#[test]
fn exact_pair_only_and_no_active_registration() {
    let candidate = manifest(OUTCOME_EFFECTS_CANDIDATE);
    let bytes = storage::encode_manifest(&candidate);
    let restored = storage::decode_manifest(&bytes).unwrap();
    assert_eq!(storage::encode_manifest(&restored), bytes);
    assert_eq!(
        Edition::classify(WireProfile::Unified, &restored).unwrap(),
        Edition::UnifiedOutcomeEffects
    );
    assert!(language_version::check_manifest(&restored, &[OUTCOME_EFFECTS_CANDIDATE]).is_err());
    for profile in [WireProfile::V15, WireProfile::V16, WireProfile::V17] {
        assert!(Edition::classify(profile, &restored).is_err());
    }
    for version in ["2.5.8.02.1", "2.5.8.2", "2.5.9.2.1", "2.5.8.2.2", "2.5.8.3.1"] {
        for profile in [WireProfile::Unified, WireProfile::V15] {
            assert!(Edition::classify(profile, &manifest(version)).is_err());
        }
    }
    let mut stale = restored;
    stale.language_component_registry_digest = "0".repeat(64);
    assert!(Edition::classify(WireProfile::Unified, &stale).is_err());
    let mut mixed = candidate;
    mixed.dependencies.insert("dependency".into(), "1".into());
    assert!(Edition::classify(WireProfile::Unified, &mixed).is_err());
}

#[test]
fn append_delta_preserves_existing_rules_and_rejects_mixed_arms() {
    let [ensures, write, unchanged] = append();
    let candidate = Edition::classify(WireProfile::Unified, &manifest(OUTCOME_EFFECTS_CANDIDATE)).unwrap();
    let ordinary = RulePredicate::read(ensures.get("predicate")).unwrap().encode_to_vec();
    let scheduling = json!({"kind":"scheduling_effects","predicate":{"scheduling_effects":{"allowed_mask":0}}});
    let bound = RulePredicate::read(scheduling.get("predicate")).unwrap().encode_to_vec();
    assert_eq!(candidate.predicate("function", &ensures).unwrap().unwrap().encode_to_vec(), ordinary);
    assert_eq!(candidate.predicate("function", &scheduling).unwrap().unwrap().encode_to_vec(), bound);
    for (effect, hash) in [
        (&write, "60943e0d56965a84a2b08f4177698052c35cfb789be7614a44518d4e9bbb8628"),
        (&unchanged, "8b1c4dd968cf9a28f99bd601fd9f514cc9a4c51780e2bda0b45401663a77c0ac"),
    ] {
        let predicate = candidate.predicate("function", effect).unwrap().unwrap();
        let (logical, _) = decode(&predicate.encode_to_vec()).unwrap();
        assert_eq!(content_hash("llmlang-server-rule-v1", &logical).unwrap(), hash);
        for kind in ["structure", "domain", "unknown"] {
            assert!(candidate.predicate(kind, effect).is_err());
        }
    }
    let mut mixed = ensures.clone();
    mixed["predicate"] = write["predicate"].clone();
    assert!(candidate.predicate("function", &mixed).is_err());
    mixed = write.clone();
    mixed["predicate"] = ensures["predicate"].clone();
    assert!(candidate.predicate("function", &mixed).is_err());

    for &version in SUPPORTED_LANGUAGE_VERSIONS {
        let current = manifest(version);
        let unified = Edition::classify(WireProfile::Unified, &current).unwrap();
        assert_eq!(unified, Edition::Current(WireProfile::Unified));
        for profile in [WireProfile::V15, WireProfile::V16, WireProfile::V17, WireProfile::Unified] {
            let expected = match profile {
                WireProfile::Unified => true,
                WireProfile::V15 => version != crate::EXACT_LAYOUTS_LANGUAGE_VERSION,
                WireProfile::V16 => version == crate::EXACT_LAYOUTS_LANGUAGE_VERSION,
                WireProfile::V17 => version == crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            };
            let edition = Edition::classify(profile, &current);
            assert_eq!(edition.is_ok(), expected);
            if let Ok(edition) = edition {
                assert_eq!(edition.predicate("function", &ensures).unwrap().unwrap().encode_to_vec(), ordinary);
                let scheduled = edition.predicate("function", &scheduling);
                if profile == WireProfile::Unified {
                    assert_eq!(scheduled.unwrap().unwrap().encode_to_vec(), bound);
                } else {
                    assert!(scheduled.is_err());
                }
                assert!(edition.predicate("function", &write).is_err());
                assert!(edition.predicate("function", &unchanged).is_err());
            }
        }
    }
}
