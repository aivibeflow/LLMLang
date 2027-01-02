//! Named source for the shipped decimal record call composition.
use super::ScalarReference;
use crate::{
    canonical_ast::{
        ArgumentRole, BodyType, BorrowRole, Expression, ScalarBody, ScalarType, Statement,
    },
    invalid, Result,
};
use syn::{Block, Ident};

pub(super) fn parameters(signature: &str) -> Option<[Ident; 2]> {
    let parameters = signature.strip_prefix('(')?.strip_suffix(") -> USize")?;
    let (dst, value) = parameters.split_once(": \"&mut [U8]\", ")?;
    let value = value.strip_suffix(": U64")?;
    Some([syn::parse_str(dst).ok()?, syn::parse_str(value).ok()?])
}

pub(super) fn body(
    block: &Block,
    names: &[Ident; 2],
    evidence: &[ScalarReference],
) -> Result<ScalarBody> {
    let [dst, value] = names;
    let [write, construct] = crate::canonical_ast::decimal_text::writer_paths(block)
        .ok_or_else(|| invalid("expected qualified writer and constructor paths"))?;
    let expected: Block = syn::parse_quote!({
        #write(#dst, #construct(#value))
    });
    if super::compound::render(block)? != super::compound::render(&expected)? {
        return Err(invalid(
            "expected the exact decimal writer and record constructor call composition",
        ));
    }
    let [ScalarReference::RecordDirect {
        reference: writer,
        signature: outer,
    }, ScalarReference::RecordDirect {
        reference: constructor,
        signature: inner,
    }] = evidence
    else {
        return Err(invalid(
            "decimal writer requires two ordered typed record references",
        ));
    };
    let slice = BodyType::Sequence {
        role: BorrowRole::Exclusive,
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
    };
    let value = BodyType::Scalar(ScalarType::U64);
    let result = BodyType::Scalar(ScalarType::Usize);
    if !matches!(&inner.result, BodyType::Record(_))
        || inner.parameters != [value.clone()]
        || outer.parameters != [slice.clone(), inner.result.clone()]
        || outer.result != result
    {
        return Err(invalid(
            "decimal writer call operands disagree with their retained exact types",
        ));
    }
    writer.validate()?;
    constructor.validate()?;
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice, value],
        result,
        statements: vec![Statement::Return {
            value: Expression::InterfaceCall {
                reference: writer.clone(),
                signature: outer.clone(),
                argument_roles: vec![ArgumentRole::Exclusive, ArgumentRole::Value],
                arguments: vec![
                    Expression::Binding { id: 0 },
                    Expression::InterfaceCall {
                        reference: constructor.clone(),
                        signature: inner.clone(),
                        argument_roles: vec![],
                        arguments: vec![Expression::Binding { id: 1 }],
                    },
                ],
            },
        }],
    })
}
