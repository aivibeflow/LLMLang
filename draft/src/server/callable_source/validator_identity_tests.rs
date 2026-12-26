//! Check ordered reference occurrences in the complete validator comparison.
use llmlang_spg::canonical_ast::{
    ArgumentRole, AstEnvelope, BodyType, BorrowRole, CheckedArithmetic, Comparison, ConversionMode,
    DirectCall, DirectCallSignature, Expression, ScalarBody, ScalarCallSignature, ScalarType,
    Statement, ACTIVE_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
    ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE, AST_ENCODING_VERSION,
    BOOTSTRAP_LENGTH_CONTRACT,
};
use llmlang_spg::semantic_identity::body_hash;
use serde_json::Value;

const VALIDATOR_BODY_HASH: &str =
    "5fea4848435da4f3cf5837036cba40b307235c3ebc97f40a099eded75e6d8676";

type Occurrence = (DirectCall, DirectCallSignature, Vec<Expression>);

/// Find calls in evaluation order for the ordinary statements in this body.
fn calls_in(value: &Value, calls: &mut Vec<Occurrence>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| calls_in(item, calls)),
        Value::Object(fields) => match value["kind"].as_str() {
            Some("direct_call") => {
                calls_in(&value["arguments"], calls);
                calls.push((
                    serde_json::from_value(value["reference"].clone()).unwrap(),
                    serde_json::from_value(value["signature"].clone()).unwrap(),
                    serde_json::from_value(value["arguments"].clone()).unwrap(),
                ));
            }
            Some("if") => {
                calls_in(&value["condition"], calls);
                calls_in(&value["then_branch"], calls);
                calls_in(&value["else_branch"], calls);
            }
            Some("while") => {
                calls_in(&value["condition"], calls);
                calls_in(&value["body"], calls);
            }
            Some("match") => {
                calls_in(&value["scrutinee"], calls);
                calls_in(&value["arms"], calls);
            }
            _ => fields.values().for_each(|field| calls_in(field, calls)),
        },
        _ => {}
    }
}

fn integer(ty: ScalarType, value: u64) -> Expression {
    Expression::Integer {
        ty,
        value: value.to_string(),
    }
}

fn to_i32(id: u32) -> Expression {
    Expression::IntegerConversion {
        source: ScalarType::Usize,
        target: ScalarType::I32,
        mode: ConversionMode::Proof,
        operand: Box::new(Expression::Binding { id }),
    }
}

