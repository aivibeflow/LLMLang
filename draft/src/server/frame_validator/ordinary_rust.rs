//! Check the pinned validator's Rust item against the source already paired with its VIR.
//! This checks Rust syntax and lowering rules independently of the candidate emitter.
//! The enclosing translation unit and its providers need separate checks.

use crate::{hash, native, obligations::ResolvedCall, validation, Result};
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, ConversionMode,
    Expression as E, Place, ScalarBody, ScalarType, Statement as S,
};
use proc_macro2::TokenStream;
use quote::{format_ident, quote, ToTokens};
use serde::Serialize;
use std::collections::BTreeMap;
use syn::{Block, Expr, ExprCall, ExprMethodCall, Ident, ItemFn, Local, Stmt};

#[derive(Default, Serialize)]
pub(super) struct Coverage {
    statements: usize,
    expressions: usize,
    provider_calls: usize,
    #[serde(skip)]
    providers: std::collections::BTreeSet<ResolvedCall>,
    loops: usize,
    stores: usize,
    returns: usize,
}

#[derive(Serialize)]
pub(super) struct Evidence {
    pub item_digest: String,
    pub checked: Coverage,
}

/// The caller must already have checked the source/VIR pairing and the exact provider rows.
pub(super) fn check(subject: &super::ResolvedEntry, symbol: &Ident, item: &ItemFn, providers: &[ResolvedCall]) -> Result<Evidence> {
    let body = subject.body();
    if !item.attrs.is_empty() || subject.inputs().len() != body.parameters.len() {
        return Err(mismatch("entry attributes or arity"));
    }
    let mut args = Vec::new();
    let mut locals = Vec::new();
    let inputs = subject.inputs();
    for (i, (name, ty)) in inputs.iter().zip(&body.parameters).enumerate() {
        let ty = match ty {
            BodyType::Sequence { role: BorrowRole::Shared, element }
                if **element == BodyType::Scalar(ScalarType::U8) => quote!(&[u8]),
            BodyType::Scalar(_) => rust_type(ty)?,
            _ => return Err(mismatch("entry parameter")),
        };
        args.push(quote!(#name: #ty));
        locals.push(binding(u32::try_from(i).map_err(validation)?));
    }
    let result = rust_type(&body.result)?;
    same(
        &item.sig,
        quote!(fn #symbol(#(#args),*) -> core::result::Result<#result, LlmlangError>),
        "shared entry ABI",
    )?;

    let mut joins = BTreeMap::new();
    collect_joins(&body.statements, &mut joins);
    let mut statements = item.block.stmts.iter();
    let entry = statements.next().ok_or_else(|| mismatch("shared entry"))?;
    same(
        entry,
        quote!(let (#(#locals),*) = (#(#inputs),*);),
        "shared entry",
    )?;
    for (id, ty) in joins {
        let name = binding(id);
        let ty = rust_type(ty)?;
        let declaration = statements
            .next()
            .ok_or_else(|| mismatch("join declaration"))?;
        same(declaration, quote!(let mut #name: #ty;), "join declaration")?;
    }
    let mut checker = Coverage::default();
    checker.block(statements.as_slice(), &body.statements, "/body/statements")?;
    if checker.providers.len() != providers.len()
        || checker.providers != providers.iter().cloned().collect()
    {
        return Err(mismatch("resolved direct call set"));
    }
    Ok(Evidence {
        item_digest: hash(&(
            "llmlang-ordinary-validator-checked-rust-item/v1",
            item.sig.to_token_stream().to_string(),
            item.block.to_token_stream().to_string(),
        ))?,
        checked: checker,
    })
}

fn collect_joins<'a>(statements: &'a [S], joins: &mut BTreeMap<u32, &'a BodyType>) {
    for statement in statements {
        match statement {
            S::TempLet { id, ty, .. } => {
                joins.insert(*id, ty);
            }
            S::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_joins(then_branch, joins);
                collect_joins(else_branch, joins);
            }
            S::Block { statements }
            | S::While {
                body: statements, ..
            } => {
                collect_joins(statements, joins);
            }
            _ => {}
        }
    }
}

fn mismatch(rule: &str) -> crate::ServerError {
    validation(format!("ordinary Rust validator differs at {rule}"))
}

fn same(actual: &impl ToTokens, expected: TokenStream, rule: &str) -> Result<()> {
    if actual.to_token_stream().to_string() != expected.to_string() {
        return Err(mismatch(rule));
    }
    Ok(())
}

/// Check the emitted parameter mapping and every subsequent statement
/// against the selected typed body, independently of the emitter.
pub(crate) fn scalar_block(body: &ScalarBody, inputs: &[Ident], block: &Block) -> Result<()> {
    let (entry, rest) = block.stmts.split_first().ok_or_else(|| mismatch("scalar entry"))?;
    if body.parameters.len() != inputs.len() {
        return Err(mismatch("scalar entry arity"));
    }
    let names = (0..body.parameters.len()).map(|i| binding(i as u32));
    same(entry, quote!(let (#(#names,)*) = (#(#inputs,)*);), "scalar entry")?;
    let mut checker = Coverage::default();
    checker.block(rest, &body.statements, "/body/statements")?;
    if checker.provider_calls != 0 {
        return Err(mismatch("unexpected scalar provider call"));
    }
    Ok(())
}

fn binding(id: u32) -> Ident {
    format_ident!("b{id}")
}

fn scalar(ty: ScalarType) -> Result<Ident> {
    Ok(match ty {
        ScalarType::Bool => format_ident!("bool"),
        ScalarType::I32 => format_ident!("i32"),
        ScalarType::U8 => format_ident!("u8"),
        ScalarType::Usize => format_ident!("usize"),
        _ => return Err(mismatch("scalar type")),
    })
}

fn rust_type(ty: &BodyType) -> Result<TokenStream> {
    match ty {
        BodyType::Scalar(ty) => {
            let ty = scalar(*ty)?;
            Ok(quote!(#ty))
        }
        BodyType::Array { element, length } => {
            let element = rust_type(element)?;
            let length = syn::LitInt::new(&length.to_string(), proc_macro2::Span::call_site());
            Ok(quote!([#element; #length]))
        }
        _ => Err(mismatch("local type")),
    }
}

fn bare(mut expression: &Expr) -> &Expr {
    while let Expr::Paren(parentheses) = expression {
        if !parentheses.attrs.is_empty() {
            break;
        }
        expression = &parentheses.expr;
    }
    expression
}

fn local_value(local: &Local) -> Result<&Expr> {
    local
        .init
        .as_ref()
        .map(|init| init.expr.as_ref())
        .ok_or_else(|| mismatch("initializer"))
}

fn method(value: &Expr) -> Result<&ExprMethodCall> {
    match bare(value) {
        Expr::MethodCall(call) => Ok(call),
        _ => Err(mismatch("method call")),
    }
}

fn argument(call: &ExprMethodCall) -> Result<&Expr> {
    if call.args.len() != 1 {
        return Err(mismatch("method argument"));
    }
    Ok(&call.args[0])
}

fn checked_receiver(value: &Expr) -> Result<&Expr> {
    let Expr::Try(propagate) = bare(value) else {
        return Err(mismatch("checked error propagation"));
    };
    Ok(&method(&propagate.expr)?.receiver)
}

fn call(value: &Expr) -> Result<&ExprCall> {
    match bare(value) {
        Expr::Call(call) => Ok(call),
        _ => Err(mismatch("function call")),
    }
}

fn nested_block(value: &Expr) -> Result<&Block> {
    match bare(value) {
        Expr::Block(block) => Ok(&block.block),
        _ => Err(mismatch("Rust block")),
    }
}

impl Coverage {
    fn block(&mut self, rust: &[Stmt], source: &[S], path: &str) -> Result<()> {
        if rust.len() != source.len() {
            return Err(mismatch(&format!("{path} (statement count)")));
        }
        for (pos, (actual, expected)) in rust.iter().zip(source).enumerate() {
            let path = format!("{path}/{pos}");
            self.statement(actual, expected, &path)
                .map_err(|error| validation(format!("{path}: {}", error.message)))?;
        }
        Ok(())
    }

    fn statement(&mut self, actual: &Stmt, expected: &S, path: &str) -> Result<()> {
        self.statements += 1;
        match (actual, expected) {
            (
                Stmt::Local(local),
                S::Let {
                    id,
                    ty,
                    initializer,
                },
            ) => {
                let name = binding(*id);
                let ty = rust_type(ty)?;
                let value = local_value(local)?;
                same(
                    actual,
                    quote!(let mut #name: #ty = #value;),
                    "local binding",
                )?;
                self.expression(value, initializer)
            }
            (
                Stmt::Expr(Expr::Assign(assign), Some(_)),
                S::TempLet {
                    id, initializer, ..
                },
            )
            | (
                Stmt::Expr(Expr::Assign(assign), Some(_)),
                S::Assign {
                    place: Place::Local { id },
                    value: initializer,
                },
            ) => {
                let name = binding(*id);
                let value = &assign.right;
                same(actual, quote!(#name = #value;), "local assignment")?;
                self.expression(value, initializer)
            }
            (
                Stmt::Expr(Expr::Block(block), None),
                S::Assign {
                    place: Place::Element { base, index },
                    value,
                },
            ) => {
                let [Stmt::Local(first), Stmt::Local(second), _] = block.block.stmts.as_slice()
                else {
                    return Err(mismatch("array store operands"));
                };
                let (E::Binding { id }, rhs, subscript) =
                    (base.as_ref(), local_value(first)?, local_value(second)?)
                else {
                    return Err(mismatch("array store base"));
                };
                let name = binding(*id);
                same(
                    actual,
                    quote!({
                        let value = #rhs;
                        let index = #subscript;
                        *#name.get_mut(index).ok_or(LlmlangError::InvalidInput)? = value;
                    }),
                    "array store order or update",
                )?;
                self.stores += 1;
                self.expression(rhs, value)?;
                self.expression(subscript, index)
            }
            (Stmt::Expr(Expr::Block(block), None), S::Block { statements }) => {
                let body = &block.block;
                same(actual, quote!(#body), "scoped block")?;
                self.block(&body.stmts, statements, &format!("{path}/statements"))
            }
            (
                Stmt::Expr(Expr::If(branch), None),
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                },
            ) => {
                let predicate = &branch.cond;
                let yes = &branch.then_branch;
                self.expression(predicate, condition)?;
                self.block(&yes.stmts, then_branch, &format!("{path}/then_branch"))?;
                match (&branch.else_branch, else_branch.is_empty()) {
                    (None, true) => same(actual, quote!(if #predicate #yes), "ordered guard"),
                    (Some((_, otherwise)), false) => {
                        let no = nested_block(otherwise)?;
                        same(
                            actual,
                            quote!(if #predicate #yes else #no),
                            "ordered branches",
                        )?;
                        self.block(&no.stmts, else_branch, &format!("{path}/else_branch"))
                    }
                    _ => Err(mismatch("branch continuation")),
                }
            }
            (
                Stmt::Expr(Expr::While(loop_), None),
                S::While {
                    condition, body, ..
                },
            ) => {
                let predicate = &loop_.cond;
                let scope = &loop_.body;
                same(
                    actual,
                    quote!(while #predicate #scope),
                    "loop guard or body",
                )?;
                self.loops += 1;
                self.expression(predicate, condition)?;
                self.block(&scope.stmts, body, &format!("{path}/body"))
            }
            (Stmt::Expr(Expr::Return(return_), Some(_)), S::Return { value }) => {
                let wrapped = return_
                    .expr
                    .as_deref()
                    .ok_or_else(|| mismatch("return result"))?;
                let result = call(wrapped)?;
                if result.args.len() != 1 {
                    return Err(mismatch("return result arity"));
                }
                let payload = &result.args[0];
                same(actual, quote!(return Ok(#payload);), "Boolean exit")?;
                self.returns += 1;
                self.expression(payload, value)
            }
            _ => Err(mismatch("statement form")),
        }
    }

    fn expression(&mut self, actual: &Expr, expected: &E) -> Result<()> {
        self.expressions += 1;
        let actual = bare(actual);
        match expected {
            E::Bool { value } => same(actual, quote!(#value), "Boolean literal"),
            E::Integer { ty, value } => {
                let ty = scalar(*ty)?;
                let literal: Expr = syn::parse_str(&format!("{value}{ty}")).map_err(validation)?;
                same(actual, literal.into_token_stream(), "typed integer literal")
            }
            E::Binding { id } => {
                let name = binding(*id);
                same(actual, quote!(#name), "local read")
            }
            E::ArrayLiteral { length, elements } => {
                let Expr::Array(array) = actual else {
                    return Err(mismatch("array initializer"));
                };
                if array.elems.len() as u64 != *length {
                    return Err(mismatch("array length"));
                }
                let items = &array.elems;
                same(actual, quote!([#items]), "array initializer")?;
                self.arguments(items, elements)
            }
            E::IntegerConversion {
                source,
                target,
                mode: ConversionMode::Proof,
                operand,
            } => {
                let [Stmt::Local(local), _] = nested_block(actual)?.stmts.as_slice() else {
                    return Err(mismatch("integer conversion block"));
                };
                let value = local_value(local)?;
                let from = scalar(*source)?;
                let to = scalar(*target)?;
                same(
                    actual,
                    quote!({
                        let value: #from = #value;
                        #to::try_from(value).map_err(|_| LlmlangError::ArithmeticOverflow)?
                    }),
                    "checked integer conversion",
                )?;
                self.expression(value, operand)
            }
            E::Compare {
                operator,
                left,
                right,
            } => {
                let operator = match operator {
                    Comparison::Equal => quote!(==),
                    Comparison::NotEqual => quote!(!=),
                    Comparison::Less => quote!(<),
                    Comparison::LessOrEqual => quote!(<=),
                    Comparison::Greater => quote!(>),
                    Comparison::GreaterOrEqual => quote!(>=),
                };
                self.binary(actual, left, right, operator)
            }
            E::LogicalAnd { left, right } => self.binary(actual, left, right, quote!(&&)),
            E::LogicalOr { left, right } => self.binary(actual, left, right, quote!(||)),
            E::LogicalNot { operand } => {
                let Expr::Unary(unary) = actual else {
                    return Err(mismatch("logical negation"));
                };
                let value = &unary.expr;
                same(actual, quote!(!#value), "logical negation")?;
                self.expression(value, operand)
            }
            E::CheckedArithmetic {
                operator,
                left,
                right,
            } => self.arithmetic(actual, *operator, left, right),
            E::SliceLen { operand } => {
                let recv = &method(actual)?.receiver;
                same(actual, quote!(#recv.len()), "shared slice length")?;
                self.expression(recv, operand)
            }
            E::Index { base, index } => {
                let Expr::Unary(deref) = actual else {
                    return Err(mismatch("checked read dereference"));
                };
                let get = method(checked_receiver(&deref.expr)?)?;
                let recv = &get.receiver;
                let subscript = argument(get)?;
                same(
                    actual,
                    quote!(*#recv.get(#subscript).ok_or(LlmlangError::InvalidInput)?),
                    "checked read",
                )?;
                self.expression(recv, base)?;
                self.expression(subscript, index)
            }
            E::DirectCall {
                reference,
                arguments,
                ..
            } => {
                llmlang_spg::check_hash(&reference.impl_hash).map_err(validation)?;
                self.providers.insert(ResolvedCall {
                    callee_impl_hash: reference.impl_hash.clone(),
                    required_contract_hash: reference.required_contract_hash.clone(),
                    binding: None,
                });
                let pin = native::source_symbol(&reference.impl_hash);
                let Expr::Try(propagate) = actual else {
                    return Err(mismatch("provider error propagation"));
                };
                let args = &call(&propagate.expr)?.args;
                same(actual, quote!(#pin(#args)?), "ordered exact provider call")?;
                self.arguments(args, arguments)?;
                self.provider_calls += 1;
                Ok(())
            }
            _ => Err(mismatch("expression form")),
        }
    }

    fn binary(&mut self, actual: &Expr, left: &E, right: &E, operator: TokenStream) -> Result<()> {
        let Expr::Binary(binary) = actual else {
            return Err(mismatch("ordered binary operation"));
        };
        let (lhs, rhs) = (&binary.left, &binary.right);
        same(
            actual,
            quote!(#lhs #operator #rhs),
            "ordered binary operation",
        )?;
        self.expression(lhs, left)?;
        self.expression(rhs, right)
    }

    fn arithmetic(
        &mut self,
        actual: &Expr,
        operator: CheckedArithmetic,
        left: &E,
        right: &E,
    ) -> Result<()> {
        use CheckedArithmetic::*;
        let name = match operator {
            Add => format_ident!("checked_add"),
            Subtract => format_ident!("checked_sub"),
            Multiply => format_ident!("checked_mul"),
            Divide => format_ident!("checked_div"),
            Remainder => format_ident!("checked_rem"),
        };
        let (lhs, rhs) = if matches!(operator, Divide | Remainder) {
            let [Stmt::Local(local), _, _] = nested_block(actual)?.stmts.as_slice() else {
                return Err(mismatch("division block"));
            };
            let Expr::Tuple(operands) = local_value(local)? else {
                return Err(mismatch("division operand order"));
            };
            if operands.elems.len() != 2 {
                return Err(mismatch("division operand count"));
            }
            let (lhs, rhs) = (&operands.elems[0], &operands.elems[1]);
            same(
                actual,
                quote!({
                    let (left, right) = (#lhs, #rhs);
                    if right == 0 { return Err(LlmlangError::DivisionByZero); }
                    left.#name(right).ok_or(LlmlangError::ArithmeticOverflow)?
                }),
                "checked division and zero guard",
            )?;
            (lhs, rhs)
        } else {
            let operation = method(checked_receiver(actual)?)?;
            let (lhs, rhs) = (operation.receiver.as_ref(), argument(operation)?);
            same(
                actual,
                quote!(#lhs.#name(#rhs).ok_or(LlmlangError::ArithmeticOverflow)?),
                "checked arithmetic",
            )?;
            (lhs, rhs)
        };
        self.expression(lhs, left)?;
        self.expression(rhs, right)
    }

    fn arguments(
        &mut self,
        actual: &syn::punctuated::Punctuated<Expr, syn::Token![,]>,
        expected: &[E],
    ) -> Result<()> {
        if actual.len() != expected.len() {
            return Err(mismatch("ordered operand count"));
        }
        for (expression, source) in actual.iter().zip(expected) {
            self.expression(expression, source)?;
        }
        Ok(())
    }
}
