//! Runtime admission, scoped reads and transactional edits of local managed records.

use super::{native_record, validation, Package, Result};
use llmlang_spg::structure::{CopyPolicy, Declaration, MemberType};
use proc_macro2::TokenStream;
use quote::quote;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use syn::ext::IdentExt;
use syn::visit_mut::{self, VisitMut};
use syn::{parse_quote, BinOp, Block, Expr, ExprCall, ExprClosure, Ident, Lit, Member, Pat, Stmt, UnOp};

pub(super) fn intrinsic(name: &str) -> bool {
    matches!(name, "region_admit" | "region_read" | "region_update")
}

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
        crate::__llmlang_region::admit(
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

fn read(region: &Expr, view: &Expr) -> Result<Expr> {
    let invalid = || validation("managed read requires an inline callback with a field projection");
    let Expr::Closure(closure) = view else {
        return Err(invalid());
    };
    let arguments = callback_arguments(closure, 1).ok_or_else(invalid)?;
    if !projection(&closure.body, arguments[0]) {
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

fn update(region: &Expr, input: &Expr, edit: &Expr) -> Result<Expr> {
    let invalid = || {
        validation(
        "managed update requires an exclusive local region and an inline edit with candidate field assignments and a Boolean decision",
    )
    };
    if !matches!(region, Expr::Reference(reference) if reference.mutability.is_some()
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
        ("region_read", [region, view]) => read(region, view),
        ("region_update", [region, input, edit]) => update(region, input, edit),
        _ => Err(validation(format!("wrong argument count for {name}"))),
    }
}
