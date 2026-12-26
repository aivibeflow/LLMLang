//! ADR-070 callable bounds. Parsing a bound does not register it as an
//! admitted contract rule or establish that an implementation satisfies it.
use super::{SchedulingEffectEvidence as Evidence, SchedulingExclusionCheck as Check};
use crate::{invalid, Error, Result};
use std::{fmt, str::FromStr};

/// Names in permission-preset order, with their exact invocation bits.
pub const EFFECTS: [(&str, u32); 5] = [
    ("kernel_entry", 1),
    ("coroutine_switch", 2),
    ("coroutine_wait", 4),
    ("thread_switch", 8),
    ("thread_block", 16),
];

/// The normalized value of one present clause. Use None for an absent rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct SchedulingClause(u32);

impl SchedulingClause {
    /// Validate a persisted mask without repairing malformed input.
    pub fn from_mask(mask: u32) -> Result<Self> {
        Evidence::UNRESOLVED.check_allowed_mask(mask)?;
        Ok(Self(mask))
    }

    pub fn allowed_mask(self) -> u32 {
        self.0
    }

    /// Input to the ordinary rule hash, before membership keys are attached.
    /// This does not bypass the repository admission check.
    pub fn canonical_rule(self) -> serde_json::Value {
        serde_json::json!({
            "kind": "scheduling_effects",
            "predicate": {"scheduling_effects": {"allowed_mask": self.0}},
        })
    }

    /// The exclusion-only preset, including the ADR-070 policy shorthands.
    pub fn forbidding(exclusions: u32) -> Result<Self> {
        Ok(Self(Evidence::allowed_after_exclusions(exclusions)?))
    }

    /// Apply the intrinsic limit even if a user permission is wider.
    pub fn in_coroutine(self) -> Self {
        Self(self.0 & !16)
    }

    /// Check a selected provider's declared bound. Its body needs a separate
    /// conformance check. Never infer a missing declaration from local facts.
    pub fn check_provider(self, provider: Option<Self>) -> Check {
        self.check(Self::public_evidence(provider))
    }

    pub(super) fn public_evidence(bound: Option<Self>) -> Evidence {
        match bound {
            Some(b) => Evidence::from_masks(b.0, 0).expect("validated scheduling bound"),
            None => Evidence::UNRESOLVED,
        }
    }

    pub fn check(self, local: Evidence) -> Check {
        local
            .check_allowed_mask(self.0)
            .expect("validated scheduling bound")
    }
}

// Scan only the clause grammar. Rust escapes, comments, raw identifiers and
// numeric masks are not alternative source spellings.
struct Parser<'a>(&'a str);

impl Parser<'_> {
    fn take(&mut self, token: &str) -> bool {
        self.0 = self.0.trim_start();
        let Some(rest) = self.0.strip_prefix(token) else {
            return false;
        };
        self.0 = rest;
        true
    }

    fn require(&mut self, token: &str) -> Result<()> {
        if !self.take(token) {
            return Err(invalid(format!("expected {token} in scheduling clause")));
        }
        Ok(())
    }

    fn effect(&mut self) -> Result<u32> {
        for (name, bit) in EFFECTS {
            if self.take(name) {
                return Ok(bit);
            }
        }
        Err(invalid("expected scheduling effect name"))
    }

    fn list(&mut self, allow_empty: bool) -> Result<u32> {
        self.require("(")?;
        if allow_empty && self.take(")") {
            return Ok(0);
        }
        let mut bits = 0;
        loop {
            let bit = self.effect()?;
            if bits & bit != 0 {
                return Err(invalid("duplicate scheduling effect"));
            }
            bits |= bit;
            if self.take(")") {
                return Ok(bits);
            }
            self.require(",")?;
        }
    }
}

impl FromStr for SchedulingClause {
    type Err = Error;

    fn from_str(source: &str) -> Result<Self> {
        let mut p = Parser(source);
        p.require("effects")?;
        p.require("{")?;
        let base = if p.take("allows_up_to") {
            p.require("(")?;
            let bit = p.effect()?;
            p.require(")")?;
            Some((bit << 1) - 1)
        } else if p.take("allows") {
            Some(Evidence::from_masks(p.list(true)?, 0)?.masks().0)
        } else {
            None
        };
        let allowed = if p.take("forbids") {
            Self::forbidding(p.list(false)?)?.0 & base.unwrap_or(u32::MAX)
        } else {
            base.ok_or_else(|| invalid("missing scheduling directive"))?
        };
        p.require("}")?;
        if !p.0.trim().is_empty() {
            return Err(invalid("trailing scheduling clause input"));
        }
        Self::from_mask(allowed)
    }
}

