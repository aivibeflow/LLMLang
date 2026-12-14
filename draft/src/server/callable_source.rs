//! Experimental canonical projection of the callable-effects native source
//! fragment (owner decision, 2026-12-11). The admitted fragment covers the
//! scalar statement subset, the await of one direct computation call, calls
//! of callback parameters by name and closures with typed captures; the
//! resolved signature supplies the callable kind, the callback parameters
//! (the frontend's own `callable_parameters` set) and the callback input and
//! result spellings. Direct pins resolve against the candidate's own
//! function and signature rows exactly like the historical direct-call
//! resolution. Everything else — resolved interface calls, builtin
//! operations, unsafe blocks, fiber entries, thread blocks, offload targets,
//! indirect call targets, generic callable spellings, records and
//! `total_scalar` proof forms — fails closed for a later increment. The
//! stored body and its identity remain the authored source; this projection
//! is the experimental canonical view, not production authoring admission.

use super::{native, validation, Package, Result};
use llmlang_spg::canonical_ast::{
    self as canonical, parse_body_type_annotation, AuthoredCapture, AuthoredClosureParameter,
    AuthoredExpression, AuthoredStatement, BodyType, CaptureMode, Comparison, DirectCall,
    FloatOperator, FloatType, ScalarCallSignature, ScalarCallableKind, ScalarType,
};
use proc_macro2::Span;
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    spanned::Spanned, BinOp, Block, Expr, ExprAwait, ExprCall, ExprClosure, Lit, Pat, ReturnType,
    Stmt, UnOp,
};

fn diagnostic(span: Span, message: impl std::fmt::Display) -> super::ServerError {
    let start = span.start();
    validation(format!(
        "callable body line {}, column {}: {message}",
        start.line,
        start.column + 1
    ))
}

/// One callback parameter resolved from the signature spelling: the concrete
/// input annotation, the projected result and the once/repeated call role.
#[derive(Clone)]
struct CallableParameter {
    input: BodyType,
    result: BodyType,
    mutable: bool,
}

/// One lexical slot: the body type, the declared mutability (a capture-role
/// input, never identity by itself) and the resolved callback input when the
/// slot is a callback parameter.
#[derive(Clone)]
struct Slot {
    ty: BodyType,
    mutable: bool,
    callback: Option<CallableParameter>,
}

/// Project one authored callable-effects body. The signature must come from
/// the resolved authoring boundary; the source is the stored
/// `canonical_body` spelling.
pub(super) fn project_callable_source(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    source: &str,
) -> Result<canonical::ScalarBody> {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return Err(validation("callable bodies require the callable-effects edition"));
    }
    if signature.typed.get("type_parameters").is_some() {
        return Err(validation("generic callable bodies are outside this projection"));
    }
    if signature.typed.get("safety").is_some() {
        return Err(validation("explicit callable safety is outside this projection"));
    }
    let kind = match signature.callable_kind() {
        llmlang_spg::CallableKind::Synchronous => ScalarCallableKind::Synchronous,
        llmlang_spg::CallableKind::Async => ScalarCallableKind::Async,
        llmlang_spg::CallableKind::Suspending => ScalarCallableKind::Suspending,
    };
    let callbacks = native::callable_parameters(&signature.typed);
    let mut parameters: Vec<(String, BodyType)> = Vec::new();
    let mut slots: BTreeMap<String, Slot> = BTreeMap::new();
    for parameter in signature.typed["parameters"].as_array()
        .ok_or_else(|| validation("missing signature parameters"))?
    {
        let name = parameter["name"].as_str()
            .ok_or_else(|| validation("missing signature parameter name"))?;
        let spelling = parameter["type"].as_str()
            .ok_or_else(|| validation(format!("unsupported parameter type for {name}")))?;
        let (ty, callback) = if callbacks.contains(name) {
            let resolved = parse_callable_spelling(spelling, name)?;
            (BodyType::Callable {
                mutable: resolved.mutable,
                input: Box::new(resolved.input.clone()),
                result: Box::new(resolved.result.clone()),
            }, Some(resolved.clone()))
        } else {
            (parse_body_type_annotation(spelling).map_err(validation)?, None)
        };
        parameters.push((name.to_owned(), ty.clone()));
        slots.insert(name.to_owned(), Slot { ty, mutable: false, callback });
    }
    let result = match signature.typed["result"].as_str() {
        Some(spelling) => parse_body_type_annotation(spelling).map_err(validation)?,
        None => return Err(validation("unsupported result type in the callable-source projection")),
    };
    let syntax: Block = syn::parse_str(source).map_err(|error| diagnostic(error.span(), error))?;
    let mut lower = Lower { package, callable_kind: kind, slots: vec![slots], error: None };
    let mut returns = Vec::new();
    let statements = lower.statements(&syntax.stmts, true, &mut returns)?;
    if let Some(error) = lower.error {
        return Err(error);
    }
    canonical::ScalarBody::normalize_with_callable_kind(&parameters, result, &statements, kind)
        .map_err(validation)
}

/// Parse one callback parameter's signature spelling: `Callable<input,
/// result>` for the once-callable form or `CallableMut<input, result>` for
/// the repeated-call form, with concrete admitted annotations only. The
/// canonical signature spelling carries no spaces (`Callable<I64,Bool>`);
/// the split is bracket-aware and trims both payloads. Generic variables
/// and nested callable inputs fail closed.
fn parse_callable_spelling(spelling: &str, name: &str) -> Result<CallableParameter> {
    let (mutable, rest) = if let Some(rest) = spelling.strip_prefix("CallableMut<") {
        (true, rest)
    } else if let Some(rest) = spelling.strip_prefix("Callable<") {
        (false, rest)
    } else {
        return Err(validation(format!("callback parameter {name} requires a Callable spelling")));
    };
    let inner = rest.strip_suffix('>')
        .ok_or_else(|| validation(format!("unterminated callback spelling for {name}")))?;
    let mut depth = 0_usize;
    let mut split = None;
    for (index, byte) in inner.bytes().enumerate() {
        match byte {
            b'<' => depth += 1,
            b'>' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                split = Some(index);
                break;
            }
            _ => {}
        }
    }
    let Some(index) = split else {
        return Err(validation(format!("callback parameter {name} requires an input and a result")));
    };
    let input = inner[..index].trim();
    let result = inner[index + 1..].trim();
    if input.is_empty() || result.is_empty() {
        return Err(validation(format!("callback parameter {name} requires an input and a result")));
    }
    if input.contains("Callable") || result.contains("Callable") {
        return Err(validation(format!(
            "callback parameter {name} requires concrete input and result spellings"
        )));
    }
    let input = parse_body_type_annotation(input).map_err(validation)?;
    let result = parse_body_type_annotation(result).map_err(validation)?;
    Ok(CallableParameter { input, result, mutable })
}

