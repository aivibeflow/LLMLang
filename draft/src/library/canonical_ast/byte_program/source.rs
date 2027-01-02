//! Resolve names before projection. No symbol, token or expression from
//! the source can pass through to generated Rust.
use super::{ByteVectorOperation, VectorRequirement, Bytes, CallKind, Expr as E, Invocation, Op, Program, Word};
use crate::{invalid, Result};
use quote::ToTokens;
use syn::{Block, Expr, Ident, Lit, Pat, Stmt};

fn unsupported() -> crate::Error {
    invalid("unsupported checked byte program syntax")
}

fn word(ty: &syn::Type) -> Result<Word> {
    match ty.to_token_stream().to_string().as_str() {
        "U8" => Ok(Word::U8),
        "U32" => Ok(Word::U32),
        "U64" => Ok(Word::U64),
        "USize" => Ok(Word::Usize),
        "Bool" => Ok(Word::Bool),
        _ => Err(unsupported()),
    }
}

fn plain(expr: &Expr) -> &Expr {
    super::super::byte_expression_source::unparenthesized(expr)
}

fn literal(expr: &Expr) -> Result<u64> {
    match plain(expr) {
        Expr::Lit(l) if l.attrs.is_empty() => match &l.lit {
            Lit::Int(n) if n.suffix().is_empty() => n.base10_parse().map_err(|_| unsupported()),
            _ => Err(unsupported()),
        },
        _ => Err(unsupported()),
    }
}

use super::records::{self, Argument, Call};
use crate::canonical_ast::{DirectCall, RecordCallSignature};
type Lookup<'a> = &'a dyn Fn(&DirectCall) -> Result<RecordCallSignature>;
struct Scope<'a>(Vec<(Ident, Word)>, Option<Lookup<'a>>, Option<Word>, &'a [VectorRequirement]);