impl fmt::Display for SchedulingClause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<_> = EFFECTS
            .iter()
            .filter(|(_, bit)| self.0 & bit != 0)
            .map(|(name, _)| *name)
            .collect();
        write!(f, "effects {{ allows({}) }}", names.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduling::{
        check_scheduling_bound, SchedulingBoundary::*, SchedulingCall::*, SchedulingNode,
    };
    use std::collections::BTreeMap;

    fn list(mask: u32) -> String {
        EFFECTS
            .iter()
            .rev()
            .filter(|(_, bit)| mask & bit != 0)
            .map(|(name, _)| *name)
            .collect::<Vec<_>>()
            .join(", ")
    }

    #[test]
    fn all_explicit_sets_and_exclusion_presets() {
        for base in 0..32 {
            let expanded = if base & 4 != 0 { base | 2 } else { base };
            assert_eq!(SchedulingClause::from_mask(base).is_ok(), base == expanded);
            for removed in 0..32 {
                let banned = if removed & 2 != 0 {
                    removed | 30
                } else if removed & 8 != 0 {
                    removed | 24
                } else {
                    removed
                };
                let suffix = if removed == 0 {
                    String::new()
                } else {
                    format!("forbids({})", list(removed))
                };
                let source = format!("effects{{ allows({}) {suffix} }}", list(base));
                let value = source.parse::<SchedulingClause>().unwrap();
                assert_eq!(value.allowed_mask(), expanded & !banned, "{source}");
                assert_eq!(
                    value.to_string().parse::<SchedulingClause>().unwrap(),
                    value
                );
                assert_eq!(value.in_coroutine().allowed_mask(), expanded & !banned & 15);
                if removed != 0 {
                    let only = format!("effects {{ {suffix} }}")
                        .parse::<SchedulingClause>()
                        .unwrap();
                    assert_eq!(only.allowed_mask(), 31 & !banned);
                }
            }
        }
        for (name, bit) in EFFECTS {
            let preset = format!("effects {{ allows_up_to ({name}) }}")
                .parse::<SchedulingClause>()
                .unwrap();
            assert_eq!(preset.allowed_mask(), 2 * bit - 1);
        }
        assert!(SchedulingClause::from_mask(32).is_err());
    }

    #[test]
    fn reject_non_clauses_and_malformed_lists() {
        for source in [
            "",
            "effects(suspends)",
            "effects {}",
            "effects{forbids()}",
            "effects{allows_up_to()}",
            "effects{allows(thread_wait)}",
            "effects{allows(kernel_entry,kernel_entry)}",
            "effects{forbids(thread_block,thread_block)}",
            "effects{allows_up_to(thread_block,thread_switch)}",
            "effects{allows(kernel_entry,)}",
            "effects{allows() allows()}",
            "effects{allows_up_to(kernel_entry) allows()}",
            "effects{forbids(thread_block) allows()}",
            "effects{forbids(thread_block) forbids(kernel_entry)}",
            "effects{allows()} effects{allows()}",
            "effects{allows(/*empty*/)}",
            "effects{allows(0)}",
            "effects{allows(thread_blocker)}",
        ] {
            assert!(source.parse::<SchedulingClause>().is_err(), "{source}");
        }
    }

    #[test]
    fn provider_subsets_use_only_the_required_bound_at_a_binding() {
        let bound = |mask| SchedulingClause::from_mask(mask).unwrap();
        let required = bound(6);
        assert_eq!(required.check_provider(Some(bound(2))), Check::Satisfied);
        assert_eq!(
            required.check_provider(Some(bound(7))),
            Check::Disallowed(1)
        );
        assert_eq!(required.check_provider(None), Check::Unresolved(25));
        let edges = [
            Inline(Public("provider", Some(required))),
            Cleanup(Exact("drop")),
        ];
        let cycle = [Inline(Exact("entry"))];
        let node = |effects, boundaries| SchedulingNode {
            local_evidence: Evidence::from_masks(effects, 0).unwrap(),
            boundaries,
        };
        let mut graph = BTreeMap::from([
            ("entry", node(0, &edges[..])),
            ("provider", node(0, &[])),
            ("drop", node(16, &cycle)),
        ]);
        fn check<'a>(
            nodes: &BTreeMap<&'a str, SchedulingNode<'_, 'a>>,
            allowed: SchedulingClause,
        ) -> Option<crate::scheduling::SchedulingViolation<'a>> {
            check_scheduling_bound("entry", nodes, allowed).unwrap()
        }
        assert_eq!(
            check(&graph, bound(16)).unwrap().path,
            ["entry", "provider"]
        );
        assert_eq!(check(&graph, bound(22)), None);
        assert_eq!(
            check(&graph, bound(31).in_coroutine()).unwrap().path,
            ["entry", "drop"]
        );
        graph.insert("provider", node(2, &[]));
        assert_eq!(check(&graph, bound(2)).unwrap().check, Check::Disallowed(4));
        let missing = [Inline(Public("provider", None))];
        graph.insert("entry", node(0, &missing));
        assert_eq!(
            check(&graph, required).unwrap().check,
            Check::Unresolved(25)
        );
    }
}
