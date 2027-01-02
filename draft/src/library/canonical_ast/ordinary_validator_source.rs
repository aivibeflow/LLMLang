//! Reconstruct the ordinary validator candidate from its named compound source.

use super::{
    byte_expression_source as bx, validator_calls_source as calls, validator_cells_source as cells,
    validator_dispatch_source as dispatch, AstEnvelope, AuthoredExpression as E, AuthoredPlace,
    AuthoredStatement as S, BodyType, CheckedArithmetic, DirectCall, ScalarBody, ScalarType,
    AST_ENCODING_VERSION,
};
use crate::{invalid, CallableKind, Error, FunctionSignature, Result};
use std::collections::BTreeMap;
use syn::{BinOp, Block, Expr, ExprIf, ExprPath, Pat, Stmt, Type, UnOp};

const RESULT: BodyType = BodyType::Scalar(ScalarType::Bool);

/// Check the ordinary validator input roles independently of their local names.
pub fn supports(signature: &FunctionSignature) -> bool {
    let typed = &signature.typed;
    signature.callable_kind() == CallableKind::Synchronous
        && typed.get("safety").is_none()
        && typed.get("type_parameters").is_none()
        && typed.get("callable_kind").is_none()
        && typed["result"] == "Bool"
        && typed["parameters"].as_array().is_some_and(|params| matches!(params.as_slice(),
            [bytes, count] if bytes["type"] == "ByteSlice" && count["type"] == "U8"))
}

/// Reconstruct the typed body under the caller's exact package resolver.
/// Bounds and provider behavior remain obligations of whole-body verification.
pub fn project(
    signature: &FunctionSignature,
    syntax: &Block,
    resolve: impl FnMut(&DirectCall) -> Result<Option<calls::ResolvedCall>>,
) -> Result<AstEnvelope> {
    crate::function_signature_text(&signature.typed)?;
    if !supports(signature) {
        return Err(invalid("expected the ordinary validator signature"));
    }
    let parameters = signature.typed["parameters"].as_array()
        .ok_or_else(|| invalid("missing ordinary validator inputs"))?
        .iter().map(|parameter| {
            let name = parameter["name"].as_str().ok_or_else(|| invalid("missing parameter name"))?;
            let ty = parameter["type"].as_str().ok_or_else(|| invalid("missing parameter type"))?;
            Ok((name.to_owned(), super::parse_body_type_annotation(ty)?))
        }).collect::<Result<Vec<_>>>()?;
    let mut reader = Reader {
        scopes: vec![parameters
            .iter()
            .map(|(name, ty): &(String, BodyType)| {
                (
                    name.clone(),
                    Slot {
                        ty: ty.clone(),
                        mutable: false,
                    },
                )
            })
            .collect()],
        resolve,
    };
    let statements = reader.statements(&syntax.stmts, true)?;
    Ok(AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: ScalarBody::normalize(&parameters, RESULT, &statements)?,
    })
}

struct Slot {
    ty: BodyType,
    mutable: bool,
}

struct Reader<F> {
    scopes: Vec<BTreeMap<String, Slot>>,
    resolve: F,
}

fn binding(path: &ExprPath) -> Result<String> {
    if !path.attrs.is_empty() || path.qself.is_some() {
        return Err(invalid("expected an ordinary validator binding name"));
    }
    path.path
        .get_ident()
        .map(ToString::to_string)
        .ok_or_else(|| invalid("expected an ordinary validator binding name"))
}

fn assign_operator(op: &BinOp) -> Option<CheckedArithmetic> {
    match op {
        BinOp::AddAssign(_) => Some(CheckedArithmetic::Add),
        _ => None,
    }
}

impl<F: FnMut(&DirectCall) -> Result<Option<calls::ResolvedCall>>> Reader<F> {
    fn slot(&self, name: &str) -> Option<&Slot> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn scoped<T>(&mut self, read: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.scopes.push(BTreeMap::new());
        let value = read(self);
        self.scopes.pop();
        value
    }

