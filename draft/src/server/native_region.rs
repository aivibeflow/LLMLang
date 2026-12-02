//! Runtime admission and scoped reads for local managed records.

use super::{native_record, validation, Package, Result};
use llmlang_spg::structure::{CopyPolicy, Declaration, MemberType};
use proc_macro2::TokenStream;
use quote::quote;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Expr, ExprCall, Ident, Lit, Member, Pat};

pub(super) fn intrinsic(name: &str) -> bool {
    matches!(name, "region_admit" | "region_read")
}

fn text(expression: &Expr) -> Result<String> {
    if let Expr::Lit(expression) = expression {
        if let Lit::Str(value) = &expression.lit {
            return Ok(value.value());
        }
    }
    Err(validation(
        "region admission requires literal pins and role mappings",
    ))
}

fn member_type(declaration: &Declaration, name: &str) -> Option<MemberType> {
    if let Some(parent) = declaration
        .parents
        .iter()
        .find(|parent| parent.name == name)
    {
        return Some(MemberType::Structure {
            struct_impl_hash: parent.struct_impl_hash.clone(),
        });
    }
    declaration
        .fields
        .iter()
        .find(|field| field.name == name)
        .map(|field| field.kind.clone())
}

fn check_candidate(package: &Package, root: &str) -> Result<()> {
    let mut pending = vec![root.to_owned()];
    let mut visited = BTreeSet::new();
    while let Some(pin) = pending.pop() {
        if !visited.insert(pin.clone()) {
            continue;
        }
        let declaration = native_record::declaration(package, &pin)?;
        if declaration.copy_policy != CopyPolicy::Copyable || declaration.contract_hash.is_some() {
            return Err(validation(
                "local managed admission requires copyable records without attached state contracts",
            ));
        }
        pending.extend(
            declaration
                .parents
                .into_iter()
                .map(|parent| parent.struct_impl_hash),
        );
        for field in declaration.fields {
            match field.kind {
                MemberType::Structure { struct_impl_hash } => pending.push(struct_impl_hash),
                MemberType::Scalar(kind) if matches!(kind.as_str(), "I64" | "U64" | "Bool") => (),
                _ => {
                    return Err(validation(
                        "managed regions support I64, U64, Bool and nested records",
                    ))
                }
            }
        }
    }
    Ok(())
}

type Roles = BTreeMap<String, (Ident, String)>;

fn roles(signature: &Value, declaration: &Declaration, mapping: &Expr) -> Result<Roles> {
    let Expr::Array(pairs) = mapping else {
        return Err(validation(
            "region admission requires a literal role mapping",
        ));
    };
    let mut members = BTreeMap::new();
    let mut used = BTreeSet::new();
    for pair in &pairs.elems {
        let Expr::Tuple(pair) = pair else {
            return Err(validation("region roles map to one top-level member"));
        };
        if pair.elems.len() != 2 {
            return Err(validation("region roles map to one top-level member"));
        }
        let role = text(&pair.elems[0])?;
        let member = text(&pair.elems[1])?;
        if !used.insert(member.clone()) || members.insert(role, member).is_some() {
            return Err(validation(
                "duplicate managed role or overlapping region members",
            ));
        }
    }

    let declared = signature["roles"]
        .as_array()
        .ok_or_else(|| validation("missing managed region roles"))?;
    let mut resolved = Roles::new();
    for role in declared {
        let name = role["name"]
            .as_str()
            .ok_or_else(|| validation("invalid managed region role"))?;
        let member = members
            .remove(name)
            .ok_or_else(|| validation(format!("unmapped managed role {name}")))?;
        let Some(MemberType::Structure { struct_impl_hash }) = member_type(declaration, &member)
        else {
            return Err(validation(format!(
                "managed role {name} requires a record member"
            )));
        };
        if role["shape"]["struct_impl_hash"] != struct_impl_hash {
            return Err(validation(format!(
                "managed role {name} requires its exact record revision"
            )));
        }
        resolved.insert(
            name.to_owned(),
            (native_record::field_ident(&member)?, struct_impl_hash),
        );
    }
    if !members.is_empty() {
        return Err(validation("unknown managed region role"));
    }
    Ok(resolved)
}

