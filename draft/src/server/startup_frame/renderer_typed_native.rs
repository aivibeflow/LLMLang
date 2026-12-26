//! Rust correspondence witness for the exact guarded renderer comparison.

use crate::{native, obligations::ResolvedCall, scalar_source, validation, Result};
#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
use crate::{changes, framing_projection::Bootstrap, Package};
use llmlang_spg::canonical_ast::{
    BodyType, CheckedArithmetic as Arith, Comparison, ConversionMode,
    Expression as E, PackageCall, PackageCallSignature, Pattern, Place,
    ScalarBody, ScalarType, Statement as S,
};
#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
use llmlang_spg::canonical_ast::{ArgumentRole, BorrowRole, OwnerBorrow, OwnerKind, BOOTSTRAP_SCALAR_FRAME_RENDERER};
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use std::collections::BTreeMap;
use syn::{Block, Ident, LitByteStr};
#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
use syn::ItemFn;

#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
const BODY_HASH: &str = "18400befa664def4887f32158bb9fa020392c85ce1a53b5d4faf75ee945cc291";
#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
const VECTORS: [&str; 2] = ["stdlib.to_vec", "stdlib.extend_from_slice"];

#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
struct Provider {
    requirement: PackageCall,
    call: ResolvedCall,
}

/// Resolve the normal emitted archive graph's two vector bindings. Keep
/// the legacy interface key distinct from the typed requirement identity.
#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
pub(super) struct Providers([Provider; 2]);

#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
impl Providers {
    pub(super) fn archive(
        package: &Package,
        bootstrap: &Bootstrap,
        requirements: [&PackageCall; 2],
    ) -> Result<Self> {
        let id = BOOTSTRAP_SCALAR_FRAME_RENDERER;
        let visible = bootstrap
            .bindings
            .interfaces
            .get(id)
            .ok_or_else(|| validation("missing guarded renderer comparison catalog"))?;
        let edges = bootstrap
            .output
            .calls
            .get(id)
            .ok_or_else(|| validation("missing guarded renderer comparison edges"))?;
        let selected = |expected: &str, requirement: &PackageCall| -> Result<Provider> {
            if requirement.qualified_interface != expected || requirement.package_slot != "stdlib" {
                return Err(validation("wrong ordered renderer vector requirement"));
            }
            PackageCallSignature::byte_vector(requirement).map_err(validation)?;
            let catalog = visible
                .get(expected)
                .ok_or_else(|| validation("missing renderer vector catalog entry"))?;
            let (scope, implementation) =
                catalog.select(native::LINUX_X86_64, &bootstrap.linked.tables["functions"])?;
            let row = &bootstrap.linked.tables["functions"][implementation];
            let matches = edges.iter().filter(|edge| {
                edge.callee_impl_hash == implementation
                    && edge.required_contract_hash == requirement.required_contract_hash
                    && edge.binding.as_ref().is_some_and(|binding| {
                        binding.interface == catalog.pin
                            && binding.target_arch == native::LINUX_X86_64.0
                            && binding.target_os == native::LINUX_X86_64.1
                            && binding.binding_arch == scope.0
                            && binding.binding_os == scope.1
                    })
            });
            let mut matches = matches;
            let edge = matches.next().ok_or_else(|| {
                validation("renderer vector edge differs from the native selection")
            })?;
            let version = package
                .manifest
                .dependencies
                .get("stdlib")
                .ok_or_else(|| validation("missing exact renderer stdlib version"))?;
            let contract = &requirement.required_contract_hash;
            if matches.next().is_some()
                || catalog.pin.version_hash != changes::version_identity(version)?
                || catalog.pin.name != expected
                || catalog.pin.interface_hash != changes::interface_identity(expected, contract)?
                || catalog.pin.required_contract_hash != *contract
                || row["provided_contract_hash"] != *contract
                || row["function_signature_hash"] != requirement.function_signature_hash
                || requirement.required_interface_hash
                    != llmlang_spg::semantic_identity::interface_hash(
                        expected,
                        contract,
                        &requirement.function_signature_hash,
                    )
                    .map_err(validation)?
            {
                return Err(validation("renderer vector binding or row differs"));
            }
            Ok(Provider {
                requirement: requirement.clone(),
                call: edge.clone(),
            })
        };
        let clone = selected(VECTORS[0], requirements[0])?;
        let append = selected(VECTORS[1], requirements[1])?;
        if clone.call.callee_impl_hash == append.call.callee_impl_hash {
            return Err(validation(
                "renderer vector requirements select one reused implementation",
            ));
        }
        Ok(Self([clone, append]))
    }