/// One resolved direct-pin callee: the projected scalar signature and the
/// callee's callable kind, resolved from the candidate's own rows exactly
/// like the historical direct-call resolution.
struct DirectCallee {
    signature: ScalarCallSignature,
    kind: llmlang_spg::CallableKind,
}

fn direct_callee(package: &Package, implementation: &str, required: &str) -> Result<DirectCallee> {
    llmlang_spg::check_hash(implementation).map_err(validation)?;
    llmlang_spg::check_hash(required).map_err(validation)?;
    let row = package.tables["functions"].get(implementation)
        .ok_or_else(|| validation("missing direct callee row"))?;
    if row["provided_contract_hash"].as_str() != Some(required) {
        return Err(validation("nonidentical required contract needs verified compatibility"));
    }
    let signature = package.function_signature(row).map_err(validation)?;
    if signature.typed.get("type_parameters").is_some() {
        return Err(validation("generic direct callees are outside this projection"));
    }
    let scalar = |kind: &serde_json::Value| kind.as_str().map(|spelling| match spelling {
        "Bool" => Ok(ScalarType::Bool),
        other => llmlang_spg::scalar_integer_kind(other)
            .map(|kind| serde_json::from_value::<ScalarType>(serde_json::json!(kind))
                .expect("scalar integer kinds are ScalarType spellings"))
            .ok_or_else(|| validation("callee signature is outside the scalar call surface")),
    }).unwrap_or_else(|| Err(validation("callee signature is outside the scalar call surface")));
    let parameters = signature.typed["parameters"].as_array()
        .ok_or_else(|| validation("missing callee parameters"))?
        .iter()
        .map(|parameter| scalar(&parameter["type"]))
        .collect::<Result<Vec<_>>>()?;
    let result = scalar(&signature.typed["result"])?;
    Ok(DirectCallee {
        signature: ScalarCallSignature { parameters, result },
        kind: signature.callable_kind(),
    })
}

struct Lower<'a> {
    package: &'a Package,
    callable_kind: ScalarCallableKind,
    slots: Vec<BTreeMap<String, Slot>>,
    error: Option<super::ServerError>,
}

