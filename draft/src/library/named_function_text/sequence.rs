//! Reconstruct typed traversals and guarded writes from named syntax.
//! These legacy records do not carry parameter names separately. Infer the
//! slice from the length operand and the byte from its use in a comparison or write,
//! then require agreement with the independently stored interface.
use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::canonical_ast::{
    byte_expression_source as source, byte_scan, lexical, AuthoredExpression as E, AuthoredPlace,
    AuthoredStatement as S, BodyType, BorrowRole, ScalarBody, ScalarType,
};
use crate::{invalid, Result};
use proc_macro2::TokenStream;
use serde_json::Value;
use std::collections::BTreeMap;
use syn::{Block, Expr, Pat, Stmt};

pub(super) struct Projection {
    pub body: ScalarBody,
    slice: String,
    byte: String,
    position: Option<String>,
}

fn owner() -> BodyType {
    use crate::canonical_ast::{OwnerBorrow, OwnerKind};
    BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    }
}

fn word() -> BodyType {
    BodyType::Scalar(ScalarType::Usize)
}

fn binding(value: &Expr) -> Option<String> {
    let Expr::Path(p) = value else { return None };
    let id = p.path.get_ident()?;
    (p.attrs.is_empty() && p.qself.is_none() && lexical::binding_ident(&id.to_string()).is_some())
        .then(|| id.to_string())
}

#[derive(Default)]
struct Scope {
    owned: bool,
    locals: BTreeMap<String, (BodyType, bool)>,
    slice: Option<String>,
    byte: Option<String>,
    position: Option<String>,
}

impl Scope {
    fn loan(&mut self, call: &syn::ExprCall) -> Option<source::Typed> {
        use crate::canonical_ast::{DirectCall, DirectCallSignature};
        if !call.attrs.is_empty()
            || call.args.len() != 5
            || (!self.owned && self.slice.is_some())
            || self.position.is_some()
            || self.byte.is_some()
            || (!self.owned && !self.locals.is_empty())
        {
            return None;
        }
        for literal in call.args.iter().take(2) {
            if !matches!(literal, Expr::Lit(l) if l.attrs.is_empty() && matches!(&l.lit,syn::Lit::Str(s) if s.suffix().is_empty()))
            {
                return None;
            }
        }
        let reference = DirectCall::from_literal_args(call).ok()?;
        let Expr::Reference(loan) = &call.args[2] else {
            return None;
        };
        let Expr::Index(view) = loan.expr.as_ref() else {
            return None;
        };
        let Expr::Range(bounds) = view.index.as_ref() else {
            return None;
        };
        if !loan.attrs.is_empty()
            || loan.mutability.is_none()
            || !view.attrs.is_empty()
            || !bounds.attrs.is_empty()
            || bounds.start.is_some()
            || bounds.end.is_some()
            || !matches!(bounds.limits, syn::RangeLimits::HalfOpen(_))
        {
            return None;
        }
        let name = binding(&view.expr)?;
        if self.owned {
            let (ty, mutable) = self.locals.get(&name)?;
            if !mutable || *ty != owner() {
                return None;
            }
        } else {
            self.slice = Some(name)
        }
        self.position = Some(binding(&call.args[3])?);
        let mut arguments = Vec::new();
        let mut parameters = Vec::new();
        for operand in [view.expr.as_ref(), &call.args[3], &call.args[4]] {
            let (value, ty) = self.expr(operand)?;
            arguments.push(value);
            parameters.push(ty);
        }
        if self.owned {
            parameters[0] = BodyType::Sequence {
                element: Box::new(BodyType::Scalar(ScalarType::U8)),
                role: BorrowRole::Exclusive,
            };
        }
        let signature = DirectCallSignature::borrowed(parameters, word()).ok()?;
        Some((
            E::DirectCall {
                reference,
                signature,
                arguments,
            },
            word(),
        ))
    }

