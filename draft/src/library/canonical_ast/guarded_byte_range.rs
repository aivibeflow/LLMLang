//! Structural proof for the bounded shared-byte comparison fragment.
use super::{
    BodyType, Comparison, Expression, ScalarBody, ScalarCallableForm, ScalarCallableKind,
    ScalarType, Statement,
};

impl ScalarBody {
    /// Resolve a length operand at entry, before any statement can rebind it.
    /// The caller must establish that the expression occurs at that point.
    pub(crate) fn entry_byte_length_argument(&self, expression: &Expression) -> Option<u32> {
        let Expression::SliceLen { operand } = expression else {
            return None;
        };
        let Expression::Binding { id } = operand.as_ref() else {
            return None;
        };
        (self.callable_form == ScalarCallableForm::Ordinary
            && self.callable_kind == ScalarCallableKind::Synchronous
            && super::direct_call::shared_bytes(self.parameters.get(*id as usize)?))
        .then_some(*id)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum GuardedByteRange<'a> {
    ProperPrefix(&'a [u8]),
    Bounded {
        bytes: &'a [u8],
        input: usize,
        start: usize,
        end: usize,
    },
    BoundedInline {
        bytes: &'a [u8],
        input: usize,
        start: usize,
        end: usize,
    },
    OpenSuffix {
        bytes: &'a [u8],
        input: usize,
        start: usize,
    },
}

// Collect the disjuncts in evaluation order. A window mismatch must be
// the last operation, after every pure test needed for a safe read.
fn alternatives<'a>(
    expr: &'a Expression,
    out: &mut Vec<&'a Expression>,
    depth: usize,
) -> Option<()> {
    match expr {
        Expression::LogicalOr { left, right } => {
            let remaining = depth.checked_sub(1)?;
            alternatives(left, out, remaining)?;
            alternatives(right, out, remaining)
        }
        _ => {
            out.push(expr);
            Some(())
        }
    }
}

fn greater(test: &Expression, a: &Expression, b: &Expression) -> bool {
    match test {
        Expression::Compare {
            operator: Comparison::Greater,
            left,
            right,
        } => **left == *a && **right == *b,
        Expression::Compare {
            operator: Comparison::Less,
            left,
            right,
        } => **left == *b && **right == *a,
        _ => false,
    }
}

impl<'a> GuardedByteRange<'a> {
    /// Establish the bounds of the actual window on the path reaching
    /// the comparison. Each lowering consumes exactly the proven operands.
    pub fn check(body: &'a ScalarBody) -> Option<Self> {
        use Expression as E;
        use Statement as S;
        let word = BodyType::Scalar(ScalarType::Usize);
        if body.callable_kind != ScalarCallableKind::Synchronous
            || body.callable_form != ScalarCallableForm::Ordinary
            || body.result != BodyType::Scalar(ScalarType::Bool)
        {
            return None;
        }
        let [locals @ .., S::If {
            condition,
            then_branch,
            else_branch,
        }, S::Return {
            value: E::Bool { value: true },
        }] = body.statements.as_slice()
        else {
            return None;
        };
        if !else_branch.is_empty()
            || !matches!(
                then_branch.as_slice(),
                [S::Return {
                    value: E::Bool { value: false }
                }]
            )
        {
            return None;
        }
        let mut terms = Vec::new();
        alternatives(condition, &mut terms, 2)?;
        let E::Compare {
            operator: Comparison::NotEqual,
            left,
            right,
        } = terms.pop()?
        else {
            return None;
        };
        let (window, operand) = match (&**left, &**right) {
            (window @ E::RangeSlice { .. }, operand) => (window, operand),
            (operand @ E::Binding { .. }, window @ E::RangeSlice { .. }) => (window, operand),
            _ => return None,
        };
        let E::RangeSlice { base, start, end } = window else {
            return None;
        };
        let parameter = |expr: &E| match expr {
            E::Binding { id } => Some(*id as usize),
            _ => None,
        };
        let input = parameter(base)?;
        if !super::direct_call::shared_bytes(body.parameters.get(input)?) {
            return None;
        }
        let offset = |expr: &E| {
            let index = parameter(expr)?;
            (body.parameters.get(index)? == &word).then_some(index)
        };
        let arity = body.parameters.len();
        let (literal, rest) = match (operand, locals) {
            (
                E::Binding { id },
                [S::Let {
                    id: local,
                    ty,
                    initializer,
                }, rest @ ..],
            ) if *id as usize == body.parameters.len()
                && id == local
                && super::direct_call::shared_bytes(ty) =>
            {
                (initializer, rest)
            }
            (E::ByteString { .. }, []) if arity == 3 => (operand, locals),
            _ => return None,
        };
        let E::ByteString { length, bytes } = literal else {
            return None;
        };
        if *length != u64::try_from(bytes.len()).ok()? {
            return None;
        }
        let size = E::SliceLen {
            operand: base.clone(),
        };
        match (arity, rest, terms.as_slice(), end.as_deref()) {
            (
                1,
                [S::Let {
                    id: 2,
                    ty,
                    initializer: E::SliceLen { operand: measured },
                }],
                [guard],
                Some(limit),
            ) if *ty == word
                && **measured == *operand
                && *limit == E::Binding { id: 2 }
                && matches!(start.as_ref(), E::Integer { ty: ScalarType::Usize, value } if value == "0") =>
            {
                let E::Compare {
                    operator,
                    left,
                    right,
                } = guard
                else {
                    return None;
                };
                match operator {
                    Comparison::LessOrEqual if **left == size && **right == *limit => (),
                    Comparison::GreaterOrEqual if **left == *limit && **right == size => (),
                    _ => return None,
                }
                Some(Self::ProperPrefix(bytes))
            }
            (2, [], [guard], None) if greater(guard, start, &size) => Some(Self::OpenSuffix {
                bytes,
                input,
                start: offset(start)?,
            }),
            (3, [], [a, b], Some(limit)) => {
                let bounds =
                    |lower, upper| greater(lower, start, limit) && greater(upper, limit, &size);
                if !bounds(*a, *b) && !bounds(*b, *a) {
                    return None;
                }
                let (start, end) = (offset(start)?, offset(limit)?);
                if start == end {
                    return None;
                }
                Some(if locals.is_empty() {
                    Self::BoundedInline {
                        bytes,
                        input,
                        start,
                        end,
                    }
                } else {
                    Self::Bounded {
                        bytes,
                        input,
                        start,
                        end,
                    }
                })
            }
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
