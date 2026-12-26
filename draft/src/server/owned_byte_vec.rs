//! Check ownership for the local byte-vector copy and move fragment.
use super::{changes, native, validation, Package, Result};
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, Expression, OwnerBorrow, OwnerKind, Pattern, ScalarBody,
    ScalarCallableForm, ScalarCallableKind, ScalarType, Statement,
};
use serde_json::Value;

pub(super) fn covers(signature: &Value) -> bool {
    signature["result"] == "ByteVec"
        && signature["parameters"]
            .as_array()
            .is_some_and(|parameters| {
                matches!(parameters.as_slice(), [parameter]
                if matches!(parameter["type"].as_str(), Some("ByteSlice" | "ByteVec" | "Allocation<U8>")))
            })
}

fn owner(kind: OwnerKind) -> BodyType {
    BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind,
        borrow: OwnerBorrow::Owned,
    }
}

fn binding(id: u32) -> Box<Expression> {
    Box::new(Expression::Binding { id })
}

pub(super) fn checked_lowering(
    package: &Package,
    contract: &str,
    signature: &Value,
    body: &ScalarBody,
) -> Result<syn::Block> {
    if body.callable_kind != ScalarCallableKind::Synchronous
        || body.callable_form != ScalarCallableForm::Ordinary
        || body.result != owner(OwnerKind::Vector)
    {
        return Err(validation(
            "expected an ordinary synchronous owned ByteVec body",
        ));
    }
    let input: syn::Ident = syn::parse_str(
        signature["parameters"][0]["name"]
            .as_str()
            .ok_or_else(|| validation("missing ByteVec parameter name"))?,
    )
    .map_err(validation)?;

    match signature["parameters"][0]["type"].as_str() {
        Some("Allocation<U8>") if body.parameters == [owner(OwnerKind::Allocation)] => {
            changes::check_exact_function_contract(package, contract)?;
            if contract != changes::contract_identity(&package.manifest, "function", &Value::Null, std::iter::empty())?
                || body.statements != [Statement::Return { value: Expression::IntoValues { owner: binding(0) } }]
            {
                return Err(validation("allocation-to-vector requires one consuming return and the exact empty contract"));
            }
            Ok(syn::parse_quote!({ Ok(crate::llmlang_allocation_into_values(#input)) }))
        }
        Some("ByteVec") if body.parameters == [owner(OwnerKind::Vector)] => {
            if contract
                != changes::contract_identity(
                    &package.manifest,
                    "function",
                    &Value::Null,
                    std::iter::empty(),
                )?
            {
                return Err(validation(
                    "ByteVec move requires the exact empty provided contract",
                ));
            }
            check_move(body)?;
            // Each accepted alias transfers the same owner without observing
            // it. Returning the input performs the one transfer to the caller.
            Ok(syn::parse_quote!({ Ok(#input) }))
        }
        Some("ByteSlice")
            if body.parameters
                == [BodyType::Sequence {
                    element: Box::new(BodyType::Scalar(ScalarType::U8)),
                    role: BorrowRole::Shared,
                }] =>
        {
            if !admits_copy_contract(package, contract, signature)? {
                return Err(validation("ByteVec copy requires the exact copy rule"));
            }
            check_copy(body)?;
            // Iteration takes one shared byte at a time. At each push the
            // initialized length is the number of earlier visits and is
            // strictly below the reserved length of the very same slice.
            // into_values consumes the allocation and returns its storage.
            Ok(syn::parse_quote!({
                let __llmlang_bytes = #input;
                let mut __llmlang_owner = llmlang_allocate_values_or_abort::<u8>(__llmlang_bytes.len());
                for &__llmlang_byte in __llmlang_bytes {
                    let _ = llmlang_allocation_push(&mut __llmlang_owner, __llmlang_byte);
                }
                Ok(llmlang_allocation_into_values(__llmlang_owner))
            }))
        }
        _ => Err(validation(
            "expected the exact owned vector or shared byte-slice parameter",
        )),
    }
}

pub(super) fn is_copy_rule(signature: &Value, rule: &Value) -> bool {
    signature["parameters"][0]["name"]
        .as_str()
        .is_some_and(|parameter| {
            rule["kind"] == "ensures"
                && rule["predicate"] == format!("copies_sequence({parameter})")
                && rule["check_boundary"].is_null()
        })
}

pub(super) fn copy_operations_are_intrinsic(version: &str, catalog: &native::Catalog) -> bool {
    [
        "slice::len",
        "allocation::values",
        "allocation::push",
        "allocation::into_values",
    ]
    .into_iter()
    .all(|operation| native::collection_operation_is_intrinsic(operation, version, catalog))
}

fn admits_copy_contract(package: &Package, contract: &str, signature: &Value) -> Result<bool> {
    changes::check_exact_function_contract(package, contract)?;
    let mut rules = package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == contract);
    Ok(matches!((rules.next(), rules.next()), (Some(rule), None) if is_copy_rule(signature, rule)))
}

fn check_move(body: &ScalarBody) -> Result<()> {
    let invalid =
        || validation("ByteVec move requires one live owner and a single consuming return");
    let Some((Statement::Return { value }, aliases)) = body.statements.split_last() else {
        return Err(invalid());
    };
    let mut live = 0;
    for statement in aliases {
        let Statement::Let {
            id,
            ty,
            initializer: Expression::Binding { id: previous },
        } = statement
        else {
            return Err(invalid());
        };
        if *previous != live || *ty != owner(OwnerKind::Vector) {
            return Err(invalid());
        }
        live = *id;
    }
    if *value != *binding(live) {
        return Err(invalid());
    }
    Ok(())
}

fn check_copy(body: &ScalarBody) -> Result<()> {
    let expected = [
        Statement::Let {
            id: 1,
            ty: owner(OwnerKind::Allocation),
            initializer: Expression::Values {
                capacity: Box::new(Expression::SliceLen {
                    operand: binding(0),
                }),
            },
        },
        Statement::For {
            iterator: *binding(0),
            pattern: Pattern::Binding { id: 2 },
            body: vec![Statement::Discard {
                value: Expression::Push {
                    owner: binding(1),
                    value: binding(2),
                },
            }],
        },
        Statement::Return {
            value: Expression::IntoValues { owner: binding(1) },
        },
    ];
    if body.statements != expected {
        return Err(validation(
            "ByteVec copy requires a reservation for the same slice, one exclusive push per byte and a consuming return",
        ));
    }
    Ok(())
}