    fn expr(&mut self, value: &Expr) -> Option<source::Typed> {
        if let Some(name) = binding(value) {
            let ty = if let Some((ty, _)) = self.locals.get(&name) {
                ty.clone()
            } else if self.owned && self.slice.as_ref() == Some(&name) {
                owner()
            } else if self.slice.as_ref() == Some(&name) {
                BodyType::Sequence {
                    element: Box::new(BodyType::Scalar(ScalarType::U8)),
                    role: if self.position.is_some() {
                        BorrowRole::Exclusive
                    } else {
                        BorrowRole::Shared
                    },
                }
            } else if self.position.as_ref() == Some(&name) {
                word()
            } else {
                if self.byte.get_or_insert_with(|| name.clone()) != &name {
                    return None;
                }
                BodyType::Scalar(ScalarType::U8)
            };
            return Some((E::Name(name), ty));
        }
        if let Expr::Call(call) = value {
            if matches!(call.func.as_ref(),Expr::Path(p) if p.attrs.is_empty()
                && p.qself.is_none() && p.path.is_ident("call"))
            {
                return self.loan(call);
            }
            // The expression projector below checks the complete intrinsic path.
            let name = binding(call.args.first()?)?;
            if self.locals.contains_key(&name)
                || self.byte.as_ref() == Some(&name)
                || self.slice.get_or_insert_with(|| name.clone()) != &name
            {
                return None;
            }
        }
        source::project(value, "USize", |node| self.expr(node).ok_or(())).ok()?
    }

    fn result(&mut self, value: &Expr) -> Option<E> {
        if self.owned {
            let (value, ty) = self.expr(value)?;
            return (ty == owner()).then_some(value);
        }
        if self.position.is_some() {
            let (operand, ty) = self.expr(value)?;
            return (ty == word()).then_some(operand);
        }
        match value {
            Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none() && p.path.is_ident("None") => {
                Some(E::OptionNone {
                    payload: ScalarType::Usize,
                })
            }
            Expr::Call(c)
                if c.attrs.is_empty()
                    && c.args.len() == 1
                    && matches!(c.func.as_ref(),Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none() && p.path.is_ident("Some")) =>
            {
                let (operand, ty) = self.expr(&c.args[0])?;
                (ty == word()).then(|| E::SomeInteger {
                    payload: ScalarType::Usize,
                    operand: Box::new(operand),
                })
            }
            _ => None,
        }
    }

    fn block(&mut self, block: &Block, outer: bool) -> Option<Vec<S>> {
        let mut out = Vec::new();
        for (i, stmt) in block.stmts.iter().enumerate() {
            out.push(match stmt {
                Stmt::Local(local) if outer && local.attrs.is_empty() => {
                    let (pat, annotated) = match &local.pat {
                        Pat::Type(t)
                            if t.attrs.is_empty()
                                && matches!(t.ty.as_ref(),syn::Type::Path(p)
                            if p.qself.is_none() && p.path.is_ident("USize")) =>
                        {
                            (t.pat.as_ref(), true)
                        }
                        other => (other, false),
                    };
                    let Pat::Ident(p) = pat else { return None };
                    let name = p.ident.to_string();
                    if !p.attrs.is_empty()
                        || p.by_ref.is_some()
                        || p.subpat.is_some()
                        || lexical::binding_ident(&name).is_none()
                    {
                        return None;
                    }
                    let init = local
                        .init
                        .as_ref()
                        .filter(|init| init.diverge.is_none())?
                        .expr
                        .as_ref();
                    let typed = self.expr(init)?;
                    let (initializer, ty) = if annotated {
                        source::adapt_integer_literal(init, typed, &word())
                    } else {
                        typed
                    };
                    if (ty != word() && !(self.owned && !annotated && ty == owner()))
                        || self.position.as_ref() == Some(&name)
                        || self.slice.as_ref() == Some(&name)
                        || self.byte.as_ref() == Some(&name)
                        || self
                            .locals
                            .insert(name.clone(), (ty.clone(), p.mutability.is_some()))
                            .is_some()
                    {
                        return None;
                    }
                    S::Let {
                        name,
                        ty,
                        initializer,
                    }
                }
                Stmt::Expr(Expr::While(w), None) if w.attrs.is_empty() && w.label.is_none() => {
                    S::While {
                        condition: self.expr(&w.cond)?.0,
                        body: self.block(&w.body, false)?,
                    }
                }
                Stmt::Expr(Expr::If(b), None) if b.attrs.is_empty() => {
                    let otherwise = match &b.else_branch {
                        None => vec![],
                        Some((_, other))
                            if self.position.is_some() && outer && i + 1 == block.stmts.len() =>
                        {
                            let Expr::Block(e) = other.as_ref() else {
                                return None;
                            };
                            if !e.attrs.is_empty() || e.label.is_some() {
                                return None;
                            }
                            self.block(&e.block, false)?
                        }
                        _ => return None,
                    };
                    S::If {
                        condition: self.expr(&b.cond)?.0,
                        then_branch: self.block(&b.then_branch, false)?,
                        else_branch: otherwise,
                    }
                }
                Stmt::Expr(Expr::Binary(add), Some(_))
                    if add.attrs.is_empty() && matches!(add.op, syn::BinOp::AddAssign(_)) =>
                {
                    element(&add.left)?;
                    let Expr::Index(place) = add.left.as_ref() else {
                        return None;
                    };
                    let base = self.expr(&place.expr)?.0;
                    let index = self.expr(&place.index)?.0;
                    S::Assign {
                        place: AuthoredPlace::Element {
                            base: Box::new(base),
                            index: Box::new(index),
                        },
                        compound: Some(crate::canonical_ast::CheckedArithmetic::Add),
                        value: self.expr(&add.right)?.0,
                    }
                }
                Stmt::Expr(Expr::Assign(a), Some(_)) if a.attrs.is_empty() => {
                    if let Expr::Index(place) = a.left.as_ref() {
                        if !place.attrs.is_empty() || self.position.is_none() {
                            return None;
                        }
                        let base = self.expr(&place.expr)?.0;
                        let index = self.expr(&place.index)?.0;
                        out.push(S::Assign {
                            place: AuthoredPlace::Element {
                                base: Box::new(base),
                                index: Box::new(index),
                            },
                            compound: None,
                            value: self.expr(&a.right)?.0,
                        });
                        continue;
                    }
                    let name = binding(&a.left)?;
                    if !self.locals.get(&name)?.1 {
                        return None;
                    }
                    S::Assign {
                        place: AuthoredPlace::Local(name),
                        compound: None,
                        value: self.expr(&a.right)?.0,
                    }
                }
                Stmt::Expr(Expr::Return(r), Some(_)) if r.attrs.is_empty() => {
                    S::Return(self.result(r.expr.as_ref()?)?)
                }
                Stmt::Expr(value, None)
                    if (outer || self.position.is_some()) && i + 1 == block.stmts.len() =>
                {
                    S::Return(self.result(value)?)
                }
                _ => return None,
            });
        }
        Some(out)
    }
}

