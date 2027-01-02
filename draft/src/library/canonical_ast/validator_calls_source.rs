//! Read direct calls and checked conversion syntax for the ordinary validator.
//! The surrounding replay retains proof obligations and admission decisions.

use super::{
    byte_expression_source as bx, AuthoredExpression as E, AuthoredStatement as S, BodyType,
    BorrowRole, Comparison, ConversionMode, DirectCall, DirectCallSignature, ScalarCallSignature,
    ScalarType, portable_frame_capacity, portable_frame_layout,
    portable_frame_signed_read, portable_frame_stride, empty_length_contract,
};
use syn::{Expr, ExprCall, ExprCast, ExprLit, ExprPath, Lit, Type};

pub trait Context {
    type Error;

    fn binding(&self, path: &ExprPath) -> Result<String, Self::Error>;
    fn is_immutable_scalar(&self, name: &str, ty: ScalarType) -> bool;
}

pub trait CallContext: Context {
    /// Resolve the exact implementation and contract in the candidate's
    /// package. The resolver checks active identity and the declaration.
    fn resolve(&mut self, reference: &DirectCall) -> Result<Option<ResolvedCall>, Self::Error>;
    fn expression(&mut self, source: &Expr) -> Result<bx::Typed, Self::Error>;
}

pub struct ResolvedCall {
    pub reference: DirectCall,
    pub signature: DirectCallSignature,
}

#[derive(Debug)]
pub enum ProjectionError<E> {
    Shape(&'static str),
    Context(E),
}

fn scalar(ty: ScalarType) -> BodyType {
    BodyType::Scalar(ty)
}

fn byte_slice() -> BodyType {
    BodyType::Sequence {
        element: Box::new(scalar(ScalarType::U8)),
        role: BorrowRole::Shared,
    }
}

/// The four ordinary providers and the typed roles expected at their sites.
/// Knowing this signature does not bypass the supplied package resolver.
pub fn expected_signature(reference: &DirectCall) -> Option<DirectCallSignature> {
    use ScalarType::I32;
    if reference.required_contract_hash != empty_length_contract() {
        return None;
    }
    let parameters = match reference.impl_hash.as_str() {
        pin if pin == portable_frame_capacity() => vec![I32, I32],
        pin if pin == portable_frame_stride() => vec![I32],
        pin if pin == portable_frame_signed_read() || pin == portable_frame_layout() => {
            return DirectCallSignature::borrowed(vec![byte_slice(), scalar(I32)], scalar(I32))
                .ok();
        }
        _ => return None,
    };
    Some(
        ScalarCallSignature {
            parameters,
            result: I32,
        }
        .into(),
    )
}

fn string_pin(source: Option<&Expr>) -> Option<String> {
    match source.map(bx::unparenthesized) {
        Some(Expr::Lit(ExprLit {
            attrs,
            lit: Lit::Str(value),
        })) if attrs.is_empty() && value.suffix().is_empty() => Some(value.value()),
        _ => None,
    }
}

fn proof(source: ScalarType, target: ScalarType, operand: E) -> bx::Typed {
    (
        E::IntegerConversion {
            source,
            target,
            mode: ConversionMode::Proof,
            operand: Box::new(operand),
        },
        scalar(target),
    )
}

fn target(cast: &ExprCast, target: &str) -> bool {
    cast.attrs.is_empty()
        && matches!(cast.ty.as_ref(), Type::Path(path) if path.qself.is_none() && path.path.is_ident(target))
}

/// Recognize the layout provider's dependent count conversion. Its Proof
/// mode retains the obligation to establish the count bound at the call site.
pub fn layout_count<'a>(cast: &'a ExprCast, reference: &DirectCall) -> Option<&'a Expr> {
    if reference.impl_hash == portable_frame_layout()
        && reference.required_contract_hash == empty_length_contract()
        && target(cast, "I32")
    {
        Some(&cast.expr)
    } else {
        None
    }
}

pub fn layout_count_conversion((operand, ty): bx::Typed) -> Option<bx::Typed> {
    (ty == scalar(ScalarType::Usize)).then(|| proof(ScalarType::Usize, ScalarType::I32, operand))
}