impl Lower<'_> {
    fn slot(&self, name: &str) -> Option<&Slot> {
        self.slots.iter().rev().find_map(|scope| scope.get(name))
    }

    fn declare(&mut self, name: &str, slot: Slot) {
        self.slots.last_mut().expect("lexical scope").insert(name.to_owned(), slot);
    }

    fn statements(
        &mut self, items: &[Stmt], tail: bool, returns: &mut Vec<BodyType>,
    ) -> Result<Vec<AuthoredStatement>> {
        let mut statements = Vec::new();
        let mut items = items.iter().peekable();
        while let Some(item) = items.next() {
            let is_last = items.peek().is_none();
            match item {
                Stmt::Local(local) => {
                    let Some(init) = &local.init else {
                        return Err(diagnostic(local.span(), "binding requires an initializer"));
                    };
                    if init.diverge.is_some() {
                        return Err(diagnostic(local.span(), "unsupported binding form"));
                    }
                    // `let [mut] name [: Type] = initializer;`
                    let (name, annotation) = match &local.pat {
                        Pat::Ident(binding) if binding.attrs.is_empty()
                            && binding.by_ref.is_none() && binding.subpat.is_none() =>
                        {
                            (binding.ident.to_string(), None)
                        }
                        Pat::Type(typed) => match typed.pat.as_ref() {
                            Pat::Ident(binding) if binding.attrs.is_empty()
                                && binding.by_ref.is_none() && binding.subpat.is_none() =>
                            {
                                (binding.ident.to_string(), Some(typed.ty.as_ref()))
                            }
                            _ => return Err(diagnostic(local.span(),
                                "callable bodies bind plain immutable names")),
                        },
                        _ => return Err(diagnostic(local.span(),
                            "callable bodies bind plain immutable names")),
                    };
                    let (value, ty) = self.expr(&init.expr)?;
                    if let Some(kind) = annotation {
                        let declared = self.annotation(kind)?;
                        if declared != ty {
                            return Err(diagnostic(local.span(),
                                "binding annotation does not match its initializer"));
                        }
                    }
                    let mutable = matches!(&local.pat, Pat::Ident(binding) if binding.mutability.is_some());
                    self.declare(&name, Slot { ty: ty.clone(), mutable, callback: None });
                    statements.push(AuthoredStatement::Let { name, ty, initializer: value });
                }
                Stmt::Expr(expr, semi) => match expr {
                    Expr::Return(returned) => {
                        let Some(value) = &returned.expr else {
                            return Err(diagnostic(returned.span(), "return requires a value"));
                        };
                        let (value, ty) = self.expr(value)?;
                        returns.push(ty);
                        statements.push(AuthoredStatement::Return(value));
                    }
                    Expr::If(_) => {
                        statements.push(self.if_statement(expr, returns)?);
                    }
                    _ if semi.is_none() => {
                        if is_last && tail {
                            // The trailing expression is the body's result.
                            let (value, ty) = self.expr(expr)?;
                            returns.push(ty);
                            statements.push(AuthoredStatement::Return(value));
                        } else {
                            return Err(diagnostic(expr.span(),
                                "value expressions require a statement position"));
                        }
                    }
                    expr => {
                        // An observable discard of one admitted form.
                        match unparenthesized(expr) {
                            Expr::Call(_) | Expr::Await(_) | Expr::Closure(_) => {}
                            _ => return Err(diagnostic(expr.span(),
                                "only calls, awaits and closures are admitted as discarded statements")),
                        }
                        let (value, _) = self.expr(expr)?;
                        statements.push(AuthoredStatement::Discard(value));
                    }
                },
                Stmt::Item(_) => {
                    return Err(diagnostic(item.span(),
                        "nested items are outside the callable-source fragment"));
                }
                Stmt::Macro(_) => {
                    return Err(diagnostic(item.span(),
                        "macros are outside the callable-source fragment"));
                }
            }
        }
        Ok(statements)
    }

    fn if_statement(
        &mut self, expr: &Expr, returns: &mut Vec<BodyType>,
    ) -> Result<AuthoredStatement> {
        let Expr::If(branch) = expr else {
            return Err(diagnostic(expr.span(), "expected an if statement"));
        };
        if !branch.attrs.is_empty() {
            return Err(diagnostic(branch.span(),
                "attributes are outside the callable-source fragment"));
        }
        let (condition, _) = self.expr(&branch.cond)?;
        let then_branch = self.statements(&branch.then_branch.stmts, true, returns)?;
        let else_branch = match &branch.else_branch {
            Some((_, other)) => match unparenthesized(other) {
                Expr::If(_) => vec![self.if_statement(other, returns)?],
                Expr::Block(block) => self.statements(&block.block.stmts, true, returns)?,
                _ => return Err(diagnostic(other.span(),
                    "the else branch must be a block or another if")),
            },
            None => Vec::new(),
        };
        Ok(AuthoredStatement::If { condition, then_branch, else_branch })
    }

    fn annotation(&self, kind: &syn::Type) -> Result<BodyType> {
        // The token-stream spelling keeps generic sum annotations intact;
        // every other shape fails closed at the annotation parser.
        let spelling = kind.to_token_stream().to_string().replace(' ', "");
        parse_body_type_annotation(&spelling).map_err(validation)
    }

    fn expr(&mut self, expr: &Expr) -> Result<(AuthoredExpression, BodyType)> {
        match unparenthesized(expr) {
            Expr::Lit(literal) => self.literal(literal),
            Expr::Path(path) => {
                if !path.attrs.is_empty() || path.qself.is_some() || path.path.leading_colon.is_some()
                    || path.path.segments.len() != 1
                {
                    return Err(diagnostic(path.span(),
                        "qualified value paths are outside the callable-source fragment"));
                }
                let name = path.path.segments[0].ident.to_string();
                let slot = self.slot(&name)
                    .ok_or_else(|| diagnostic(path.span(), format!("unresolved local reference {name}")))?;
                Ok((AuthoredExpression::Name(name), slot.ty.clone()))
            }
            Expr::Call(call) => self.call(call),
            Expr::Await(awaited) => self.await_expr(awaited),
            Expr::Closure(closure) => self.closure(closure),
            Expr::Binary(binary) => self.binary(binary),
            Expr::Unary(unary) => self.unary(unary),
            _ => Err(diagnostic(expr.span(), "expression outside the callable-source fragment")),
        }
    }

    fn literal(&mut self, literal: &syn::ExprLit) -> Result<(AuthoredExpression, BodyType)> {
        match &literal.lit {
            Lit::Bool(value) => Ok((AuthoredExpression::Bool(value.value), BodyType::Scalar(ScalarType::Bool))),
            Lit::Int(value) => {
                let spelling = value.suffix();
                let digits = value.base10_digits();
                if spelling.is_empty() || spelling == "i64" {
                    // Unsuffixed and i64-suffixed integer literals use the
                    // dialect's dedicated I64 literal node.
                    let number: i64 = digits.parse()
                        .map_err(|_| diagnostic(literal.span(), "invalid integer literal"))?;
                    Ok((AuthoredExpression::I64(number), BodyType::Scalar(ScalarType::I64)))
                } else {
                    let ty = integer_suffix(spelling)
                        .ok_or_else(|| diagnostic(literal.span(), format!("unsupported integer suffix {spelling}")))?;
                    Ok((AuthoredExpression::Integer { ty, value: digits.to_owned() }, BodyType::Scalar(ty)))
                }
            }
            Lit::Float(value) => {
                let ty = float_suffix(value.suffix())
                    .ok_or_else(|| diagnostic(literal.span(),
                        "float literals require a format suffix in this projection"))?;
                Ok((
                    AuthoredExpression::FloatLiteral { ty, value: value.base10_digits().to_owned() },
                    BodyType::Float(ty),
                ))
            }
            _ => Err(diagnostic(literal.span(), "literal outside the callable-source fragment")),
        }
    }

    fn call(&mut self, call: &ExprCall) -> Result<(AuthoredExpression, BodyType)> {
        let Expr::Path(path) = call.func.as_ref() else {
            return Err(diagnostic(call.func.span(), "callable bodies call direct source names"));
        };
        if !call.attrs.is_empty() || path.qself.is_some() || path.path.leading_colon.is_some()
            || path.path.segments.len() != 1
            || path.path.segments.iter().any(|segment| !segment.arguments.is_empty())
        {
            return Err(diagnostic(call.span(), "callable bodies call direct source names"));
        }
        let name = path.path.segments[0].ident.to_string();
        if name == "call" {
            return self.direct_call(call);
        }
        let Some(slot) = self.slot(&name).cloned() else {
            return Err(diagnostic(call.span(), format!(
                "call {name} is outside the callable-source fragment: resolved interface calls, \
                builtin operations and unknown names fail closed"
            )));
        };
        let Some(callback) = slot.callback else {
            return Err(diagnostic(call.span(), format!(
                "call {name} is outside the callable-source fragment: only callback parameters \
                and direct pins are admitted"
            )));
        };
        // The dialect's callback types carry exactly one input.
        if call.args.len() != 1 {
            return Err(diagnostic(call.span(), "a callback parameter call takes exactly one argument"));
        }
        let argument = call.args.iter().next().expect("one argument");
        let (value, ty) = self.expr(argument)?;
        if ty != callback.input {
            return Err(diagnostic(call.span(), "callback argument type mismatch"));
        }
        let BodyType::Callable { result, .. } = slot.ty else {
            unreachable!("callback slots carry the callable marker");
        };
        Ok((AuthoredExpression::CallbackCall { parameter: name, arguments: vec![value] }, *result))
    }

    fn direct_call(&mut self, call: &ExprCall) -> Result<(AuthoredExpression, BodyType)> {
        let mut arguments = call.args.iter();
        let implementation = literal_hash(arguments.next(), call.span(), "implementation")?;
        let required = literal_hash(arguments.next(), call.span(), "contract")?;
        let remaining: Vec<_> = arguments.collect();
        let callee = direct_callee(self.package, &implementation, &required)?;
        if remaining.len() != callee.signature.parameters.len() {
            return Err(diagnostic(call.span(), "direct call argument count mismatch"));
        }
        let mut projected = Vec::with_capacity(remaining.len());
        for (argument, expected) in remaining.iter().zip(&callee.signature.parameters) {
            let (value, ty) = self.expr(argument)?;
            if ty != BodyType::Scalar(*expected) {
                return Err(diagnostic(argument.span(), "direct call argument type mismatch"));
            }
            projected.push(value);
        }
        let result = callee.signature.result;
        Ok((AuthoredExpression::DirectCall {
            reference: DirectCall { impl_hash: implementation, required_contract_hash: required },
            signature: callee.signature,
            arguments: projected,
        }, BodyType::Scalar(result)))
    }

    fn await_expr(&mut self, awaited: &ExprAwait) -> Result<(AuthoredExpression, BodyType)> {
        if !awaited.attrs.is_empty() {
            return Err(diagnostic(awaited.span(),
                "attributes are outside the callable-source fragment"));
        }
        // The frontend admits the await operator only in async bodies;
        // suspending bodies park through their providers instead.
        if self.callable_kind != ScalarCallableKind::Async {
            return Err(diagnostic(awaited.span(), "await requires an async function body"));
        }
        let Expr::Call(call) = unparenthesized(&awaited.base) else {
            return Err(diagnostic(awaited.base.span(),
                "await currently requires a direct computation call"));
        };
        let (operand, ty) = self.call(call)?;
        let AuthoredExpression::DirectCall { reference, signature, arguments } = operand else {
            return Err(diagnostic(awaited.base.span(),
                "await currently requires a direct computation call"));
        };
        // The awaited callee must be a cold async computation, mirroring the
        // frontend's awaited-direct admission; the async kind check rides on
        // the same row resolution.
        let callee = direct_callee(self.package, &reference.impl_hash, &reference.required_contract_hash)?;
        if callee.kind != llmlang_spg::CallableKind::Async {
            return Err(diagnostic(awaited.span(), "await requires an async computation"));
        }
        Ok((AuthoredExpression::Await {
            operand: Box::new(AuthoredExpression::DirectCall { reference, signature, arguments }),
        }, ty))
    }

    fn binary(&mut self, binary: &syn::ExprBinary) -> Result<(AuthoredExpression, BodyType)> {
        let (left, left_type) = self.expr(&binary.left)?;
        let (right, right_type) = self.expr(&binary.right)?;
        match &binary.op {
            BinOp::And(_) => {
                if left_type != BodyType::Scalar(ScalarType::Bool) || right_type != BodyType::Scalar(ScalarType::Bool) {
                    return Err(diagnostic(binary.span(), "logical conjunction requires boolean operands"));
                }
                Ok((AuthoredExpression::LogicalAnd { left: Box::new(left), right: Box::new(right) },
                    BodyType::Scalar(ScalarType::Bool)))
            }
            BinOp::Or(_) => {
                if left_type != BodyType::Scalar(ScalarType::Bool) || right_type != BodyType::Scalar(ScalarType::Bool) {
                    return Err(diagnostic(binary.span(), "logical disjunction requires boolean operands"));
                }
                Ok((AuthoredExpression::LogicalOr { left: Box::new(left), right: Box::new(right) },
                    BodyType::Scalar(ScalarType::Bool)))
            }
            BinOp::Eq(_) | BinOp::Ne(_) | BinOp::Lt(_) | BinOp::Le(_) | BinOp::Gt(_) | BinOp::Ge(_) => {
                let operator = comparison(&binary.op)?;
                if left_type != right_type {
                    return Err(diagnostic(binary.span(), "comparison operands must have the same type"));
                }
                let node = if matches!(left_type, BodyType::Float(_)) {
                    AuthoredExpression::FloatCompare { operator, left: Box::new(left), right: Box::new(right) }
                } else {
                    AuthoredExpression::Compare { operator, left: Box::new(left), right: Box::new(right) }
                };
                Ok((node, BodyType::Scalar(ScalarType::Bool)))
            }
            BinOp::Add(_) | BinOp::Sub(_) | BinOp::Mul(_) | BinOp::Div(_) => {
                if left_type != right_type {
                    return Err(diagnostic(binary.span(), "arithmetic operands must have the same type"));
                }
                if let BodyType::Float(format) = left_type {
                    return Ok((AuthoredExpression::FloatArithmetic {
                        operator: arithmetic(&binary.op)?,
                        left: Box::new(left), right: Box::new(right),
                    }, BodyType::Float(format)));
                }
                Ok((AuthoredExpression::CheckedArithmetic {
                    operator: checked_arithmetic(&binary.op)?,
                    left: Box::new(left), right: Box::new(right),
                }, left_type))
            }
            _ => Err(diagnostic(binary.span(), "operator outside the callable-source fragment")),
        }
    }

    fn unary(&mut self, unary: &syn::ExprUnary) -> Result<(AuthoredExpression, BodyType)> {
        let (operand, ty) = self.expr(&unary.expr)?;
        match unary.op {
            UnOp::Not(_) => {
                if ty != BodyType::Scalar(ScalarType::Bool) {
                    return Err(diagnostic(unary.span(), "logical negation requires a boolean operand"));
                }
                Ok((AuthoredExpression::LogicalNot { operand: Box::new(operand) }, BodyType::Scalar(ScalarType::Bool)))
            }
            UnOp::Neg(_) => {
                let BodyType::Float(format) = ty else {
                    return Err(diagnostic(unary.span(),
                        "unary negation is admitted for float operands; negative integers are \
                        spelled as signed literals"));
                };
                Ok((AuthoredExpression::FloatNegate { operand: Box::new(operand) }, BodyType::Float(format)))
            }
            _ => Err(diagnostic(unary.span(), "operator outside the callable-source fragment")),
        }
    }

    fn closure(&mut self, closure: &ExprClosure) -> Result<(AuthoredExpression, BodyType)> {
        if !closure.attrs.is_empty() || closure.constness.is_some() || closure.movability.is_some()
            || closure.asyncness.is_some() || closure.lifetimes.is_some()
        {
            return Err(diagnostic(closure.span(),
                "closure attributes and modifiers are outside the callable-source fragment"));
        }
        // Typed parameters only: an unannotated closure parameter cannot be
        // typed without inference evidence this projection does not supply.
        let mut parameters = Vec::with_capacity(closure.inputs.len());
        for input in &closure.inputs {
            let Pat::Type(typed) = input else {
                return Err(diagnostic(input.span(), "closure parameters require type annotations"));
            };
            let Pat::Ident(binding) = typed.pat.as_ref() else {
                return Err(diagnostic(input.span(), "closure parameters bind plain immutable names"));
            };
            if binding.attrs.is_empty() && binding.by_ref.is_none() && binding.subpat.is_none()
                && binding.mutability.is_none()
            {
                let ty = self.annotation(&typed.ty)?;
                parameters.push((binding.ident.to_string(), ty));
            } else {
                return Err(diagnostic(input.span(), "closure parameters bind plain immutable names"));
            }
        }
        let movable = closure.capture.is_some();
        let mut returns = Vec::new();
        if let ReturnType::Type(_, kind) = &closure.output {
            returns.push(self.annotation(kind)?);
        }
        // The closure's own scope shadows the enclosing one; outer
        // references become captures.
        self.slots.push(BTreeMap::new());
        let lowered = match closure.body.as_ref() {
            Expr::Block(block) => {
                for (name, ty) in &parameters {
                    self.declare(name, Slot { ty: ty.clone(), mutable: false, callback: None });
                }
                self.statements(&block.block.stmts, true, &mut returns)?
            }
            expr => {
                for (name, ty) in &parameters {
                    self.declare(name, Slot { ty: ty.clone(), mutable: false, callback: None });
                }
                let (value, ty) = self.expr(expr)?;
                returns.push(ty);
                vec![AuthoredStatement::Return(value)]
            }
        };
        self.slots.pop();
        // Exactly one result type across the closure's returns.
        let first = returns.first().ok_or_else(|| diagnostic(closure.span(),
            "a closure requires exactly one result type across its returns"))?;
        if returns.iter().any(|ty| ty != first) {
            return Err(diagnostic(closure.span(),
                "a closure requires exactly one result type across its returns"));
        }
        let result = first.clone();
        // Capture happens by use: every outer reference in the closure body
        // becomes one capture, and the typed ownership role follows the
        // resolved frontend's rule — a move closure captures by owned
        // transfer, a mutable outer binding or a repeated-call callback by
        // exclusive access, everything else by shared read.
        let outer = self.collect_outer_references(&lowered, &parameters)?;
        let mut captures = Vec::with_capacity(outer.len());
        for (name, called_callback) in outer {
            let slot = self.slot(&name)
                .ok_or_else(|| diagnostic(closure.span(), format!("unresolved closure capture {name}")))?
                .clone();
            let mode = if movable {
                CaptureMode::Owned
            } else if slot.mutable || (called_callback && callable_mutability(&slot.ty) == Some(true)) {
                CaptureMode::Exclusive
            } else {
                CaptureMode::Shared
            };
            captures.push(AuthoredCapture { name, mode });
        }
        Ok((AuthoredExpression::Closure {
            captures,
            parameters: parameters.into_iter()
                .map(|(name, ty)| AuthoredClosureParameter { name, ty })
                .collect(),
            result: result.clone(),
            statements: lowered,
        }, result))
    }

    /// Collect the outer names one lowered closure body references, with
    /// whether each is referenced by a callback call. The closure's own
    /// parameters and locals shadow the enclosing scopes; a nested closure
    /// contributes its capture declarations — its interiors are projected
    /// recursively with their own scopes and captures.
    fn collect_outer_references(
        &self, statements: &[AuthoredStatement], parameters: &[(String, BodyType)],
    ) -> Result<BTreeMap<String, bool>> {
        let mut inner: BTreeSet<String> = BTreeSet::new();
        for (name, _) in parameters {
            inner.insert(name.clone());
        }
        collect_inner_bindings(statements, &mut inner);
        let mut outer = BTreeMap::new();
        collect_outer_references_in(statements, &inner, self, &mut outer)?;
        Ok(outer)
    }
}

