//! Check the canonical shared byte search used by stdlib.first_byte.
use super::{changes, unified_source, validation, Package, Result};
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, Expression, LoopDirection, LoopMeasure,
    Place, ScalarBody, ScalarCallableForm, ScalarCallableKind, ScalarType, Statement,
};
use serde_json::Value;

pub(super) fn covers(signature: &Value) -> bool {
    signature["result"] == "Option<USize>"
        && signature["parameters"]
            .as_array()
            .is_some_and(|parameters| {
                matches!(parameters.as_slice(), [bytes, needle]
                if bytes["type"] == "ByteSlice" && needle["type"] == "U8")
            })
}

pub(super) fn matches_rule(signature: &Value, rule: &Value) -> bool {
    let bytes = signature["parameters"][0]["name"].as_str();
    let needle = signature["parameters"][1]["name"].as_str();
    matches!((bytes, needle), (Some(bytes), Some(needle))
        if rule["kind"] == "ensures" && rule["check_boundary"].is_null()
            && rule["predicate"] == format!("first_byte({bytes}, {needle})"))
}

pub(super) fn check(
    package: &Package,
    signature: &Value,
    body: &ScalarBody,
    provided: &str,
) -> Result<()> {
    changes::check_exact_function_contract(package, provided)?;
    let mut rules = package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == provided);
    if !matches!((rules.next(), rules.next()), (Some(rule), None) if matches_rule(signature, rule))
    {
        return Err(validation("byte search requires the exact first_byte rule"));
    }

    use ScalarType::{Usize, U8};
    let word = BodyType::Scalar(Usize);
    let bind = |id| Box::new(Expression::Binding { id });
    let integer = |value: &str| Expression::Integer {
        ty: Usize,
        value: value.into(),
    };
    let expected = [
        Statement::Let {
            id: 2,
            ty: word.clone(),
            initializer: integer("0"),
        },
        Statement::Let {
            id: 3,
            ty: word.clone(),
            initializer: Expression::SliceLen { operand: bind(0) },
        },
        Statement::While {
            condition: Expression::Compare {
                operator: Comparison::Less,
                left: bind(2),
                right: bind(3),
            },
            measure: LoopMeasure {
                counter: 2,
                bound: *bind(3),
                direction: LoopDirection::IncrementToBound,
            },
            body: vec![
                Statement::If {
                    condition: Expression::Compare {
                        operator: Comparison::Equal,
                        left: Box::new(Expression::Index {
                            base: bind(0),
                            index: bind(2),
                        }),
                        right: bind(1),
                    },
                    then_branch: vec![Statement::Return {
                        value: Expression::SomeInteger {
                            payload: Usize,
                            operand: bind(2),
                        },
                    }],
                    else_branch: vec![],
                },
                Statement::Assign {
                    place: Place::Local { id: 2 },
                    value: Expression::CheckedArithmetic {
                        operator: CheckedArithmetic::Add,
                        left: bind(2),
                        right: Box::new(integer("1")),
                    },
                },
            ],
        },
        Statement::Return {
            value: Expression::OptionNone { payload: Usize },
        },
    ];
    if body.callable_kind != ScalarCallableKind::Synchronous
        || body.callable_form != ScalarCallableForm::Ordinary
        || body.parameters
            != [
                BodyType::Sequence {
                    element: Box::new(BodyType::Scalar(U8)),
                    role: BorrowRole::Shared,
                },
                BodyType::Scalar(U8),
            ]
        || body.result != BodyType::Option(Box::new(word))
        || body.statements != expected
    {
        return Err(validation(
            "byte search requires the exact unit-step scan and first-match exit",
        ));
    }
    Ok(())
}

pub(super) fn check_row(package: &Package, row: &Value, signature: &Value) -> Result<()> {
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing byte search contract"))?;
    check(
        package,
        signature,
        &unified_source::decode_row(package, row)?.body,
        provided,
    )
}

pub(super) fn lower(signature: &Value) -> Result<syn::Block> {
    let parse = |index: usize| -> Result<syn::Ident> {
        syn::parse_str(
            signature["parameters"][index]["name"]
                .as_str()
                .ok_or_else(|| validation("missing byte search parameter"))?,
        )
        .map_err(validation)
    };
    let bytes = parse(0)?;
    let needle = parse(1)?;
    Ok(syn::parse_quote!({
        let (__bytes, __needle) = (#bytes, #needle);
        Ok(__bytes.iter().position(|&byte| byte == __needle).map(|index| index as u64))
    }))
}