/// Pin the full canonical envelope and the five syntactic direct-call sites.
pub(super) fn assert_validator_identity(body: &ScalarBody) {
    let envelope = AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: body.clone(),
    };
    let wire = serde_json::to_value(&envelope).unwrap();
    let hash = body_hash(&wire).unwrap();
    assert_eq!(hash, VALIDATOR_BODY_HASH);
    assert_eq!(hash, body.body_hash().unwrap());
    let encoded = serde_json::to_vec(&wire).unwrap();
    let restored = AstEnvelope::decode(&encoded).unwrap();
    assert_eq!(restored, envelope);
    assert_eq!(restored.body.body_hash().unwrap(), hash);
    use llmlang_spg::canonical_ast::frame_validator::memory::{checked_accesses, AccessKind};
    use llmlang_spg::canonical_ast::frame_validator::numeric::{checked_numeric_sites, Operation};
    use llmlang_spg::canonical_ast::frame_validator::path_facts::checked_memory_paths;
    let (accesses, paths) = checked_memory_paths(body).unwrap();
    for (path, kind) in [
        (&paths.length_guard, "if"),
        (&paths.capacity_rejection, "if"),
        (&paths.layout_rejection, "if"),
        (&paths.record_loop, "while"),
        (&paths.stride_match, "match"),
        (&paths.negative_reader_rejection, "if"),
        (&paths.clearing_loop, "while"),
        (&paths.final_return, "return"),
    ] {
        assert_eq!(
            wire.pointer(path).expect("guard in the pinned AST")["kind"],
            kind
        );
    }
    for access in accesses {
        let site = wire
            .pointer(&access.path)
            .expect("memory site in the pinned AST");
        let expected_kind = match access.kind {
            AccessKind::Read => "index",
            AccessKind::Write => "element",
        };
        assert_eq!(site["kind"], expected_kind);
    }
    for site in checked_numeric_sites(body).unwrap() {
        let node = wire.pointer(&site.path).expect("numeric site in the pinned AST");
        let kind = match site.operation {
            Operation::Convert { .. } => "integer_conversion",
            _ => "checked_arithmetic",
        };
        assert_eq!(node["kind"], kind);
    }
    llmlang_spg::canonical_ast::frame_validator::state::checked_state(body).unwrap();
    let dispatch = llmlang_spg::canonical_ast::frame_validator::dispatch::checked_dispatch(body)
        .unwrap();
    assert_eq!(dispatch.arms.len(), 25);
    for path in dispatch.arms.iter().map(|arm| &arm.path).chain([
        &dispatch.header_rejection,
        &dispatch.fallback,
    ]) {
        assert_eq!(wire.pointer(path).expect("opcode or header test in AST")["kind"], "if");
    }
    assert_eq!(
        wire.pointer(&dispatch.final_return).expect("final result in AST")["kind"],
        "return",
    );

    let Statement::Let {
        id: length,
        initializer: Expression::SliceLen { operand },
        ..
    } = &body.statements[0]
    else {
        panic!("expected input length as the first validator binding");
    };
    assert_eq!(operand.as_ref(), &Expression::Binding { id: 0 });
    let Statement::Let {
        id: size,
        initializer,
        ..
    } = &body.statements[2]
    else {
        panic!("expected guarded capacity input conversion");
    };
    assert_eq!(*initializer, to_i32(*length));
    let subtract_header = Expression::CheckedArithmetic {
        operator: CheckedArithmetic::Subtract,
        left: Box::new(Expression::Binding { id: *length }),
        right: Box::new(integer(ScalarType::Usize, 4)),
    };
    let count = body
        .statements
        .iter()
        .find_map(|statement| match statement {
            Statement::Let {
                id,
                initializer:
                    Expression::CheckedArithmetic {
                        operator: CheckedArithmetic::Divide,
                        left,
                        right,
                    },
                ..
            } if **left == subtract_header && **right == integer(ScalarType::Usize, 5) => Some(*id),
            _ => None,
        })
        .expect("record count must be (length - 4) / 5");
    let (index, loop_body) = body
        .statements
        .iter()
        .find_map(|statement| match statement {
            Statement::While { measure, body, .. } => Some((measure.counter, body)),
            _ => None,
        })
        .expect("expected the validator record loop");
    let [Statement::Match {
        scrutinee: Expression::DirectCall {
            reference: stride, ..
        },
        ..
    }, Statement::Let {
        id: offset,
        ty: BodyType::Scalar(ScalarType::Usize),
        ..
    }, ..] = loop_body.as_slice()
    else {
        panic!("expected checked stride followed by the offset binding");
    };
    assert_eq!(stride.impl_hash, ACTIVE_BOOTSTRAP_STRIDE);

    let checked = |arity| DirectCallSignature::Checked {
        checked_scalar: ScalarCallSignature {
            parameters: vec![ScalarType::I32; arity],
            result: ScalarType::I32,
        },
    };
    let borrowed = DirectCallSignature::Borrowed {
        parameters: vec![
            BodyType::Sequence {
                element: Box::new(BodyType::Scalar(ScalarType::U8)),
                role: BorrowRole::Shared,
            },
            BodyType::Scalar(ScalarType::I32),
        ],
        argument_roles: vec![ArgumentRole::Shared, ArgumentRole::Value],
        result: BodyType::Scalar(ScalarType::I32),
    };
    let occurrence = |implementation: &str, signature, arguments| {
        (
            DirectCall {
                impl_hash: implementation.into(),
                required_contract_hash: BOOTSTRAP_LENGTH_CONTRACT.into(),
            },
            signature,
            arguments,
        )
    };
    let binding = |id| Expression::Binding { id };
    let mut calls = Vec::new();
    calls_in(&wire["body"]["statements"], &mut calls);
    assert_eq!(
        calls,
        vec![
            occurrence(
                ACTIVE_BOOTSTRAP_CAPACITY,
                checked(2),
                vec![integer(ScalarType::I32, 9), binding(*size)]
            ),
            occurrence(
                ACTIVE_BOOTSTRAP_CAPACITY,
                checked(2),
                vec![binding(*size), integer(ScalarType::I32, 1284)]
            ),
            occurrence(
                ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
                borrowed.clone(),
                vec![binding(0), to_i32(count)]
            ),
            occurrence(ACTIVE_BOOTSTRAP_STRIDE, checked(1), vec![to_i32(index)]),
            occurrence(
                ACTIVE_BOOTSTRAP_SIGNED_READ,
                borrowed,
                vec![binding(0), to_i32(*offset)]
            ),
        ]
    );
    assert_eq!(
        llmlang_spg::canonical_ast::frame_validator::checked_calls(body)
            .unwrap()
            .as_slice(),
        calls
            .iter()
            .map(|(reference, _, _)| reference.clone())
            .collect::<Vec<_>>()
    );

    // Flip only the final validated kind predicate; all types and pinned calls stay valid.
    let mut changed = restored;
    let Some(Statement::Return {
        value: Expression::Compare { operator, .. },
    }) = changed.body.statements.last_mut()
    else {
        panic!("expected the validator's final kind predicate");
    };
    assert_eq!(*operator, Comparison::Equal);
    *operator = Comparison::NotEqual;
    changed.validate().unwrap();
    assert!(llmlang_spg::canonical_ast::frame_validator::checked_calls(&changed.body).is_err());
    assert!(checked_accesses(&changed.body).is_err());
    assert!(checked_memory_paths(&changed.body).is_err());
    assert!(checked_numeric_sites(&changed.body).is_err());
    assert!(llmlang_spg::canonical_ast::frame_validator::state::checked_state(&changed.body).is_err());
    assert_ne!(
        body_hash(&serde_json::to_value(changed).unwrap()).unwrap(),
        hash
    );
}
