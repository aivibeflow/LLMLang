//! Resolved, ordered value expressions. Not a wire format or proof receipt.
use super::*;
use crate::ServerError;
use llmlang_spg::StagedFunctionRule;

/// Relative to a demanded application, in left-to-right operand order.
/// A skipped operand also skips the rest of that short-circuit chain.
#[derive(Debug, PartialEq, Eq)]
pub enum Demand {
    Always,
    IfPrevious(bool),
}

/// Parameter slots follow signature order. Arm-local payload slots start
/// after all parameters and are valid only in their own constructor arm.
#[derive(Debug, PartialEq, Eq)]
pub enum Expression {
    Boolean(bool),
    Integer(String),
    Variable {
        slot: u32,
        sort: Sort,
    },
    EntryLength {
        slot: u32,
    },
    Apply {
        operator: &'static str,
        sort: Sort,
        operands: Vec<(Demand, Expression)>,
    },
}

impl Expression {
    fn resolve(term: Term) -> Check<Self> {
        Ok(match term {
            Term::Bool(value) => Self::Boolean(value),
            Term::Int(value) => Self::Integer(value),
            Term::Variable(_, sort, Origin::Parameter(slot) | Origin::Payload(slot)) => {
                Self::Variable { slot, sort }
            }
            Term::Variable(_, _, Origin::Result) => return Err(Invalid),
            Term::EntryLength(_, slot) => Self::EntryLength { slot },
            Term::Apply(operator, sort, args, _) => {
                let mut operands = Vec::with_capacity(args.len());
                for (index, arg) in args.into_iter().enumerate() {
                    let demand = match (index, operator) {
                        (0, _) => Demand::Always,
                        (_, "and") => Demand::IfPrevious(true),
                        (_, "or") => Demand::IfPrevious(false),
                        _ => Demand::Always,
                    };
                    operands.push((demand, Self::resolve(arg)?));
                }
                Self::Apply {
                    operator,
                    sort,
                    operands,
                }
            }
        })
    }
}

/// Constructor of a completed value. A declared language error has no tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Constructor {
    Some,
    None,
    Ok,
    Err,
}

/// Only the selected constructor demands its expression. The original
/// payload type remains distinct from its mathematical expression sort.
#[derive(Debug, PartialEq, Eq)]
pub struct TypedArm {
    pub pattern: Pattern,
    pub payload_type: Option<String>,
    pub binding: Option<String>,
    pub expression: Expression,
}

impl TypedArm {
    fn resolve(arm: Arm) -> Check<Self> {
        let payload_type = arm
            .payload
            .map(|ty| ty.as_str().map(str::to_owned).ok_or(Unsupported))
            .transpose()?;
        Ok(Self {
            pattern: arm.pattern,
            payload_type,
            expression: Expression::resolve(arm.term)?,
            binding: arm.binding,
        })
    }
}

/// An isolated typed match for a supplied value context. The manifest
/// resolves the signature only. No edition is selected for contract use.
/// Entry validity (including live, fixed slice extents) remains a premise.
/// Scalar operations are total under ADR-037, including quotient at zero.
#[derive(Debug, PartialEq, Eq)]
pub struct TypedMatch {
    manifest: Manifest,
    occurrence: Option<(usize, Vec<u8>)>,
    signature: FunctionSignature,
    source: String,
    sort: Sort,
    arms: [TypedArm; 2],
}

impl TypedMatch {
    /// Elaborate both arms, even if an implementation returns only one tag.
    /// The expected sort is supplied by the enclosing value expression.
    pub fn parse(
        manifest: &Manifest,
        signature: &FunctionSignature,
        source: &str,
        expected: Sort,
    ) -> crate::Result<Self> {
        let check = || -> Check<_> {
            let Shape {
                arms: [left, right],
                ..
            } = elaborate(manifest, signature, Outcome::Value, source)?.scalar(expected)?;
            Ok([TypedArm::resolve(left)?, TypedArm::resolve(right)?])
        };
        let arms = check().map_err(|failure| match failure {
            Invalid => {
                ServerError::new("ValidationFailed", "invalid result match, binding or sort")
            }
            Unsupported => ServerError::new(
                "UnsupportedProfile",
                "result match needs resolved scalar domains",
            ),
        })?;
        Ok(Self {
            manifest: manifest.clone(),
            occurrence: None,
            signature: signature.clone(),
            source: source.into(),
            sort: expected,
            arms,
        })
    }

    /// Re-elaborate a complete Boolean match from either supported rule site.
    /// Transport alone supplies no types, effect validity or membership.
    pub fn from_rule(
        manifest: &Manifest,
        signature: &FunctionSignature,
        rule: &StagedFunctionRule,
    ) -> crate::Result<Self> {
        let rule = rule
            .rule()
            .map_err(|e| ServerError::new("ValidationFailed", e.to_string()))?;
        let block = &rule["predicate"]["outcome_effect"];
        let source = match rule["kind"].as_str() {
            Some("ensures") => rule["predicate"].as_str(),
            Some("outcome_effect") if block["value"] == true => block["guard"].as_str(),
            _ => None,
        }
        .ok_or_else(|| {
            ServerError::new(
                "ValidationFailed",
                "expected a value postcondition or value effect guard",
            )
        })?;
        Self::parse(manifest, signature, source, Sort::Bool)
    }

    /// Bind the original record bytes and zero-based position in the
    /// supplied ordered rules. The caller still owns the independent check
    /// of complete contract membership and the enclosing package identity.
    pub fn from_occurrence(
        manifest: &Manifest,
        signature: &FunctionSignature,
        rules: &[StagedFunctionRule],
        position: usize,
    ) -> crate::Result<Self> {
        let rule = rules
            .get(position)
            .ok_or_else(|| ServerError::new("ValidationFailed", "missing match rule occurrence"))?;
        let mut typed = Self::from_rule(manifest, signature, rule)?;
        typed.occurrence = Some((position, rule.encode()));
        Ok(typed)
    }

    /// Source context stays outside the mathematical VIR formula.
    pub fn origin(&self) -> Option<(&Manifest, &FunctionSignature, usize, &[u8])> {
        let (position, bytes) = self.occurrence.as_ref()?;
        Some((&self.manifest, &self.signature, *position, bytes))
    }

    /// Select by constructor, independently of the source order. A tag from
    /// another result family cannot select a fallback arm.
    pub fn select(&self, constructor: Constructor) -> crate::Result<&TypedArm> {
        self.arms
            .iter()
            .find(|arm| {
                matches!(
                    (constructor, &arm.pattern),
                    (Constructor::Some, Pattern::Some { .. })
                        | (Constructor::None, Pattern::None)
                        | (Constructor::Ok, Pattern::Ok { .. })
                        | (Constructor::Err, Pattern::Err { .. })
                )
            })
            .ok_or_else(|| ServerError::new("ValidationFailed", "constructor outside match domain"))
    }

    pub fn arms(&self) -> &[TypedArm; 2] {
        &self.arms
    }
    pub fn source(&self) -> &str {
        &self.source
    }
    pub fn signature(&self) -> &FunctionSignature {
        &self.signature
    }
    pub fn sort(&self) -> Sort {
        self.sort
    }
}
