//! Immutable fixed-width record expressions. The signature pins the declaration.
//! Replay learns field types only from explicit initialization and checks every
//! subsequent literal against the same map. Admission checks it against layout.
use super::*;
use crate::canonical_ast::Comparison;
use syn::{BinOp, Expr as E, Stmt as S};

struct Reader<'a> {
    pin: &'a str,
    record: BodyType,
    locals: BTreeMap<String, BodyType>,
    fields: Option<BTreeMap<String, BodyType>>,
}

impl Reader<'_> {
    fn value(&mut self, e: &E) -> Result<(Expr, BodyType)> {
        let bad = || invalid("expected a fixed scalar record value");
        match e {
            E::Paren(v) if v.attrs.is_empty() => self.value(&v.expr),
            E::Path(v) if v.attrs.is_empty() && v.qself.is_none() => {
                let name = v.path.get_ident().ok_or_else(bad)?.to_string();
                let ty = self.locals.get(&name).ok_or_else(bad)?.clone();
                Ok((Expr::Name(name), ty))
            }
            E::Lit(_) | E::Unary(_) => {
                // Share the exact literal rules, including signed minima and
                // the dedicated I64 node. Unary minus accepts only literals.
                let (v, kind) = initializer(e, &BTreeMap::new())?;
                Ok((v, BodyType::Scalar(kind)))
            }
            E::Field(f) if f.attrs.is_empty() => {
                let syn::Member::Named(name) = &f.member else {
                    return Err(bad());
                };
                let (base, kind) = self.value(&f.base)?;
                if kind != self.record {
                    return Err(bad());
                }
                let field = name.to_string();
                let ty = self
                    .fields
                    .as_ref()
                    .and_then(|m| m.get(&field))
                    .ok_or_else(bad)?
                    .clone();
                Ok((
                    Expr::FieldAccess {
                        base: Box::new(base),
                        field,
                        ty: ty.clone(),
                    },
                    ty,
                ))
            }
            E::Struct(v)
                if v.qself.is_none()
                    && v.attrs.is_empty()
                    && v.rest.is_none()
                    && v.dot2_token.is_none()
                    && v.path.is_ident(&format!("Record_{}", self.pin)) =>
            {
                let mut fields = Vec::new();
                let mut shape = BTreeMap::new();
                for f in &v.fields {
                    let syn::Member::Named(name) = &f.member else {
                        return Err(bad());
                    };
                    let name = name.to_string();
                    let (value, ty) = self.value(&f.expr)?;
                    if !f.attrs.is_empty()
                        || f.colon_token.is_none()
                        || !matches!(ty, BodyType::Scalar(_))
                        || shape.insert(name.clone(), ty.clone()).is_some()
                    {
                        return Err(bad());
                    }
                    fields.push(AuthoredRecordField { name, ty, value });
                }
                if shape.is_empty() || self.fields.get_or_insert_with(|| shape.clone()) != &shape {
                    return Err(invalid("inconsistent record initialization"));
                }
                let BodyType::Record(type_hash) = &self.record else {
                    return Err(bad());
                };
                Ok((
                    Expr::RecordLiteral {
                        type_hash: type_hash.clone(),
                        fields,
                    },
                    self.record.clone(),
                ))
            }
            // The existing checked U64 operators are also needed inside
            // branch tests and selected values. Never widen another type.
            E::Binary(binary) if binary.attrs.is_empty() => {
                let operator = match binary.op {
                    BinOp::Add(_) => CheckedArithmetic::Add,
                    BinOp::Sub(_) => CheckedArithmetic::Subtract,
                    _ => return Err(bad()),
                };
                let (left, ty) = self.value(&binary.left)?;
                let (right, other) = self.value(&binary.right)?;
                if ty != BodyType::Scalar(ScalarType::U64) || other != ty {
                    return Err(bad());
                }
                Ok((
                    Expr::CheckedArithmetic {
                        operator,
                        left: Box::new(left),
                        right: Box::new(right),
                    },
                    ty,
                ))
            }
            E::If(branch) => {
                let (yes, no) = super::super::scalar_choice(branch).ok_or_else(bad)?;
                let mut guard = branch.cond.as_ref();
                while let E::Paren(p) = guard {
                    if !p.attrs.is_empty() {
                        return Err(bad());
                    }
                    guard = &p.expr;
                }
                let condition = if let E::Binary(test) = guard {
                    if !test.attrs.is_empty() {
                        return Err(bad());
                    }
                    let operator = match test.op {
                        BinOp::Eq(_) => Comparison::Equal,
                        BinOp::Ne(_) => Comparison::NotEqual,
                        BinOp::Lt(_) => Comparison::Less,
                        BinOp::Le(_) => Comparison::LessOrEqual,
                        BinOp::Gt(_) => Comparison::Greater,
                        BinOp::Ge(_) => Comparison::GreaterOrEqual,
                        _ => return Err(bad()),
                    };
                    let (left, l) = self.value(&test.left)?;
                    let (right, r) = self.value(&test.right)?;
                    if l != r || !matches!(l, BodyType::Scalar(_)) {
                        return Err(bad());
                    }
                    Expr::Compare {
                        operator,
                        left: Box::new(left),
                        right: Box::new(right),
                    }
                } else {
                    let (value, ty) = self.value(guard)?;
                    if ty != BodyType::Scalar(ScalarType::Bool) {
                        return Err(bad());
                    }
                    value
                };
                let (yes, ty) = self.value(yes)?;
                let (no, other) = self.value(no)?;
                if ty != other {
                    return Err(bad());
                }
                Ok((
                    Expr::ValueIf {
                        ty: ty.clone(),
                        condition: Box::new(condition),
                        then_statements: vec![],
                        then_value: Box::new(yes),
                        else_statements: vec![],
                        else_value: Box::new(no),
                    },
                    ty,
                ))
            }
            _ => Err(bad()),
        }
    }
}

