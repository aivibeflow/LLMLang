//! Named projection of a bounded right-aligned copy from a byte record.
use super::{compound, RecordFieldType};
use crate::canonical_ast::{
    AuthoredExpression as E, AuthoredPlace as Place, AuthoredStatement as S, BodyType,
    BorrowRole, CheckedArithmetic as Arithmetic, Comparison, ScalarBody, ScalarType,
};
use crate::{invalid, Result};
use serde_json::Value;
use std::collections::BTreeSet;
use syn::{Block, Expr, Ident, Lit, Member, Pat, Stmt};

pub fn parameters(typed: &Value) -> Option<(&str, &str, &str)> {
    let [dst, record] = typed["parameters"].as_array()?.as_slice() else { return None };
    (dst["type"] == "&mut [U8]" && typed["result"] == "USize"
        && typed.get("type_parameters").is_none()
        && typed.get("safety").is_none() && typed.get("callable_kind").is_none())
        .then_some((dst["name"].as_str()?, record["name"].as_str()?,
                    record["type"]["struct_impl_hash"].as_str()?))
}

fn unsupported() -> crate::Error {
    invalid("expected a guarded, bounded record suffix copy")
}

fn input(expr: &Expr) -> Result<&Ident> {
    let Expr::Path(path) = expr else { return Err(unsupported()) };
    path.path.get_ident().ok_or_else(unsupported)
}

fn local(stmt: &Stmt) -> Result<(&Ident, &Expr)> {
    let Stmt::Local(local) = stmt else { return Err(unsupported()) };
    let pat = match &local.pat {
        Pat::Type(typed) => typed.pat.as_ref(),
        pat => pat,
    };
    let (Pat::Ident(binding), Some(init)) = (pat, &local.init) else { return Err(unsupported()) };
    Ok((&binding.ident, &init.expr))
}

fn bound(expr: &Expr) -> Result<(&syn::LitInt, u64)> {
    let Expr::Lit(syn::ExprLit { lit: Lit::Int(literal), .. }) = expr else { return Err(unsupported()) };
    if !literal.suffix().is_empty() {
        return Err(unsupported());
    }
    let value = literal.base10_parse::<i64>().map_err(|_| unsupported())?;
    Ok((literal, value as u64))
}

pub(super) struct Suffix<'a> {
    dst: &'a Ident,
    record: &'a Ident,
    capacity: &'a Ident,
    array: &'a Ident,
    first: &'a Ident,
    start: &'a Ident,
    end: &'a Ident,
    fields: Vec<&'a Ident>,
    short: u64,
    trim: u64,
    copy: u64,
    pad: u8,
}