impl Scope<'_> {
    fn shared(&self, c: &syn::ExprCall) -> Result<Call> {
        if !c.attrs.is_empty() || c.func.to_token_stream().to_string() != "call" || c.args.len() < 3
        {
            return Err(unsupported());
        }
        let hash = |e: &Expr| match e {
            Expr::Lit(l) if l.attrs.is_empty() => match &l.lit {
                Lit::Str(s) if s.suffix().is_empty() => Ok(s.value()),
                _ => Err(unsupported()),
            },
            _ => Err(unsupported()),
        };
        let reference = DirectCall {
            impl_hash: hash(&c.args[0])?,
            required_contract_hash: hash(&c.args[1])?,
        };
        let signature = self.1.ok_or_else(unsupported)?(&reference)?;
        if c.args.len() != 2 + signature.parameters.len() {
            return Err(invalid("byte call arity mismatch"));
        }
        let arguments = c
            .args
            .iter()
            .skip(2)
            .zip(&signature.parameters)
            .map(|(e, t)| {
                if records::tag(t)? == "Sequence<U8>" {
                    Ok(Argument::Shared(self.bytes(e)?))
                } else if records::tag(t)? == "MutSequence<U8>" {
                    Ok(Argument::Exclusive(self.view(e, true)?))
                } else {
                    Ok(Argument::Value(self.expr(e, Some(records::scalar(t)?))?))
                }
            })
            .collect::<Result<_>>()?;
        Ok(Call {
            kind: CallKind::DirectCall,
            reference,
            signature,
            arguments,
        })
    }
    fn branch(&mut self, stmts: &[Stmt]) -> Result<Vec<Op>> {
        let depth = self.0.len();
        let ops = stmts
            .iter()
            .map(|s| self.statement(s))
            .collect::<Result<_>>()?;
        self.0.truncate(depth);
        Ok(ops)
    }
    fn slot(&self, expr: &Expr) -> Result<usize> {
        let Expr::Path(path) = plain(expr) else {
            return Err(unsupported());
        };
        if !path.attrs.is_empty() || path.qself.is_some() {
            return Err(unsupported());
        }
        self.0
            .iter()
            .rposition(|(name, _)| path.path.is_ident(name))
            .ok_or_else(|| invalid("unknown byte program binding"))
    }

    fn ty(&self, expr: &E) -> Word {
        match expr {
            E::Shared(call) => {
                records::scalar(&call.signature.result).expect("checked scalar result")
            }
            E::CompareBytes(..) | E::Order(..) => Word::Bool,
            E::Read(i) | E::Index(i, _) => self.0[*i].1,
            E::Number(t, _) | E::Cast(t, _) => *t,
            E::Length(_) => Word::Usize,
            E::EqualBytes(..) | E::Invoke(_) => Word::Bool,
            E::Not(e) | E::Select(_, e, _) => self.ty(e),
            E::Binary(op, left, _) => match op.as_str() {
                "==" | "!=" | ">" | "<" | "<=" | ">=" | "||" | "&&" => Word::Bool,
                _ => self.ty(left),
            },
        }
    }

    fn bytes(&self, value: &Expr) -> Result<Bytes> {
        let base = if let Expr::Reference(r) = plain(value) {
            let Expr::Index(i) = plain(&r.expr) else {
                return Err(unsupported());
            };
            let Expr::Range(range) = plain(&i.index) else {
                return Err(unsupported());
            };
            if !r.attrs.is_empty()
                || r.mutability.is_some()
                || !i.attrs.is_empty()
                || !range.attrs.is_empty()
                || !matches!(range.limits, syn::RangeLimits::HalfOpen(_))
            {
                return Err(unsupported());
            }
            if range.start.is_some() || range.end.is_some() {
                if self.1.is_none() {
                    return Err(unsupported());
                }
                let id = self.slot(&i.expr)?;
                let at = |e: &Expr| self.expr(e, Some(Word::Usize));
                let start = range
                    .start
                    .as_deref()
                    .map(at)
                    .transpose()?
                    .unwrap_or(E::Number(Word::Usize, 0));
                let end = range
                    .end
                    .as_deref()
                    .map(at)
                    .transpose()?
                    .unwrap_or(E::Length(id));
                return Ok(Bytes::Slice(id, Box::new(start), Box::new(end)));
            }
            plain(&i.expr)
        } else {
            plain(value)
        };
        if let Expr::Lit(lit) = base {
            if let Lit::ByteStr(bytes) = &lit.lit {
                if lit.attrs.is_empty() && bytes.suffix().is_empty() {
                    return Ok(Bytes::Literal(bytes.value()));
                }
            }
        }
        Ok(Bytes::Buffer(self.slot(base)?))
    }

    fn operation(&self, func: &Expr) -> Option<ByteVectorOperation> {
        let Expr::Path(path) = func else { return None };
        let name = super::super::package_call::qualified_path(path)?;
        let req = self.3.iter().find(|r| r.reference.qualified_interface == name)?;
        req.signature.vector_operation(&req.reference).ok()
    }

    fn copy(&self, value: &Expr) -> Result<Option<Bytes>> {
        if let Expr::Call(c) = plain(value) {
            if c.attrs.is_empty()
                && self.operation(&c.func) == Some(ByteVectorOperation::Clone)
                && c.args.len() == 1
            {
                return self.bytes(&c.args[0]).map(Some);
            }
        }
        Ok(None)
    }

    fn view(&self, value: &Expr, mutable: bool) -> Result<usize> {
        let Expr::Reference(r) = plain(value) else {
            return if mutable {
                Err(unsupported())
            } else {
                self.slot(value)
            };
        };
        let Expr::Index(i) = plain(&r.expr) else {
            return Err(unsupported());
        };
        let Expr::Range(range) = plain(&i.index) else {
            return Err(unsupported());
        };
        if !r.attrs.is_empty()
            || r.mutability.is_some() != mutable
            || !i.attrs.is_empty()
            || !range.attrs.is_empty()
            || !matches!(range.limits, syn::RangeLimits::HalfOpen(_))
            || range.start.is_some()
            || range.end.is_some()
        {
            return Err(unsupported());
        }
        self.slot(&i.expr)
    }

    fn expr(&self, syntax: &Expr, expected: Option<Word>) -> Result<E> {
        let e = match plain(syntax) {
            Expr::Path(_) => E::Read(self.slot(syntax)?),
            Expr::Lit(l) if l.attrs.is_empty() => match &l.lit {
                Lit::Bool(b) => E::Number(Word::Bool, b.value.into()),
                Lit::Byte(b) if b.suffix().is_empty() => E::Number(Word::U8, b.value().into()),
                Lit::Int(n) => {
                    let width = match n.suffix() {
                        "" => expected
                            .filter(|w| *w != Word::Bool)
                            .ok_or_else(unsupported)?,
                        "u8" => Word::U8,
                        "u32" => Word::U32,
                        "u64" => Word::U64,
                        "usize" if self.1.is_some() => Word::Usize,
                        _ => return Err(unsupported()),
                    };
                    E::Number(width, n.base10_parse().map_err(|_| unsupported())?)
                }
                _ => return Err(unsupported()),
            },
            Expr::Call(c)
                if c.attrs.is_empty()
                    && c.args.len() == 1
                    && c.func.to_token_stream().to_string() == "slice :: len" =>
            {
                E::Length(self.slot(&c.args[0])?)
            }
            Expr::Call(c) if self.1.is_some() => {
                let call = self.shared(c)?;
                records::scalar(&call.signature.result)?;
                E::Shared(Box::new(call))
            }
            Expr::Call(c)
                if c.attrs.is_empty()
                    && c.args.len() == 4
                    && c.func.to_token_stream().to_string() == "call" =>
            {
                let hash = |expr: &Expr| match expr {
                    Expr::Lit(l) if l.attrs.is_empty() => match &l.lit {
                        Lit::Str(s) if s.suffix().is_empty() => Ok(s.value()),
                        _ => Err(unsupported()),
                    },
                    _ => Err(unsupported()),
                };
                E::Invoke(Invocation {
                    kind: CallKind::DirectCall,
                    reference: super::super::DirectCall {
                        impl_hash: hash(&c.args[0])?,
                        required_contract_hash: hash(&c.args[1])?,
                    },
                    input: self.view(&c.args[2], false)?,
                    output: self.view(&c.args[3], true)?,
                })
            }
            Expr::Binary(b)
                if self.1.is_some()
                    && b.attrs.is_empty()
                    && matches!(b.op, syn::BinOp::Eq(_) | syn::BinOp::Ne(_))
                    && (matches!(plain(&b.left), Expr::Reference(_))
                        || matches!(
                            plain(&b.right),
                            Expr::Reference(_)
                                | Expr::Lit(syn::ExprLit {
                                    lit: Lit::ByteStr(_),
                                    ..
                                })
                        )) =>
            {
                E::CompareBytes(
                    matches!(b.op, syn::BinOp::Eq(_)),
                    self.bytes(&b.left)?,
                    self.bytes(&b.right)?,
                )
            }
            Expr::Binary(b)
                if b.attrs.is_empty()
                    && matches!(b.op, syn::BinOp::Eq(_))
                    && matches!(plain(&b.left), Expr::Reference(_)) =>
            {
                E::EqualBytes(self.view(&b.left, false)?, self.view(&b.right, false)?)
            }
            Expr::Index(i) if i.attrs.is_empty() => E::Index(
                self.slot(&i.expr)?,
                Box::new(self.expr(&i.index, Some(Word::Usize))?),
            ),
            Expr::Unary(u) if u.attrs.is_empty() && matches!(u.op, syn::UnOp::Not(_)) => {
                E::Not(Box::new(self.expr(&u.expr, expected)?))
            }
            Expr::Cast(c) if c.attrs.is_empty() => {
                E::Cast(word(&c.ty)?, Box::new(self.expr(&c.expr, None)?))
            }
            Expr::Binary(b) if b.attrs.is_empty() => {
                let op = b.op.to_token_stream().to_string();
                if literal(&b.right).is_ok_and(|n| n == 0)
                    && self.1.is_some()
                    && matches!(op.as_str(), "<" | ">" | "<=" | ">=" | "==" | "!=")
                {
                    if let Expr::Call(call) = plain(&b.left) {
                        if call.func.to_token_stream().to_string() == "call" {
                            let order = self.shared(call)?;
                            if records::tag(&order.signature.result)? == "i32" {
                                return Ok(E::Order(op, Box::new(order)));
                            }
                        }
                    }
                }
                let (left, right) = if literal(&b.left).is_ok() {
                    let right = self.expr(&b.right, expected)?;
                    (self.expr(&b.left, Some(self.ty(&right)))?, right)
                } else {
                    let left = self.expr(&b.left, expected)?;
                    let right = self.expr(&b.right, Some(self.ty(&left)))?;
                    (left, right)
                };
                E::Binary(op, Box::new(left), Box::new(right))
            }
            Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => {
                self.tail(&b.block, expected)?
            }
            Expr::If(i) if i.attrs.is_empty() => {
                let (_, other) = i.else_branch.as_ref().ok_or_else(unsupported)?;
                let yes = self.tail(&i.then_branch, expected)?;
                let no = self.expr(other, Some(self.ty(&yes)))?;
                E::Select(
                    Box::new(self.expr(&i.cond, Some(Word::Bool))?),
                    Box::new(yes),
                    Box::new(no),
                )
            }
            _ => return Err(unsupported()),
        };
        Ok(e)
    }

    fn tail(&self, block: &Block, expected: Option<Word>) -> Result<E> {
        let [Stmt::Expr(expr, None)] = block.stmts.as_slice() else {
            return Err(unsupported());
        };
        self.expr(expr, expected)
    }

    fn local(&mut self, local: &syn::Local) -> Result<Op> {
        let (pattern, annotation) = match &local.pat {
            Pat::Type(t) if t.attrs.is_empty() => (t.pat.as_ref(), Some(word(&t.ty)?)),
            p => (p, None),
        };
        let Pat::Ident(p) = pattern else {
            return Err(unsupported());
        };
        if !p.attrs.is_empty()
            || p.by_ref.is_some()
            || p.subpat.is_some()
            || p.ident.to_string().starts_with("r#")
        {
            return Err(unsupported());
        }
        let mutable = p.mutability.is_some();
        let value = local
            .init
            .as_ref()
            .filter(|v| v.diverge.is_none())
            .ok_or_else(unsupported)?;
        let (op, ty) = match plain(&value.expr) {
            Expr::Call(_)
                if mutable && annotation.is_none() && self.copy(&value.expr)?.is_some() =>
            {
                (
                    Op::CloneBytes(self.copy(&value.expr)?.ok_or_else(unsupported)?),
                    Word::U8,
                )
            }
            Expr::Lit(l)
                if !mutable && annotation.is_none() && matches!(l.lit, Lit::ByteStr(_)) =>
            {
                let Bytes::Literal(bytes) = self.bytes(&value.expr)? else {
                    return Err(unsupported());
                };
                (
                    Op::Array(
                        false,
                        bytes
                            .into_iter()
                            .map(|b| E::Number(Word::U8, b.into()))
                            .collect(),
                    ),
                    Word::U8,
                )
            }
            Expr::Reference(_) if self.1.is_some() && !mutable && annotation.is_none() => {
                (Op::View(self.bytes(&value.expr)?), Word::U8)
            }
            Expr::Call(c)
                if self.1.is_some()
                    && c.func.to_token_stream().to_string() == "call"
                    && annotation.is_none() =>
            {
                let call = self.shared(c)?;
                if records::tag(&call.signature.result)? == "Vector<U8>" {
                    (Op::Own(mutable, call), Word::U8)
                } else {
                    let ty = records::scalar(&call.signature.result)?;
                    (Op::Let(mutable, E::Shared(Box::new(call))), ty)
                }
            }
            Expr::Array(a) if a.attrs.is_empty() && annotation.is_none() => {
                let first = self.expr(a.elems.first().ok_or_else(unsupported)?, None)?;
                let ty = self.ty(&first);
                let values = a
                    .elems
                    .iter()
                    .map(|e| self.expr(e, Some(ty)))
                    .collect::<Result<_>>()?;
                (Op::Array(mutable, values), ty)
            }
            Expr::Repeat(a) if a.attrs.is_empty() && annotation.is_none() => {
                let e = self.expr(&a.expr, None)?;
                let ty = self.ty(&e);
                (
                    Op::Repeat(
                        mutable,
                        e,
                        literal(&a.len)?.try_into().map_err(|_| unsupported())?,
                    ),
                    ty,
                )
            }
            e => {
                let init = self.expr(e, annotation)?;
                let ty = self.ty(&init);
                if annotation.is_some_and(|w| w != ty) {
                    return Err(invalid("byte local annotation mismatch"));
                }
                (Op::Let(mutable, init), ty)
            }
        };
        self.0.push((p.ident.clone(), ty));
        Ok(op)
    }

    fn statement(&mut self, stmt: &Stmt) -> Result<Op> {
        match stmt {
            Stmt::Expr(Expr::Call(c), Some(_)) if c.attrs.is_empty() && c.args.len() == 2 => {
                let dest = self.slot(&c.args[0])?;
                match self.operation(&c.func) {
                    Some(ByteVectorOperation::Extend) => Ok(Op::Extend(dest, self.bytes(&c.args[1])?)),
                    Some(ByteVectorOperation::Push) => {
                        Ok(Op::Push(dest, self.expr(&c.args[1], Some(Word::U8))?))
                    }
                    _ => Err(unsupported()),
                }
            }
            Stmt::Expr(Expr::Break(b), Some(_))
                if self.1.is_some()
                    && b.attrs.is_empty()
                    && b.expr.is_none()
                    && b.label.is_none() =>
            {
                Ok(Op::Break)
            }
            Stmt::Expr(Expr::Return(r), Some(_)) if self.1.is_some() && r.attrs.is_empty() => {
                let expr = r.expr.as_deref().ok_or_else(unsupported)?;
                if let Some(bytes) = self.copy(expr)? {
                    return Ok(Op::ReturnCopyIf(E::Number(Word::Bool, 1), bytes));
                }
                Ok(Op::Return(self.expr(expr, self.2)?))
            }
            Stmt::Expr(Expr::If(i), None)
                if self.1.is_some()
                    && i.attrs.is_empty()
                    && (i.else_branch.is_some()
                        || !matches!(
                            i.then_branch.stmts.as_slice(),
                            [Stmt::Expr(Expr::Return(_), Some(_))]
                        )) =>
            {
                let test = self.expr(&i.cond, Some(Word::Bool))?;
                let yes = self.branch(&i.then_branch.stmts)?;
                let no = match &i.else_branch {
                    None => vec![],
                    Some((_, e)) => match e.as_ref() {
                        Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => {
                            self.branch(&b.block.stmts)?
                        }
                        Expr::If(_) => self.branch(&[Stmt::Expr(e.as_ref().clone(), None)])?,
                        _ => return Err(unsupported()),
                    },
                };
                Ok(Op::Branch(test, yes, no))
            }
            Stmt::Local(l) if l.attrs.is_empty() => self.local(l),
            Stmt::Expr(Expr::If(i), None) if i.attrs.is_empty() && i.else_branch.is_none() => {
                let [Stmt::Expr(Expr::Return(r), Some(_))] = i.then_branch.stmts.as_slice() else {
                    return Err(unsupported());
                };
                if !r.attrs.is_empty() {
                    return Err(unsupported());
                }
                if let Some(bytes) = self.copy(r.expr.as_deref().ok_or_else(unsupported)?)? {
                    return Ok(Op::ReturnCopyIf(
                        self.expr(&i.cond, Some(Word::Bool))?,
                        bytes,
                    ));
                }
                Ok(Op::ExitIf(
                    self.expr(&i.cond, Some(Word::Bool))?,
                    self.expr(r.expr.as_deref().ok_or_else(unsupported)?, self.2)?,
                ))
            }
            Stmt::Expr(Expr::While(w), None) if w.attrs.is_empty() && w.label.is_none() => {
                let Expr::Binary(c) = plain(&w.cond) else {
                    return Err(unsupported());
                };
                let Some((Stmt::Expr(Expr::Binary(step), Some(_)), body)) =
                    w.body.stmts.split_last()
                else {
                    return Err(unsupported());
                };
                let counter = self.slot(&c.left)?;
                if !c.attrs.is_empty()
                    || !step.attrs.is_empty()
                    || !matches!(c.op, syn::BinOp::Lt(_))
                    || !matches!(step.op, syn::BinOp::AddAssign(_))
                {
                    return Err(unsupported());
                }
                let bound = self.expr(&c.right, Some(Word::Usize))?;
                let depth = self.0.len();
                let ops = body
                    .iter()
                    .map(|s| self.statement(s))
                    .collect::<Result<_>>()?;
                if self.slot(&step.left)? != counter {
                    return Err(invalid("changed loop counter"));
                }
                self.0.truncate(depth);
                Ok(Op::Count(counter, bound, literal(&step.right)?, ops))
            }
            Stmt::Expr(e, Some(_)) => {
                let (left, right, op) = match e {
                    Expr::Assign(a) if a.attrs.is_empty() => (&a.left, &a.right, None),
                    Expr::Binary(b) if b.attrs.is_empty() => (
                        &b.left,
                        &b.right,
                        Some(match b.op {
                            syn::BinOp::BitOrAssign(_) => "|",
                            syn::BinOp::AddAssign(_) => "+",
                            _ => return Err(unsupported()),
                        }),
                    ),
                    _ => return Err(unsupported()),
                };
                if self.1.is_some() && op.is_none() {
                    if let Expr::Call(c) = plain(right) {
                        if c.func.to_token_stream().to_string() == "call" {
                            let call = self.shared(c)?;
                            if records::tag(&call.signature.result)? == "Vector<U8>" {
                                return Ok(Op::Replace(self.slot(left)?, call));
                            }
                        }
                    }
                }
                let target = self.expr(left, None)?;
                let rhs = self.expr(right, Some(self.ty(&target)))?;
                let value = match op {
                    Some(op) => E::Binary(op.into(), Box::new(target.clone()), Box::new(rhs)),
                    None => rhs,
                };
                match target {
                    E::Read(i) => Ok(Op::Set(i, value)),
                    E::Index(i, at) => Ok(Op::Store(i, *at, value)),
                    _ => Err(unsupported()),
                }
            }
            _ => Err(unsupported()),
        }
    }
}