fn integer_suffix(spelling: &str) -> Option<ScalarType> {
    match spelling {
        "i8" => Some(ScalarType::I8),
        "i16" => Some(ScalarType::I16),
        "i32" => Some(ScalarType::I32),
        "i64" => Some(ScalarType::I64),
        "u8" => Some(ScalarType::U8),
        "u16" => Some(ScalarType::U16),
        "u32" => Some(ScalarType::U32),
        "u64" => Some(ScalarType::U64),
        _ => None,
    }
}

fn float_suffix(spelling: &str) -> Option<FloatType> {
    match spelling {
        "f16" => Some(FloatType::F16),
        "f32" => Some(FloatType::F32),
        "f64" => Some(FloatType::F64),
        "f80" => Some(FloatType::F80),
        "e4m3fn" | "f8e4m3fn" => Some(FloatType::F8E4M3FN),
        "e5m2" | "f8e5m2" => Some(FloatType::F8E5M2),
        _ => None,
    }
}

fn comparison(operator: &BinOp) -> Result<Comparison> {
    Ok(match operator {
        BinOp::Eq(_) => Comparison::Equal,
        BinOp::Ne(_) => Comparison::NotEqual,
        BinOp::Lt(_) => Comparison::Less,
        BinOp::Le(_) => Comparison::LessOrEqual,
        BinOp::Gt(_) => Comparison::Greater,
        BinOp::Ge(_) => Comparison::GreaterOrEqual,
        _ => return Err(validation("unsupported comparison operator")),
    })
}

