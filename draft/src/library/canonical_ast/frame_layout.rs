//! Canonical projection of the bootstrap frame length check.
use super::{
    ArgumentRole, AstEnvelope, BodyType, BorrowRole, CheckedArithmetic, Comparison, DirectCall,
    DirectCallSignature, Expression as E, LoopDirection, LoopMeasure, MatchArm, Pattern, Place,
    Result, ScalarBody, ScalarCallSignature, ScalarType::I32, Statement as S, AST_ENCODING_VERSION,
    TEMPORARY_ID_BASE,
};

pub(crate) fn project(stride: DirectCall, read: DirectCall) -> Result<AstEnvelope> {
    let signed = BodyType::Scalar(I32);
    let shared = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(super::ScalarType::U8)),
        role: BorrowRole::Shared,
    };
    let binding = |id| E::Binding { id };
    let integer = |value: &str| E::Integer {
        ty: I32,
        value: value.into(),
    };
    let cmp = |operator, left, right| E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    };
    let add = |left, right| E::CheckedArithmetic {
        operator: CheckedArithmetic::Add,
        left: Box::new(left),
        right: Box::new(right),
    };
    let reject = || S::Return {
        value: integer("0"),
    };
    let guard = |condition| S::If {
        condition,
        then_branch: vec![reject()],
        else_branch: vec![],
    };
    let either = |left, right| E::LogicalOr {
        left: Box::new(left),
        right: Box::new(right),
    };
    let local = |id, initializer| S::Let {
        id,
        ty: signed.clone(),
        initializer,
    };
    let assign = |id, value| S::Assign {
        place: Place::Local { id },
        value,
    };
    let read_at = |offset| E::DirectCall {
        reference: read.clone(),
        signature: DirectCallSignature::Borrowed {
            parameters: vec![shared.clone(), signed.clone()],
            argument_roles: vec![ArgumentRole::Shared, ArgumentRole::Value],
            result: signed.clone(),
        },
        arguments: vec![binding(0), binding(offset)],
    };
    let body = ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![shared.clone(), signed.clone()],
        result: signed.clone(),
        statements: vec![
            guard(either(
                cmp(Comparison::Less, binding(1), integer("1")),
                cmp(Comparison::Greater, binding(1), integer("256")),
            )),
            local(2, integer("0")),
            local(3, integer("4")),
            S::While {
                condition: cmp(Comparison::Less, binding(2), binding(1)),
                measure: LoopMeasure {
                    counter: 2,
                    bound: binding(1),
                    direction: LoopDirection::IncrementToBound,
                },
                body: vec![
                    S::Match {
                        scrutinee: E::DirectCall {
                            reference: stride,
                            signature: DirectCallSignature::Checked {
                                checked_scalar: ScalarCallSignature {
                                    parameters: vec![I32],
                                    result: I32,
                                },
                            },
                            arguments: vec![binding(2)],
                        },
                        temporary: None,
                        arms: vec![
                            MatchArm {
                                pattern: Pattern::Ok {
                                    payload: Box::new(Pattern::Binding { id: 4 }),
                                },
                                statements: vec![S::TempLet {
                                    id: TEMPORARY_ID_BASE,
                                    ty: signed.clone(),
                                    initializer: binding(4),
                                }],
                            },
                            MatchArm {
                                pattern: Pattern::Err {
                                    payload: Box::new(Pattern::Wildcard),
                                },
                                statements: vec![reject()],
                            },
                        ],
                    },
                    local(5, binding(TEMPORARY_ID_BASE)),
                    guard(either(
                        cmp(Comparison::Less, binding(5), integer("0")),
                        cmp(Comparison::Greater, binding(5), integer("1279")),
                    )),
                    local(6, add(binding(5), integer("4"))),
                    guard(cmp(Comparison::Less, read_at(6), integer("0"))),
                    assign(3, add(binding(6), integer("1"))),
                    assign(2, add(binding(2), integer("1"))),
                ],
            },
            guard(cmp(Comparison::GreaterOrEqual, read_at(3), integer("0"))),
            S::Return {
                value: integer("1"),
            },
        ],
    };
    let envelope = AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body,
    };
    envelope.validate()?;
    Ok(envelope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{
        ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE, BOOTSTRAP_LENGTH_CONTRACT,
    };

    fn reference(pin: &str) -> DirectCall {
        DirectCall {
            impl_hash: pin.into(),
            required_contract_hash: BOOTSTRAP_LENGTH_CONTRACT.into(),
        }
    }

    #[test]
    fn checked_stride_preserves_tag_payload_and_error_arm() {
        let original = project(
            reference(ACTIVE_BOOTSTRAP_STRIDE),
            reference(ACTIVE_BOOTSTRAP_SIGNED_READ),
        )
        .unwrap();
        let mut scalar = original.clone();
        let S::While { body, .. } = &mut scalar.body.statements[3] else {
            unreachable!()
        };
        let S::Match { scrutinee, .. } = &mut body[0] else {
            unreachable!()
        };
        let E::DirectCall { signature, .. } = scrutinee else {
            unreachable!()
        };
        *signature = DirectCallSignature::Scalar(ScalarCallSignature {
            parameters: vec![I32],
            result: I32,
        });
        assert!(scalar
            .validate()
            .unwrap_err()
            .to_string()
            .contains("match requires an option or result"));

        let mut reversed = original.clone();
        let S::While { body, .. } = &mut reversed.body.statements[3] else {
            unreachable!()
        };
        let S::Match { arms, .. } = &mut body[0] else {
            unreachable!()
        };
        arms.swap(0, 1);
        assert!(reversed
            .validate()
            .unwrap_err()
            .to_string()
            .contains("success and error outcomes in order"));

        let mut captured = original.clone();
        let S::While { body, .. } = &mut captured.body.statements[3] else {
            unreachable!()
        };
        let S::Match { arms, .. } = &mut body[0] else {
            unreachable!()
        };
        arms[1].statements[0] = S::Return {
            value: E::Integer {
                ty: I32,
                value: "1".into(),
            },
        };
        // The type alone cannot authorize an altered recovery branch.
        assert_ne!(
            original.body.body_hash().unwrap(),
            captured.body.body_hash().unwrap()
        );
        assert!(super::super::direct_call::comparison_only(
            &serde_json::to_value(captured).unwrap()
        ));
    }
}
