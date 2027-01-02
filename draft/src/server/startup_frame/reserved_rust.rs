//! Check the owned renderer's Rust syntax against its normalized body.
use crate::{validation, Result};
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, ConversionMode, Expression as E,
    PackageCallSignature, Pattern, Place, ScalarBody, ScalarType, Statement as S,
};
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, ToTokens};
use serde::Serialize;
use std::collections::BTreeMap;
use syn::{Expr, ExprBlock, Ident, ItemFn, LitByteStr, Stmt};

#[derive(Default, Serialize)]
pub(super) struct Coverage {
    pub(super) writes: usize,
    loops: usize,
    returns: usize,
}

pub(super) fn identifier(name: Option<&str>) -> Result<Ident> {
    syn::parse_str(name.ok_or_else(|| validation("missing Rust parameter name"))?)
        .map_err(validation)
}

fn mismatch(site: &str) -> crate::ServerError {
    validation(format!("reserved renderer Rust differs at {site}"))
}

pub(super) fn same(actual: &impl ToTokens, expected: TokenStream, site: &str) -> Result<()> {
    if actual.to_token_stream().to_string() != expected.to_string() {
        return Err(mismatch(site));
    }
    Ok(())
}

pub(super) fn check(
    body: &ScalarBody,
    signature: &serde_json::Value,
    symbol: &Ident,
    append: &Ident,
    item: &ItemFn,
) -> Result<Coverage> {
    let destination = super::destination(body)?;
    let args = signature["parameters"].as_array().ok_or_else(|| mismatch("parameters"))?;
    if args.len() != body.parameters.len() {
        return Err(mismatch("parameter count"));
    }
    let mut inputs = Vec::new();
    let mut types = Vec::new();
    let mut locals = Vec::new();
    for (i, (arg, ty)) in args.iter().zip(&body.parameters).enumerate() {
        let id = u32::try_from(i).map_err(validation)?;
        let name = slot(id);
        inputs.push(identifier(arg["name"].as_str())?);
        if id == destination {
            types.push(quote!(Allocation<u8>));
            locals.push(quote!(mut #name));
        } else {
            types.push(rust_type(ty)?);
            locals.push(quote!(#name));
        }
    }
    same(
        &item.sig,
        quote! {
            fn #symbol(#(#inputs: #types),*)
                -> core::result::Result<core::result::Result<Allocation<u8>, u8>, LlmlangError>
        },
        "owned entry ABI",
    )?;
    let mut rust = item.block.stmts.iter();
    same(
        rust.next().ok_or_else(|| mismatch("owned entry"))?,
        quote!(let (#(#locals),*) = (#(#inputs),*);),
        "owned entry",
    )?;
    let mut joins = BTreeMap::new();
    collect_joins(&body.statements, &mut joins);
    for (id, ty) in joins {
        let local = slot(id);
        let ty = rust_type(ty)?;
        same(
            rust.next().ok_or_else(|| mismatch("join declaration"))?,
            quote!(let mut #local: #ty;),
            "join declaration",
        )?;
    }
    let mut checker = Checker {
        destination,
        append,
        coverage: Coverage::default(),
    };
    checker.block(rust.as_slice(), &body.statements)?;
    let coverage = checker.coverage;
    // Count source nodes independently of the Rust walk. A missing or extra
    // arm, exit or provider call must not be hidden by the generated syntax.
    let source = serde_json::to_value(&body.statements)?;
    let mut calls = Vec::new();
    crate::dependency_upgrade::sites(&source, "", &mut calls)?;
    let (loops, exits) = control_counts(&body.statements);
    if (coverage.writes, coverage.loops, coverage.returns) != (calls.len(), loops, exits) {
        return Err(mismatch("write, loop and exit counts"));
    }
    Ok(coverage)
}

fn control_counts(nodes: &[S]) -> (usize, usize) {
    let mut pending = vec![nodes];
    let (mut loops, mut exits) = (0, 0);
    while let Some(block) = pending.pop() {
        for node in block {
            match node {
                S::While { body, .. } => {
                    loops += 1;
                    pending.push(body);
                }
                S::Return { .. } => exits += 1,
                S::Block { statements } => pending.push(statements),
                S::If { then_branch, else_branch, .. } => {
                    pending.push(then_branch);
                    pending.push(else_branch);
                }
                S::Match { arms, .. } => {
                    pending.extend(arms.iter().map(|arm| arm.statements.as_slice()));
                }
                _ => {}
            }
        }
    }
    (loops, exits)
}

fn collect_joins<'a>(statements: &'a [S], result: &mut BTreeMap<u32, &'a BodyType>) {
    for statement in statements {
        match statement {
            S::TempLet { id, ty, .. } => {
                result.insert(*id, ty);
            }
            S::While { body, .. } | S::Block { statements: body } => collect_joins(body, result),
            S::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_joins(then_branch, result);
                collect_joins(else_branch, result);
            }
            S::Match { arms, .. } => {
                for arm in arms {
                    collect_joins(&arm.statements, result);
                }
            }
            _ => {}
        }
    }
}

fn slot(id: u32) -> Ident {
    format_ident!("b{id}")
}

fn rust_type(ty: &BodyType) -> Result<TokenStream> {
    let byte = BodyType::Scalar(ScalarType::U8);
    Ok(match ty {
        BodyType::Scalar(ScalarType::Bool) => quote!(bool),
        BodyType::Scalar(ScalarType::U8) => quote!(u8),
        BodyType::Scalar(ScalarType::Usize) => quote!(u64),
        BodyType::Sequence {
            element,
            role: BorrowRole::Shared,
        } if **element == byte => quote!(&[u8]),
        BodyType::Array { element, length } if **element == byte => {
            let length = usize::try_from(*length).map_err(validation)?;
            quote!([u8; #length])
        }
        _ => return Err(mismatch("local type")),
    })
}

fn pattern(pattern: &Pattern) -> Result<TokenStream> {
    match pattern {
        Pattern::Wildcard => Ok(quote!(_)),
        Pattern::ByteRanges { ranges } if !ranges.is_empty() => {
            let clauses = ranges.iter().map(|range| {
                let (start, end) = (range.start, range.end);
                if start == end {
                    quote!(#start)
                } else {
                    quote!(#start..=#end)
                }
            });
            Ok(quote!(#(#clauses)|*))
        }
        _ => Err(mismatch("byte arm pattern")),
    }
}

struct Checker<'a> {
    destination: u32,
    append: &'a Ident,
    coverage: Coverage,
}

impl Checker<'_> {
    fn block(&mut self, rust: &[Stmt], expected: &[S]) -> Result<()> {
        let mut rust = rust.iter();
        for source in expected {
            let statement = rust.next().ok_or_else(|| mismatch("missing statement"))?;
            match source {
                S::Let {
                    id,
                    ty,
                    initializer,
                } => {
                    let local = slot(*id);
                    let ty = rust_type(ty)?;
                    let value = self.expression(initializer)?;
                    same(
                        statement,
                        quote!(let mut #local: #ty = #value;),
                        "local initializer",
                    )?;
                }
                S::TempLet {
                    id, initializer, ..
                }
                | S::Assign {
                    place: Place::Local { id },
                    value: initializer,
                } => {
                    let local = slot(*id);
                    let value = self.expression(initializer)?;
                    same(statement, quote!(#local = #value;), "state assignment")?;
                }
                S::Block { statements } => {
                    let Stmt::Expr(Expr::Block(block), None) = statement else {
                        return Err(mismatch("block"));
                    };
                    if block.label.is_some() || !block.attrs.is_empty() {
                        return Err(mismatch("block scope"));
                    }
                    self.block(&block.block.stmts, statements)?;
                }
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    let Stmt::Expr(Expr::If(branch), None) = statement else {
                        return Err(mismatch("branch"));
                    };
                    if !branch.attrs.is_empty() {
                        return Err(mismatch("branch attributes"));
                    }
                    same(
                        branch.cond.as_ref(),
                        self.expression(condition)?,
                        "branch guard",
                    )?;
                    self.block(&branch.then_branch.stmts, then_branch)?;
                    match &branch.else_branch {
                        Some((_, otherwise)) => {
                            let Expr::Block(otherwise) = otherwise.as_ref() else {
                                return Err(mismatch("alternative"));
                            };
                            if otherwise.label.is_some() || !otherwise.attrs.is_empty() {
                                return Err(mismatch("alternative scope"));
                            }
                            self.block(&otherwise.block.stmts, else_branch)?;
                        }
                        None => return Err(mismatch("alternative")),
                    }
                }
                S::While {
                    condition, body, ..
                } => {
                    let Stmt::Expr(Expr::While(loop_), None) = statement else {
                        return Err(mismatch("loop"));
                    };
                    if loop_.label.is_some() || !loop_.attrs.is_empty() {
                        return Err(mismatch("loop scope"));
                    }
                    same(
                        loop_.cond.as_ref(),
                        self.expression(condition)?,
                        "loop guard",
                    )?;
                    self.block(&loop_.body.stmts, body)?;
                    self.coverage.loops += 1;
                }
                S::Match {
                    scrutinee,
                    arms,
                    temporary,
                } => {
                    let value = self.expression(scrutinee)?;
                    let (statement, value) = if let Some(id) = temporary {
                        let local = slot(*id);
                        same(statement, quote!(let #local = #value;), "match capture")?;
                        (
                            rust.next().ok_or_else(|| mismatch("missing dispatch"))?,
                            quote!(#local),
                        )
                    } else {
                        (statement, value)
                    };
                    let Stmt::Expr(Expr::Match(dispatch), None) = statement else {
                        return Err(mismatch("dispatch"));
                    };
                    if !dispatch.attrs.is_empty() || dispatch.arms.len() != arms.len() {
                        return Err(mismatch("dispatch arms"));
                    }
                    same(dispatch.expr.as_ref(), value, "dispatch input")?;
                    for (actual, expected) in dispatch.arms.iter().zip(arms) {
                        if actual.guard.is_some() || !actual.attrs.is_empty() {
                            return Err(mismatch("dispatch arm guard"));
                        }
                        same(
                            &actual.pat,
                            pattern(&expected.pattern)?,
                            "dispatch byte pattern",
                        )?;
                        let Expr::Block(ExprBlock {
                            block,
                            attrs,
                            label,
                        }) = actual.body.as_ref()
                        else {
                            return Err(mismatch("dispatch body"));
                        };
                        if label.is_some() || !attrs.is_empty() {
                            return Err(mismatch("dispatch scope"));
                        }
                        self.block(&block.stmts, &expected.statements)?;
                    }
                }
                S::Return { value } => {
                    let value = self.expression(value)?;
                    same(
                        statement,
                        quote!(return Ok(#value);),
                        "consuming success or error exit",
                    )?;
                    self.coverage.returns += 1;
                }
                _ => return Err(mismatch("unsupported source statement")),
            }
        }
        if rust.next().is_some() {
            return Err(mismatch("surplus emitted statement"));
        }
        Ok(())
    }

    fn expression(&mut self, value: &E) -> Result<TokenStream> {
        Ok(match value {
            E::Bool { value } => quote!(#value),
            E::Integer { ty, value } => {
                let suffix = match ty {
                    ScalarType::U8 => "u8",
                    ScalarType::Usize => "u64",
                    _ => return Err(mismatch("integer width")),
                };
                let literal: syn::LitInt =
                    syn::parse_str(&format!("{value}{suffix}")).map_err(validation)?;
                quote!(#literal)
            }
            E::Binding { id } => {
                let local = slot(*id);
                quote!(#local)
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
            E::ByteString { length, bytes } if *length == bytes.len() as u64 => {
                let literal = LitByteStr::new(bytes, Span::call_site());
                quote!(&(#literal)[..])
            }
            E::LogicalNot { operand } => {
                let inner = self.expression(operand)?;
                quote!(!(#inner))
            }
            E::Compare { left, right, .. }
            | E::LogicalAnd { left, right }
            | E::LogicalOr { left, right } => {
                let op = match value {
                    E::Compare {
                        operator: Comparison::Equal,
                        ..
                    } => quote!(==),
                    E::Compare {
                        operator: Comparison::NotEqual,
                        ..
                    } => quote!(!=),
                    E::Compare {
                        operator: Comparison::Less,
                        ..
                    } => quote!(<),
                    E::Compare {
                        operator: Comparison::Greater,
                        ..
                    } => quote!(>),
                    E::Compare {
                        operator: Comparison::LessOrEqual,
                        ..
                    } => quote!(<=),
                    E::Compare {
                        operator: Comparison::GreaterOrEqual,
                        ..
                    } => quote!(>=),
                    E::LogicalAnd { .. } => quote!(&&),
                    E::LogicalOr { .. } => quote!(||),
                    _ => return Err(mismatch("binary condition")),
                };
                let left = self.expression(left)?;
                let right = self.expression(right)?;
                quote!(((#left) #op (#right)))
            }
            E::CheckedArithmetic {
                operator,
                left,
                right,
            } => {
                let left = self.expression(left)?;
                let right = self.expression(right)?;
                let operation = match operator {
                    CheckedArithmetic::Add => quote!(checked_add),
                    CheckedArithmetic::Subtract => quote!(checked_sub),
                    CheckedArithmetic::Multiply => quote!(checked_mul),
                    CheckedArithmetic::Divide => {
                        return Ok(quote!({
                            let (dividend, divisor) = (#left, #right);
                            if divisor == 0 { return Err(LlmlangError::DivisionByZero); }
                            dividend.checked_div(divisor).ok_or(LlmlangError::ArithmeticOverflow)?
                        }))
                    }
                    CheckedArithmetic::Remainder => return Err(mismatch("unproved remainder")),
                };
                quote!((#left).#operation(#right).ok_or(LlmlangError::ArithmeticOverflow)?)
            }
            E::SliceLen { operand } => {
                let operand = self.expression(operand)?;
                quote!((#operand).len() as u64)
            }
            E::Capacity { owner } | E::Len { owner }
                if matches!(owner.as_ref(), E::Binding { id } if *id == self.destination) =>
            {
                let output = slot(self.destination);
                if matches!(value, E::Capacity { .. }) {
                    quote!(crate::llmlang_allocation_capacity(&#output) as u64)
                } else {
                    quote!(crate::llmlang_allocation_len(&#output) as u64)
                }
            }
            E::Index { base, index } => {
                let base = self.expression(base)?;
                let index = self.expression(index)?;
                quote!(*(#base).get(usize::try_from(#index).map_err(|_| LlmlangError::InvalidInput)?)
                    .ok_or(LlmlangError::InvalidInput)?)
            }
            E::RangeSlice { base, start, end } => {
                let base = self.expression(base)?;
                let start = self.expression(start)?;
                let end = match end {
                    Some(end) => {
                        let end = self.expression(end)?;
                        quote!(usize::try_from(#end).map_err(|_| LlmlangError::InvalidInput)?)
                    }
                    None => TokenStream::new(),
                };
                quote!((#base).get(usize::try_from(#start).map_err(|_| LlmlangError::InvalidInput)?..#end)
                    .ok_or(LlmlangError::InvalidInput)?)
            }
            E::ArrayLiteral { length, elements } if *length == elements.len() as u64 => {
                let elements = elements
                    .iter()
                    .map(|e| self.expression(e))
                    .collect::<Result<Vec<_>>>()?;
                quote!([#(#elements),*])
            }
            E::PackageCall {
                signature: PackageCallSignature::BoundedAppend { .. },
                arguments,
                ..
            } => {
                let [E::Binding { id }, bytes] = arguments.as_slice() else {
                    return Err(mismatch("append owner"));
                };
                if *id != self.destination {
                    return Err(mismatch("append owner"));
                }
                let output = slot(*id);
                let expression = self.expression(bytes)?;
                let argument = if matches!(bytes, E::ArrayLiteral { .. }) {
                    quote!(&(#expression)[..])
                } else {
                    expression
                };
                self.coverage.writes += 1;
                let append = self.append;
                quote!(#append(&mut #output, #argument)?)
            }
            E::Ok { operand } if matches!(operand.as_ref(), E::Binding { id } if *id == self.destination) => {
                let output = slot(self.destination);
                quote!(core::result::Result::Ok(#output))
            }
            E::Err { operand } => {
                let code = self.expression(operand)?;
                quote!(core::result::Result::Err(#code))
            }
            _ => return Err(mismatch("unsupported source expression")),
        })
    }
}