impl Projection {
    pub(super) fn check(&self, typed: &Value) -> Result<()> {
        let (parameters, result) = if self.body.result == owner() {
            let index = self
                .position
                .as_ref()
                .ok_or_else(|| invalid("missing loan position"))?;
            (
                vec![
                    (&self.slice, "ByteVec"),
                    (index, "USize"),
                    (&self.byte, "U8"),
                ],
                "ByteVec",
            )
        } else if let Some(index) = &self.position {
            (
                vec![
                    (&self.slice, "&mut [U8]"),
                    (index, "USize"),
                    (&self.byte, "U8"),
                ],
                "USize",
            )
        } else {
            (
                vec![(&self.slice, "ByteSlice"), (&self.byte, "U8")],
                "Option<USize>",
            )
        };
        if typed["result"] == result
            && typed.get("safety").is_none()
            && typed.get("callable_kind").is_none()
            && typed.get("type_parameters").is_none()
            && typed["parameters"].as_array().is_some_and(|params| {
                params.len() == parameters.len()
                    && params
                        .iter()
                        .zip(parameters)
                        .all(|(param, (name, ty))| param["name"] == *name && param["type"] == ty)
            })
        {
            Ok(())
        } else {
            Err(invalid("named traversal disagrees with its signature"))
        }
    }
}

// Fold only repeated pure element places. Calls and computed indices cannot
// be evaluated twice. Keep the historic compound spelling for equal bodies.
fn element(value: &Expr) -> Option<(String, String)> {
    let Expr::Index(place) = value else {
        return None;
    };
    if !place.attrs.is_empty() {
        return None;
    }
    Some((binding(&place.expr)?, binding(&place.index)?))
}