    fn expression(&mut self, source: &Expr) -> Result<bx::Typed> {
        let source = bx::unparenthesized(source);
        if let Some(value) = bx::project(source, "USize", |operand| self.expression(operand))
            .map_err(|error| match error {
                bx::ProjectionError::Source { error, .. } | bx::ProjectionError::Operand(error) => {
                    error
                }
            })?
        {
            return Ok(value);
        }
        match source {
            Expr::Path(path) => {
                let name = binding(path)?;
                let slot = self
                    .slot(&name)
                    .ok_or_else(|| invalid(format!("unresolved validator name {name}")))?;
                Ok((E::Name(name), slot.ty.clone()))
            }
            Expr::Repeat(source) => cells::repeat(source, 256)?
                .ok_or_else(|| invalid("expected a fixed validator array repeat")),
            Expr::Call(source) => calls::project_call(source, self)
                .map_err(|error| match error {
                    calls::ProjectionError::Shape(message) => invalid(message),
                    calls::ProjectionError::Context(error) => error,
                })?
                .ok_or_else(|| invalid("unsupported validator call")),
            Expr::Unary(source) if source.attrs.is_empty() && matches!(source.op, UnOp::Not(_)) => {
                Ok((
                    E::LogicalNot {
                        operand: Box::new(self.boolean(&source.expr)?),
                    },
                    RESULT,
                ))
            }
            _ => Err(invalid("unsupported ordinary validator expression")),
        }
    }

    fn boolean(&mut self, source: &Expr) -> Result<E> {
        let (value, ty) = self.expression(source)?;
        if ty != RESULT {
            return Err(invalid("expected Bool in ordinary validator"));
        }
        Ok(value)
    }

    fn statement_if(&mut self, source: &ExprIf) -> Result<S> {
        if !source.attrs.is_empty() {
            return Err(invalid("unexpected attributes on validator if"));
        }
        let condition = self.boolean(&source.cond)?;
        let then_branch =
            self.scoped(|reader| reader.statements(&source.then_branch.stmts, false))?;
        let else_branch = match source
            .else_branch
            .as_ref()
            .map(|(_, source)| bx::unparenthesized(source))
        {
            Some(Expr::Block(block)) if block.attrs.is_empty() && block.label.is_none() => {
                self.scoped(|reader| reader.statements(&block.block.stmts, false))?
            }
            Some(Expr::If(source)) => vec![self.statement_if(source)?],
            None => Vec::new(),
            _ => return Err(invalid("unsupported validator else")),
        };
        Ok(S::If {
            condition,
            then_branch,
            else_branch,
        })
    }

    fn assign(
        &mut self,
        left: &Expr,
        right: &Expr,
        compound: Option<CheckedArithmetic>,
    ) -> Result<S> {
        let (place, ty) = match bx::unparenthesized(left) {
            Expr::Path(path) => {
                let name = binding(path)?;
                let slot = self
                    .slot(&name)
                    .filter(|slot| slot.mutable)
                    .ok_or_else(|| {
                        invalid("validator local assignment requires a mutable binding")
                    })?;
                (AuthoredPlace::Local(name), slot.ty.clone())
            }
            Expr::Index(source) if source.attrs.is_empty() => {
                let Expr::Path(path) = bx::unparenthesized(&source.expr) else {
                    return Err(invalid(
                        "validator element assignment requires a local base",
                    ));
                };
                let name = binding(path)?;
                let slot = self
                    .slot(&name)
                    .ok_or_else(|| invalid("unresolved validator array"))?;
                let element = cells::array_write_type(&slot.ty, slot.mutable)?
                    .ok_or_else(|| invalid("validator writes require an own array"))?
                    .clone();
                (
                    cells::indexed_place(name, self.expression(&source.index)?)?,
                    element,
                )
            }
            _ => return Err(invalid("unsupported validator assignment place")),
        };
        let (value, value_type) = bx::adapt_integer_literal(right, self.expression(right)?, &ty);
        if ty != value_type {
            return Err(invalid("validator assignment value type mismatch"));
        }
        Ok(S::Assign {
            place,
            compound,
            value,
        })
    }

