//! Extract the closed constructor and mutation fragments for state verification.

use super::{native_record, validation, Package, Result};
use llmlang_spg::structure::{receiver_type, Declaration, MemberType, ReceiverMode};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{Expr, Lit, Member, Stmt, UnOp};

pub(super) enum Body {
    Construction(Value),
    Mutation(Value),
}

pub(super) fn extract(
    package: &Package,
    implementation: &str,
    checks: &[Value],
) -> Result<Option<Body>> {
    let Some(first) = checks.first() else {
        return Ok(None);
    };
    if checks.iter().any(|check| {
        check["struct_impl_hash"] != first["struct_impl_hash"]
            || !matches!(
                check["rule_kind"].as_str(),
                Some("invariant" | "transition")
            )
            || !matches!(
                check["check_boundary"].as_str(),
                Some("write" | "operation_exit")
            )
    }) {
        return Ok(None);
    }
    let row = &package.tables["functions"][implementation];
    let signature = package.function_signature(row).map_err(validation)?.typed;
    let hash = first["struct_impl_hash"]
        .as_str()
        .expect("exact record pin");
    if signature.get("callable_kind").is_some() || signature.get("type_parameters").is_some() {
        return Ok(None);
    }
    let Some(body) = row["canonical_body"]
        .as_str()
        .and_then(|source| syn::parse_str::<syn::Block>(source).ok())
    else {
        return Ok(None);
    };
    let declaration = native_record::declaration(package, hash)?;
    if !declaration.parents.is_empty()
        || declaration
            .fields
            .iter()
            .any(|field| !matches!(&field.kind, MemberType::Scalar(kind) if supported_scalar(kind)))
    {
        return Ok(None);
    }
    let parameters = signature["parameters"]
        .as_array()
        .expect("canonical parameters");
    match (body.stmts.as_slice(), parameters.as_slice()) {
        ([Stmt::Expr(Expr::Struct(record), None)], parameters)
            if signature["result"]["struct_impl_hash"] == hash
                && checks.iter().any(|check| check["rule_kind"] == "invariant") =>
        {
            Ok(construction(record, hash, &declaration, parameters).map(Body::Construction))
        }
        (statements, [receiver, parameters @ ..])
            if !statements.is_empty()
                && signature["result"] == "Unit"
                && receiver["name"] == "self"
                && receiver_type(&receiver["type"]) == Some((hash, ReceiverMode::Exclusive)) =>
        {
            Ok(mutation_with_field_aliases(statements, &declaration, parameters)
                .map(Body::Mutation))
        }
        _ => Ok(None),
    }
}

fn construction(
    record: &syn::ExprStruct,
    hash: &str,
    declaration: &Declaration,
    parameters: &[Value],
) -> Option<Value> {
    if record.qself.is_some()
        || record.rest.is_some()
        || native_record::exact_path(&record.path).as_deref() != Some(hash)
        || record.fields.len() != declaration.fields.len()
    {
        return None;
    }
    let parameters = scalar_parameters(parameters)?;
    let mut fields = BTreeMap::new();
    let mut arguments = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for field in &record.fields {
        let Member::Named(name) = &field.member else {
            return None;
        };
        let name = name.to_string();
        let kind = field_kind(declaration, &name)?;
        if !seen.insert(name.clone()) {
            return None;
        }
        if let Some(value) = literal(kind, &field.expr) {
            fields.insert(name, value);
        } else {
            arguments.insert(name, parameter(&field.expr, kind, &parameters)?);
        }
    }
    Some(json!({"fields": fields, "field_arguments": arguments, "parameters": parameters}))
}

struct FieldAlias<'a> {
    place: &'a Expr,
    field: String,
    writable: bool,
    last_use: Option<usize>,
}

impl FieldAlias<'_> {
    fn overlaps(&self, field: &str, step: usize, write: bool) -> bool {
        self.field == field
            && (self.writable || write)
            && self.last_use.is_some_and(|last_use| last_use >= step)
    }
}

