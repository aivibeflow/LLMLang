//! Checked satisfiability evidence for a conjunction of Boolean branch guards.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{BooleanOperand, BranchCondition};
use crate::{check_hash, invalid, semantic_identity, valid_binding_target, Result};

const MAX_GUARDS: usize = 128;
const DOMAIN: &str = "llmlang-dependent-path-satisfiability/v1";

/// Exact subject of a comparison query. The ordinal follows the decoded
/// body's call-site order. The provided contract identifies the subject
/// but contributes no premises to this Boolean-only query.
#[derive(Clone, Copy, Serialize)]
pub struct Scope<'a> {
    pub caller_package: &'a str,
    pub body_hash: &'a str,
    pub function_signature_hash: &'a str,
    pub provided_contract_hash: &'a str,
    pub arch: &'a str,
    pub os: &'a str,
    pub call_site: usize,
}

/// Bind evidence to the exact positive conjunction and its comparison scope.
fn query_hash(scope: Scope<'_>, guards: &[BranchCondition]) -> Result<String> {
    for digest in [scope.body_hash, scope.function_signature_hash, scope.provided_contract_hash] {
        check_hash(digest)?;
    }
    if scope.caller_package.is_empty() || !valid_binding_target(scope.arch, scope.os) {
        return Err(invalid("invalid dependent path scope"));
    }
    if guards.len() > MAX_GUARDS {
        return Err(invalid("dependent path guard limit exceeded"));
    }
    semantic_identity::identity(DOMAIN, &serde_json::to_value((scope, guards))?)
}

/// A value for a Boolean caller parameter named by a guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Assignment {
    pub parameter: usize,
    pub value: bool,
}

/// A satisfying assignment or a locally checkable contradiction.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Witness {
    SatisfyingAssignment { assignments: Vec<Assignment> },
    ContradictoryLiteral { guard: usize },
    ContradictoryParameter { first_guard: usize, second_guard: usize },
}

/// Evidence for the exact comparison query. It carries no memory premise.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub query_hash: String,
    pub witness: Witness,
}

/// Find a witness for a checked decoded guard sequence. The checker below
/// independently evaluates the witness against the exact query.
pub fn construct(scope: Scope<'_>, guards: &[BranchCondition]) -> Result<Evidence> {
    let query_hash = query_hash(scope, guards)?;
    let mut assignments = BTreeMap::new();
    for (index, guard) in guards.iter().enumerate() {
        match guard.condition {
            BooleanOperand::Literal(value) if value != guard.expected => {
                return Ok(Evidence { query_hash, witness: Witness::ContradictoryLiteral { guard: index } });
            }
            BooleanOperand::Literal(_) => (),
            BooleanOperand::Parameter(parameter) => {
                let (first_guard, first_value) = *assignments.entry(parameter).or_insert((index, guard.expected));
                if first_value != guard.expected {
                    return Ok(Evidence {
                        query_hash, witness: Witness::ContradictoryParameter { first_guard, second_guard: index },
                    });
                }
            }
        }
    }
    let assignments = assignments.into_iter().map(|(parameter, (_, value))| Assignment { parameter, value }).collect();
    Ok(Evidence { query_hash, witness: Witness::SatisfyingAssignment { assignments } })
}

/// Check the exact query identity and replay a witness without search.
pub fn check(scope: Scope<'_>, guards: &[BranchCondition], evidence: &Evidence) -> Result<()> {
    if evidence.query_hash != query_hash(scope, guards)? {
        return Err(invalid("dependent path evidence belongs to a different query"));
    }
    let valid = match &evidence.witness {
        Witness::SatisfyingAssignment { assignments } => check_assignment(guards, assignments),
        Witness::ContradictoryLiteral { guard } => guards.get(*guard).is_some_and(|guard| {
            matches!(guard.condition, BooleanOperand::Literal(value) if value != guard.expected)
        }),
        Witness::ContradictoryParameter { first_guard, second_guard } => {
            match (guards.get(*first_guard), guards.get(*second_guard)) {
                (Some(first), Some(second)) if first_guard < second_guard =>
                    matches!((first.condition, second.condition),
                        (BooleanOperand::Parameter(a), BooleanOperand::Parameter(b))
                            if a == b && first.expected != second.expected),
                _ => false,
            }
        }
    };
    if !valid {
        return Err(invalid("invalid dependent path witness"));
    }
    Ok(())
}

