//! Test-only adapter for closed synchronous byte bodies. Reuse Reader's
//! scopes, scalar expressions, locals and assignments. Ordinary validator
//! replay has a fixed Bool result and restricts stores to local arrays.
//! This projection takes those two contexts from the declared signature.
//! No source registration, direct calls, proof or callable admission.
use super::*;
use crate::canonical_ast::{parse_unified_body_type_annotation_in, BorrowRole};
use crate::named_function_text::NamedFunctionText;

fn unsupported() -> Error {
    invalid("unsupported closed byte source")
}

#[derive(Debug)]
pub(in crate::canonical_ast) struct Unsupported;

pub(in crate::canonical_ast) fn project(
    signature: &FunctionSignature,
    source: &str,
) -> std::result::Result<ScalarBody, Unsupported> {
    lower(signature, source).map_err(|_| Unsupported)
}

fn lower(signature: &FunctionSignature, source: &str) -> Result<ScalarBody> {
    let sig = &signature.typed;
    crate::function_signature_text(sig)?;
    signature.check_unified_size_types()?;
    if ["safety", "type_parameters", "callable_kind"]
        .iter()
        .any(|key| sig.get(key).is_some())
    {
        return Err(unsupported());
    }
    let syntax: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    // Check compound syntax without projecting through Form::source templates.
    NamedFunctionText::render_compound_candidate(&syntax)?;
    let ty = |value: &serde_json::Value| {
        parse_unified_body_type_annotation_in(value.as_str().ok_or_else(unsupported)?, &[])
    };
    let mut parameters = Vec::new();
    let mut scope = BTreeMap::new();
    for input in sig["parameters"].as_array().ok_or_else(unsupported)? {
        let name = input["name"].as_str().ok_or_else(unsupported)?.to_owned();
        let ty = ty(&input["type"])?;
        match &ty {
            BodyType::Scalar(_) => (),
            BodyType::Sequence { element, .. } if **element == BodyType::Scalar(ScalarType::U8) => (),
            _ => return Err(unsupported()),
        }
        parameters.push((name.clone(), ty.clone()));
        scope.insert(name, Slot { ty, mutable: false });
    }
    let result = ty(&sig["result"])?;
    let mut reader = Reader {
        scopes: vec![scope],
        resolve: |_: &DirectCall| Err(unsupported()),
    };
    let statements = reader.closed_block(&syntax, true, &result)?;
    ScalarBody::normalize(&parameters, result, &statements)
}

impl<F: FnMut(&DirectCall) -> Result<Option<calls::ResolvedCall>>> Reader<F> {
    fn closed_result(&mut self, value: &Expr, result: &BodyType) -> Result<S> {
        let out = match result {
            BodyType::Scalar(_) => {
                let (v, t) = self.expression(value)?;
                if &t != result {
                    return Err(unsupported());
                }
                v
            }
            BodyType::Option(inner) => {
                let BodyType::Scalar(payload) = **inner else {
                    return Err(unsupported());
                };
                if self.slot("Some").is_some() || self.slot("None").is_some() {
                    return Err(unsupported());
                }
                match value {
                    Expr::Path(p) if binding(p)? == "None" => E::OptionNone { payload },
                    Expr::Call(c)
                        if c.attrs.is_empty()
                            && c.args.len() == 1
                            && matches!(&*c.func,Expr::Path(p) if binding(p)?=="Some") =>
                    {
                        let (v, t) = self.expression(&c.args[0])?;
                        if t != **inner {
                            return Err(unsupported());
                        }
                        E::SomeInteger {
                            payload,
                            operand: Box::new(v),
                        }
                    }
                    _ => return Err(unsupported()),
                }
            }
            _ => return Err(unsupported()),
        };
        Ok(S::Return(out))
    }

    fn closed_block(&mut self, block: &Block, tail: bool, result: &BodyType) -> Result<Vec<S>> {
        let mut out = Vec::new();
        for (pos, stmt) in block.stmts.iter().enumerate() {
            let end = tail && pos + 1 == block.stmts.len();
            let step = match stmt {
                Stmt::Local(_) => {
                    out.extend(self.statements(std::slice::from_ref(stmt), false)?);
                    continue;
                }
                Stmt::Expr(Expr::Assign(a), Some(_)) if a.attrs.is_empty() => {
                    if let Expr::Index(i) = &*a.left {
                        let Expr::Path(base) = &*i.expr else {
                            return Err(unsupported());
                        };
                        let name = binding(base)?;
                        if !i.attrs.is_empty()
                            || !matches!(
                                self.slot(&name).map(|s| &s.ty),
                                Some(BodyType::Sequence {
                                    role: BorrowRole::Exclusive,
                                    ..
                                })
                            )
                        {
                            return Err(unsupported());
                        }
                        let index = bx::adapt_integer_literal(
                            &i.index,
                            self.expression(&i.index)?,
                            &BodyType::Scalar(ScalarType::Usize),
                        );
                        let place = cells::indexed_place(name, index)?;
                        let byte = BodyType::Scalar(ScalarType::U8);
                        let (value, t) =
                            bx::adapt_integer_literal(&a.right, self.expression(&a.right)?, &byte);
                        if t != byte {
                            return Err(unsupported());
                        }
                        S::Assign {
                            place,
                            value,
                            compound: None,
                        }
                    } else {
                        self.assign(&a.left, &a.right, None)?
                    }
                }
                Stmt::Expr(Expr::While(w), None) if w.attrs.is_empty() && w.label.is_none() => S::While {
                    condition: self.boolean(&w.cond)?,
                    body: self.scoped(|r| r.closed_block(&w.body, false, result))?,
                },
                Stmt::Expr(Expr::If(i), None) if i.attrs.is_empty() => {
                    let condition = self.boolean(&i.cond)?;
                    let then_branch = self.scoped(|r| r.closed_block(&i.then_branch, end, result))?;
                    let else_branch = match &i.else_branch {
                        Some((_, other)) => match &**other {
                            Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => {
                                self.scoped(|r| r.closed_block(&b.block, end, result))?
                            }
                            _ => return Err(unsupported()),
                        },
                        None if !end => Vec::new(),
                        None => return Err(unsupported()),
                    };
                    S::If {
                        condition,
                        then_branch,
                        else_branch,
                    }
                }
                Stmt::Expr(Expr::Return(r), Some(_)) if r.attrs.is_empty() => {
                    self.closed_result(r.expr.as_deref().ok_or_else(unsupported)?, result)?
                }
                Stmt::Expr(v, None) if end => self.closed_result(v, result)?,
                _ => return Err(unsupported()),
            };
            out.push(step);
        }
        Ok(out)
    }
}
