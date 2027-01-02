//! Closed typed projection of the shipped unsigned decimal-to-Text composition.
use super::{
    ArgumentRole, BodyType, BorrowRole, DirectCall, Expression, OwnerBorrow, OwnerKind,
    PackageCall, RecordCallSignature, ScalarType, AST_ENCODING_VERSION,
};
use crate::{invalid, Result};
use serde_json::{json, Value};

/// The writer consumes a constructed record. Paths are extracted in the
/// same order as the two retained references (outer call, then operand).
pub fn writer_paths(block: &syn::Block) -> Option<[&syn::Path; 2]> {
    let [syn::Stmt::Expr(expr, None)] = block.stmts.as_slice() else { return None };
    let syn::Expr::Call(call) = expr else { return None };
    Some([super::c_string::provider_path(expr)?, super::c_string::provider_path(call.args.get(1)?)?])
}

/// Writer and bounded byte-copy paths for the owned decimal conversion.
pub fn text_paths(block: &syn::Block) -> Option<[&syn::Path; 2]> {
    let syn::Stmt::Local(start) = block.stmts.get(1)? else { return None };
    Some([
        super::c_string::provider_path(&start.init.as_ref()?.expr)?,
        super::c_string::guarded_provider(block.stmts.get(4)?)?,
    ])
}

pub fn body(writer: DirectCall, append: DirectCall, trap: PackageCall) -> Result<Value> {
    writer.validate()?;
    append.validate()?;
    // The shared builtin check verifies the registered Never prototype and contract.
    super::vector_clone_body(trap.clone())?;
    let binding = |id| Expression::Binding { id };
    let [writer_type, append_type] = provider_signatures();
    let writer = Expression::InterfaceCall {
        reference: writer,
        signature: writer_type,
        argument_roles: vec![ArgumentRole::Exclusive, ArgumentRole::Value],
        arguments: vec![binding(1), binding(0)],
    };
    let append = Expression::InterfaceCall {
        reference: append,
        signature: append_type,
        argument_roles: vec![ArgumentRole::Exclusive, ArgumentRole::Shared],
        arguments: vec![binding(4), binding(3)],
    };
    let buffer = Expression::ArrayLiteral {
        length: 20,
        elements: vec![
            Expression::Integer {
                ty: ScalarType::U8,
                value: "0".into()
            };
            20
        ],
    };
    let digits = Expression::RangeSlice {
        base: Box::new(binding(1)),
        start: Box::new(binding(2)),
        end: None,
    };
    let owner = Expression::Values {
        capacity: Box::new(Expression::SliceLen {
            operand: Box::new(binding(3)),
        }),
    };
    let refused = json!({"kind": "package_call", "reference":trap});
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "decimal_text",
            "parameters": ["u64"],
            "result": "Text",
            "statements": [
                {"kind":"let", "id":1, "ty":"[U8; 20]", "initializer":buffer},
                {"kind":"let", "id":2, "ty":"usize", "initializer":writer},
                {"kind":"let", "id":3, "ty":"Sequence<U8>", "initializer":digits},
                {"kind":"let", "id":4, "ty":"Allocation<U8>", "initializer":owner},
                {"kind":"if", "condition":{"kind":"logical_not", "operand":append},
                 "then_branch":[refused], "else_branch":[]},
                {"kind":"match", "scrutinee":{"kind":"allocation_into_utf8", "owner":4, "role":"move",
                                               "result":"Result<Text, Allocation<U8>>"},
                 "arms":[
                     {"pattern":{"kind":"ok","payload":{"kind":"binding","id":5}},
                      "statements":[{"kind":"return","value":binding(5)}]},
                     {"pattern":{"kind":"err","payload":{"kind":"wildcard"}},"statements":[refused]}
                 ]}
            ]
        }
    }))
}

pub(crate) fn canonical_body(ast: &Value) -> Result<Value> {
    let statements = ast["body"]["statements"]
        .as_array()
        .filter(|statements| statements.len() == 6)
        .ok_or_else(|| invalid("expected the exact owned decimal Text statements"))?;
    body(
        serde_json::from_value(statements[1]["initializer"]["reference"].clone())?,
        serde_json::from_value(statements[4]["condition"]["operand"]["reference"].clone())?,
        serde_json::from_value(statements[4]["then_branch"][0]["reference"].clone())?,
    )
}

pub(crate) fn provider_signatures() -> [RecordCallSignature; 2] {
    let element = || Box::new(BodyType::Scalar(ScalarType::U8));
    [
        RecordCallSignature {
            parameters: vec![
                BodyType::Sequence {
                    role: BorrowRole::Exclusive,
                    element: element(),
                },
                BodyType::Scalar(ScalarType::U64),
            ],
            result: BodyType::Scalar(ScalarType::Usize),
        },
        RecordCallSignature {
            parameters: vec![
                BodyType::Owner {
                    kind: OwnerKind::Allocation,
                    borrow: OwnerBorrow::Exclusive,
                    element: element(),
                },
                BodyType::Sequence {
                    role: BorrowRole::Shared,
                    element: element(),
                },
            ],
            result: BodyType::Scalar(ScalarType::Bool),
        },
    ]
}