fn mutation_with_field_aliases(
    statements: &[Stmt],
    declaration: &Declaration,
    parameters: &[Value],
) -> Option<Value> {
    let has_aliases = statements.iter().any(|statement| matches!(
        statement, Stmt::Local(local)
            if local.init.as_ref().is_some_and(|init| matches!(init.expr.as_ref(), Expr::Reference(_)))
    ));
    if !has_aliases {
        return mutation(statements, declaration, parameters);
    }

    // A direct borrow of a scalar field has no state effect. Resolve each
    // dereference to its exact receiver field before deriving the footprint.
    let mut last_uses = BTreeMap::new();
    for (index, statement) in statements.iter().enumerate() {
        if let Stmt::Expr(Expr::Assign(write), _) = statement {
            for name in [&write.left, &write.right]
                .into_iter()
                .filter_map(|expr| dereference(expr))
            {
                last_uses.insert(name, index);
            }
        }
    }
    let mut aliases = BTreeMap::<String, FieldAlias<'_>>::new();
    let mut expanded = Vec::new();
    for (index, statement) in statements.iter().enumerate() {
        match statement {
            Stmt::Local(local) => {
                let syn::Pat::Ident(binding) = &local.pat else {
                    return None;
                };
                let initializer = local.init.as_ref()?;
                let Expr::Reference(reference) = initializer.expr.as_ref() else {
                    return None;
                };
                let name = binding.ident.to_string();
                if name == "self"
                    || binding.by_ref.is_some()
                    || binding.mutability.is_some()
                    || binding.subpat.is_some()
                    || initializer.diverge.is_some()
                    || parameters.iter().any(|parameter| parameter["name"] == name)
                {
                    return None;
                }
                let field = receiver_field(&reference.expr)?;
                field_kind(declaration, &field)?;
                let writable = reference.mutability.is_some();
                if aliases
                    .values()
                    .any(|alias| alias.overlaps(&field, index, writable))
                {
                    return None;
                }
                let alias = FieldAlias {
                    place: &reference.expr,
                    field,
                    writable,
                    last_use: last_uses.get(&name).copied(),
                };
                if aliases.insert(name, alias).is_some() {
                    return None;
                }
            }
            Stmt::Expr(Expr::Assign(write), semi) => {
                let mut assignment = write.clone();
                *assignment.left = alias_place(&write.left, &aliases, index, true)?.clone();
                *assignment.right = alias_place(&write.right, &aliases, index, false)?.clone();
                expanded.push(Stmt::Expr(Expr::Assign(assignment), *semi));
            }
            _ => return None,
        }
    }
    if expanded.is_empty() {
        return None;
    }
    mutation(&expanded, declaration, parameters)
}

fn alias_place<'a>(
    expression: &'a Expr,
    aliases: &BTreeMap<String, FieldAlias<'a>>,
    index: usize,
    write: bool,
) -> Option<&'a Expr> {
    let expression = operand(expression);
    if let Some(name) = dereference(expression) {
        let alias = aliases.get(&name)?;
        return (!write || alias.writable).then_some(alias.place);
    }
    if let Some(field) = receiver_field(expression) {
        // A direct assignment writes only after the right-hand side has read
        // its operands. A borrow whose final use was that read has ended.
        let access = index + usize::from(write);
        if aliases
            .values()
            .any(|alias| alias.overlaps(&field, access, write))
        {
            return None;
        }
    }
    Some(expression)
}

fn dereference(expression: &Expr) -> Option<String> {
    let Expr::Unary(unary) = operand(expression) else {
        return None;
    };
    if !matches!(unary.op, UnOp::Deref(_)) {
        return None;
    }
    let Expr::Path(path) = operand(&unary.expr) else {
        return None;
    };
    let name = path.path.get_ident().filter(|_| path.qself.is_none())?;
    Some(name.to_string())
}

fn operand(expression: &Expr) -> &Expr {
    match expression {
        Expr::Paren(wrapped) => operand(&wrapped.expr),
        Expr::Group(wrapped) => operand(&wrapped.expr),
        _ => expression,
    }
}

fn scalar_parameters(parameters: &[Value]) -> Option<BTreeMap<&str, &str>> {
    parameters
        .iter()
        .map(|parameter| {
            let kind = parameter["type"]
                .as_str()
                .filter(|kind| supported_scalar(kind))?;
            Some((
                parameter["name"].as_str().expect("canonical parameter"),
                kind,
            ))
        })
        .collect()
}