/// Read an ordinary validator call with literal implementation and contract
/// pins, requiring the exact resolved signature with its declared roles.
pub fn project_call<C: CallContext>(
    call: &ExprCall,
    context: &mut C,
) -> Result<Option<bx::Typed>, ProjectionError<C::Error>> {
    let Expr::Path(callee) = call.func.as_ref() else {
        return Ok(None);
    };
    if !callee.path.is_ident("call") {
        return Ok(None);
    }
    if !call.attrs.is_empty() || !callee.attrs.is_empty() || callee.qself.is_some() {
        return Err(ProjectionError::Shape("expected a direct source call"));
    }
    let mut arguments = call.args.iter();
    let reference = DirectCall {
        impl_hash: string_pin(arguments.next())
            .ok_or(ProjectionError::Shape("missing literal implementation pin"))?,
        required_contract_hash: string_pin(arguments.next())
            .ok_or(ProjectionError::Shape("missing literal contract pin"))?,
    };
    let expected = expected_signature(&reference).ok_or(ProjectionError::Shape(
        "unknown exact validator provider or contract",
    ))?;
    let resolved = context
        .resolve(&reference)
        .map_err(ProjectionError::Context)?
        .ok_or(ProjectionError::Shape("missing exact validator provider"))?;
    if resolved.reference != reference || resolved.signature != expected {
        return Err(ProjectionError::Shape(
            "validator provider identity or roles changed",
        ));
    }
    let parameters = match &resolved.signature {
        DirectCallSignature::Scalar(signature) => {
            signature.parameters.iter().copied().map(scalar).collect()
        }
        DirectCallSignature::Borrowed { parameters, .. } => parameters.clone(),
        DirectCallSignature::Checked { .. } => unreachable!("exact ordinary signature validated"),
    };
    if arguments.len() != parameters.len() {
        return Err(ProjectionError::Shape(
            "validator provider argument count changed",
        ));
    }
    let mut values = Vec::with_capacity(parameters.len());
    for (index, (source, expected_type)) in arguments.zip(parameters).enumerate() {
        let source = bx::unparenthesized(source);
        let dependent = match source {
            Expr::Cast(cast) if index == 1 => layout_count(cast, &reference),
            _ => None,
        };
        let (value, ty) = if let Some(operand) = dependent {
            layout_count_conversion(
                context
                    .expression(operand)
                    .map_err(ProjectionError::Context)?,
            )
            .ok_or(ProjectionError::Shape(
                "layout count conversion requires USize",
            ))?
        } else {
            context
                .expression(source)
                .map_err(ProjectionError::Context)?
        };
        if ty != expected_type
            || expected_type == byte_slice()
                && !(matches!(source, Expr::Path(_)) && matches!(value, E::Name(_)))
        {
            return Err(ProjectionError::Shape(
                "validator provider argument type or role changed",
            ));
        }
        values.push(value);
    }
    Ok(Some((
        E::DirectCall {
            reference,
            signature: resolved.signature,
            arguments: values,
        },
        scalar(ScalarType::I32),
    )))
}

fn rejects(statement: &S, name: &str, operator: Comparison, ty: ScalarType, literal: &str) -> bool {
    matches!(statement, S::If {
        condition: E::Compare { operator: compared, left, right }, then_branch, else_branch,
    } if *compared == operator
        && matches!(left.as_ref(), E::Name(tested) if tested == name)
        && matches!(right.as_ref(), E::Integer { ty: actual, value } if *actual == ty && value == literal)
        && matches!(then_branch.as_slice(), [S::Return(E::Bool(false))])
        && else_branch.is_empty())
}

/// Lower a cast at the fallthrough of the immediately preceding typed
/// reject in its enclosing block. No cast is inferred from a mutable slot.
pub fn guarded_conversion<C: Context>(
    cast: &ExprCast,
    previous: &[S],
    context: &C,
) -> Result<Option<bx::Typed>, C::Error> {
    use ScalarType::{Usize, I32, U8};
    let Expr::Path(operand) = bx::unparenthesized(&cast.expr) else {
        return Ok(None);
    };
    if !operand.attrs.is_empty() {
        return Ok(None);
    }
    let Some(guard) = previous.last() else {
        return Ok(None);
    };
    let name = context.binding(operand)?;
    let (source, target) = if target(cast, "I32")
        && context.is_immutable_scalar(&name, Usize)
        && rejects(guard, &name, Comparison::Greater, Usize, "2147483647")
    {
        (Usize, I32)
    } else if target(cast, "USize")
        && context.is_immutable_scalar(&name, I32)
        && rejects(guard, &name, Comparison::Less, I32, "0")
    {
        (I32, Usize)
    } else if target(cast, "U8")
        && context.is_immutable_scalar(&name, I32)
        && rejects(guard, &name, Comparison::Less, I32, "0")
        && matches!(previous, [.., S::Let {
            name: selected, ty, initializer: E::DirectCall { reference, signature, arguments }
        }, _] if selected == &name
            && *ty == scalar(I32)
            && reference.impl_hash == portable_frame_signed_read()
            && expected_signature(reference).as_ref() == Some(signature)
            && matches!(arguments.as_slice(), [E::Name(_), E::Name(offset)]
                if context.is_immutable_scalar(offset, I32)))
    {
        (I32, U8)
    } else {
        return Ok(None);
    };
    Ok(Some(proof(source, target, E::Name(name))))
}
