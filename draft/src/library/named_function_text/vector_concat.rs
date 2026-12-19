//! Straight-line composition of the two exact U8 vector operations.
use crate::{
    canonical_ast::{
        BodyType, BorrowRole, Expression, OwnerBorrow, OwnerKind, PackageCall,
        PackageCallSignature, ScalarBody, ScalarType, Statement,
    },
    invalid, Result,
};
use syn::{Block, Expr, Ident, Lit, Pat, RangeLimits, Stmt};

pub type Inputs = Vec<Input>;

#[derive(Debug)]
pub enum Input {
    Parameter(usize),
    Literal(Vec<u8>),
}

pub(super) fn parameters(signature: &str) -> Option<[Ident; 2]> {
    let text = signature.strip_prefix('(')?.strip_suffix(") -> ByteVec")?;
    let (first, second) = text.split_once(", ")?;
    let parse =
        |parameter: &str| syn::parse_str::<Ident>(parameter.strip_suffix(": ByteSlice")?).ok();
    let names = [parse(first)?, parse(second)?];
    (names[0] != names[1]).then_some(names)
}

fn identifier(expression: &Expr) -> Option<&Ident> {
    let Expr::Path(path) = expression else {
        return None;
    };
    (path.attrs.is_empty() && path.qself.is_none())
        .then(|| path.path.get_ident())
        .flatten()
}

fn operands<'a>(
    expr: &'a Expr,
    name: &str,
) -> Option<&'a syn::punctuated::Punctuated<Expr, syn::Token![,]>> {
    let Expr::Call(call) = expr else { return None };
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    (call.attrs.is_empty()
        && path.attrs.is_empty()
        && path.qself.is_none()
        && path.path.leading_colon.is_none()
        && path.path.segments.len() == 2
        && path.path.segments[0].ident == "stdlib"
        && path.path.segments[1].ident == name
        && path
            .path
            .segments
            .iter()
            .all(|segment| segment.arguments.is_empty()))
    .then_some(&call.args)
}

fn input(expr: &Expr, names: &[Ident; 2]) -> Option<Input> {
    let base = if let Expr::Reference(reference) = expr {
        let Expr::Index(index) = reference.expr.as_ref() else {
            return None;
        };
        let Expr::Range(range) = index.index.as_ref() else {
            return None;
        };
        if !reference.attrs.is_empty()
            || reference.mutability.is_some()
            || !index.attrs.is_empty()
            || !range.attrs.is_empty()
            || !matches!(range.limits, RangeLimits::HalfOpen(_))
            || range.start.is_some()
            || range.end.is_some()
        {
            return None;
        }
        index.expr.as_ref()
    } else {
        expr
    };
    if let Expr::Lit(lit) = base {
        if let Lit::ByteStr(bytes) = &lit.lit {
            if lit.attrs.is_empty() && bytes.suffix().is_empty() {
                return Some(Input::Literal(bytes.value()));
            }
        }
    }
    let name = identifier(base)?;
    names
        .iter()
        .position(|expected| expected == name)
        .map(Input::Parameter)
}

pub(super) fn historical_vector_type(path: &syn::Path) -> bool {
    path.leading_colon.is_none() && path.segments.len() == 1
        && path.segments.first().is_some_and(|segment| {
            segment.ident == "Vec" && matches!(&segment.arguments,
                syn::PathArguments::AngleBracketed(arguments) if arguments.colon2_token.is_none()
                    && arguments.args.len() == 1
                    && matches!(arguments.args.first(), Some(syn::GenericArgument::Type(syn::Type::Path(item)))
                        if item.qself.is_none() && item.path.is_ident("u8")))
        })
}

fn vector_type(ty: &syn::Type) -> bool {
    matches!(ty, syn::Type::Path(path) if path.qself.is_none()
        && (path.path.is_ident("ByteVec") || historical_vector_type(&path.path)))
}

pub(super) fn parse(block: &Block, names: &[Ident; 2]) -> Result<Inputs> {
    let unsupported =
        || invalid("expected one U8 vector clone, ordered appends and an owned return");
    let [Stmt::Local(local), tail @ .., Stmt::Expr(returned, None)] = block.stmts.as_slice() else {
        return Err(unsupported());
    };
    let owner = match &local.pat {
        Pat::Type(typed) if typed.attrs.is_empty() && vector_type(&typed.ty) => typed.pat.as_ref(),
        pat => pat,
    };
    let Pat::Ident(owner) = owner else {
        return Err(unsupported());
    };
    if !local.attrs.is_empty()
        || !owner.attrs.is_empty()
        || owner.by_ref.is_some()
        || owner.mutability.is_none()
        || owner.subpat.is_some()
        || names.contains(&owner.ident)
        || identifier(returned) != Some(&owner.ident)
        || tail.is_empty()
    {
        return Err(unsupported());
    }
    let initializer = local
        .init
        .as_ref()
        .filter(|init| init.diverge.is_none())
        .ok_or_else(unsupported)?;
    let clone = operands(&initializer.expr, "to_vec")
        .filter(|args| args.len() == 1)
        .ok_or_else(unsupported)?;
    let mut inputs = vec![input(&clone[0], names).ok_or_else(unsupported)?];
    for statement in tail {
        let Stmt::Expr(expr, Some(_)) = statement else {
            return Err(unsupported());
        };
        let append = operands(expr, "extend_from_slice")
            .filter(|args| args.len() == 2)
            .ok_or_else(unsupported)?;
        if identifier(&append[0]) != Some(&owner.ident) {
            return Err(unsupported());
        }
        inputs.push(input(&append[1], names).ok_or_else(unsupported)?);
    }
    Ok(inputs)
}

pub(super) fn project(
    inputs: &[Input],
    clone: &PackageCall,
    append: &PackageCall,
) -> Result<ScalarBody> {
    if clone.qualified_interface != "stdlib.to_vec"
        || append.qualified_interface != "stdlib.extend_from_slice"
    {
        return Err(invalid(
            "vector concatenation requires the ordered clone and append requirements",
        ));
    }
    let clone_signature = PackageCallSignature::byte_vector(clone)?;
    let append_signature = PackageCallSignature::byte_vector(append)?;
    let element = Box::new(BodyType::Scalar(ScalarType::U8));
    let sequence = BodyType::Sequence {
        role: BorrowRole::Shared,
        element: element.clone(),
    };
    let vector = BodyType::Owner {
        element,
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    let owner = || Expression::Binding { id: 2 };
    let operand = |input: &Input| match input {
        Input::Parameter(index) => Expression::Binding { id: *index as u32 },
        Input::Literal(bytes) => Expression::ByteString {
            length: bytes.len() as u64,
            bytes: bytes.clone(),
        },
    };
    let mut statements = vec![Statement::Let {
        id: 2,
        ty: vector.clone(),
        initializer: Expression::PackageCall {
            reference: clone.clone(),
            signature: clone_signature,
            arguments: vec![operand(&inputs[0])],
        },
    }];
    for input in &inputs[1..] {
        statements.push(Statement::Discard {
            value: Expression::PackageCall {
                reference: append.clone(),
                signature: append_signature.clone(),
                arguments: vec![owner(), operand(input)],
            },
        });
    }
    statements.push(Statement::Return { value: owner() });
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![sequence; 2],
        result: vector,
        statements,
    })
}
