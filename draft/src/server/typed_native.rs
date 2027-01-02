//! Emit canonical statements with optional access to a checked append provider.

use crate::{native, obligations::ResolvedCall, scalar_source, validation, Result};
use llmlang_spg::canonical_ast::{
    ArgumentRole, BodyType, BorrowRole, CheckedArithmetic as Arith, Comparison, ConversionMode,
    DirectCallSignature, OwnerBorrow, OwnerKind,
    Expression as E, PackageCall, PackageCallSignature, Pattern, Place,
    ScalarBody, ScalarType, Statement as S,
};
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use std::collections::BTreeMap;
use syn::{Block, Ident, LitByteStr};

fn local(id: u32) -> Ident {
    format_ident!("b{id}")
}

fn scalar(ty: ScalarType) -> Result<Ident> {
    match ty {
        ScalarType::Bool => Ok(format_ident!("bool")),
        ScalarType::U8 | ScalarType::Usize => scalar_source::rust_integer(match ty {
            ScalarType::U8 => "u8",
            _ => "usize",
        })
        .ok_or_else(|| validation("missing ordinary renderer scalar type")),
        _ => Err(validation("unsupported renderer scalar type")),
    }
}

fn byte_type() -> BodyType {
    BodyType::Scalar(ScalarType::U8)
}