    fn initializer(&mut self, source: &Expr, prior: &mut Vec<S>) -> Result<bx::Typed> {
        match bx::unparenthesized(source) {
            Expr::Match(source) => {
                let (prelude, expression, ty) = dispatch::project(source, self)
                    .map_err(|error| match error {
                        dispatch::ProjectionError::Source(_, message) => invalid(message),
                        dispatch::ProjectionError::Context(error) => error,
                    })?
                    .ok_or_else(|| invalid("unsupported ordinary validator value match"))?;
                prior.extend(prelude);
                return Ok((expression, ty));
            }
            Expr::If(source) => {
                if let Some(typed) = cells::prior_kind(source, 256, self)? {
                    return Ok(typed);
                }
            }
            Expr::Cast(source) => {
                if let Some(typed) = calls::guarded_conversion(source, prior, self)? {
                    return Ok(typed);
                }
            }
            _ => {}
        }
        self.expression(source)
    }

    fn statements(&mut self, statements: &[Stmt], final_value: bool) -> Result<Vec<S>> {
        let mut out = Vec::new();
        for (position, statement) in statements.iter().enumerate() {
            let lowered = match statement {
                Stmt::Local(local) if local.attrs.is_empty() => {
                    let (pat, annotation) = match &local.pat {
                        Pat::Type(typed)
                            if typed.attrs.is_empty()
                                && matches!(typed.ty.as_ref(), Type::Path(path)
                                if path.qself.is_none() && path.path.is_ident("USize")) =>
                        {
                            (
                                typed.pat.as_ref(),
                                Some(BodyType::Scalar(ScalarType::Usize)),
                            )
                        }
                        pat => (pat, None),
                    };
                    let Pat::Ident(pat) = pat else {
                        return Err(invalid("ordinary validator requires a local binding"));
                    };
                    if !pat.attrs.is_empty() || pat.by_ref.is_some() || pat.subpat.is_some() {
                        return Err(invalid("invalid ordinary validator binding"));
                    }
                    let source = local
                        .init
                        .as_ref()
                        .filter(|init| init.diverge.is_none())
                        .ok_or_else(|| {
                            invalid("ordinary validator requires a local initializer")
                        })?;
                    let name = pat.ident.to_string();
                    let projected = self.initializer(&source.expr, &mut out)?;
                    let (initializer, ty) = if let Some(annotation) = annotation {
                        let typed = bx::adapt_integer_literal(&source.expr, projected, &annotation);
                        if typed.1 != annotation {
                            return Err(invalid("ordinary validator binding annotation mismatch"));
                        }
                        typed
                    } else {
                        projected
                    };
                    self.scopes.last_mut().expect("a validator scope").insert(
                        name.clone(),
                        Slot {
                            ty: ty.clone(),
                            mutable: pat.mutability.is_some(),
                        },
                    );
                    S::Let {
                        name,
                        ty,
                        initializer,
                    }
                }
                Stmt::Expr(source, semicolon) => match bx::unparenthesized(source) {
                    Expr::If(source) => self.statement_if(source)?,
                    Expr::While(source) if source.attrs.is_empty() && source.label.is_none() => {
                        let condition = self.boolean(&source.cond)?;
                        let body =
                            self.scoped(|reader| reader.statements(&source.body.stmts, false))?;
                        S::While { condition, body }
                    }
                    Expr::Return(source) if source.attrs.is_empty() => {
                        let value = source
                            .expr
                            .as_ref()
                            .ok_or_else(|| invalid("validator return requires a value"))?;
                        S::Return(self.boolean(value)?)
                    }
                    Expr::Assign(source) if source.attrs.is_empty() && semicolon.is_some() => {
                        self.assign(&source.left, &source.right, None)?
                    }
                    Expr::Binary(source)
                        if source.attrs.is_empty()
                            && semicolon.is_some()
                            && assign_operator(&source.op).is_some() =>
                    {
                        self.assign(&source.left, &source.right, assign_operator(&source.op))?
                    }
                    _ if final_value && position + 1 == statements.len() && semicolon.is_none() => {
                        S::Return(self.boolean(source)?)
                    }
                    _ => return Err(invalid("unsupported ordinary validator statement")),
                },
                _ => return Err(invalid("unsupported ordinary validator block item")),
            };
            out.push(lowered);
        }
        Ok(out)
    }

