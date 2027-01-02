//! Derive one scalar write on an exclusive receiver, including copies
//! through immutable locals. Callers establish the receiver's loan and
//! resolve the declaration. No calls, borrows or other writes are admitted.
use crate::structure::{Field, MemberType};
use std::collections::BTreeMap;
use syn::{Expr, Member, Pat, Stmt};

#[derive(Debug, Eq, PartialEq)]
pub struct FieldCopy {
    pub destination: usize,
    pub source: usize,
}

fn field(expr: &Expr, receiver: &str, fields: &[Field]) -> Option<usize> {
    let Expr::Field(place) = expr else {
        return None;
    };
    let Expr::Path(base) = place.base.as_ref() else {
        return None;
    };
    let Member::Named(name) = &place.member else {
        return None;
    };
    if !place.attrs.is_empty()
        || !base.attrs.is_empty()
        || base.qself.is_some()
        || !base.path.is_ident(receiver)
    {
        return None;
    }
    let slot = fields.iter().position(|f| name == f.name.as_str())?;
    matches!(fields[slot].kind, MemberType::Scalar(_)).then_some(slot)
}

fn read(
    expr: &Expr,
    receiver: &str,
    fields: &[Field],
    locals: &BTreeMap<syn::Ident, usize>,
) -> Option<usize> {
    if let Expr::Path(path) = expr {
        if path.qself.is_none() && path.attrs.is_empty() {
            return locals.get(path.path.get_ident()?).copied();
        }
        return None;
    }
    field(expr, receiver, fields)
}

/// Track field origins at each binding position, reading the initializer
/// before installing a shadow. Preserve exact scalar types at the write.
pub fn project(block: &syn::Block, receiver: &str, fields: &[Field]) -> Option<FieldCopy> {
    let (write, prefix) = block.stmts.split_last()?;
    let mut locals = BTreeMap::new();
    for statement in prefix {
        let Stmt::Local(local) = statement else {
            return None;
        };
        let Pat::Ident(id) = &local.pat else {
            return None;
        };
        let init = local.init.as_ref()?;
        if !local.attrs.is_empty()
            || !id.attrs.is_empty()
            || id.by_ref.is_some()
            || id.mutability.is_some()
            || id.subpat.is_some()
            || init.diverge.is_some()
            || id.ident == receiver
            || crate::canonical_ast::binding_ident(&id.ident.to_string()).is_none()
        {
            return None;
        }
        let slot = read(&init.expr, receiver, fields, &locals)?;
        locals.insert(id.ident.clone(), slot);
    }
    let Stmt::Expr(Expr::Assign(assignment), Some(_)) = write else {
        return None;
    };
    if !assignment.attrs.is_empty() {
        return None;
    }
    let destination = field(&assignment.left, receiver, fields)?;
    let source = read(&assignment.right, receiver, fields, &locals)?;
    (fields[source].kind == fields[destination].kind).then_some(FieldCopy {
        destination,
        source,
    })
}

#[test]
fn copies_use_the_reaching_definition_and_preserve_types() {
    let fields = ["first", "second", "third"].map(|name| Field {
        name: name.into(),
        kind: MemberType::Scalar(if name == "third" { "U8" } else { "I64" }.into()),
    });
    let block = syn::parse_quote!({
        let old = item.second;
        let old = item.first;
        item.second = old;
    });
    assert_eq!(
        project(&block, "item", &fields),
        Some(FieldCopy {
            destination: 1,
            source: 0
        })
    );
    for bad in [
        syn::parse_quote!({
            item.second = item.third;
        }),
        syn::parse_quote!({
            let item = item.first;
            item.second = item;
        }),
        syn::parse_quote!({
            let old = other.first;
            item.second = old;
        }),
        syn::parse_quote!({
            item.second = item.first;
            item.first = item.second;
        }),
        syn::parse_quote!({
            let old = compute();
            item.second = old;
        }),
    ] {
        assert_eq!(project(&bad, "item", &fields), None);
    }
}
