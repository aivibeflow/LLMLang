//! Check the canonical AST of stdlib's bounded append to an allocation.
use super::{changes, native, unified_source, validation, Package, Result};
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, Expression, MatchArm, OwnerBorrow,
    OwnerKind, Pattern, ScalarBody, ScalarCallableForm, ScalarCallableKind, ScalarType, Statement,
};
use serde_json::Value;

pub(super) fn covers(signature: &Value) -> bool {
    signature["result"] == "Bool"
        && signature["parameters"]
            .as_array()
            .is_some_and(|parameters| {
                matches!(parameters.as_slice(), [output, input]
                if output["type"] == "&mut Allocation<U8>" && input["type"] == "Sequence<U8>")
            })
}

pub(super) fn operations_are_intrinsic(version: &str, catalog: &native::Catalog) -> bool {
    [
        "slice::len",
        "allocation::capacity",
        "allocation::len",
        "allocation::push",
    ]
    .into_iter()
    .all(|operation| native::collection_operation_is_intrinsic(operation, version, catalog))
}

pub(super) fn matches_rule(signature: &Value, rule: &Value) -> bool {
    let output = signature["parameters"][0]["name"].as_str();
    let input = signature["parameters"][1]["name"].as_str();
    matches!((output, input), (Some(output), Some(input))
        if rule["kind"] == "ensures" && rule["check_boundary"].is_null()
            && rule["predicate"] == format!("appends_bytes_within_capacity({output}, {input})"))
}

pub(super) fn check_contract(package: &Package, contract: &str, signature: &Value) -> Result<()> {
    changes::check_exact_function_contract(package, contract)?;
    let mut rules = package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == contract);
    if matches!((rules.next(), rules.next()), (Some(rule), None) if matches_rule(signature, rule)) {
        return Ok(());
    }
    Err(validation(
        "bounded byte append requires the exact append rule",
    ))
}

/// A byte copied from the visited position, or an authored constant for
/// the verifier to check against the same contract.
pub(super) fn byte(body: &ScalarBody) -> Result<Option<u8>> {
    let invalid = || {
        validation(
        "bounded byte append requires the exact preflight, exclusive push and single shared traversal",
    )
    };
    let element = || Box::new(BodyType::Scalar(ScalarType::U8));
    let parameters = [
        BodyType::Owner {
            element: element(),
            kind: OwnerKind::Allocation,
            borrow: OwnerBorrow::Exclusive,
        },
        BodyType::Sequence {
            element: element(),
            role: BorrowRole::Shared,
        },
    ];
    if body.callable_kind != ScalarCallableKind::Synchronous
        || body.callable_form != ScalarCallableForm::Ordinary
        || body.result != BodyType::Scalar(ScalarType::Bool)
        || body.parameters != parameters
    {
        return Err(invalid());
    }
    let [_, _, Statement::For {
        body: iteration, ..
    }, _] = body.statements.as_slice()
    else {
        return Err(invalid());
    };
    let [Statement::Match {
        scrutinee: Expression::Push { value, .. },
        ..
    }] = iteration.as_slice()
    else {
        return Err(invalid());
    };
    let binding = |id| Box::new(Expression::Binding { id });
    let ret = |value| Statement::Return {
        value: Expression::Bool { value },
    };
    let expected = [
        Statement::Let {
            id: 2,
            ty: BodyType::Scalar(ScalarType::Usize),
            initializer: Expression::CheckedArithmetic {
                operator: CheckedArithmetic::Subtract,
                left: Box::new(Expression::Capacity { owner: binding(0) }),
                right: Box::new(Expression::Len { owner: binding(0) }),
            },
        },
        Statement::If {
            condition: Expression::Compare {
                operator: Comparison::Greater,
                left: Box::new(Expression::SliceLen {
                    operand: binding(1),
                }),
                right: binding(2),
            },
            then_branch: vec![ret(false)],
            else_branch: vec![],
        },
        Statement::For {
            iterator: *binding(1),
            pattern: Pattern::Binding { id: 3 },
            body: vec![Statement::Match {
                scrutinee: Expression::Push {
                    owner: binding(0),
                    value: value.clone(),
                },
                arms: vec![
                    MatchArm {
                        pattern: Pattern::Err {
                            payload: Box::new(Pattern::Wildcard),
                        },
                        statements: vec![ret(false)],
                    },
                    MatchArm {
                        pattern: Pattern::Wildcard,
                        statements: vec![],
                    },
                ],
                temporary: None,
            }],
        },
        ret(true),
    ];
    if body.statements != expected {
        return Err(invalid());
    }
    match value.as_ref() {
        Expression::Binding { id: 3 } => Ok(None),
        Expression::Integer {
            ty: ScalarType::U8,
            value,
        } => Ok(Some(value.parse().map_err(validation)?)),
        _ => Err(invalid()),
    }
}

pub(super) fn row_byte(package: &Package, row: &Value, signature: &Value) -> Result<Option<u8>> {
    let contract = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing bounded byte append contract"))?;
    check_contract(package, contract, signature)?;
    byte(&unified_source::decode_row(package, row)?.body)
}

pub(super) fn lower(signature: &Value, byte: Option<u8>) -> Result<syn::Block> {
    let names = |slot: usize| -> Result<syn::Ident> {
        syn::parse_str(
            signature["parameters"][slot]["name"]
                .as_str()
                .ok_or_else(|| validation("missing bounded byte append parameter"))?,
        )
        .map_err(validation)
    };
    let output = names(0)?;
    let input = names(1)?;
    let byte = byte.map_or_else(|| quote::quote!(__byte), |value| quote::quote!(#value));
    Ok(syn::parse_quote!({
        let (__output, __input) = (#output, #input);
        let __room = llmlang_allocation_capacity(__output) - llmlang_allocation_len(__output);
        if __input.len() > __room { return Ok(false); }
        for &__byte in __input {
            if llmlang_allocation_push(__output, #byte).is_err() { return Ok(false); }
        }
        Ok(true)
    }))
}