pub(super) fn body(
    block: &syn::Block,
    parameters: &[(String, ScalarType)],
    pin: &str,
    type_hash: &str,
) -> Result<AstEnvelope> {
    let bad = || invalid("expected immutable scalar record construction");
    if parameters.iter().any(|(_, kind)| {
        !matches!(
            kind,
            ScalarType::U8
                | ScalarType::U16
                | ScalarType::U32
                | ScalarType::U64
                | ScalarType::I8
                | ScalarType::I16
                | ScalarType::I32
                | ScalarType::I64
                | ScalarType::Bool
        )
    }) {
        return Err(bad());
    }
    let params = parameters
        .iter()
        .map(|(n, t)| (n.clone(), BodyType::Scalar(*t)))
        .collect::<Vec<_>>();
    let mut reader = Reader {
        pin,
        record: BodyType::Record(type_hash.into()),
        fields: None,
        locals: params.iter().cloned().collect(),
    };
    let (last, locals) = block.stmts.split_last().ok_or_else(bad)?;
    let mut steps = Vec::new();
    for local in locals {
        let S::Local(v) = local else {
            return Err(bad());
        };
        let syn::Pat::Ident(p) = &v.pat else {
            return Err(bad());
        };
        let name = p.ident.to_string();
        if !v.attrs.is_empty()
            || !p.attrs.is_empty()
            || p.by_ref.is_some()
            || p.mutability.is_some()
            || p.subpat.is_some()
            || reader.locals.contains_key(&name)
        {
            return Err(bad());
        }
        let (initializer, ty) = reader.value(
            &v.init
                .as_ref()
                .filter(|i| i.diverge.is_none())
                .ok_or_else(bad)?
                .expr,
        )?;
        reader.locals.insert(name.clone(), ty.clone());
        steps.push(Stmt::Let {
            name,
            ty,
            initializer,
        });
    }
    let tail = match last {
        S::Expr(E::Return(r), Some(_)) if r.attrs.is_empty() => {
            r.expr.as_deref().ok_or_else(bad)?
        }
        S::Expr(e, None) => e,
        _ => return Err(bad()),
    };
    let (result, ty) = reader.value(tail)?;
    if ty != reader.record {
        return Err(bad());
    }
    steps.push(Stmt::Return(result));
    Ok(AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: ScalarBody::normalize(&params, ty, &steps)?,
    })
}
