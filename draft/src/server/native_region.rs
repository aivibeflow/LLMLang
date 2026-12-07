//! Runtime admission, scoped reads and transactional edits of local managed records.

use super::{native_record, native_record::member_type, validation, Package, Result};
use llmlang_spg::structure::{CopyPolicy, Declaration, MemberType};
use proc_macro2::TokenStream;
use quote::quote;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::ext::IdentExt;
use syn::visit_mut::{self, VisitMut};
use syn::{parse_quote, BinOp, Block, Expr, ExprCall, ExprClosure, Ident, Lit, Member, Pat, Stmt, Type, UnOp};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LocalRegion {
    Admission,
    Handle,
}

#[derive(Default)]
struct RegionFields {
    locals: BTreeMap<Ident, LocalRegion>,
    raw_field: bool,
}

impl RegionFields {
    fn value(&self, expression: &Expr) -> Option<LocalRegion> {
        match expression {
            Expr::Path(path) if path.qself.is_none() => {
                self.locals.get(&path.path.get_ident()?.unraw()).copied()
            }
            Expr::Call(call)
                if matches!(call.func.as_ref(), Expr::Path(path) if path.qself.is_none()
                    && path.path.is_ident("region_admit")) =>
            {
                Some(LocalRegion::Admission)
            }
            Expr::Group(group) => self.value(&group.expr),
            Expr::Paren(group) => self.value(&group.expr),
            Expr::Reference(reference) => self.value(&reference.expr),
            Expr::Unary(unary) if matches!(unary.op, UnOp::Deref(_)) => self.value(&unary.expr),
            _ => None,
        }
    }

    fn bind(&mut self, pattern: &mut Pat, value: Option<LocalRegion>) {
        // Clear names introduced by ordinary patterns before recording the managed cases.
        self.visit_pat_mut(pattern);
        match (pattern, value) {
            (Pat::Ident(binding), Some(value)) => {
                self.locals.insert(binding.ident.unraw(), value);
            }
            (Pat::TupleStruct(pattern), Some(LocalRegion::Admission))
                if pattern.path.get_ident().is_some_and(|name| name.unraw() == "Some") =>
            {
                if let Some(Pat::Ident(binding)) = pattern.elems.first() {
                    self.locals.insert(binding.ident.unraw(), LocalRegion::Handle);
                }
            }
            _ => {}
        }
    }
}

impl VisitMut for RegionFields {
    fn visit_pat_ident_mut(&mut self, binding: &mut syn::PatIdent) {
        self.locals.remove(&binding.ident.unraw());
        visit_mut::visit_pat_ident_mut(self, binding);
    }

    fn visit_block_mut(&mut self, block: &mut Block) {
        let outer = self.locals.clone();
        visit_mut::visit_block_mut(self, block);
        self.locals = outer;
    }

    fn visit_local_mut(&mut self, local: &mut syn::Local) {
        let value = local.init.as_mut().and_then(|initial| {
            visit_mut::visit_local_init_mut(self, initial);
            self.value(&initial.expr)
        });
        self.bind(&mut local.pat, value);
    }

    fn visit_expr_match_mut(&mut self, expression: &mut syn::ExprMatch) {
        self.visit_expr_mut(&mut expression.expr);
        let value = self.value(&expression.expr);
        for arm in &mut expression.arms {
            let outer = self.locals.clone();
            self.bind(&mut arm.pat, value);
            if let Some((_, guard)) = &mut arm.guard {
                self.visit_expr_mut(guard);
            }
            self.visit_expr_mut(&mut arm.body);
            self.locals = outer;
        }
    }

    fn visit_expr_if_mut(&mut self, expression: &mut syn::ExprIf) {
        if let Expr::Let(condition) = expression.cond.as_mut() {
            self.visit_expr_mut(&mut condition.expr);
            let outer = self.locals.clone();
            self.bind(&mut condition.pat, self.value(&condition.expr));
            self.visit_block_mut(&mut expression.then_branch);
            self.locals = outer;
            if let Some((_, branch)) = &mut expression.else_branch {
                self.visit_expr_mut(branch);
            }
        } else {
            visit_mut::visit_expr_if_mut(self, expression);
        }
    }

    fn visit_expr_for_loop_mut(&mut self, expression: &mut syn::ExprForLoop) {
        self.visit_expr_mut(&mut expression.expr);
        let outer = self.locals.clone();
        self.bind(&mut expression.pat, None);
        self.visit_block_mut(&mut expression.body);
        self.locals = outer;
    }