fn checked_arithmetic(operator: &BinOp) -> Result<canonical::CheckedArithmetic> {
    Ok(match operator {
        BinOp::Add(_) => canonical::CheckedArithmetic::Add,
        BinOp::Sub(_) => canonical::CheckedArithmetic::Subtract,
        BinOp::Mul(_) => canonical::CheckedArithmetic::Multiply,
        BinOp::Div(_) => canonical::CheckedArithmetic::Divide,
        _ => return Err(validation("unsupported arithmetic operator")),
    })
}

fn arithmetic(operator: &BinOp) -> Result<FloatOperator> {
    Ok(match operator {
        BinOp::Add(_) => FloatOperator::Add,
        BinOp::Sub(_) => FloatOperator::Subtract,
        BinOp::Mul(_) => FloatOperator::Multiply,
        BinOp::Div(_) => FloatOperator::Divide,
        _ => return Err(validation("unsupported arithmetic operator")),
    })
}

fn unparenthesized(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(wrapped) => unparenthesized(&wrapped.expr),
        Expr::Group(wrapped) => unparenthesized(&wrapped.expr),
        expr => expr,
    }
}

fn literal_hash(argument: Option<&Expr>, span: Span, what: &str) -> Result<String> {
    let Some(Expr::Lit(literal)) = argument else {
        return Err(diagnostic(span, format!("a direct call requires a {what} hash literal")));
    };
    let Lit::Str(value) = &literal.lit else {
        return Err(diagnostic(span, format!("a direct call requires a {what} hash literal")));
    };
    let hash = value.value();
    llmlang_spg::check_hash(&hash)
        .map(|_| hash)
        .map_err(|_| diagnostic(span, format!("invalid {what} hash")))
}