/// Replay a model with exactly one value per referenced parameter.
fn check_assignment(guards: &[BranchCondition], assignments: &[Assignment]) -> bool {
    let required: BTreeSet<_> = guards.iter().filter_map(|guard| match guard.condition {
        BooleanOperand::Parameter(parameter) => Some(parameter),
        BooleanOperand::Literal(_) => None,
    }).collect();
    if !required.into_iter().eq(assignments.iter().map(|item| item.parameter)) {
        return false;
    }
    guards.iter().all(|guard| match guard.condition {
        BooleanOperand::Literal(value) => value == guard.expected,
        BooleanOperand::Parameter(parameter) => assignments.binary_search_by_key(&parameter, |item| item.parameter)
            .is_ok_and(|index| assignments[index].value == guard.expected),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixed subject for the fragment and evidence controls.
    fn scope() -> Scope<'static> {
        Scope {
            caller_package: "comparison",
            body_hash: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            function_signature_hash: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            provided_contract_hash: "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            arch: "x86_64",
            os: "linux",
            call_site: 0,
        }
    }

    /// Compare search and replay against all valuations of two parameters.
    #[test]
    fn dependent_path_evidence_matches_boolean_oracle() {
        let atoms: Vec<_> = [
            BooleanOperand::Literal(false), BooleanOperand::Literal(true),
            BooleanOperand::Parameter(0), BooleanOperand::Parameter(1),
        ].into_iter().flat_map(|condition| [false, true].map(|expected| BranchCondition { condition, expected }))
            .collect();
        for length in 0..=3 {
            for mut ordinal in 0..atoms.len().pow(length) {
                let guards: Vec<_> = (0..length).map(|_| {
                    let guard = atoms[ordinal % atoms.len()];
                    ordinal /= atoms.len();
                    guard
                }).collect();
                let satisfiable = [false, true].into_iter().any(|a| [false, true].into_iter().any(|b| {
                    guards.iter().all(|guard| {
                        let input = match guard.condition {
                            BooleanOperand::Literal(value) => value,
                            BooleanOperand::Parameter(index) => [a, b][index],
                        };
                        input == guard.expected
                    })
                }));
                let evidence = construct(scope(), &guards).unwrap();
                assert_eq!(matches!(evidence.witness, Witness::SatisfyingAssignment { .. }), satisfiable, "{guards:?}");
                check(scope(), &guards, &evidence).unwrap();
            }
        }
    }

    /// Reject stale scopes, invalid witnesses, malformed records and excessive guards.
    #[test]
    fn dependent_path_checker_rejects_stale_or_invalid_evidence() {
        let guard = BranchCondition { condition: BooleanOperand::Parameter(0), expected: true };
        let scope = scope();
        let model = construct(scope, &[guard]).unwrap();
        assert!(check(Scope { call_site: 1, ..scope }, &[guard], &model).is_err());
        assert!(check(Scope { body_hash: scope.function_signature_hash, ..scope }, &[guard], &model).is_err());
        assert!(check(Scope { arch: "aarch64", ..scope }, &[guard], &model).is_err());
        let negated = BranchCondition { expected: false, ..guard };
        assert!(check(scope, &[negated], &model).is_err());

        for assignments in [
            vec![],
            vec![Assignment { parameter: 0, value: false }],
            vec![Assignment { parameter: 0, value: true }, Assignment { parameter: 0, value: true }],
        ] {
            let mut invalid = model.clone();
            invalid.witness = Witness::SatisfyingAssignment { assignments };
            assert!(check(scope, &[guard], &invalid).is_err());
        }

        let conflict = [guard, negated];
        let mut proof = construct(scope, &conflict).unwrap();
        assert!(check(scope, &[negated, guard], &proof).is_err());
        proof.witness = Witness::ContradictoryParameter { first_guard: 0, second_guard: 2 };
        assert!(check(scope, &conflict, &proof).is_err());
        proof.witness = Witness::ContradictoryLiteral { guard: 0 };
        assert!(check(scope, &conflict, &proof).is_err());
        let mut malformed = serde_json::to_value(&proof).unwrap();
        malformed["witness"]["unrecognized"] = serde_json::json!(true);
        assert!(serde_json::from_value::<Evidence>(malformed).is_err());
        let too_many = vec![guard; MAX_GUARDS + 1];
        assert!(construct(scope, &too_many).unwrap_err().to_string().contains("guard limit"));
        assert!(check(scope, &too_many, &model).unwrap_err().to_string().contains("guard limit"));
    }
}