fn field(package: &Package, value: &Value, roles: &Roles) -> Result<TokenStream> {
    let (member, record) = value["role"]
        .as_str()
        .and_then(|role| roles.get(role))
        .ok_or_else(|| validation("unmapped managed region role"))?;
    let path = value["path"]
        .as_array()
        .ok_or_else(|| validation("missing managed field path"))?;
    let mut declaration = native_record::declaration(package, record)?;
    let mut expression = quote!(candidate.#member);
    for (index, name) in path.iter().enumerate() {
        let name = name
            .as_str()
            .ok_or_else(|| validation("invalid managed field path"))?;
        let ident = native_record::field_ident(name)?;
        expression = quote!(#expression.#ident);
        match member_type(&declaration, name) {
            Some(MemberType::Structure { struct_impl_hash }) => {
                declaration = native_record::declaration(package, &struct_impl_hash)?;
            }
            Some(MemberType::Scalar(kind)) if index + 1 == path.len() => {
                if kind == "Bool" {
                    return Ok(expression);
                }
                return Ok(quote!(i128::from(#expression)));
            }
            _ => break,
        }
    }
    Err(validation("managed predicates require scalar fields"))
}

fn predicate(package: &Package, value: &Value, roles: &Roles) -> Result<TokenStream> {
    Ok(match value["op"].as_str() {
        Some("bool") => {
            let literal = value["value"]
                .as_bool()
                .ok_or_else(|| validation("invalid region Boolean"))?;
            quote!(#literal)
        }
        Some("int") => {
            let literal = value["value"]
                .as_i64()
                .ok_or_else(|| validation("invalid region integer"))?;
            quote!(i128::from(#literal))
        }
        Some("field") if value["state"] == "current" => field(package, value, roles)?,
        Some("not") => {
            let operand = predicate(package, &value["operand"], roles)?;
            quote!(!(#operand))
        }
        Some("binary") => {
            let left = predicate(package, &value["left"], roles)?;
            let right = predicate(package, &value["right"], roles)?;
            let op = match value["operator"].as_str() {
                Some("and") => quote!(&&),
                Some("or") => quote!(||),
                Some("eq") => quote!(==),
                Some("ne") => quote!(!=),
                Some("lt") => quote!(<),
                Some("le") => quote!(<=),
                Some("gt") => quote!(>),
                Some("ge") => quote!(>=),
                Some("add") => quote!(+),
                Some("sub") => quote!(-),
                _ => return Err(validation("unsupported region predicate operator")),
            };
            quote!((#left) #op (#right))
        }
        _ => return Err(validation("unsupported managed region invariant")),
    })
}

fn admit(
    package: &Package,
    domain: &Expr,
    record: &Expr,
    value: &Expr,
    mapping: &Expr,
) -> Result<Expr> {
    let domain = text(domain)?;
    let root = text(record)?;
    let signature = package.tables["contracts"]
        .get(&domain)
        .filter(|contract| contract["contract_kind"] == "domain")
        .map(|contract| &contract["state_signature"])
        .ok_or_else(|| validation("managed region requires an exact domain contract"))?;
    if signature["compatibility"] != "runtime" {
        return Err(validation(
            "local managed admission requires runtime domain compatibility",
        ));
    }
    if !matches!(value, Expr::Struct(literal) if native_record::exact_path(&literal.path).as_deref() == Some(root.as_str()))
    {
        return Err(validation(
            "managed admission requires an inline candidate of its exact record revision",
        ));
    }
    check_candidate(package, &root)?;
    let declaration = native_record::declaration(package, &root)?;
    let roles = roles(signature, &declaration, mapping)?;
    let mut checks = Vec::new();
    for rule in package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == domain)
    {
        if rule["check_boundary"] != "transaction_commit" {
            return Err(validation(
                "managed region rules require the transaction_commit boundary",
            ));
        }
        if rule["kind"] == "invariant" {
            checks.push(predicate(package, &rule["predicate"], &roles)?);
        }
    }
    let root = native_record::symbol(&root);
    Ok(parse_quote! {
        crate::__llmlang_region::admit(#value, |candidate: &#root| true #(&& (#checks))*)
    })
}

fn read(region: &Expr, view: &Expr) -> Result<Expr> {
    let invalid = || validation("managed read requires an inline callback with a field projection");
    let Expr::Closure(closure) = view else {
        return Err(invalid());
    };
    let Some(Pat::Ident(receiver)) = closure.inputs.first() else {
        return Err(invalid());
    };
    if closure.inputs.len() != 1
        || closure.asyncness.is_some()
        || receiver.by_ref.is_some()
        || receiver.subpat.is_some()
        || receiver.mutability.is_some()
    {
        return Err(invalid());
    }
    let Expr::Field(projection) = closure.body.as_ref() else {
        return Err(invalid());
    };
    let mut base = projection;
    loop {
        if !matches!(base.member, Member::Named(_)) {
            return Err(invalid());
        }
        match base.base.as_ref() {
            Expr::Field(parent) => base = parent,
            Expr::Path(path) if path.qself.is_none() && path.path.is_ident(&receiver.ident) => {
                break
            }
            _ => return Err(invalid()),
        }
    }
    Ok(parse_quote!(crate::__llmlang_region::read(#region, #view)))
}

pub(super) fn lower(package: &Package, name: &str, call: &ExprCall) -> Result<Expr> {
    let arguments: Vec<_> = call.args.iter().collect();
    match (name, arguments.as_slice()) {
        ("region_admit", [domain, record, value, mapping]) => {
            admit(package, domain, record, value, mapping)
        }
        ("region_read", [region, view]) => read(region, view),
        _ => Err(validation(format!("wrong argument count for {name}"))),
    }
}