/// Gather the binding names one lowered closure body declares itself.
/// Nested closure interiors shadow nothing here: their outer references are
/// handled through their own capture declarations.
fn collect_inner_bindings(statements: &[AuthoredStatement], inner: &mut BTreeSet<String>) {
    for statement in statements {
        match statement {
            AuthoredStatement::Let { name, .. } => {
                inner.insert(name.clone());
            }
            AuthoredStatement::Block(statements) => collect_inner_bindings(statements, inner),
            AuthoredStatement::If { then_branch, else_branch, .. } => {
                collect_inner_bindings(then_branch, inner);
                collect_inner_bindings(else_branch, inner);
            }
            AuthoredStatement::Match { arms, .. } => {
                for arm in arms {
                    collect_inner_bindings(&arm.statements, inner);
                }
            }
            _ => {}
        }
    }
}

/// Collect the outer names one lowered closure body references, together
/// with whether the reference is a callback-parameter call.
fn collect_outer_references_in(
    statements: &[AuthoredStatement],
    inner: &BTreeSet<String>,
    lower: &Lower<'_>,
    outer: &mut BTreeMap<String, bool>,
) -> Result<()> {
    for statement in statements {
        match statement {
            AuthoredStatement::Let { initializer, .. } => {
                collect_outer_references_expr(initializer, inner, lower, outer)?;
            }
            AuthoredStatement::Block(statements) => {
                collect_outer_references_in(statements, inner, lower, outer)?;
            }
            AuthoredStatement::If { condition, then_branch, else_branch } => {
                collect_outer_references_expr(condition, inner, lower, outer)?;
                collect_outer_references_in(then_branch, inner, lower, outer)?;
                collect_outer_references_in(else_branch, inner, lower, outer)?;
            }
            AuthoredStatement::Return(value) | AuthoredStatement::Discard(value) => {
                collect_outer_references_expr(value, inner, lower, outer)?;
            }
            AuthoredStatement::Match { scrutinee, arms } => {
                collect_outer_references_expr(scrutinee, inner, lower, outer)?;
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        collect_outer_references_expr(guard, inner, lower, outer)?;
                    }
                    collect_outer_references_in(&arm.statements, inner, lower, outer)?;
                }
            }
            // The callable-effects lowering never authors a let-else; the
            // form stays outside the closure fragment and fails closed.
            AuthoredStatement::LetElse { .. } => {
                return Err(validation("let-else is not admitted in closure bodies"))
            }
            AuthoredStatement::Fail(_) => {}
        }
    }
    Ok(())
}