fn mutation(statements: &[Stmt], declaration: &Declaration, parameters: &[Value]) -> Option<Value> {
    let parameters = scalar_parameters(parameters)?;
    let steps = statements
        .iter()
        .map(|statement| {
            let Stmt::Expr(Expr::Assign(write), _) = statement else {
                return None;
            };
            assignment(write, declaration, &parameters)
        })
        .collect::<Option<Vec<_>>>()?;
    Some(json!({"steps": steps, "parameters": parameters}))
}

fn assignment(
    write: &syn::ExprAssign,
    declaration: &Declaration,
    parameters: &BTreeMap<&str, &str>,
) -> Option<Value> {
    let field = receiver_field(&write.left)?;
    let kind = field_kind(declaration, &field)?;
    let mut reads = Vec::new();
    let value = if let Some(value) = literal(kind, &write.right) {
        json!({"literal": value})
    } else if let Some(source) = receiver_field(&write.right) {
        if field_kind(declaration, &source)? != kind {
            return None;
        }
        reads.push(vec![source.clone()]);
        json!({"field": source})
    } else {
        json!({"parameter": parameter(&write.right, kind, parameters)?})
    };
    Some(json!({"write": [field], "reads": reads, "value": value}))
}

fn parameter(expression: &Expr, kind: &str, parameters: &BTreeMap<&str, &str>) -> Option<String> {
    let Expr::Path(path) = expression else {
        return None;
    };
    let name = path.path.get_ident().filter(|_| path.qself.is_none())?.to_string();
    (parameters.get(name.as_str()).copied() == Some(kind)).then_some(name)
}

fn receiver_field(expression: &Expr) -> Option<String> {
    let Expr::Field(field) = expression else {
        return None;
    };
    let Expr::Path(base) = field.base.as_ref() else {
        return None;
    };
    let Member::Named(name) = &field.member else {
        return None;
    };
    (base.qself.is_none() && base.path.is_ident("self")).then(|| name.to_string())
}

fn field_kind<'a>(declaration: &'a Declaration, name: &str) -> Option<&'a str> {
    match &declaration
        .fields
        .iter()
        .find(|field| field.name == name)?
        .kind
    {
        MemberType::Scalar(kind) => Some(kind),
        MemberType::Structure { .. } => None,
    }
}

fn supported_scalar(kind: &str) -> bool {
    kind == "Bool" || llmlang_spg::scalar_integer_kind(kind).is_some()
}

fn literal(kind: &str, expression: &Expr) -> Option<Value> {
    match (kind, expression) {
        ("Bool", Expr::Lit(literal)) => match &literal.lit {
            Lit::Bool(value) => Some(json!(value.value)),
            _ => None,
        },
        (_, Expr::Paren(wrapped)) => literal(kind, &wrapped.expr),
        (_, Expr::Group(wrapped)) => literal(kind, &wrapped.expr),
        _ => {
            let spelling = llmlang_spg::scalar_integer_kind(kind)?;
            let (expression, negative) = match expression {
                Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => {
                    (unary.expr.as_ref(), true)
                }
                expression => (expression, false),
            };
            let Expr::Lit(literal) = expression else {
                return None;
            };
            let Lit::Int(value) = &literal.lit else {
                return None;
            };
            if !value.suffix().is_empty() && value.suffix() != spelling {
                return None;
            }
            let magnitude = value.base10_parse::<u64>().ok()?;
            let width = spelling[1..].parse::<u32>().ok()?;
            if spelling.starts_with('i') {
                let limit = 1u64 << (width - 1);
                let valid = if negative {
                    magnitude <= limit
                } else {
                    magnitude < limit
                };
                let signed = if negative {
                    -(i128::from(magnitude))
                } else {
                    i128::from(magnitude)
                };
                valid.then(|| json!(signed as i64))
            } else {
                (!negative && (width == 64 || magnitude < 1u64 << width)).then(|| json!(magnitude))
            }
        }
    }
}