fn rust_type(ty: &BodyType) -> Result<TokenStream> {
    Ok(match ty {
        BodyType::Scalar(ty) => {
            let ty = scalar(*ty)?;
            quote!(#ty)
        }
        BodyType::Owner { element, kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned }
            if **element == byte_type() => quote!(Vec<u8>),
        BodyType::Sequence { element, role: BorrowRole::Shared }
            if **element == byte_type() => quote!(&[u8]),
        BodyType::Array { element, length } if **element == byte_type() => {
            let length = usize::try_from(*length).map_err(validation)?;
            quote!([u8; #length])
        }
        _ => return Err(validation("unsupported renderer local type")),
    })
}

fn pattern(value: &Pattern) -> Result<TokenStream> {
    match value {
        Pattern::Wildcard => Ok(quote!(_)),
        Pattern::ByteRanges { ranges } if !ranges.is_empty() => {
            let ranges = ranges.iter().map(|range| {
                let (start, end) = (range.start, range.end);
                if start == end {
                    quote!(#start)
                } else {
                    quote!(#start..=#end)
                }
            });
            Ok(quote!(#(#ranges)|*))
        }
        _ => Err(validation("unsupported renderer byte pattern")),
    }
}

struct Emitter<'a> {
    append: Option<(&'a PackageCall, &'a ResolvedCall, u32)>,
    direct: Option<&'a ResolvedCall>,
    writes: usize,
}

impl Emitter<'_> {
    fn package_call(
        &mut self, reference: &PackageCall, signature: &PackageCallSignature, arguments: &[E],
    ) -> Result<TokenStream> {
        let (required, call, destination) = self.append
            .ok_or_else(|| validation("unexpected package call in a closed body"))?;
        let [E::Binding { id }, bytes] = arguments else {
            return Err(validation("reserved renderer append changed its destination or operands"));
        };
        if *id != destination || reference != required || *signature != PackageCallSignature::bounded_byte_append(required).map_err(validation)? {
            return Err(validation("reserved renderer append changed its checked requirement"));
        }
        let symbol = native::source_symbol(&call.callee_impl_hash);
        let shared = self.expression(bytes)?;
        let shared = if matches!(bytes, E::ArrayLiteral { .. }) { quote!(&(#shared)[..]) } else { shared };
        self.writes += 1;
        let output = local(destination);
        Ok(quote!(#symbol(&mut #output, #shared)?))
    }

    fn expression(&mut self, value: &E) -> Result<TokenStream> {
        Ok(match value {
            E::Bool { value } => quote!(#value),
            E::Integer { ty, value } => format!("{value}{}", scalar(*ty)?)
                .parse()
                .map_err(validation)?,
            E::Binding { id } => {
                let id = local(*id);
                quote!(#id)
            }
            E::IntegerConversion {
                source: ScalarType::U8,
                target: ScalarType::Usize,
                mode: ConversionMode::Proof,
                operand,
            } => {
                let value = self.expression(operand)?;
                quote!(u64::from(#value))
            }
            E::ByteString { length, bytes }
                if usize::try_from(*length).ok() == Some(bytes.len()) =>
            {
                let bytes = LitByteStr::new(bytes, Span::call_site());
                quote!(&(#bytes)[..])
            }
            E::LogicalAnd { left, right }
            | E::LogicalOr { left, right }
            | E::Compare { left, right, .. } => {
                let left = self.expression(left)?;
                let right = self.expression(right)?;
                let operator = match value {
                    E::LogicalAnd { .. } => quote!(&&),
                    E::LogicalOr { .. } => quote!(||),
                    E::Compare { operator, .. } => match operator {
                        Comparison::Equal => quote!(==),
                        Comparison::NotEqual => quote!(!=),
                        Comparison::Less => quote!(<),
                        Comparison::LessOrEqual => quote!(<=),
                        Comparison::Greater => quote!(>),
                        Comparison::GreaterOrEqual => quote!(>=),
                    },
                    _ => unreachable!(),
                };
                quote!(((#left) #operator (#right)))
            }
            E::LogicalNot { operand } => {
                let operand = self.expression(operand)?;
                quote!(!(#operand))
            }
            E::CheckedArithmetic {
                operator,
                left,
                right,
            } => {
                let left = self.expression(left)?;
                let right = self.expression(right)?;
                let method = match operator {
                    Arith::Add => format_ident!("checked_add"),
                    Arith::Subtract => format_ident!("checked_sub"),
                    Arith::Multiply => format_ident!("checked_mul"),
                    Arith::Divide => {
                        return Ok(quote!({
                            let (dividend, divisor) = (#left, #right);
                            if divisor == 0 { return Err(LlmlangError::DivisionByZero); }
                            dividend.checked_div(divisor).ok_or(LlmlangError::ArithmeticOverflow)?
                        }));
                    }
                    Arith::Remainder => return Err(validation("unexpected renderer remainder")),
                };
                quote!((#left).#method(#right).ok_or(LlmlangError::ArithmeticOverflow)?)
            }
            E::SliceLen { operand } => {
                let operand = self.expression(operand)?;
                // The correspondence witness is explicitly built for Linux x86-64.
                quote!((#operand).len() as u64)
            }
            E::Len { owner } | E::Capacity { owner }
                if self.append.is_some_and(|(_, _, id)| **owner == E::Binding { id }) =>
            {
                let intrinsic = if matches!(value, E::Len { .. }) { format_ident!("llmlang_allocation_len") }
                    else { format_ident!("llmlang_allocation_capacity") };
                let output = self.expression(owner)?;
                quote!(crate::#intrinsic(&#output) as u64)
            }
            E::SomeInteger { operand, .. } => {
                let operand = self.expression(operand)?;
                quote!(core::option::Option::Some(#operand))
            }
            E::OptionNone { .. } => quote!(core::option::Option::None),
            E::Ok { operand } | E::Err { operand } => {
                let constructor = if matches!(value, E::Ok { .. }) { quote!(Ok) } else { quote!(Err) };
                let operand = self.expression(operand)?;
                quote!(core::result::Result::#constructor(#operand))
            }
            E::Index { base, index } => {
                let base = self.expression(base)?;
                let index = self.expression(index)?;
                quote!(*(#base).get(usize::try_from(#index)
                    .map_err(|_| LlmlangError::InvalidInput)?).ok_or(LlmlangError::InvalidInput)?)
            }
            E::RangeSlice { base, start, end } => {
                let base = self.expression(base)?;
                let start = self.expression(start)?;
                let start =
                    quote!(usize::try_from(#start).map_err(|_| LlmlangError::InvalidInput)?);
                let range = if let Some(end) = end {
                    let end = self.expression(end)?;
                    quote!(#start..usize::try_from(#end).map_err(|_| LlmlangError::InvalidInput)?)
                } else {
                    quote!(#start..)
                };
                quote!((#base).get(#range).ok_or(LlmlangError::InvalidInput)?)
            }
            E::ArrayLiteral { length, elements }
                if usize::try_from(*length).ok() == Some(elements.len()) =>
            {
                let elements = elements
                    .iter()
                    .map(|element| self.expression(element))
                    .collect::<Result<Vec<_>>>()?;
                quote!([#(#elements),*])
            }
            E::DirectCall {
                reference,
                signature: DirectCallSignature::Borrowed { parameters, argument_roles, .. },
                arguments,
            } => {
                let call = self.direct.take().ok_or_else(|| validation("unplanned direct call"))?;
                if call.binding.is_some() || call.callee_impl_hash != reference.impl_hash
                    || call.required_contract_hash != reference.required_contract_hash
                {
                    return Err(validation("direct call differs from the checked provider"));
                }
                let symbol = native::source_symbol(&reference.impl_hash);
                if arguments.len() != parameters.len() || arguments.len() != argument_roles.len() {
                    return Err(validation("incomplete direct call roles"));
                }
                // An exclusive or shared sequence operand borrows only the
                // initialized slice for this call, retaining the original owner.
                let operands = arguments.iter().zip(parameters).zip(argument_roles)
                    .map(|((arg, parameter), role)| {
                        let value = self.expression(arg)?;
                        match (parameter, role) {
                            (BodyType::Sequence { role: BorrowRole::Exclusive, .. }, ArgumentRole::Exclusive)
                                if matches!(arg, E::Binding { .. }) => Ok(quote!(&mut (#value)[..])),
                            (BodyType::Sequence { role: BorrowRole::Shared, .. }, ArgumentRole::Shared)
                                if matches!(arg, E::Binding { .. }) => Ok(quote!(&(#value)[..])),
                            (BodyType::Scalar(_), ArgumentRole::Value) => Ok(value),
                            _ => Err(validation("unsupported direct operand role")),
                        }
                    }).collect::<Result<Vec<_>>>()?;
                quote!(#symbol(#(#operands),*)?)
            }
            E::PackageCall {
                reference,
                signature,
                arguments,
            } => self.package_call(reference, signature, arguments)?,
            _ => {
                return Err(validation(format!(
                    "unsupported typed renderer expression: {value:?}"
                )))
            }
        })
    }

    fn statements(&mut self, nodes: &[S]) -> Result<TokenStream> {
        let mut output = TokenStream::new();
        for node in nodes {
            output.extend(match node {
                S::Let {
                    id,
                    ty,
                    initializer,
                } => {
                    let id = local(*id);
                    let ty = rust_type(ty)?;
                    let initializer = self.expression(initializer)?;
                    quote!(let mut #id: #ty = #initializer;)
                }
                S::TempLet {
                    id, initializer, ..
                } => {
                    let id = local(*id);
                    let initializer = self.expression(initializer)?;
                    quote!(#id = #initializer;)
                }
                S::Block { statements } => {
                    let statements = self.statements(statements)?;
                    quote!({ #statements })
                }
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    let condition = self.expression(condition)?;
                    let then_branch = self.statements(then_branch)?;
                    let else_branch = self.statements(else_branch)?;
                    quote!(if #condition { #then_branch } else { #else_branch })
                }
                S::While {
                    condition, body, ..
                } => {
                    let condition = self.expression(condition)?;
                    let body = self.statements(body)?;
                    quote!(while #condition { #body })
                }
                S::Match {
                    scrutinee,
                    arms,
                    temporary,
                } => {
                    let mut scrutinee = self.expression(scrutinee)?;
                    let mut capture = TokenStream::new();
                    if let Some(id) = temporary {
                        let id = local(*id);
                        capture = quote!(let #id = #scrutinee;);
                        scrutinee = quote!(#id);
                    }
                    let mut clauses = TokenStream::new();
                    for arm in arms {
                        let pattern = pattern(&arm.pattern)?;
                        let body = self.statements(&arm.statements)?;
                        clauses.extend(quote!(#pattern => { #body },));
                    }
                    quote!(#capture match #scrutinee { #clauses })
                }
                S::Assign {
                    place: Place::Local { id },
                    value,
                } => {
                    let id = local(*id);
                    let value = self.expression(value)?;
                    quote!(#id = #value;)
                }
                S::Assign {
                    place: Place::Element { base, index },
                    value,
                } if self.append.is_none() && matches!(base.as_ref(), E::Binding { .. }) => {
                    let base = self.expression(base)?;
                    let index = self.expression(index)?;
                    let value = self.expression(value)?;
                    // Compute the RHS before taking the mutable slot. A checked
                    // read of the same element must finish before the write.
                    quote!({
                        let rhs = #value;
                        let slot = usize::try_from(#index).map_err(|_| LlmlangError::InvalidInput)?;
                        *(#base).get_mut(slot).ok_or(LlmlangError::InvalidInput)? = rhs;
                    })
                }
                S::Return { value } => {
                    let value = self.expression(value)?;
                    quote!(return Ok(#value);)
                }
                S::Discard { value } => {
                    let value = self.expression(value)?;
                    quote!(let _ = #value;)
                }
                _ => {
                    return Err(validation(format!(
                        "unsupported typed renderer statement: {node:?}"
                    )))
                }
            });
        }
        Ok(output)
    }
}

// Join bindings are canonical identifiers unique across the body. Their
// declaration can be hoisted without reading an uninitialized value.
fn joins<'a>(nodes: &'a [S], types: &mut BTreeMap<u32, &'a BodyType>) -> Result<()> {
    for node in nodes {
        match node {
            S::TempLet { id, ty, .. } => {
                if types.insert(*id, ty).is_some_and(|old| old != ty) {
                    return Err(validation("renderer join changes type between branches"));
                }
            }
            S::If {
                then_branch,
                else_branch,
                ..
            } => {
                joins(then_branch, types)?;
                joins(else_branch, types)?;
            }
            S::While {
                body: statements, ..
            }
            | S::Block { statements } => joins(statements, types)?,
            S::Match { arms, .. } => {
                for arm in arms {
                    joins(&arm.statements, types)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn emit(emitter: &mut Emitter<'_>, body: &ScalarBody) -> Result<TokenStream> {
    let mut types = BTreeMap::new();
    joins(&body.statements, &mut types)?;
    let declarations = types
        .iter()
        .map(|(id, ty)| {
            let id = local(*id);
            let ty = rust_type(ty)?;
            Ok(quote!(let mut #id: #ty;))
        })
        .collect::<Result<Vec<_>>>()?;
    let emitted = emitter.statements(&body.statements)?;
    Ok(quote!(#(#declarations)* #emitted))
}

fn parameter_names(body: &ScalarBody, signature: &serde_json::Value) -> Result<Vec<Ident>> {
    let parameters = signature["parameters"].as_array()
        .ok_or_else(|| validation("missing typed parameter list"))?
        .iter().map(|arg| syn::parse_str::<Ident>(arg["name"].as_str()
            .ok_or_else(|| validation("missing typed parameter name"))?)
            .map_err(validation))
        .collect::<Result<Vec<_>>>()?;
    if body.parameters.len() != parameters.len() {
        return Err(validation("wrong argument count for typed body"));
    }
    Ok(parameters)
}

/// Bind all arguments simultaneously so parameter names cannot capture
/// canonical local identifiers. The caller validates the signature and body.
pub(super) fn emit_body(
    body: &ScalarBody,
    signature: &serde_json::Value,
    direct: Option<&ResolvedCall>,
) -> Result<Block> {
    let parameters = parameter_names(body, signature)?;
    let locals = (0..u32::try_from(parameters.len()).map_err(validation)?).map(local);
    let mut emitter = Emitter { append: None, direct, writes: 0 };
    let emitted = emit(&mut emitter, body)?;
    if emitter.direct.is_some() {
        return Err(validation("unused direct provider in typed body"));
    }
    syn::parse2(quote!({
        let (#(#locals,)*) = (#(#parameters,)*);
        #emitted
    })).map_err(validation)
}

pub(super) fn emit_reserved(
    body: &ScalarBody, signature: &serde_json::Value, destination: u32,
    required: &PackageCall, call: &ResolvedCall, expected_writes: usize,
) -> Result<Block> {
    let parameters = parameter_names(body, signature)?;
    let locals = (0..u32::try_from(parameters.len()).map_err(validation)?).map(|id| {
        let name = local(id);
        if id == destination { quote!(mut #name) } else { quote!(#name) }
    });
    let mut emitter = Emitter { append: Some((required, call, destination)), direct: None, writes: 0 };
    let emitted = emit(&mut emitter, body)?;
    if emitter.writes != expected_writes {
        return Err(validation("wrong renderer native write site counts"));
    }
    syn::parse2(quote!({
        let (#(#locals),*) = (#(#parameters),*);
        #emitted
    })).map_err(validation)
}