fn collect_outer_references_expr(
    expr: &AuthoredExpression,
    inner: &BTreeSet<String>,
    lower: &Lower<'_>,
    outer: &mut BTreeMap<String, bool>,
) -> Result<()> {
    match expr {
        AuthoredExpression::Name(name) => {
            if !inner.contains(name) {
                if lower.slot(name).is_none() {
                    return Err(validation(format!("unresolved closure reference {name}")));
                }
                outer.insert(name.clone(), false);
            }
        }
        AuthoredExpression::CallbackCall { parameter, arguments } => {
            if !inner.contains(parameter) {
                if lower.slot(parameter).is_none() {
                    return Err(validation(format!("unresolved closure reference {parameter}")));
                }
                outer.insert(parameter.clone(), true);
            }
            for argument in arguments {
                collect_outer_references_expr(argument, inner, lower, outer)?;
            }
        }
        AuthoredExpression::ValueIf { condition, then_statements, then_value, else_statements, else_value, .. } => {
            collect_outer_references_expr(condition, inner, lower, outer)?;
            collect_outer_references_in(then_statements, inner, lower, outer)?;
            collect_outer_references_expr(then_value, inner, lower, outer)?;
            collect_outer_references_in(else_statements, inner, lower, outer)?;
            collect_outer_references_expr(else_value, inner, lower, outer)?;
        }
        AuthoredExpression::ValueMatch { scrutinee, arms, .. } => {
            collect_outer_references_expr(scrutinee, inner, lower, outer)?;
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    collect_outer_references_expr(guard, inner, lower, outer)?;
                }
                collect_outer_references_in(&arm.statements, inner, lower, outer)?;
                collect_outer_references_expr(&arm.value, inner, lower, outer)?;
            }
        }
        AuthoredExpression::Closure { captures, .. } => {
            // A nested closure's capture declarations keep the enclosing
            // bindings live; its interior carries no further references of
            // this closure — every outer reference it has became one of its
            // own captures.
            for capture in captures {
                if !inner.contains(&capture.name) {
                    if lower.slot(&capture.name).is_none() {
                        return Err(validation(format!(
                            "unresolved closure reference {}", capture.name
                        )));
                    }
                    let called_callback = lower.slot(&capture.name)
                        .is_some_and(|slot| slot.callback.is_some());
                    outer.insert(capture.name.clone(), called_callback);
                }
            }
        }
        AuthoredExpression::Await { operand }
        | AuthoredExpression::Try { operand }
        | AuthoredExpression::Some { operand }
        | AuthoredExpression::Ok { operand }
        | AuthoredExpression::Err { operand }
        | AuthoredExpression::FloatNegate { operand }
        | AuthoredExpression::LogicalNot { operand } => {
            collect_outer_references_expr(operand, inner, lower, outer)?;
        }
        AuthoredExpression::Compare { operator: _, left, right }
        | AuthoredExpression::CheckedArithmetic { operator: _, left, right }
        | AuthoredExpression::FloatArithmetic { operator: _, left, right }
        | AuthoredExpression::FloatCompare { operator: _, left, right }
        | AuthoredExpression::LogicalAnd { left, right }
        | AuthoredExpression::LogicalOr { left, right } => {
            collect_outer_references_expr(left, inner, lower, outer)?;
            collect_outer_references_expr(right, inner, lower, outer)?;
        }
        AuthoredExpression::DirectCall { arguments, .. }
        | AuthoredExpression::PackageCall { arguments, .. }
        | AuthoredExpression::FloatDirectCall { arguments, .. } => {
            for argument in arguments {
                collect_outer_references_expr(argument, inner, lower, outer)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Whether one body-surface callback marker is the repeated-call form.
fn callable_mutability(ty: &BodyType) -> Option<bool> {
    match ty {
        BodyType::Callable { mutable, .. } => Some(*mutable),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::canonical_ast::{Expression, Statement};
    use llmlang_spg::semantic_identity::SemanticFunction;
    use serde_json::json;

    const CONTRACT: &str = "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd";

    struct Fixture {
        package: Package,
        async_callee: String,
        sync_callee: String,
    }

    fn stage_callee(package: &mut Package, typed: &serde_json::Value) -> String {
        use llmlang_spg::canonical_ast::{AuthoredExpression, AuthoredStatement};
        let signature_hash = package.stage_function_signature(typed).unwrap();
        let kind = if typed["callable_kind"] == "async" {
            ScalarCallableKind::Async
        } else {
            ScalarCallableKind::Synchronous
        };
        let body = llmlang_spg::canonical_ast::ScalarBody::normalize_with_callable_kind(
            &[("value".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Return(AuthoredExpression::Name("value".into()))],
            kind,
        ).unwrap();
        let ast = serde_json::to_value(llmlang_spg::canonical_ast::AstEnvelope {
            encoding_version: 1, body,
        }).unwrap();
        let function = SemanticFunction::new(&signature_hash, ast, CONTRACT, "", "").unwrap();
        let implementation = function.impl_hash.clone();
        package.tables.get_mut("functions").unwrap()
            .insert(implementation.clone(), function.to_row().unwrap());
        implementation
    }

    fn fixture() -> Fixture {
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let async_callee = stage_callee(&mut package, &json!({
            "parameters": [{"name": "value", "type": "I64"}],
            "result": "I64", "callable_kind": "async",
        }));
        let sync_callee = stage_callee(&mut package, &json!({
            "parameters": [{"name": "value", "type": "I64"}], "result": "I64",
        }));
        Fixture { package, async_callee, sync_callee }
    }

    fn signature(typed: &serde_json::Value) -> llmlang_spg::FunctionSignature {
        llmlang_spg::parse_function_signature(&llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        }, &llmlang_spg::function_signature_text(typed).unwrap()).unwrap()
    }

    fn project_async(fixture: &Fixture, source: &str) -> Result<canonical::ScalarBody> {
        project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}],
            "result": "I64", "callable_kind": "async",
        })), source)
    }

    #[test]
    fn async_await_projects_into_the_canonical_nodes() {
        use llmlang_spg::canonical_ast::{Expression, Statement};
        let fixture = fixture();
        let awaited = format!(
            "{{ return call(\"{}\", \"{}\", x).await; }}", fixture.async_callee, CONTRACT
        );
        let body = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}],
            "result": "I64", "callable_kind": "async",
        })), &awaited).unwrap();
        assert_eq!(body.callable_kind, ScalarCallableKind::Async);
        let [Statement::Return { value: Expression::Await { operand } }] = body.statements.as_slice()
        else {
            panic!("expected the awaited return");
        };
        let Expression::DirectCall { reference, .. } = operand.as_ref() else {
            panic!("expected the awaited direct call");
        };
        assert_eq!(reference.impl_hash, fixture.async_callee);
        assert_eq!(reference.required_contract_hash, CONTRACT);
        // The adapter and the library agree on one identity for the same
        // body over the same pins.
        let expected = llmlang_spg::canonical_ast::ScalarBody::normalize_with_callable_kind(
            &[("x".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[llmlang_spg::canonical_ast::AuthoredStatement::Return(AuthoredExpression::Await {
                operand: Box::new(AuthoredExpression::DirectCall {
                    reference: DirectCall {
                        impl_hash: fixture.async_callee.clone(),
                        required_contract_hash: CONTRACT.into(),
                    },
                    signature: ScalarCallSignature { parameters: vec![ScalarType::I64], result: ScalarType::I64 },
                    arguments: vec![AuthoredExpression::Name("x".into())],
                }),
            })],
            ScalarCallableKind::Async,
        ).unwrap();
        assert_eq!(body.body_hash().unwrap(), expected.body_hash().unwrap());
        // Renaming the parameter preserves BodyHash.
        let renamed = format!(
            "{{ return call(\"{}\", \"{}\", value).await; }}", fixture.async_callee, CONTRACT
        );
        let renamed_body = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "value", "type": "I64"}],
            "result": "I64", "callable_kind": "async",
        })), &renamed).unwrap();
        assert_eq!(body.body_hash().unwrap(), renamed_body.body_hash().unwrap());
        // A suspending caller admits direct calls and hashes the kind.
        let suspending = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}],
            "result": "I64", "callable_kind": "suspending",
        })), &format!("{{ return call(\"{}\", \"{}\", x); }}", fixture.sync_callee, CONTRACT)).unwrap();
        assert_eq!(suspending.callable_kind, ScalarCallableKind::Suspending);
    }

    #[test]
    fn callback_calls_project_from_the_signature_parameters() {
        use llmlang_spg::canonical_ast::{Expression, Statement};
        let fixture = fixture();
        let typed = json!({
            "parameters": [
                {"name": "cb", "type": "Callable<I64,Bool>"},
                {"name": "x", "type": "I64"}],
            "result": "Bool",
        });
        let body = project_callable_source(&fixture.package, signature(&typed),
            "{ return cb(x); }").unwrap();
        let [Statement::Return { value: Expression::CallbackCall { parameter, arguments } }] =
            body.statements.as_slice() else {
            panic!("expected the callback call");
        };
        assert_eq!(*parameter, 0);
        assert_eq!(arguments.len(), 1);
        // The callback marker rides on the body surface with the exact
        // signature spelling.
        assert_eq!(body.parameters[0], BodyType::Callable {
            mutable: false,
            input: Box::new(BodyType::Scalar(ScalarType::I64)),
            result: Box::new(BodyType::Scalar(ScalarType::Bool)),
        });
        // Renaming the callback parameter and its argument preserves
        // BodyHash.
        let renamed = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [
                {"name": "handler", "type": "Callable<I64,Bool>"},
                {"name": "value", "type": "I64"}],
            "result": "Bool",
        })), "{ return handler(value); }").unwrap();
        assert_eq!(body.body_hash().unwrap(), renamed.body_hash().unwrap());
    }

    #[test]
    fn closures_project_capture_roles_and_rename_invariantly() {
        let fixture = fixture();
        let shared = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}], "result": "I64",
        })), &format!(
            "{{ (|| {{ return call(\"{}\", \"{}\", x); }}); return x; }}",
            fixture.sync_callee, CONTRACT,
        )).unwrap();
        // The non-move closure over an immutable binding captures shared.
        let Statement::Discard { value, .. } = &shared.statements[0] else {
            panic!("expected the discarded closure");
        };
        let Expression::Closure { captures, .. } = value else {
            panic!("expected the closure node");
        };
        assert_eq!(captures.len(), 1);
        assert_eq!(captures[0].id, 0);
        assert_eq!(captures[0].mode, CaptureMode::Shared);
        // A move closure captures owned; a mutable binding exclusive.
        let owned = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}], "result": "I64",
        })), &format!(
            "{{ (move || {{ return call(\"{}\", \"{}\", x); }}); return x; }}",
            fixture.sync_callee, CONTRACT,
        )).unwrap();
        let exclusive = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "m", "type": "I64"}], "result": "I64",
        })), &format!(
            "{{ let mut m = m; (|| {{ return call(\"{}\", \"{}\", m); }}); return m; }}",
            fixture.sync_callee, CONTRACT,
        )).unwrap();
        let modes = [&shared, &owned, &exclusive].map(|body| {
            let value = body.statements.iter().find_map(|statement| match statement {
                Statement::Discard { value, .. } => Some(value),
                _ => None,
            }).expect("expected the discarded closure");
            let Expression::Closure { captures, .. } = value else {
                panic!("expected the closure node");
            };
            captures[0].mode
        });
        assert_ne!(modes[0], modes[1]);
        assert_ne!(modes[0], modes[2]);
        assert_ne!(modes[1], modes[2]);
        assert_eq!(modes[2], CaptureMode::Exclusive);
        // Renaming the captured binding preserves BodyHash; a different
        // capture role changes it.
        let renamed = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "value", "type": "I64"}], "result": "I64",
        })), &format!(
            "{{ (|| {{ return call(\"{}\", \"{}\", value); }}); return value; }}",
            fixture.sync_callee, CONTRACT,
        )).unwrap();
        assert_eq!(shared.body_hash().unwrap(), renamed.body_hash().unwrap());
        assert_ne!(shared.body_hash().unwrap(), owned.body_hash().unwrap());
        // A typed closure parameter binds inside the closure and captures
        // nothing.
        let parameterized = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [], "result": "I64",
        })), &format!(
            "{{ (|seed: I64| {{ return call(\"{}\", \"{}\", seed); }}); return 7i64; }}",
            fixture.sync_callee, CONTRACT,
        )).unwrap();
        let Statement::Discard { value, .. } = &parameterized.statements[0]
        else {
            panic!("expected the discarded closure");
        };
        let Expression::Closure { captures, parameters, .. } = value else {
            panic!("expected the closure node");
        };
        assert!(captures.is_empty());
        assert_eq!(parameters.len(), 1);
        assert_eq!(parameters[0].ty, BodyType::Scalar(ScalarType::I64));
    }

    #[test]
    fn callable_source_fails_closed_outside_the_admitted_fragment() {
        let fixture = fixture();
        let async_call = format!("call(\"{}\", \"{}\", x)", fixture.async_callee, CONTRACT);
        let sync_call = format!("call(\"{}\", \"{}\", x)", fixture.sync_callee, CONTRACT);
        let async_caller = signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}],
            "result": "I64", "callable_kind": "async",
        }));
        let sync_caller = signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}], "result": "I64",
        }));
        // Await outside an async body fails closed.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            &format!("{{ return {sync_call}.await; }}")).unwrap_err();
        assert!(error.to_string().contains("await requires an async function body"), "{error}");
        // Awaiting a synchronous computation fails closed.
        let error = project_callable_source(&fixture.package, async_caller.clone(),
            &format!("{{ return {sync_call}.await; }}")).unwrap_err();
        assert!(error.to_string().contains("await requires an async computation"), "{error}");
        // Await requires a direct computation call operand.
        let error = project_callable_source(&fixture.package, async_caller.clone(),
            "{ return x.await; }").unwrap_err();
        assert!(error.to_string().contains("await currently requires a direct computation call"), "{error}");
        // Calling a name outside the callback parameters fails closed.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ return helper(x); }").unwrap_err();
        assert!(error.to_string().contains("outside the callable-source fragment"), "{error}");
        // Calling a scalar parameter fails closed.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ return x(1i64); }").unwrap_err();
        assert!(error.to_string().contains("only callback parameters and direct pins"), "{error}");
        // A callback parameter call with the wrong arity or type fails
        // closed.
        let callback_caller = signature(&json!({
            "parameters": [
                {"name": "cb", "type": "Callable<I64,Bool>"},
                {"name": "x", "type": "I64"}],
            "result": "Bool",
        }));
        let error = project_callable_source(&fixture.package, callback_caller.clone(),
            "{ return cb(x, x); }").unwrap_err();
        assert!(error.to_string().contains("exactly one argument"), "{error}");
        let error = project_callable_source(&fixture.package, callback_caller.clone(),
            "{ return cb(true); }").unwrap_err();
        assert!(error.to_string().contains("callback argument type mismatch"), "{error}");
        // Resolved interface calls, builtin operations and qualified paths
        // fail closed.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ return iterator::from_fn(x); }").unwrap_err();
        assert!(error.to_string().contains("callable bodies call direct source names"), "{error}");
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ builtin::task_offload_i64(move || { return 1i64; }); return x; }").unwrap_err();
        assert!(error.to_string().contains("callable bodies call direct source names"), "{error}");
        // Unsafe blocks and dereferences fail closed.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            &format!("{{ unsafe {{ return {sync_call}; }}; return x; }}")).unwrap_err();
        assert!(error.to_string().contains("only calls, awaits and closures"), "{error}");
        // Direct-pin resolution failures: missing rows and nonidentical
        // contracts.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            &format!("{{ return call(\"{}\", \"{}\", x); }}", "ab".repeat(32), CONTRACT)).unwrap_err();
        assert!(error.to_string().contains("missing direct callee row"), "{error}");
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            &format!("{{ return call(\"{}\", \"{}\", x); }}", fixture.sync_callee, "ee".repeat(32))).unwrap_err();
        assert!(error.to_string().contains("nonidentical required contract"), "{error}");
        // Unannotated closure parameters and closures with two result types
        // fail closed.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ (|seed| { return seed; }); return x; }").unwrap_err();
        assert!(error.to_string().contains("closure parameters require type annotations"), "{error}");
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ (|| { if true { return 1i64; } return true; }); return x; }").unwrap_err();
        assert!(error.to_string().contains("exactly one result type"), "{error}");
        // A closure bound to a typed local conflates the closure with its
        // result type and fails closed through the library validator.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            &format!("{{ let f = (|| {{ return {sync_call}; }}); return x; }}")).unwrap_err();
        assert!(error.to_string().contains("closures are admitted only as discarded statements"), "{error}");
        // The scalar (non-callable-effects) edition fails closed.
        let scalar_package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::SIMD_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let error = project_callable_source(&scalar_package, sync_caller.clone(),
            "{ return x; }").unwrap_err();
        assert!(error.to_string().contains("callable-effects edition"), "{error}");
    }
}
