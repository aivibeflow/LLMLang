//! Check the exclusive single-cell update used by stdlib.append_byte.
use super::{changes, unified_source, validation, Package, Result};
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, Expression, Place, ScalarBody,
    ScalarCallableForm, ScalarCallableKind, ScalarType, Statement,
};
use serde_json::Value;

pub(super) fn covers(signature: &Value) -> bool {
    signature["result"] == "USize"
        && signature["parameters"]
            .as_array()
            .is_some_and(|parameters| {
                matches!(parameters.as_slice(), [bytes, index, value]
                    if bytes["type"] == "&mut [U8]" && index["type"] == "USize" && value["type"] == "U8")
            })
}

pub(super) fn matches_rule(signature: &Value, rule: &Value) -> bool {
    let parameters = &signature["parameters"];
    let names = (
        parameters[0]["name"].as_str(),
        parameters[1]["name"].as_str(),
        parameters[2]["name"].as_str(),
    );
    matches!(names, (Some(bytes), Some(index), Some(value))
        if rule["kind"] == "ensures" && rule["check_boundary"].is_null()
            && rule["predicate"] == format!("append_initialized_byte({bytes}, {index}, {value})"))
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
        return Err(validation(
            "exclusive byte update requires the exact append_initialized_byte rule",
        ));
    }
    use ScalarType::{Usize, U8};
    let word = BodyType::Scalar(Usize);
    let bind = |id| Box::new(Expression::Binding { id });
    let expected = [
        Statement::Let {
            id: 3,
            ty: word.clone(),
            initializer: Expression::SliceLen { operand: bind(0) },
        },
        Statement::If {
            condition: Expression::Compare {
                operator: Comparison::Less,
                left: bind(1),
                right: bind(3),
            },
            then_branch: vec![
                Statement::Assign {
                    place: Place::Element {
                        base: bind(0),
                        index: bind(1),
                    },
                    value: *bind(2),
                },
                Statement::Return {
                    value: Expression::CheckedArithmetic {
                        operator: CheckedArithmetic::Add,
                        left: bind(1),
                        right: Box::new(Expression::Integer {
                            ty: Usize,
                            value: "1".into(),
                        }),
                    },
                },
            ],
            else_branch: vec![Statement::Return { value: *bind(1) }],
        },
    ];
    if body.callable_kind != ScalarCallableKind::Synchronous
        || body.callable_form != ScalarCallableForm::Ordinary
        || body.parameters
            != [
                BodyType::Sequence {
                    element: Box::new(BodyType::Scalar(U8)),
                    role: BorrowRole::Exclusive,
                },
                word.clone(),
                BodyType::Scalar(U8),
            ]
        || body.result != word
        || body.statements != expected
    {
        return Err(validation(
            "exclusive byte update requires one guarded write at the exact index",
        ));
    }
    Ok(())
}

pub(super) fn check_row(package: &Package, row: &Value, signature: &Value) -> Result<()> {
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing byte update contract"))?;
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
                .ok_or_else(|| validation("missing byte update parameter"))?,
        )
        .map_err(validation)
    };
    let bytes = parse(0)?;
    let index = parse(1)?;
    let value = parse(2)?;
    Ok(syn::parse_quote!({
        let (__bytes, __index, __value) = (#bytes, #index, #value);
        if __index < __bytes.len() as u64 {
            __bytes[__index as usize] = __value;
            Ok(__index + 1)
        } else {
            Ok(__index)
        }
    }))
}