    /// Rebind only after the ordinary provider verifier has checked the
    /// exact owning publication and selected call receipts.
    pub(super) fn active(
        requirements: [&PackageCall; 2],
        calls: [&ResolvedCall; 2],
    ) -> Result<Self> {
        let selected = |index: usize| -> Result<Provider> {
            let requirement = requirements[index];
            let call = calls[index];
            let binding = call.binding.as_ref()
                .ok_or_else(|| validation("missing active guarded renderer binding receipt"))?;
            PackageCallSignature::byte_vector(requirement).map_err(validation)?;
            if requirement.qualified_interface != VECTORS[index]
                || requirement.package_slot != "stdlib"
                || binding.interface.name != VECTORS[index]
                || binding.interface.interface_hash != requirement.required_interface_hash
                || binding.interface.required_contract_hash != requirement.required_contract_hash
                || call.required_contract_hash != requirement.required_contract_hash
                || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
                || binding.provider_inputs_hash.is_none()
            {
                return Err(validation("active renderer emission differs from its exact vector receipt"));
            }
            Ok(Provider {
                requirement: requirement.clone(),
                call: call.clone(),
            })
        };
        let clone = selected(0)?;
        let append = selected(1)?;
        if clone.call.callee_impl_hash == append.call.callee_impl_hash {
            return Err(validation("active renderer vector receipts select one reused implementation"));
        }
        Ok(Self([clone, append]))
    }

    pub(super) fn clone_symbol(&self) -> Ident {
        native::source_symbol(&self.0[0].call.callee_impl_hash)
    }
}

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

#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
fn slice_type() -> BodyType {
    BodyType::Sequence {
        element: Box::new(byte_type()),
        role: BorrowRole::Shared,
    }
}

#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
fn vector_type() -> BodyType {
    BodyType::Owner {
        kind: OwnerKind::Vector,
        element: Box::new(byte_type()),
        borrow: OwnerBorrow::Owned,
    }
}

