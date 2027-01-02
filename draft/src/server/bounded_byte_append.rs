//! Check the typed capacity guard and traversal of a bounded byte append.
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
        native::SLICE_LEN,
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
    // Validation establishes canonical binding numbering and types. Track
    // the actual definitions below, including the loop-local element.
    body.validate().map_err(validation)?;
    let [
        Statement::Let {
            id: room, ty: BodyType::Scalar(ScalarType::Usize),
            initializer: Expression::CheckedArithmetic {
                operator: CheckedArithmetic::Subtract, left: capacity, right: used,
            },
        },
        Statement::If {
            condition: Expression::Compare { operator, left, right },
            then_branch, else_branch,
        },
        Statement::For {
            iterator: Expression::Binding { id: source },
            pattern: Pattern::Binding { id: item }, body: iteration,
        },
        Statement::Return { value: Expression::Bool { value: true } },
    ] = body.statements.as_slice() else { return Err(invalid()) };
    let is_output = |owner: &Expression| matches!(owner, Expression::Binding { id: 0 });
    let rejects = |branch: &[Statement]| matches!(branch,
        [Statement::Return { value: Expression::Bool { value: false } }]);
    if !matches!(capacity.as_ref(), Expression::Capacity { owner } if is_output(owner))
        || !matches!(used.as_ref(), Expression::Len { owner } if is_output(owner))
        || !rejects(then_branch) || !else_branch.is_empty()
    {
        return Err(invalid());
    }
    // These operands are pure reads of an immutable length and a local
    // word. Reversing their order must also reverse the strict comparison.
    let (needed, available) = match operator {
        Comparison::Greater => (left, right),
        Comparison::Less => (right, left),
        _ => return Err(invalid()),
    };
    let Expression::SliceLen { operand } = needed.as_ref() else { return Err(invalid()) };
    if *source != 1 || !matches!(operand.as_ref(), Expression::Binding { id } if id == source)
        || !matches!(available.as_ref(), Expression::Binding { id } if id == room)
    {
        return Err(invalid());
    }
    let [Statement::Match {
        scrutinee: Expression::Push { owner, value }, arms, temporary: None,
    }] = iteration.as_slice() else { return Err(invalid()) };
    let [
        MatchArm { pattern: Pattern::Err { payload }, statements: failure },
        MatchArm { pattern: Pattern::Wildcard, statements: success },
    ] = arms.as_slice() else { return Err(invalid()) };
    if !is_output(owner) || !matches!(payload.as_ref(), Pattern::Wildcard)
        || !rejects(failure) || !success.is_empty()
    {
        return Err(invalid());
    }
    match value.as_ref() {
        Expression::Binding { id } if id == item => Ok(None),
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
    let length = super::primitive_contracts::sequence_length(syn::parse_quote!(__input));
    let byte = byte.map_or_else(|| quote::quote!(__byte), |value| quote::quote!(#value));
    Ok(syn::parse_quote!({
        let (__output, __input) = (#output, #input);
        let __room = llmlang_allocation_capacity(__output) - llmlang_allocation_len(__output);
        if #length > __room { return Ok(false); }
        for &__byte in __input {
            if llmlang_allocation_push(__output, #byte).is_err() { return Ok(false); }
        }
        Ok(true)
    }))
}