fn fold_assignments(block: &mut Block) {
    for stmt in &mut block.stmts {
        if let Stmt::Expr(Expr::If(branch), None) = stmt {
            fold_assignments(&mut branch.then_branch);
        }
        let Stmt::Expr(value, Some(_)) = stmt else {
            continue;
        };
        let Expr::Assign(assign) = value else {
            continue;
        };
        let Expr::Binary(add) = assign.right.as_ref() else {
            continue;
        };
        if !assign.attrs.is_empty()
            || !add.attrs.is_empty()
            || !matches!(add.op, syn::BinOp::Add(_))
            || element(&assign.left).is_none()
            || element(&assign.left) != element(&add.left)
        {
            continue;
        }
        let (place, term) = (&assign.left, &add.right);
        *value = syn::parse_quote!(#place += #term);
    }
}

pub(super) fn parse_tokens(tokens: TokenStream) -> Option<(String, Projection)> {
    let mut syntax: Block = syn::parse2(tokens).ok()?;
    fold_assignments(&mut syntax);
    let mut scope = Scope::default();
    if let Some(Stmt::Local(local)) = syntax.stmts.first() {
        if let Some(input) = local.init.as_ref().and_then(|init| binding(&init.expr)) {
            scope.owned = true;
            scope.slice = Some(input);
        }
    }
    // A store identifies the caller's position and the scalar input without
    // relying on their spelling. Normalization independently checks their uses.
    if let Some(Stmt::Expr(Expr::If(branch), None)) = syntax.stmts.last() {
        let Expr::Block(other) = branch.else_branch.as_ref()?.1.as_ref() else {
            return None;
        };
        let mut writes = branch
            .then_branch
            .stmts
            .iter()
            .chain(&other.block.stmts)
            .filter_map(|s| match s {
                Stmt::Expr(Expr::Assign(a), Some(_)) => Some(a),
                _ => None,
            });
        let write = writes.next()?;
        if writes.next().is_some() {
            return None;
        }
        let Expr::Index(destination) = write.left.as_ref() else {
            return None;
        };
        scope.position = Some(binding(&destination.index)?);
        scope.byte = Some(binding(&write.right)?);
    }
    let statements = scope.block(&syntax, true)?;
    let slice = scope.slice?;
    let byte = scope.byte?;
    let position = scope.position;
    let (mut parameters, result) = if scope.owned {
        (
            vec![(slice.clone(), owner()), (position.clone()?, word())],
            owner(),
        )
    } else if let Some(index) = &position {
        if index == &slice || index == &byte {
            return None;
        }
        (
            vec![
                (
                    slice.clone(),
                    BodyType::Sequence {
                        element: Box::new(BodyType::Scalar(ScalarType::U8)),
                        role: BorrowRole::Exclusive,
                    },
                ),
                (index.clone(), word()),
            ],
            word(),
        )
    } else {
        (
            vec![(
                slice.clone(),
                BodyType::Sequence {
                    element: Box::new(BodyType::Scalar(ScalarType::U8)),
                    role: BorrowRole::Shared,
                },
            )],
            BodyType::Option(Box::new(word())),
        )
    };
    parameters.push((byte.clone(), BodyType::Scalar(ScalarType::U8)));
    let body = ScalarBody::normalize(&parameters, result, &statements).ok()?;
    if scope.owned {
        byte_scan::owned_loan(&body)?;
    } else if position.is_some() {
        if !byte_scan::guarded_write(&body) && byte_scan::post_call_write(&body).is_none() {
            return None;
        }
    } else {
        byte_scan::traversal(&body).ok()?;
    }
    let text = compound::render(&syntax).ok()?;
    Some((
        text,
        Projection {
            body,
            slice,
            byte,
            position,
        },
    ))
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Projection>> {
    if named.text.len() > 4096 || named.version != TEXT_VERSION {
        return Ok(None);
    }
    let Some((rendered, projection)) = named.text.parse().ok().and_then(parse_tokens) else {
        return Ok(None);
    };
    if rendered != named.text {
        return Err(invalid("noncanonical named traversal"));
    }
    Ok(Some(projection))
}

impl NamedFunctionText {
    /// Replay a named exclusive update before checking the caller's loan.
    pub fn guarded_write(&self) -> Result<ScalarBody> {
        replay(self)?
            .filter(|p| byte_scan::guarded_write(&p.body))
            .map(|p| p.body)
            .ok_or_else(|| invalid("expected a guarded write"))
    }

    /// Return the normalized instructions before checking a traversal contract.
    pub fn immutable_traversal(&self) -> Result<ScalarBody> {
        replay(self)?
            .filter(|p| p.position.is_none())
            .map(|p| p.body)
            .ok_or_else(|| invalid("expected an immutable traversal"))
    }
}