fn rust_type(ty: &BodyType) -> Result<TokenStream> {
    Ok(match ty {
        BodyType::Scalar(ty) => {
            let ty = scalar(*ty)?;
            quote!(#ty)
        }
        BodyType::Sequence { element, role: llmlang_spg::canonical_ast::BorrowRole::Shared }
            if **element == byte_type() => quote!(&[u8]),
        #[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
        BodyType::Owner { .. } if *ty == vector_type() => quote!(Vec<u8>),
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

#[derive(Clone, Copy)]
enum Calls<'a> {
    #[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
    Vectors(&'a Providers),
    Reserved(&'a PackageCall, &'a ResolvedCall),
}

struct Emitter<'a> {
    calls: Calls<'a>,
    sites: [usize; 2],
}

impl Emitter<'_> {
    #[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
    fn vector_call(
        &mut self,
        reference: &PackageCall,
        signature: &PackageCallSignature,
        arguments: &[E],
    ) -> Result<TokenStream> {
        let Calls::Vectors(providers) = self.calls else {
            return Err(validation("allocating vector call in reserved renderer"));
        };
        let index = providers.0
            .iter()
            .position(|provider| &provider.requirement == reference)
            .ok_or_else(|| validation("unselected renderer vector requirement"))?;
        let expected = PackageCallSignature::byte_vector(reference).map_err(validation)?;
        if signature != &expected {
            return Err(validation(
                "renderer vector argument roles differ from its requirement",
            ));
        }
        let PackageCallSignature::Specialized { argument_roles, .. } = signature else {
            return Err(validation(
                "renderer vector call needs exact specialization",
            ));
        };
        let symbol = native::source_symbol(&providers.0[index].call.callee_impl_hash);
        let shared = |emitter: &mut Self, value: &E| -> Result<TokenStream> {
            let lowered = emitter.expression(value)?;
            if matches!(value, E::ArrayLiteral { .. }) {
                // The inline fragment is evaluated once and borrowed for the call.
                Ok(quote!(&(#lowered)[..]))
            } else {
                Ok(lowered)
            }
        };
        let call = match (index, argument_roles.as_slice(), arguments) {
            (0, [ArgumentRole::Shared], [input]) => {
                let input = shared(self, input)?;
                quote!(#symbol(#input))
            }
            (1, [ArgumentRole::Exclusive, ArgumentRole::Shared], [E::Binding { id }, input]) => {
                let destination = local(*id);
                let input = shared(self, input)?;
                quote!(#symbol(&mut #destination, #input))
            }
            _ => return Err(validation("wrong renderer vector operands")),
        };
        self.sites[index] += 1;
        Ok(call)
    }

    fn package_call(
        &mut self, reference: &PackageCall, signature: &PackageCallSignature, arguments: &[E],
    ) -> Result<TokenStream> {
        match self.calls {
            #[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
            Calls::Vectors(_) => self.vector_call(reference, signature, arguments),
            Calls::Reserved(required, call) => {
                let [E::Binding { id: 3 }, bytes] = arguments else {
                    return Err(validation("reserved renderer append changed its destination or operands"));
                };
                if reference != required || *signature != PackageCallSignature::bounded_byte_append(required).map_err(validation)? {
                    return Err(validation("reserved renderer append changed its checked requirement"));
                }
                let symbol = native::source_symbol(&call.callee_impl_hash);
                let shared = self.expression(bytes)?;
                let shared = if matches!(bytes, E::ArrayLiteral { .. }) { quote!(&(#shared)[..]) } else { shared };
                self.sites[1] += 1;
                Ok(quote!(#symbol(&mut b3, #shared)?))
            }
        }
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
                if matches!(self.calls, Calls::Reserved(..)) && matches!(owner.as_ref(), E::Binding { id: 3 }) =>
            {
                let intrinsic = if matches!(value, E::Len { .. }) { format_ident!("llmlang_allocation_len") }
                    else { format_ident!("llmlang_allocation_capacity") };
                quote!(crate::#intrinsic(&b3) as u64)
            }
            E::Ok { operand } | E::Err { operand } if matches!(self.calls, Calls::Reserved(..)) => {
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

#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
pub(super) fn check_vector_controls(providers: &Providers) -> Result<()> {
    let requirement = &providers.0[0].requirement;
    let signature = PackageCallSignature::byte_vector(requirement).map_err(validation)?;
    let mut changed_role = signature.clone();
    let PackageCallSignature::Specialized { argument_roles, .. } = &mut changed_role else {
        return Err(validation("missing clone vector specialization"));
    };
    argument_roles[0] = ArgumentRole::Value;
    let mut changed_site = requirement.clone();
    changed_site.required_contract_hash = "ee".repeat(32);
    let mut emitter = Emitter {
        calls: Calls::Vectors(providers),
        sites: [0; 2],
    };
    let input = [E::Binding { id: 0 }];
    assert_eq!(
        emitter
            .vector_call(requirement, &changed_role, &input)
            .unwrap_err()
            .message,
        "renderer vector argument roles differ from its requirement"
    );
    assert_eq!(
        emitter
            .vector_call(&changed_site, &signature, &input)
            .unwrap_err()
            .message,
        "unselected renderer vector requirement"
    );
    assert_eq!(emitter.sites, [0; 2]);
    Ok(())
}

fn emit_body(body: &ScalarBody, calls: Calls<'_>, expected: [usize; 2]) -> Result<(Vec<TokenStream>, TokenStream)> {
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
    let mut emitter = Emitter { calls, sites: [0; 2] };
    let emitted = emitter.statements(&body.statements)?;
    if emitter.sites != expected {
        return Err(validation("wrong renderer native write site counts"));
    }
    Ok((declarations, emitted))
}

pub(super) fn emit_reserved(body: &ScalarBody, required: &PackageCall, call: &ResolvedCall) -> Result<Block> {
    let (declarations, emitted) = emit_body(body, Calls::Reserved(required, call), [0, 97])?;
    syn::parse2(quote!({
        let (b0, b1, b2, mut b3) = (input, helper, callee_arity, output);
        #(#declarations)*
        #emitted
    })).map_err(validation)
}

#[cfg(all(test, target_arch = "x86_64", target_os = "linux"))]
pub(super) fn emit(body: &ScalarBody, providers: &Providers) -> Result<ItemFn> {
    body.validate().map_err(validation)?;
    if body.body_hash().map_err(validation)? != BODY_HASH
        || body.parameters
            != [
                slice_type(),
                BodyType::Scalar(ScalarType::Bool),
                byte_type(),
            ]
        || body.result != vector_type()
    {
        return Err(validation("expected the exact guarded renderer typed body"));
    }
    let (declarations, emitted) = emit_body(body, Calls::Vectors(providers), [7, 96])?;
    syn::parse2(quote! {
        fn typed_guarded_renderer(b0: &[u8], b1: bool, b2: u8) -> Result<Vec<u8>, LlmlangError> {
            #(#declarations)*
            #emitted
        }
    })
    .map_err(validation)
}