    fn visit_expr_closure_mut(&mut self, closure: &mut ExprClosure) {
        let outer = self.locals.clone();
        visit_mut::visit_expr_closure_mut(self, closure);
        self.locals = outer;
    }

    fn visit_expr_field_mut(&mut self, field: &mut syn::ExprField) {
        self.raw_field |= self.value(&field.base) == Some(LocalRegion::Handle);
        visit_mut::visit_expr_field_mut(self, field);
    }
}

pub(super) fn check_local_fields(body: &mut Block) -> Result<()> {
    let mut fields = RegionFields::default();
    fields.visit_block_mut(body);
    if fields.raw_field {
        return Err(validation(
            "managed region handles are opaque; use region_read or region_update",
        ));
    }
    Ok(())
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

fn literal_mapping(mapping: &Expr) -> Result<BTreeMap<String, String>> {
    let Expr::Array(pairs) = mapping else {
        return Err(validation(
            "region admission requires a literal role mapping",
        ));
    };
    let mut members = BTreeMap::new();
    for pair in &pairs.elems {
        let Expr::Tuple(pair) = pair else {
            return Err(validation("region roles map to one top-level member"));
        };
        if pair.elems.len() != 2 {
            return Err(validation("region roles map to one top-level member"));
        }
        let role = text(&pair.elems[0])?;
        let member = text(&pair.elems[1])?;
        if members.insert(role, member).is_some() {
            return Err(validation(
                "duplicate managed role or overlapping region members",
            ));
        }
    }

    Ok(members)
}

fn roles(signature: &Value, declaration: &Declaration, mut members: BTreeMap<String, String>) -> Result<Roles> {
    if members.values().collect::<BTreeSet<_>>().len() != members.len() {
        return Err(validation("duplicate managed role or overlapping region members"));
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

fn field(package: &Package, value: &Value, roles: &Roles, transition: bool) -> Result<TokenStream> {
    let (member, record) = value["role"]
        .as_str()
        .and_then(|role| roles.get(role))
        .ok_or_else(|| validation("unmapped managed region role"))?;
    let path = value["path"]
        .as_array()
        .ok_or_else(|| validation("missing managed field path"))?;
    let mut declaration = native_record::declaration(package, record)?;
    let mut expression = match (transition, value["state"].as_str()) {
        (false, Some("current")) | (true, Some("after")) => quote!(candidate.#member),
        (true, Some("before")) => quote!(before.#member),
        _ => return Err(validation("invalid managed region predicate phase")),
    };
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

fn predicate(
    package: &Package,
    value: &Value,
    roles: &Roles,
    transition: bool,
) -> Result<TokenStream> {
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
        Some("field") => field(package, value, roles, transition)?,
        Some("not") => {
            let operand = predicate(package, &value["operand"], roles, transition)?;
            quote!(!(#operand))
        }
        Some("binary") => {
            let left = predicate(package, &value["left"], roles, transition)?;
            let right = predicate(package, &value["right"], roles, transition)?;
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
        _ => return Err(validation("unsupported managed region predicate")),
    })
}

fn domain_signature<'a>(package: &'a Package, domain: &str) -> Result<&'a Value> {
    let signature = package.tables["contracts"]
        .get(domain)
        .filter(|contract| contract["contract_kind"] == "domain")
        .map(|contract| &contract["state_signature"])
        .ok_or_else(|| validation("managed region requires an exact domain contract"))?;
    if !matches!(signature["compatibility"].as_str(), Some("runtime" | "static")) {
        return Err(validation("managed admission requires runtime or static domain compatibility"));
    }
    Ok(signature)
}

fn region_brand(domain: &str, mapping: &Value) -> Result<(u128, u128)> {
    let identity = super::hash(&("llmlang-managed-role-mapping/v1", domain, mapping))?;
    let (hi, lo) = identity.split_at(32);
    let convert = |part| u128::from_str_radix(part, 16)
        .map_err(|_| validation("invalid managed region identity"));
    Ok((convert(hi)?, convert(lo)?))
}

pub(super) fn signature_type(kind: &Value) -> Result<Option<Type>> {
    let (handle, optional) = if let Some(handle) = llmlang_spg::managed_option_type(kind).map_err(validation)? {
        (handle, true)
    } else if let Some(handle) = llmlang_spg::managed_read_type(kind).map_err(validation)? {
        (handle, false)
    } else {
        return Ok(None);
    };
    let (hi, lo) = region_brand(handle.domain, &json!(handle.mapping))?;
    let record = native_record::symbol(handle.record);
    let region: Type = parse_quote!(crate::__llmlang_region::Region<#record, #hi, #lo>);
    Ok(Some(if optional {
        parse_quote!(::core::option::Option<#region>)
    } else if handle.owned {
        region
    } else {
        parse_quote!(&#region)
    }))
}

pub(super) fn check_provider(package: &Package, signature: &Value, body: &Block) -> Result<()> {
    if let Some(handle) = llmlang_spg::managed_option_type(&signature["result"]).map_err(validation)? {
        return check_factory(package, &handle, body);
    }
    let [parameter] = signature["parameters"].as_array().expect("decoded parameters").as_slice() else {
        return Ok(());
    };
    let Some(handle) = llmlang_spg::managed_read_type(&parameter["type"]).map_err(validation)? else {
        return Ok(());
    };
    let domain = domain_signature(package, handle.domain)?;
    if domain["compatibility"] != "runtime" {
        return Err(validation("managed reads require runtime domain compatibility"));
    }
    check_candidate(package, handle.record)?;
    let declaration = native_record::declaration(package, handle.record)?;
    let members = handle.mapping.iter().map(|(role, member)| {
        (role.clone(), member.as_str().expect("decoded role mapping").to_owned())
    }).collect();
    let mapped = roles(domain, &declaration, members)?;

    let forwards = signature["result"].get("managed_region").is_some();
    let invalid = || validation(if forwards {
        "a managed result body must directly return its owned region parameter"
    } else if signature["result"].is_string() {
        "a managed projection body must directly read one mapped scalar from its region parameter"
    } else {
        "a managed projection body must directly read mapped scalars from its shared region parameter"
    });
    let [statement] = body.stmts.as_slice() else { return Err(invalid()) };
    let source = match statement {
        Stmt::Expr(Expr::Return(result), _) => result.expr.as_deref().ok_or_else(invalid)?,
        Stmt::Expr(expression, None) => expression,
        _ => return Err(invalid()),
    };
    let parameter = native_record::field_ident(parameter["name"].as_str().expect("decoded parameter"))?;
    if forwards {
        return if local(source, &parameter) { Ok(()) } else { Err(invalid()) };
    }
    let Expr::Call(call) = source else { return Err(invalid()) };
    if !matches!(call.func.as_ref(), Expr::Path(path) if path.qself.is_none() && path.path.is_ident("region_read"))
        || call.args.len() != 2
    {
        return Err(invalid());
    }
    let region = &call.args[0];
    let direct = if handle.owned {
        matches!(region, Expr::Reference(reference)
            if reference.mutability.is_none() && local(&reference.expr, &parameter))
    } else {
        local(region, &parameter)
    };
    if !direct {
        return Err(invalid());
    }
    let Expr::Closure(view) = &call.args[1] else { return Err(invalid()) };
    let arguments = callback_arguments(view, 1).ok_or_else(invalid)?;
    if let Some(result) = signature["result"].as_str() {
        if mapped_scalar(package, &view.body, arguments[0], &mapped, result)? {
            return Ok(());
        }
    } else if let Expr::Struct(snapshot) = view.body.as_ref() {
        if native_record::exact_path(&snapshot.path).as_deref() != signature["result"]["struct_impl_hash"].as_str() {
            return Err(invalid());
        }
        for (field, kind) in snapshot_fields(package, snapshot)? {
            if !mapped_scalar(package, field, arguments[0], &mapped, &kind)? {
                return Err(invalid());
            }
        }
        return Ok(());
    }
    Err(invalid())
}

fn check_factory(package: &Package, handle: &llmlang_spg::ManagedReadType<'_>, body: &Block) -> Result<()> {
    let invalid = || validation(
        "a managed factory must directly admit a complete I64 literal of its exact domain, record and role mapping",
    );
    let call = tail(body).and_then(|body| direct_call(body, "region_admit")).ok_or_else(invalid)?;
    let args = call.args.iter().collect::<Vec<_>>();
    let [domain, record, candidate, mapping] = args.as_slice() else { return Err(invalid()) };
    if text(domain)? != handle.domain || text(record)? != handle.record
        || json!(literal_mapping(mapping)?) != json!(handle.mapping)
        || literal_snapshot(package, candidate, handle.record, "", &mut BTreeMap::new()).is_none()
    {
        return Err(invalid());
    }
    if domain_signature(package, handle.domain)?["compatibility"] != "runtime" {
        return Err(validation("managed factories require runtime domain compatibility"));
    }
    Ok(())
}

fn mapped_scalar(package: &Package, field: &Expr, receiver: &Ident, mapped: &Roles, expected: &str) -> Result<bool> {
    let Some(path) = scalar_path(field, receiver) else { return Ok(false) };
    let mut members = path.split('.');
    let named = members.next().expect("field path has a member");
    let Some((_, mut record)) = mapped.values().find(|(member, _)| member.unraw() == named).cloned() else {
        return Ok(false);
    };
    while let Some(member) = members.next() {
        let declaration = native_record::declaration(package, &record)?;
        match member_type(&declaration, member) {
            Some(MemberType::Structure { struct_impl_hash }) => record = struct_impl_hash,
            Some(MemberType::Scalar(kind)) => return Ok(members.next().is_none() && kind == expected),
            _ => return Ok(false),
        }
    }
    Ok(false)
}

fn snapshot_fields<'a>(package: &Package, snapshot: &'a syn::ExprStruct) -> Result<Vec<(&'a Expr, String)>> {
    let invalid = || validation("a managed snapshot requires a complete copyable record of scalar projections");
    let pin = native_record::exact_path(&snapshot.path).ok_or_else(invalid)?;
    let declaration = native_record::declaration(package, &pin)?;
    if snapshot.qself.is_some() || snapshot.rest.is_some() || declaration.copy_policy != CopyPolicy::Copyable
        || declaration.contract_hash.is_some() || declaration.cleanup.is_some() || !declaration.parents.is_empty()
        || declaration.variants.is_some() || declaration.fields.is_empty() || snapshot.fields.len() != declaration.fields.len()
    {
        return Err(invalid());
    }
    let mut fields = declaration.fields.into_iter().map(|field| (field.name, field.kind)).collect::<BTreeMap<_, _>>();
    snapshot.fields.iter().map(|field| {
        let Member::Named(name) = &field.member else { return Err(invalid()) };
        match fields.remove(&name.unraw().to_string()) {
            Some(MemberType::Scalar(kind)) if matches!(kind.as_str(), "I64" | "U64" | "Bool") => Ok((&field.expr, kind)),
            _ => Err(invalid()),
        }
    }).collect()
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
    let signature = domain_signature(package, &domain)?;
    if !matches!(value, Expr::Struct(literal) if native_record::exact_path(&literal.path).as_deref() == Some(root.as_str()))
    {
        return Err(validation(
            "managed admission requires an inline candidate of its exact record revision",
        ));
    }
    check_candidate(package, &root)?;
    let declaration = native_record::declaration(package, &root)?;
    let mapping = literal_mapping(mapping)?;
    let (hi, lo) = region_brand(&domain, &json!(mapping))?;
    let roles = roles(signature, &declaration, mapping)?;
    let mut invariants = Vec::new();
    let mut transitions = Vec::new();
    for rule in package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == domain)
    {
        if rule["check_boundary"] != "transaction_commit" {
            return Err(validation(
                "managed region rules require the transaction_commit boundary",
            ));
        }
        match rule["kind"].as_str() {
            Some("invariant") => {
                invariants.push(predicate(package, &rule["predicate"], &roles, false)?)
            }
            Some("transition") => {
                transitions.push(predicate(package, &rule["predicate"], &roles, true)?)
            }
            _ => return Err(validation("unsupported managed region rule")),
        }
    }
    let publication = invariants.iter().chain(&transitions);
    let root = native_record::symbol(&root);
    Ok(parse_quote! {
        crate::__llmlang_region::admit::<_, #hi, #lo>(
            #value,
            |candidate: &#root| true #(&& (#invariants))*,
            |before: &#root, candidate: &#root| true #(&& (#publication))*,
        )
    })
}

fn projection(expression: &Expr, receiver: &Ident) -> bool {
    let Expr::Field(field) = expression else {
        return false;
    };
    let mut field = field;
    loop {
        if !matches!(field.member, Member::Named(_)) {
            return false;
        }
        match field.base.as_ref() {
            Expr::Field(parent) => field = parent,
            base => return local(base, receiver),
        }
    }
}

fn local(expression: &Expr, name: &Ident) -> bool {
    matches!(expression, Expr::Path(path) if path.qself.is_none() && path.path.is_ident(name))
}

fn callback_arguments(closure: &ExprClosure, count: usize) -> Option<Vec<&Ident>> {
    if closure.inputs.len() != count || closure.asyncness.is_some() {
        return None;
    }
    closure
        .inputs
        .iter()
        .map(|pattern| match pattern {
            Pat::Ident(binding)
                if binding.by_ref.is_none()
                    && binding.subpat.is_none()
                    && binding.mutability.is_none() =>
            {
                Some(&binding.ident)
            }
            _ => None,
        })
        .collect()
}

fn read(package: &Package, region: &Expr, view: &Expr) -> Result<Expr> {
    let invalid = || validation("managed read requires an inline callback with a field projection");
    let Expr::Closure(closure) = view else {
        return Err(invalid());
    };
    let arguments = callback_arguments(closure, 1).ok_or_else(invalid)?;
    let receiver = arguments[0];
    let projected = match closure.body.as_ref() {
        Expr::Tuple(fields) => !fields.elems.is_empty()
            && fields.elems.iter().all(|field| projection(field, receiver)),
        Expr::Struct(snapshot) => snapshot_fields(package, snapshot)?.iter()
            .all(|(field, _)| projection(field, receiver)),
        field => projection(field, receiver),
    };
    if !projected {
        return Err(invalid());
    }
    Ok(parse_quote!(crate::__llmlang_region::read(#region, #view)))
}

fn update_value(expression: &Expr, candidate: &Ident, input: &Ident) -> Option<Expr> {
    match expression {
        Expr::Lit(literal) if matches!(literal.lit, Lit::Bool(_) | Lit::Int(_)) => {
            Some(expression.clone())
        }
        Expr::Field(_) if projection(expression, candidate) => Some(expression.clone()),
        Expr::Path(_) if local(expression, input) => Some(expression.clone()),
        Expr::Paren(group) => {
            let value = update_value(&group.expr, candidate, input)?;
            Some(parse_quote!((#value)))
        }
        Expr::Unary(unary) => {
            let value = update_value(&unary.expr, candidate, input)?;
            match unary.op {
                // A signed minimum is expressed as one negative literal.
                UnOp::Neg(_) if matches!(unary.expr.as_ref(), Expr::Lit(_)) => {
                    Some(expression.clone())
                }
                UnOp::Neg(_) => Some(parse_quote!(crate::__llmlang_region::checked_neg(#value)?)),
                UnOp::Not(_) => Some(parse_quote!(!#value)),
                _ => None,
            }
        }
        Expr::Binary(binary) => {
            let left = update_value(&binary.left, candidate, input)?;
            let right = update_value(&binary.right, candidate, input)?;
            let op = &binary.op;
            match op {
                BinOp::Add(_) => Some(parse_quote!(crate::__llmlang_region::checked_add(#left, #right)?)),
                BinOp::Sub(_) => Some(parse_quote!(crate::__llmlang_region::checked_sub(#left, #right)?)),
                BinOp::Eq(_)
                | BinOp::Ne(_)
                | BinOp::Lt(_)
                | BinOp::Le(_)
                | BinOp::Gt(_)
                | BinOp::Ge(_)
                | BinOp::And(_)
                | BinOp::Or(_) => Some(parse_quote!(#left #op #right)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn update_statement(statement: &Stmt, candidate: &Ident, input: &Ident) -> Option<Stmt> {
    match statement {
        Stmt::Expr(Expr::Assign(write), Some(_)) if projection(&write.left, candidate) => {
            let place = &write.left;
            let value = update_value(&write.right, candidate, input)?;
            Some(parse_quote!(#place = #value;))
        }
        Stmt::Expr(Expr::If(guard), _) if guard.else_branch.is_none() => {
            let [Stmt::Expr(Expr::Return(refusal), _)] = guard.then_branch.stmts.as_slice() else {
                return None;
            };
            let Some(Expr::Lit(value)) = refusal.expr.as_deref() else {
                return None;
            };
            if !matches!(&value.lit, Lit::Bool(boolean) if !boolean.value) {
                return None;
            }
            let condition = update_value(&guard.cond, candidate, input)?;
            Some(parse_quote!(if #condition { return ::core::option::Option::Some(false); }))
        }
        _ => None,
    }
}

fn update_input(expression: &Expr) -> bool {
    match expression {
        Expr::Path(path) => path.qself.is_none() && path.path.get_ident().is_some(),
        Expr::Lit(expression) => matches!(expression.lit, Lit::Int(_)),
        Expr::Paren(group) => update_input(&group.expr),
        Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => update_input(&unary.expr),
        _ => false,
    }
}

fn update(region: &Expr, input: &Expr, edit: &Expr, shared: bool) -> Result<Expr> {
    let invalid = || validation(if shared {
        "shared managed update requires a shared region borrow and an inline edit with candidate field assignments and a Boolean decision"
    } else {
        "managed update requires an exclusive local region and an inline edit with candidate field assignments and a Boolean decision"
    });
    if !matches!(region, Expr::Reference(reference) if reference.mutability.is_none() == shared
        && matches!(reference.expr.as_ref(), Expr::Path(path) if path.qself.is_none() && path.path.get_ident().is_some()))
        || !update_input(input)
    {
        return Err(invalid());
    }
    let Expr::Closure(closure) = edit else {
        return Err(invalid());
    };
    if closure.capture.is_some()
        || closure.constness.is_some()
        || closure.movability.is_some()
        || closure.lifetimes.is_some()
    {
        return Err(invalid());
    }
    let arguments = callback_arguments(closure, 2).ok_or_else(invalid)?;
    let (candidate, request) = (arguments[0], arguments[1]);
    let Expr::Block(block) = closure.body.as_ref() else {
        return Err(invalid());
    };
    let Some((Stmt::Expr(decision, None), statements)) = block.block.stmts.split_last() else {
        return Err(invalid());
    };
    if candidate == request {
        return Err(invalid());
    }
    let decision = update_value(decision, candidate, request).ok_or_else(invalid)?;
    let statements = statements
        .iter()
        .map(|statement| update_statement(statement, candidate, request))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(invalid)?;
    Ok(parse_quote!(crate::__llmlang_region::update(#region, #input, |#candidate, #request| {
        #(#statements)*
        ::core::option::Option::Some(#decision)
    })))
}

pub(super) fn lower(package: &Package, name: &str, call: &ExprCall) -> Result<Expr> {
    let arguments: Vec<_> = call.args.iter().collect();
    match (name, arguments.as_slice()) {
        ("region_admit", [domain, record, value, mapping]) => {
            admit(package, domain, record, value, mapping)
        }
        ("region_read", [region, view]) => read(package, region, view),
        ("region_update" | "region_update_shared", [region, input, edit]) => {
            update(region, input, edit, name == "region_update_shared")
        }
        _ => Err(validation(format!("wrong argument count for {name}"))),
    }
}

/// Identify a static admission independently of whether its body can be proved.
pub(super) fn static_admission(package: &Package, row: &Value) -> Result<Option<(String, String)>> {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return Ok(None);
    }
    let Some(source) = row["canonical_body"].as_str().filter(|body| body.contains("region_admit")) else {
        return Ok(None);
    };
    Ok(llmlang_spg::structure::managed_region_pins(source).map_err(validation)?
        .into_iter().find(|(domain, _)| {
            package.tables["contracts"].get(domain).is_some_and(|contract| {
                contract["state_signature"]["compatibility"] == "static"
            })
        }))
}

fn i64_literal(expression: &Expr) -> Option<i64> {
    let (negative, expression) = match expression {
        Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => (true, unary.expr.as_ref()),
        expression => (false, expression),
    };
    let Expr::Lit(literal) = expression else { return None };
    let Lit::Int(value) = &literal.lit else { return None };
    if value.suffix() != "i64" {
        return None;
    }
    let magnitude = i128::from(value.base10_parse::<u64>().ok()?);
    i64::try_from(if negative { -magnitude } else { magnitude }).ok()
}

pub(super) fn literal_snapshot(
    package: &Package,
    expression: &Expr,
    revision: &str,
    prefix: &str,
    values: &mut BTreeMap<String, i64>,
) -> Option<()> {
    record_snapshot(package, expression, revision, prefix, values, &i64_literal)
}

fn record_snapshot<T>(
    package: &Package,
    expression: &Expr,
    revision: &str,
    prefix: &str,
    values: &mut BTreeMap<String, T>,
    scalar: &impl Fn(&Expr) -> Option<T>,
) -> Option<()> {
    let Expr::Struct(record) = expression else { return None };
    if record.qself.is_some() || record.rest.is_some()
        || native_record::exact_path(&record.path).as_deref() != Some(revision)
    {
        return None;
    }
    let declaration = native_record::declaration(package, revision).ok()?;
    if record.fields.len() != declaration.parents.len() + declaration.fields.len() {
        return None;
    }
    for field in &record.fields {
        let Member::Named(name) = &field.member else { return None };
        let name = name.unraw().to_string();
        let path = format!("{prefix}{name}");
        match member_type(&declaration, &name)? {
            MemberType::Structure { struct_impl_hash } => {
                record_snapshot(package, &field.expr, &struct_impl_hash, &format!("{path}."), values, scalar)?;
            }
            MemberType::Scalar(kind) if kind == "I64" => {
                if values.insert(path, scalar(&field.expr)?).is_some() {
                    return None;
                }
            }
            _ => return None,
        }
    }
    Some(())
}

fn tail(block: &Block) -> Option<&Expr> {
    let [Stmt::Expr(expression, None)] = block.stmts.as_slice() else { return None };
    Some(expression)
}

fn direct_call<'a>(expression: &'a Expr, name: &str) -> Option<&'a ExprCall> {
    let Expr::Call(call) = expression else { return None };
    matches!(call.func.as_ref(), Expr::Path(path) if path.qself.is_none() && path.path.is_ident(name))
        .then_some(call)
}

fn scalar_path(expression: &Expr, receiver: &Ident) -> Option<String> {
    let Expr::Field(field) = expression else { return None };
    let Member::Named(name) = &field.member else { return None };
    let member = name.unraw().to_string();
    if local(&field.base, receiver) {
        Some(member)
    } else {
        Some(format!("{}.{member}", scalar_path(&field.base, receiver)?))
    }
}

fn i64_range_guard(guard: &syn::ExprIf, input: &Ident) -> Option<(i64, i64)> {
    let [Stmt::Expr(Expr::Return(refusal), _)] = guard.then_branch.stmts.as_slice() else {
        return None;
    };
    if guard.else_branch.is_some() || !matches!(refusal.expr.as_deref(),
        Some(Expr::Lit(literal)) if matches!(&literal.lit, Lit::Bool(value) if !value.value()))
    {
        return None;
    }
    let Expr::Binary(range) = guard.cond.as_ref() else { return None };
    let (Expr::Binary(lower), Expr::Binary(upper)) = (range.left.as_ref(), range.right.as_ref()) else {
        return None;
    };
    if !matches!(range.op, BinOp::Or(_))
        || !matches!(lower.op, BinOp::Lt(_)) || !matches!(upper.op, BinOp::Gt(_))
        || !local(&lower.left, input) || !local(&upper.left, input)
    {
        return None;
    }
    let low = i64_literal(&lower.right)?;
    let high = i64_literal(&upper.right)?;
    (low <= high).then_some((low, high))
}

/// Extract one publication from an exact record literal and guarded scalar inputs.
pub(super) fn static_update_job(
    package: &Package,
    implementation: &str,
    row: &Value,
    domain: &str,
    revision: &str,
    rules: &[&Value],
) -> Option<Value> {
    let signature = package.function_signature(row).ok()?.typed;
    if signature["result"] != "Bool" || signature.get("callable_kind").is_some()
        || signature["safety"] == "unsafe" || rules.is_empty()
    {
        return None;
    }
    let body: Block = syn::parse_str(row["canonical_body"].as_str()?).ok()?;
    let parameters = signature["parameters"].as_array()?;
    let (Stmt::Expr(Expr::Match(branch), None), guards) = body.stmts.split_last()? else {
        return None;
    };
    if parameters.len() != guards.len() {
        return None;
    }
    let inputs: BTreeMap<_, _> = parameters.iter().zip(guards)
        .map(|(parameter, guard)| {
            let Stmt::Expr(Expr::If(guard), _) = guard else { return None };
            if parameter["type"] != "I64" { return None; }
            let name = native_record::field_ident(parameter["name"].as_str()?).ok()?;
            let (low, high) = i64_range_guard(guard, &name)?;
            Some((name.unraw().to_string(), (low, high)))
        })
        .collect::<Option<_>>()?;
    let parameter = |expression: &Expr| {
        let Expr::Path(path) = expression else { return None };
        if path.qself.is_some() { return None; }
        let name = path.path.get_ident()?.unraw().to_string();
        inputs.contains_key(&name).then_some(name)
    };
    let [success, failure] = branch.arms.as_slice() else { return None };
    let Pat::TupleStruct(some) = &success.pat else { return None };
    let Pat::Ident(receiver) = some.elems.first()? else { return None };
    let missing = match &failure.pat {
        Pat::Ident(name) => name.ident == "None" && name.subpat.is_none(),
        Pat::Path(path) => path.qself.is_none() && path.path.is_ident("None"),
        _ => false,
    };
    if !some.path.is_ident("Some") || some.elems.len() != 1
        || receiver.mutability.is_none() || receiver.by_ref.is_some() || receiver.subpat.is_some()
        || !missing || success.guard.is_some() || failure.guard.is_some()
        || !matches!(failure.body.as_ref(), Expr::Lit(literal) if matches!(&literal.lit, Lit::Bool(value) if !value.value()))
    {
        return None;
    }
    let admit = direct_call(&branch.expr, "region_admit")?;
    if admit.args.len() != 4 || text(&admit.args[0]).ok()? != domain || text(&admit.args[1]).ok()? != revision {
        return None;
    }
    let mapping = literal_mapping(&admit.args[3]).ok()?;
    let mut before = BTreeMap::new();
    record_snapshot(package, &admit.args[2], revision, "", &mut before, &|value| {
        i64_literal(value).map(|literal| json!(literal))
            .or_else(|| parameter(value).map(|name| json!({"parameter": name})))
    })?;

    let operation = match success.body.as_ref() {
        Expr::Block(block) => tail(&block.block)?,
        expression => expression,
    };
    let update = direct_call(operation, "region_update")?;
    if update.args.len() != 3 {
        return None;
    }
    let request = if inputs.is_empty() {
        i64_literal(&update.args[1])?;
        None
    } else {
        Some(parameter(&update.args[1])?)
    };
    let Expr::Reference(handle) = &update.args[0] else { return None };
    if handle.mutability.is_none() || !local(&handle.expr, &receiver.ident) {
        return None;
    }
    let Expr::Closure(edit) = &update.args[2] else { return None };
    let arguments = callback_arguments(edit, 2)?;
    let Expr::Block(edit) = edit.body.as_ref() else { return None };
    let (Stmt::Expr(Expr::Lit(result), None), writes) = edit.block.stmts.split_last()? else { return None };
    if writes.is_empty() || !matches!(&result.lit, Lit::Bool(value) if value.value()) {
        return None;
    }
    let mut after = before.clone();
    let mut arithmetic = Vec::new();
    for (index, statement) in writes.iter().enumerate() {
        let Stmt::Expr(Expr::Assign(write), Some(_)) = statement else { return None };
        let path = scalar_path(&write.left, arguments[0])?;
        let current = after.get_mut(&path)?;
        *current = match (&request, write.right.as_ref()) {
            (Some(name), value) if local(value, arguments[1]) => {
                json!({"parameter": name})
            }
            (Some(name), Expr::Binary(binary))
                if scalar_path(&binary.left, arguments[0]).as_deref() == Some(path.as_str())
                    && local(&binary.right, arguments[1]) =>
            {
                let operator = match binary.op {
                    BinOp::Add(_) => "add",
                    BinOp::Sub(_) => "sub",
                    _ => return None,
                };
                if current.get("operator").is_some() && current["base"].get("operator").is_some() {
                    return None;
                }
                let value = json!({
                    "operator": operator, "base": current.clone(), "parameter": name,
                });
                arithmetic.push(json!({"step": index + 1, "field": path, "value": value}));
                value
            }
            _ => json!(i64_literal(&write.right)?),
        };
    }
    let mut job = json!({
        "implementation_hash": implementation, "struct_impl_hash": revision,
        "contract_hash": domain, "role_mapping": mapping,
        "signature": domain_signature(package, domain).ok()?, "rules": rules,
        "before": before, "after": after,
    });
    let ranges: Vec<_> = inputs.iter().map(|(name, (low, high))| {
        json!({"parameter": name, "minimum": low, "maximum": high})
    }).collect();
    match ranges.as_slice() {
        [] => {}
        [range] => job["input_range"] = range.clone(),
        _ => job["input_ranges"] = Value::Array(ranges),
    }
    if !arithmetic.is_empty() {
        job["arithmetic"] = json!(arithmetic);
    }
    Some(job)
}
