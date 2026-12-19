//! Structural proof for the bounded shared-byte comparison fragment.
use super::{
    BodyType, Comparison, Expression, ScalarBody, ScalarCallableForm,
    ScalarCallableKind, ScalarType, Statement,
};

#[derive(Debug, PartialEq, Eq)]
pub enum GuardedByteRange<'a> {
    ProperPrefix(&'a [u8]),
    Bounded(&'a [u8]),
    BoundedInline(&'a [u8]),
    OpenSuffix(&'a [u8]),
}

impl<'a> GuardedByteRange<'a> {
    /// Recognize a full, reference-free body. The failed guards dominate the
    /// range expression on both short-circuit paths. Only this full fragment
    /// may admit range equality and its immutable literal.
    pub fn check(body: &'a ScalarBody) -> Option<Self> {
        if body.callable_kind != ScalarCallableKind::Synchronous
            || body.callable_form != ScalarCallableForm::Ordinary
            || body.result != BodyType::Scalar(ScalarType::Bool)
            || !body
                .parameters
                .first()
                .is_some_and(super::direct_call::shared_bytes)
        {
            return None;
        }
        let binding = |id| Box::new(Expression::Binding { id });
        let length = |id| {
            Box::new(Expression::SliceLen {
                operand: binding(id),
            })
        };
        let compare = |operator, left, right| {
            Box::new(Expression::Compare {
                operator,
                left,
                right,
            })
        };
        let either = |left, right| Box::new(Expression::LogicalOr { left, right });
        let word = BodyType::Scalar(ScalarType::Usize);
        let (prefix, range_start, range_end, bound_check, rest) =
            match (&body.parameters[1..], body.statements.as_slice()) {
                ([], [prefix, width, rest @ ..]) => {
                    let end = binding(2);
                    if *width
                        != (Statement::Let {
                            id: 2,
                            ty: word,
                            initializer: *length(1),
                        })
                    {
                        return None;
                    }
                    let zero = Box::new(Expression::Integer {
                        ty: ScalarType::Usize,
                        value: "0".into(),
                    });
                    // A zero lower bound is ordered even for an empty literal.
                    let guard = compare(Comparison::LessOrEqual, length(0), end.clone());
                    (Some((1, prefix)), zero, Some(end), guard, rest)
                }
                ([start], [prefix, rest @ ..]) if *start == word => {
                    let start = binding(1);
                    let guard = compare(Comparison::Greater, start.clone(), length(0));
                    (Some((2, prefix)), start, None, guard, rest)
                }
                ([start, end], statements) if *start == word && *end == word => {
                    let (prefix, rest) = match statements {
                        [prefix @ Statement::Let { .. }, rest @ ..] => (Some((3, prefix)), rest),
                        _ => (None, statements),
                    };
                    let start = binding(1);
                    let end = binding(2);
                    let guard = either(
                        compare(Comparison::Greater, start.clone(), end.clone()),
                        compare(Comparison::Greater, end.clone(), length(0)),
                    );
                    (prefix, start, Some(end), guard, rest)
                }
                _ => return None,
            };
        let (literal, operand) = if let Some((literal_id, declaration)) = prefix {
            let Statement::Let { id, ty, initializer } = declaration else { return None; };
            if *id != literal_id || !super::direct_call::shared_bytes(ty) {
                return None;
            }
            (initializer, binding(literal_id))
        } else {
            let [Statement::If { condition: Expression::LogicalOr { right, .. }, .. }, Statement::Return { .. }] =
                rest else { return None; };
            let Expression::Compare { right: literal, .. } = right.as_ref() else { return None; };
            (literal.as_ref(), literal.clone())
        };
        let Expression::ByteString { length, bytes } = literal else { return None; };
        if *length != u64::try_from(bytes.len()).ok()? {
            return None;
        }

        let mismatch = compare(
            Comparison::NotEqual,
            Box::new(Expression::RangeSlice {
                base: binding(0),
                start: range_start,
                end: range_end,
            }),
            operand,
        );
        // Preserve the source's left-associated short circuit for the two
        // variable bounds, then the comparison.
        let condition = match *bound_check {
            Expression::LogicalOr { left, right } => either(either(left, right), mismatch),
            bound => either(Box::new(bound), mismatch),
        };
        let expected = [
            Statement::If {
                condition: *condition,
                then_branch: vec![Statement::Return {
                    value: Expression::Bool { value: false },
                }],
                else_branch: vec![],
            },
            Statement::Return {
                value: Expression::Bool { value: true },
            },
        ];
        if rest != expected {
            return None;
        }
        match body.parameters.len() {
            1 => Some(Self::ProperPrefix(bytes)),
            2 => Some(Self::OpenSuffix(bytes)),
            3 if prefix.is_none() => Some(Self::BoundedInline(bytes)),
            3 => Some(Self::Bounded(bytes)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        check_semantic_record, language_component_registry_digest,
        semantic_identity::SemanticFunction, Manifest, WireProfile,
        CALLABLE_EFFECTS_LANGUAGE_VERSION,
    };
    use serde_json::{json, Value};

    #[test]
    fn published_range_comparison_requires_both_bounds_before_the_read() {
        let binding = |id| json!({"kind":"binding", "id":id});
        let compare = |operator: &str, left: Value, right: Value| json!({"kind":"compare","operator":operator,"left":left,"right":right});
        let either =
            |left: Value, right: Value| json!({"kind":"logical_or","left":left,"right":right});
        let lower = compare("greater", binding(1), binding(2));
        let upper = compare(
            "greater",
            binding(2),
            json!({"kind":"slice_len","operand":binding(0)}),
        );
        let mismatch = compare(
            "not_equal",
            json!({
                "kind":"range_slice", "base":binding(0), "start":binding(1), "end":binding(2)
            }),
            binding(3),
        );
        let condition = either(either(lower.clone(), upper.clone()), mismatch.clone());
        let mut ast = json!({"encoding_version":1,"body":{
            "parameters":["Sequence<U8>","usize","usize"],"result":"bool","statements":[
                {"kind":"let","id":3,"ty":"Sequence<U8>",
                 "initializer":{"kind":"byte_string","length":2,"bytes":[0,255]}},
                {"kind":"if","condition":condition,
                 "then_branch":[{"kind":"return","value":{"kind":"bool","value":false}}],"else_branch":[]},
                {"kind":"return","value":{"kind":"bool","value":true}}
            ]
        }});
        let manifest = Manifest {
            language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let check = |ast: Value, published| {
            let function =
                SemanticFunction::new(&"ab".repeat(32), ast, &"cd".repeat(32), "", "").unwrap();
            let row = function.to_row().unwrap();
            check_semantic_record(
                WireProfile::Unified,
                &manifest,
                "functions",
                &function.impl_hash,
                &row,
                published,
            )
        };
        for published in [false, true] {
            check(ast.clone(), published).unwrap();
        }
        for unsafe_guard in [
            either(lower.clone(), mismatch.clone()),
            either(upper.clone(), mismatch.clone()),
            either(mismatch, either(lower, upper)),
        ] {
            ast["body"]["statements"][1]["condition"] = unsafe_guard;
            for published in [false, true] {
                assert!(check(ast.clone(), published)
                    .unwrap_err()
                    .to_string()
                    .contains("comparison-only"));
            }
        }
    }
}