pub(super) fn parse(
    block: &Block,
    input: &Ident,
    output: &Ident,
    writable: bool,
    vectors: &[VectorRequirement],
) -> Result<Program> {
    if input == output {
        return Err(unsupported());
    }
    let mut scope = Scope(
        vec![(input.clone(), Word::U8), (output.clone(), Word::U8)],
        None,
        Some(Word::Bool),
        vectors,
    );
    let Some((Stmt::Expr(result, None), statements)) = block.stmts.split_last() else {
        return Err(unsupported());
    };
    let operations = statements
        .iter()
        .map(|stmt| scope.statement(stmt))
        .collect::<Result<_>>()?;
    Ok(Program {
        record: None,
        writable,
        vectors: vec![],
        operations,
        result: scope.expr(result, Some(Word::Bool))?,
    })
}

pub(super) fn record(
    block: &Block,
    names: Vec<Ident>,
    sig: RecordCallSignature,
    lookup: Lookup<'_>,
    vectors: &[VectorRequirement],
) -> Result<Program> {
    let params = names
        .into_iter()
        .zip(&sig.parameters)
        .map(|(name, ty)| {
            let word = if matches!(
                records::tag(ty)?.as_str(),
                "Sequence<U8>" | "MutSequence<U8>"
            ) {
                Word::U8
            } else {
                records::scalar(ty)?
            };
            Ok((name, word))
        })
        .collect::<Result<_>>()?;
    let mut scope = Scope(params, Some(lookup), records::scalar(&sig.result).ok(), vectors);
    let Some((Stmt::Expr(result, None), statements)) = block.stmts.split_last() else {
        return Err(unsupported());
    };
    let operations = statements
        .iter()
        .map(|s| scope.statement(s))
        .collect::<Result<_>>()?;
    Ok(Program {
        writable: false,
        record: Some(sig),
        vectors: vec![],
        operations,
        result: scope.expr(result, scope.2)?,
    })
}