impl<'a> Suffix<'a> {
    pub(super) fn parse(body: &'a Block) -> Result<Self> {
        let [capacity, Stmt::Expr(Expr::If(guard), None), array, first,
             Stmt::Expr(Expr::While(trim), None), start, end,
             Stmt::Expr(Expr::While(copy), None), _] = body.stmts.as_slice()
        else { return Err(unsupported()) };
        let (capacity, Expr::Call(len)) = local(capacity)? else { return Err(unsupported()) };
        let dst = input(len.args.first().ok_or_else(unsupported)?)?;
        let (array, Expr::Array(items)) = local(array)? else { return Err(unsupported()) };
        let mut fields = Vec::new();
        let mut record = None;
        for item in &items.elems {
            let Expr::Field(field) = item else { return Err(unsupported()) };
            let Member::Named(member) = &field.member else { return Err(unsupported()) };
            let base = input(&field.base)?;
            if record.replace(base).is_some_and(|expected| expected != base) {
                return Err(unsupported());
            }
            fields.push(member);
        }
        let record = record.ok_or_else(unsupported)?;
        if fields.len() > 20 {
            return Err(unsupported());
        }
        let (first, _) = local(first)?;
        let (start, _) = local(start)?;
        let (end, _) = local(end)?;
        let names = [dst, record, capacity, array, first, start, end];
        if names.iter().any(|name| name.to_string().starts_with("r#"))
            || names.into_iter().collect::<BTreeSet<_>>().len() != names.len()
        {
            return Err(unsupported());
        }
        let (Expr::Binary(guard), Expr::Binary(trim), Expr::Binary(copy)) =
            (guard.cond.as_ref(), trim.cond.as_ref(), copy.cond.as_ref())
        else { return Err(unsupported()) };
        let (Expr::Binary(trim_limit), Expr::Binary(padding)) = (trim.left.as_ref(), trim.right.as_ref())
            else { return Err(unsupported()) };
        let Expr::Lit(syn::ExprLit { lit: Lit::Int(pad), .. }) = padding.right.as_ref()
            else { return Err(unsupported()) };
        let pad_byte: u8 = pad.base10_parse().map_err(|_| unsupported())?;
        if pad.suffix() != "u8" {
            return Err(unsupported());
        }
        let (short_limit, short) = bound(&guard.right)?;
        let (trim_limit, trim) = bound(&trim_limit.right)?;
        let (copy_limit, copy) = bound(&copy.right)?;
        let width = syn::LitInt::new(&fields.len().to_string(), proc_macro2::Span::call_site());
        let expected: Block = syn::parse_quote!({
            let #capacity = slice::len(#dst);
            if #capacity < #short_limit { return #capacity; }
            let #array = [#(#record.#fields),*];
            let mut #first: USize = 0;
            while #first < #trim_limit && #array[#first] == #pad { #first += 1; }
            let #start: USize = #capacity - (#width - #first);
            let mut #end: USize = #start;
            while #first < #copy_limit {
                #dst[#end] = #array[#first];
                #first += 1;
                #end += 1;
            }
            #start
        });
        if compound::render(body)? != compound::render(&expected)? {
            return Err(unsupported());
        }
        Ok(Self { dst, record, capacity, array, first, start, end, fields, short, trim, copy, pad: pad_byte })
    }

    pub(super) fn check(&self, signature: &Value, reference: &RecordFieldType) -> Result<()> {
        if reference.result == ScalarType::Usize && parameters(signature).is_some_and(|(dst, record, _)| {
            self.dst == dst && self.record == record
        }) {
            Ok(())
        } else {
            Err(invalid("named record suffix disagrees with its exact exclusive signature"))
        }
    }

    pub(super) fn body(&self, reference: &RecordFieldType) -> Result<ScalarBody> {
        if reference.result != ScalarType::Usize {
            return Err(invalid("named record suffix must return USize"));
        }
        crate::check_hash(&reference.type_hash)?;
        let usize_type = BodyType::Scalar(ScalarType::Usize);
        let byte = BodyType::Scalar(ScalarType::U8);
        let name = |id: &Ident| E::Name(id.to_string());
        let size = |value: u64| E::Integer { ty: ScalarType::Usize, value: value.to_string() };
        let compare = |operator, left, right| E::Compare {
            operator, left: Box::new(left), right: Box::new(right),
        };
        let less = |left, right| compare(Comparison::Less, left, right);
        let sub = |left, right| E::CheckedArithmetic {
            operator: Arithmetic::Subtract, left: Box::new(left), right: Box::new(right),
        };
        let size_local = |id: &Ident, initializer| S::Let {
            name: id.to_string(), ty: usize_type.clone(), initializer,
        };
        let advance = |id: &Ident| S::Assign {
            place: Place::Local(id.to_string()), compound: Some(Arithmetic::Add), value: size(1),
        };
        let digit = || E::Index { base: Box::new(name(self.array)), index: Box::new(name(self.first)) };
        let width = self.fields.len() as u64;
        let parameters = [
            (self.dst.to_string(), BodyType::Sequence { element: Box::new(byte.clone()), role: BorrowRole::Exclusive }),
            (self.record.to_string(), BodyType::Record(reference.type_hash.clone())),
        ];
        ScalarBody::normalize(&parameters, usize_type.clone(), &[
            size_local(self.capacity, E::SliceLen { operand: Box::new(name(self.dst)) }),
            S::If {
                condition: less(name(self.capacity), size(self.short)),
                then_branch: vec![S::Return(name(self.capacity))],
                else_branch: Vec::new(),
            },
            S::Let {
                name: self.array.to_string(),
                ty: BodyType::Array { element: Box::new(byte.clone()), length: width },
                initializer: E::ArrayLiteral { elements: self.fields.iter().map(|field| E::FieldAccess {
                    base: Box::new(name(self.record)), field: field.to_string(), ty: byte.clone(),
                }).collect() },
            },
            size_local(self.first, size(0)),
            S::While {
                condition: E::LogicalAnd {
                    left: Box::new(less(name(self.first), size(self.trim))),
                    right: Box::new(compare(Comparison::Equal, digit(),
                        E::Integer { ty: ScalarType::U8, value: self.pad.to_string() })),
                },
                body: vec![advance(self.first)],
            },
            size_local(self.start, sub(name(self.capacity), sub(size(width), name(self.first)))),
            size_local(self.end, name(self.start)),
            S::While {
                condition: less(name(self.first), size(self.copy)),
                body: vec![
                    S::Assign {
                        place: Place::Element { base: Box::new(name(self.dst)), index: Box::new(name(self.end)) },
                        compound: None,
                        value: digit(),
                    },
                    advance(self.first),
                    advance(self.end),
                ],
            },
            S::Return(name(self.start)),
        ])
    }
}