    fn arm_block(&mut self, block: &Block, expected: &BodyType) -> Result<(Vec<S>, E)> {
        let [prefix @ .., Stmt::Expr(tail, None)] = block.stmts.as_slice() else {
            return Err(invalid("ordinary validator arm requires a tail value"));
        };
        self.scoped(|reader| {
            let prefix = reader.statements(prefix, false)?;
            let value = reader.arm_tail(tail, expected)?;
            Ok((prefix, value))
        })
    }

    fn arm_value(&mut self, source: &Expr, expected: &BodyType) -> Result<(Vec<S>, E)> {
        match bx::unparenthesized(source) {
            Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() => {
                self.arm_block(&block.block, expected)
            }
            _ => Ok((Vec::new(), self.arm_tail(source, expected)?)),
        }
    }

    fn arm_tail(&mut self, source: &Expr, expected: &BodyType) -> Result<E> {
        if let Expr::If(source) = bx::unparenthesized(source) {
            let Some((_, otherwise)) = &source.else_branch else {
                return Err(invalid("validator arm value if requires an alternative"));
            };
            if !source.attrs.is_empty() {
                return Err(invalid("unexpected attributes on validator arm value if"));
            }
            let condition = self.boolean(&source.cond)?;
            let yes = self.arm_block(&source.then_branch, expected)?;
            let no = self.arm_value(otherwise, expected)?;
            return Ok(dispatch::choose(expected, condition, yes, no));
        }
        let (value, ty) = bx::adapt_integer_literal(source, self.expression(source)?, expected);
        if ty != *expected {
            return Err(invalid("validator arm value type mismatch"));
        }
        Ok(value)
    }
}

impl<F: FnMut(&DirectCall) -> Result<Option<calls::ResolvedCall>>> calls::Context for Reader<F> {
    type Error = Error;

    fn binding(&self, source: &ExprPath) -> Result<String> {
        binding(source)
    }

    fn is_immutable_scalar(&self, name: &str, ty: ScalarType) -> bool {
        self.slot(name)
            .is_some_and(|slot| !slot.mutable && slot.ty == BodyType::Scalar(ty))
    }
}

impl<F: FnMut(&DirectCall) -> Result<Option<calls::ResolvedCall>>> calls::CallContext
    for Reader<F>
{
    fn resolve(&mut self, reference: &DirectCall) -> Result<Option<calls::ResolvedCall>> {
        (self.resolve)(reference)
    }

    fn expression(&mut self, source: &Expr) -> Result<bx::Typed> {
        self.expression(source)
    }
}

impl<F: FnMut(&DirectCall) -> Result<Option<calls::ResolvedCall>>> dispatch::Context for Reader<F> {
    type Error = Error;

    fn result_type(&self) -> &BodyType {
        &RESULT
    }

    fn binding_name(&self, source: &ExprPath) -> Result<String> {
        binding(source)
    }

    fn is_immutable_byte(&self, name: &str) -> bool {
        calls::Context::is_immutable_scalar(self, name, ScalarType::U8)
    }

    fn expression(&mut self, source: &Expr) -> Result<bx::Typed> {
        self.expression(source)
    }

    fn arm_value(&mut self, source: &Expr, expected: &BodyType) -> Result<(Vec<S>, E)> {
        self.arm_value(source, expected)
    }
}

impl<F: FnMut(&DirectCall) -> Result<Option<calls::ResolvedCall>>> cells::Context for Reader<F> {
    type Error = Error;

    fn binding(&self, source: &ExprPath) -> Result<(String, Option<BodyType>)> {
        let name = binding(source)?;
        let ty = self.slot(&name).map(|slot| slot.ty.clone());
        Ok((name, ty))
    }

    fn expression(&mut self, source: &Expr) -> Result<bx::Typed> {
        self.expression(source)
    }
}

#[cfg(test)]
pub(super) mod closed_byte;
