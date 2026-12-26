//! Extract the closed constructor and mutation fragments for state verification.

use super::{native, native_record, obligations::ResolvedCall, validation, Package, Result};
use llmlang_spg::structure::{receiver_type, CopyPolicy, Declaration, MemberType, ReceiverMode};
use llmlang_spg::{structure_layout::ExactLayout, Graph};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{Expr, Lit, Member, Pat, Stmt, UnOp};

pub(super) type CallPins<'a> = BTreeSet<(&'a str, &'a str)>;

pub(super) enum Body {
    Construction(Value),
    Mutation(Value),
}

pub(super) struct ExactConstruction {
    pub expression: Expr,
    jobs: Vec<Value>,
}

impl ExactConstruction {
    pub(super) fn jobs(mut self, implementation: &str) -> Vec<Value> {
        for job in &mut self.jobs {
            job["implementation_hash"] = json!(implementation);
        }
        self.jobs
    }

    pub(super) fn observe(&mut self, call: &ResolvedCall, forwarded: &[ResolvedCall], read: &[String]) {
        for job in &mut self.jobs {
            record_exact_observation(job, call, forwarded, read, 2);
        }
    }

    pub(super) fn observe_after_i64_write(&mut self, call: &ResolvedCall, forwarded: &[ResolvedCall],
                                          read: &[String], write: &[String], value: &Expr) -> bool {
        if !exact_literal(value) {
            return false;
        }
        let Some(value) = literal("I64", value) else { return false };
        let mut checks = Vec::new();
        for initial in &self.jobs {
            let path: Vec<String> = serde_json::from_value(initial["construction"]["component_path"].clone())
                .expect("exact construction component path");
            let mut observed = initial.clone();
            record_exact_observation(&mut observed, call, forwarded, read, 4);
            if let Some(relative) = write.strip_prefix(path.as_slice()) {
                let rules = initial["rules"].as_array().expect("exact construction rules");
                observed["staged_write"] = json!({
                    "before": initial["construction"]["fields"], "writes": [write], "step": 3,
                    "callee_impl_hash": call.callee_impl_hash, "required_contract_hash": call.required_contract_hash,
                });
                let Some(field) = observed["construction"]["fields"].get_mut(relative.join(".")) else { return false };
                *field = value.clone();
                // The private observer is a projection, so the written value is also the operation exit state.
                let mutation_rules = rules.iter()
                    .filter(|rule| rule["check_boundary"] == "write" || rule["kind"] == "transition")
                    .collect::<Vec<_>>();
                if !mutation_rules.is_empty() {
                    let mut mutation = observed.clone();
                    mutation.as_object_mut().expect("exact check object").remove("observation");
                    mutation["rules"] = json!(mutation_rules);
                    checks.push(mutation);
                }
            }
            checks.push(observed);
        }
        self.jobs.extend(checks);
        true
    }

    pub(super) fn observe_after_parent_writes(
        &mut self, call: &ResolvedCall, forwarded: &[ResolvedCall], read: &[String],
        writes: [(&[String], &Expr); 2],
    ) -> bool {
        let [Some(first), Some(second)] = writes.map(|(_, value)| {
            exact_literal(value).then(|| literal("I64", value)).flatten()
        }) else { return false };
        let mut checks = Vec::new();
        for initial in &self.jobs {
            let path: Vec<String> = serde_json::from_value(initial["construction"]["component_path"].clone())
                .expect("exact construction component path");
            let rules = initial["rules"].as_array().expect("exact construction rules");
            let write_rules: Vec<_> = rules.iter().filter(|rule| rule["check_boundary"] == "write").collect();
            let exit_rules: Vec<_> = rules.iter().filter(|rule| {
                rule["check_boundary"] == "operation_exit" && rule["kind"] == "transition"
            }).collect();
            let mut current = initial.clone();
            record_exact_observation(&mut current, call, forwarded, read, 6);
            let mut affected = Vec::new();
            for (index, ((write, _), value)) in writes.into_iter().zip([&first, &second]).enumerate() {
                let Some(relative) = write.strip_prefix(path.as_slice()) else { continue };
                let before = current["construction"]["fields"].clone();
                let Some(field) = current["construction"]["fields"].get_mut(relative.join(".")) else { return false };
                *field = value.clone();
                affected.push(write);
                if !write_rules.is_empty() {
                    let mut mutation = current.clone();
                    mutation.as_object_mut().expect("exact check object").remove("observation");
                    mutation["rules"] = json!(write_rules);
                    mutation["staged_write"] = json!({
                        "before": before, "writes": [write], "step": index + 4,
                        "callee_impl_hash": call.callee_impl_hash, "required_contract_hash": call.required_contract_hash,
                    });
                    checks.push(mutation);
                }
            }
            if !affected.is_empty() {
                current["staged_write"] = json!({
                    "before": initial["construction"]["fields"], "writes": affected, "step": 5,
                    "callee_impl_hash": call.callee_impl_hash, "required_contract_hash": call.required_contract_hash,
                });
                if !exit_rules.is_empty() {
                    let mut exit = current.clone();
                    exit.as_object_mut().expect("exact check object").remove("observation");
                    exit["rules"] = json!(exit_rules);
                    checks.push(exit);
                }
            }
            checks.push(current);
        }
        self.jobs.extend(checks);
        true
    }
}

fn record_exact_observation(
    job: &mut Value, call: &ResolvedCall, forwarded: &[ResolvedCall], read: &[String], step: usize,
) {
    job["observation"] = json!({
        "callee_impl_hash": call.callee_impl_hash, "required_contract_hash": call.required_contract_hash,
        "reads": [read], "step": step,
    });
    // Staged write and transition checks also depend on the chain doing no writes.
    if !forwarded.is_empty() {
        job["observation_call_chain"] = json!(std::iter::once(call).chain(forwarded).collect::<Vec<_>>());
    }
}

/// Admit the same complete literal for lowering and for its construction proof.
pub(super) fn exact_construction(
    graph: &Graph, package: &Package, signature: &Value, block: &syn::Block,
) -> Result<Option<ExactConstruction>> {
    if !signature["parameters"].as_array().is_some_and(Vec::is_empty)
        || signature.get("callable_kind").is_some() || signature.get("type_parameters").is_some()
    {
        return Ok(None);
    }
    let Some(pin) = signature["result"]["type_hash"].as_str() else { return Ok(None) };
    let [Stmt::Expr(Expr::Struct(source), None)] = block.stmts.as_slice() else { return Ok(None) };
    exact_literal_construction(graph, package, pin, source)
}

pub(super) fn exact_literal_construction(
    graph: &Graph, package: &Package, pin: &str, source: &syn::ExprStruct,
) -> Result<Option<ExactConstruction>> {
    let Some((_, root_layout)) = graph.exact_structure_type(pin) else { return Ok(None) };
    let mut model = ExactLiteralModel { graph, package, root: root_layout, root_type_hash: pin, jobs: Vec::new() };
    let Some((expression, _)) = model.record(pin, source, &[])? else { return Ok(None) };
    Ok((!model.jobs.is_empty()).then_some(ExactConstruction { expression, jobs: model.jobs }))
}

type LiteralFields = BTreeMap<String, Value>;

struct ExactLiteralModel<'a> {
    graph: &'a Graph,
    package: &'a Package,
    root: &'a ExactLayout,
    root_type_hash: &'a str,
    jobs: Vec<Value>,
}

impl ExactLiteralModel<'_> {
    fn record(&mut self, pin: &str, source: &syn::ExprStruct, path: &[String]) -> Result<Option<(Expr, LiteralFields)>> {
        if source.qself.is_some() || source.rest.is_some() || !source.attrs.is_empty()
            || native_record::exact_path(&source.path).as_deref() != Some(pin)
        {
            return Ok(None);
        }
        let graph = self.graph;
        let Some((record, layout)) = graph.exact_structure_type(pin) else { return Ok(None) };
        let declaration: Declaration = serde_json::from_value(record.canonical_declaration.clone())?;
        if declaration.copy_policy != CopyPolicy::Copyable || declaration.cleanup.is_some()
            || declaration.resource.is_some() || declaration.variants.is_some()
        {
            return Ok(None);
        }
        let mut initializers = BTreeMap::new();
        for field in &source.fields {
            let Member::Named(name) = &field.member else { return Ok(None) };
            if field.colon_token.is_none() || !field.attrs.is_empty()
                || initializers.insert(name.to_string(), &field.expr).is_some()
            {
                return Ok(None);
            }
        }
        let members = declaration.parents.iter().map(|parent| {
            (&parent.name, MemberType::Structure { struct_impl_hash: parent.struct_impl_hash.clone() })
        }).chain(declaration.fields.iter().map(|field| (&field.name, field.kind.clone())));
        let mut values = Vec::new();
        let mut fields = BTreeMap::new();
        for (name, kind) in members {
            let Some(expression) = initializers.remove(name) else { return Ok(None) };
            match kind {
                MemberType::Scalar(kind) if supported_scalar(&kind) && exact_literal(expression) => {
                    let Some(value) = literal(&kind, expression) else { return Ok(None) };
                    fields.insert(name.clone(), value);
                    values.push(expression.clone());
                }
                MemberType::Structure { .. } => {
                    let Expr::Struct(child) = expression else { return Ok(None) };
                    let Some(nested) = layout.nested_layout_hash(name)
                        .and_then(|pin| graph.exact_structure_layout(pin)) else { return Ok(None) };
                    let mut child_path = path.to_vec();
                    child_path.push(name.clone());
                    let Some((value, nested_fields)) = self.record(&nested.type_hash().map_err(validation)?, child, &child_path)?
                    else { return Ok(None) };
                    values.push(value);
                    fields.extend(nested_fields.into_iter().map(|(field, value)| (format!("{name}.{field}"), value)));
                }
                _ => return Ok(None),
            }
        }
        if !initializers.is_empty() {
            return Ok(None);
        }
        if let Some(contract) = &record.contract_hash {
            let rules = self.package.tables["contract_rules"].values()
                .filter(|rule| rule["contract_hash"] == contract.as_str()).collect::<Vec<_>>();
            if !rules.iter().any(|rule| rule["kind"] == "invariant")
                || rules.iter().any(|rule| !matches!(rule["check_boundary"].as_str(), Some("write" | "operation_exit")))
            {
                return Ok(None);
            }
            self.jobs.push(json!({
                "struct_impl_hash": layout.declaration_hash(), "type_hash": pin, "layout_hash": layout.layout_hash(),
                "root_type_hash": self.root_type_hash, "root_layout_hash": self.root.layout_hash(),
                "contract_hash": contract, "rules": rules,
                "signature": self.package.tables["contracts"][contract]["state_signature"],
                "construction": {"fields": fields, "field_arguments": {}, "parameters": {},
                                 "component_path": path, "root_struct_impl_hash": self.root.declaration_hash()},
            }));
        }
        let symbol = native_record::symbol(pin);
        Ok(Some((syn::parse_quote!(#symbol::__llmlang_new(#(#values),*)), fields)))
    }
}

fn exact_literal(expression: &Expr) -> bool {
    match expression {
        Expr::Lit(atom) => atom.attrs.is_empty(),
        Expr::Paren(group) => group.attrs.is_empty() && exact_literal(&group.expr),
        Expr::Unary(negative) => negative.attrs.is_empty() && matches!(negative.op, UnOp::Neg(_))
            && matches!(negative.expr.as_ref(), Expr::Lit(atom) if atom.attrs.is_empty()),
        _ => false,
    }
}

pub(super) fn extract(
    package: &Package,
    implementation: &str,
    checks: &[Value],
    pins: Option<&CallPins<'_>>,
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
    if row["named_text"]["record_constructor_type_hash"].is_string() {
        if signature["result"]["struct_impl_hash"] != hash
            || !checks.iter().all(|c| c["rule_kind"] == "invariant")
        {
            return Ok(None);
        }
        // This replays the exact layout and every initializer against the
        // declaration, and compares the named projection to stored bytes.
        super::structural_result::checked_row(package, row)?
            .ok_or_else(||validation("missing checked constructor"))?;
        let ast: llmlang_spg::canonical_ast::AstEnvelope = serde_json::from_value(row["canonical_body"].clone())?;
        let parameters = signature["parameters"].as_array().ok_or_else(||validation("missing constructor parameters"))?;
        let mut expanded = ast;
        llmlang_spg::structure_layout::static_helper::expand(&mut expanded, &package.tables).map_err(validation)?;
        return Ok(unified_construction(&expanded.body, parameters).map(Body::Construction));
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
        (statements, parameters)
            if signature["result"]["struct_impl_hash"] == hash
                && checks.iter().any(|check| check["rule_kind"] == "invariant") =>
        {
            Ok(construction(statements, hash, &declaration, parameters).map(Body::Construction))
        }
        (statements, [receiver, parameters @ ..])
            if !statements.is_empty()
                && signature["result"] == "Unit"
                && receiver["name"] == "self"
                && receiver_type(&receiver["type"]) == Some((hash, ReceiverMode::Exclusive)) =>
        {
            let resolve_call =
                |call: &syn::ExprCall| state_call(package, call, hash, &declaration, pins?);
            Ok(mutation_with_field_aliases(statements, &declaration, parameters, resolve_call).map(Body::Mutation))
        }
        (_, [_]) if checks.iter().any(|check| check["rule_kind"] == "invariant") => {
            let Some(field) = shared_projection(package, row, &signature, hash, &declaration) else {
                return Ok(None);
            };
            Ok(Some(Body::Mutation(json!({
                "parameters": {},
                "steps": [{"observe": {"reads": [[field]]}}]
            }))))
        }
        _ => Ok(None),
    }
}

/// Extract exact invariant jobs for every instance in a closed composed literal.
pub(super) fn composed_construction(
    package: &Package,
    implementation: &str,
    checks: &[Value],
    rules_by_contract: &BTreeMap<&str, Vec<&Value>>,
) -> Result<Option<Vec<Value>>> {
    if checks.iter().any(|check| {
        !matches!(check["rule_kind"].as_str(), Some("invariant" | "transition"))
            || !matches!(check["check_boundary"].as_str(), Some("write" | "operation_exit"))
    }) {
        return Ok(None);
    }
    let row = &package.tables["functions"][implementation];
    let signature = package.function_signature(row).map_err(validation)?.typed;
    let Some(root) = signature["result"]["struct_impl_hash"].as_str() else { return Ok(None) };
    if signature.get("callable_kind").is_some() || signature.get("type_parameters").is_some()
        || !signature["parameters"].as_array().is_some_and(Vec::is_empty)
    {
        return Ok(None);
    }
    let declaration = native_record::declaration(package, root)?;
    let composed = !declaration.parents.is_empty() || declaration.fields.iter()
        .any(|field| matches!(field.kind, MemberType::Structure { .. }));
    if !composed {
        return Ok(None);
    }
    let Some(body) = row["canonical_body"].as_str().and_then(|source| syn::parse_str::<syn::Block>(source).ok())
    else { return Ok(None) };
    let [Stmt::Expr(expression @ Expr::Struct(_), None)] = body.stmts.as_slice() else { return Ok(None) };
    let mut fields = BTreeMap::new();
    if super::native_region::literal_snapshot(package, expression, root, "", &mut fields).is_none() {
        return Ok(None);
    }

    let mut jobs = Vec::new();
    let mut pending = vec![(Vec::<String>::new(), root.to_owned())];
    while let Some((path, revision)) = pending.pop() {
        let declaration = native_record::declaration(package, &revision)?;
        if declaration.copy_policy != CopyPolicy::Copyable || declaration.cleanup.is_some() {
            return Ok(None);
        }
        if let Some(contract) = declaration.contract_hash.as_deref() {
            let Some(rules) = rules_by_contract.get(contract) else { return Ok(None) };
            if rules.iter().any(|rule| rule["kind"] == "invariant") {
                let prefix = if path.is_empty() { String::new() } else { format!("{}.", path.join(".")) };
                let relative = fields.iter()
                    .filter_map(|(name, value)| name.strip_prefix(&prefix).map(|name| (name, value)))
                    .collect::<BTreeMap<_, _>>();
                jobs.push(json!({
                    "implementation_hash": implementation, "struct_impl_hash": revision,
                    "contract_hash": contract, "rules": rules,
                    "signature": package.tables["contracts"][contract]["state_signature"],
                    "construction": {"fields": relative, "field_arguments": {}, "parameters": {},
                                     "component_path": path, "root_struct_impl_hash": root},
                }));
            }
        }
        push_component_paths(&mut pending, path, declaration);
    }
    Ok((!jobs.is_empty()).then_some(jobs))
}

/// Model literal writes to nested I64 fields, with a borrow allowed for one write.
pub(super) fn composed_mutation(
    package: &Package,
    implementation: &str,
    checks: &[Value],
    rules_by_contract: &BTreeMap<&str, Vec<&Value>>,
    pins: Option<&CallPins<'_>>,
) -> Result<Option<Value>> {
    if checks.iter().any(|check| {
        !matches!(check["rule_kind"].as_str(), Some("invariant" | "transition"))
            || !matches!(check["check_boundary"].as_str(), Some("write" | "operation_exit"))
    }) {
        return Ok(None);
    }
    let row = &package.tables["functions"][implementation];
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if signature["result"] != "Unit"
        || signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
    {
        return Ok(None);
    }
    let Some([receiver]) = signature["parameters"].as_array().map(Vec::as_slice) else { return Ok(None) };
    let Some((root, ReceiverMode::Exclusive)) = receiver_type(&receiver["type"]) else { return Ok(None) };
    if receiver["name"] != "self" {
        return Ok(None);
    }
    let Some(body) = row["canonical_body"].as_str().and_then(|source| syn::parse_str::<syn::Block>(source).ok())
    else { return Ok(None) };
    if let Some((index, call)) = body.stmts.iter().enumerate().find_map(|(index, statement)| {
        match statement {
            Stmt::Expr(Expr::Call(call), _) => Some((index, call)),
            _ => None,
        }
    }) {
        let Some(pins) = pins else { return Ok(None) };
        if native::requires_unsafe_call(&package.manifest.language_version, &signature, row) {
            return Ok(None);
        }
        let surrounding = (&body.stmts[..index], &body.stmts[index + 1..]);
        if matches!(call.args.iter().nth(2), Some(Expr::Reference(argument)) if argument.mutability.is_none()) {
            return composed_staged_observations(package, implementation, root, &body.stmts, pins, rules_by_contract);
        }
        return composed_exclusive_call(package, implementation, root, call, pins, rules_by_contract, surrounding);
    }
    let (assignments, disjoint_parent_writes) = if let Some(assignments) = disjoint_parent_assignments(&body.stmts) {
        (Vec::from(assignments), true)
    } else if let Some(assignments) = composed_assignments(&body.stmts) {
        (assignments, false)
    } else {
        return Ok(None);
    };
    let mut writes = Vec::new();
    let mut paths: Vec<Vec<String>> = Vec::new();
    for (place, rhs) in assignments {
        let Some(path) = composed_write_path(package, root, place, disjoint_parent_writes)? else { return Ok(None) };
        if let Some(first) = paths.first() {
            let compatible = if disjoint_parent_writes {
                first[0] != path[0]
            } else {
                first[..first.len() - 1] == path[..path.len() - 1]
            };
            if !compatible {
                return Ok(None);
            }
        }
        let Some(value) = literal("I64", rhs) else { return Ok(None) };
        writes.push(json!({"path": path, "value": value}));
        paths.push(path);
    }
    let paths = paths.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let Some(scopes) = composed_invariant_scopes(package, root, rules_by_contract, &paths)? else { return Ok(None) };
    let mut mutation = json!({"scopes": scopes, "writes": writes});
    if disjoint_parent_writes {
        mutation["disjoint_parent_writes"] = json!(true);
    }
    Ok(Some(json!({
        "implementation_hash": implementation, "struct_impl_hash": root,
        "signature": {"roles": []}, "composed_mutation": mutation,
    })))
}

/// Replay one exact call and direct literal writes to the same component around it.
fn composed_exclusive_call(
    package: &Package,
    implementation: &str,
    root: &str,
    call: &syn::ExprCall,
    pins: &CallPins<'_>,
    rules_by_contract: &BTreeMap<&str, Vec<&Value>>,
    (before, after): (&[Stmt], &[Stmt]),
) -> Result<Option<Value>> {
    let Some(pin) = exact_state_call(call, pins) else { return Ok(None) };
    let (before, argument) = match (before, after, &call.args[2]) {
        (_, _, Expr::Reference(argument)) => (before, argument),
        ([Stmt::Local(local)], [], argument) if local.attrs.is_empty() => {
            let Some(reference) = local_call_reference(local, argument) else { return Ok(None) };
            // A direct loan consumed by the sole call adds no state write.
            (&[][..], reference)
        }
        _ => return Ok(None),
    };
    if argument.mutability.is_none() {
        return Ok(None);
    }
    let Some(path) = receiver_path(&argument.expr) else { return Ok(None) };
    let Some(component) = projected_component(package, root, &path)? else { return Ok(None) };
    let Some(callee) = package.tables["functions"].get(&pin.callee_impl_hash) else { return Ok(None) };
    let signature = package.function_signature(callee).map_err(validation)?.typed;
    let Some(assignments) = exclusive_assignments(package, callee, &signature, &component.revision, &component.declaration)
    else { return Ok(None) };
    let staged_writes = |statements: &[Stmt]| -> Result<Option<Vec<Value>>> {
        let mut writes = Vec::new();
        for statement in statements {
            let Stmt::Expr(Expr::Assign(write), _) = statement else { return Ok(None) };
            let Some(write_path) = composed_write_path(package, root, &write.left, false)? else { return Ok(None) };
            let Some(value) = literal("I64", &write.right) else { return Ok(None) };
            if write_path[..write_path.len() - 1] != path {
                return Ok(None);
            }
            writes.push(json!({"path": write_path, "value": value}));
        }
        Ok(Some(writes))
    };
    let Some(mut writes) = staged_writes(before)? else { return Ok(None) };
    let start = writes.len();
    for assignment in assignments {
        let Some([field]) = assignment["write"].as_array().map(Vec::as_slice) else { return Ok(None) };
        let Some(field) = field.as_str() else { return Ok(None) };
        let Some(value) = assignment["value"].get("literal") else { return Ok(None) };
        if field_kind(&component.declaration, field) != Some("I64") {
            return Ok(None);
        }
        let mut write_path = path.clone();
        write_path.push(field.into());
        writes.push(json!({"path": write_path, "value": value}));
    }
    let end = writes.len();
    let Some(after) = staged_writes(after)? else { return Ok(None) };
    writes.extend(after);
    let Some(scopes) = composed_invariant_scopes(package, root, rules_by_contract, &[&path])? else { return Ok(None) };
    if !static_scopes(package, &scopes) {
        return Ok(None);
    }
    let mut call = json!({
        "callee_impl_hash": pin.callee_impl_hash, "required_contract_hash": pin.required_contract_hash,
        "component_projection": component.pins,
    });
    if start != 0 || end != writes.len() {
        call["write_range"] = json!({"start": start, "end": end, "component_path": path});
    }
    Ok(Some(json!({
        "implementation_hash": implementation, "struct_impl_hash": root,
        "signature": {"roles": []},
        "composed_mutation": {"scopes": scopes, "writes": writes, "exclusive_call": call},
    })))
}

/// Model one scalar observation through a shared projection of the receiver.
pub(super) fn composed_observation(
    package: &Package,
    implementation: &str,
    checks: &[Value],
    rules_by_contract: &BTreeMap<&str, Vec<&Value>>,
    pins: Option<&CallPins<'_>>,
) -> Result<Option<Value>> {
    let Some(pins) = pins else { return Ok(None) };
    if checks.iter().any(|check| {
        check["rule_kind"] != "invariant"
            || !matches!(check["check_boundary"].as_str(), Some("write" | "operation_exit"))
    }) {
        return Ok(None);
    }
    let row = &package.tables["functions"][implementation];
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if signature["result"] != "I64"
        || signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || native::requires_unsafe_call(&package.manifest.language_version, &signature, row)
    {
        return Ok(None);
    }
    let Some([receiver]) = signature["parameters"].as_array().map(Vec::as_slice) else { return Ok(None) };
    let Some((root, ReceiverMode::Shared)) = receiver_type(&receiver["type"]) else { return Ok(None) };
    if receiver["name"] != "self" {
        return Ok(None);
    }
    let Some(body) = row["canonical_body"].as_str().and_then(|source| syn::parse_str::<syn::Block>(source).ok())
    else { return Ok(None) };
    let Some((call, place)) = composed_observer_call(&body.stmts) else { return Ok(None) };
    let Some((_, observation)) = projected_observation(package, root, call, place, pins)? else { return Ok(None) };
    let Some(scopes) = composed_invariant_scopes(package, root, rules_by_contract, &[])? else { return Ok(None) };
    if !static_scopes(package, &scopes) {
        return Ok(None);
    }
    Ok(Some(json!({
        "implementation_hash": implementation, "struct_impl_hash": root,
        "signature": {"roles": []},
        "composed_mutation": {"scopes": scopes, "observe": observation},
    })))
}

/// Model direct shared reads interleaved with literal writes to one nested component.
fn composed_staged_observations(
    package: &Package,
    implementation: &str,
    root: &str,
    statements: &[Stmt],
    pins: &CallPins<'_>,
    rules_by_contract: &BTreeMap<&str, Vec<&Value>>,
) -> Result<Option<Value>> {
    if !matches!(statements.last(), Some(Stmt::Expr(Expr::Assign(_), Some(_)))) {
        return Ok(None);
    }
    let mut component = None;
    let mut writes = Vec::new();
    let mut observations = Vec::new();
    for statement in statements {
        match statement {
            Stmt::Expr(Expr::Assign(write), Some(_))
                if write.attrs.is_empty() && exact_literal(&write.right) =>
            {
                let Some(path) = composed_write_path(package, root, &write.left, false)? else { return Ok(None) };
                let members = &path[..path.len() - 1];
                if component.get_or_insert_with(|| members.to_vec()).as_slice() != members {
                    return Ok(None);
                }
                let Some(value) = literal("I64", &write.right) else { return Ok(None) };
                writes.push(json!({"path": path, "value": value}));
            }
            Stmt::Expr(Expr::Call(call), Some(_)) if call.attrs.is_empty() => {
                let Some(Expr::Reference(argument)) = call.args.iter().nth(2) else { return Ok(None) };
                if argument.mutability.is_some() || !argument.attrs.is_empty() {
                    return Ok(None);
                }
                let Some((path, mut observation)) =
                    projected_observation(package, root, call, &argument.expr, pins)? else { return Ok(None) };
                let Some(staged) = component.as_deref() else { return Ok(None) };
                // Admit an exact sibling projection without dropping any invariant
                // checks at the call. Ancestor and descendant borrows remain outside
                // this fragment.
                if staged != path.as_slice() && (staged.starts_with(&path) || path.starts_with(staged)) {
                    return Ok(None);
                }
                observation["after_write"] = json!(writes.len());
                observations.push(observation);
            }
            _ => return Ok(None),
        }
    }
    let Some(component) = component.filter(|_| !observations.is_empty()) else { return Ok(None) };
    let Some(scopes) = composed_invariant_scopes(package, root, rules_by_contract, &[&component])?
    else { return Ok(None) };
    if !static_scopes(package, &scopes) {
        return Ok(None);
    }
    Ok(Some(json!({
        "implementation_hash": implementation, "struct_impl_hash": root,
        "signature": {"roles": []},
        "composed_mutation": {"scopes": scopes, "writes": writes, "observations": observations},
    })))
}

fn projected_observation(
    package: &Package,
    root: &str,
    call: &syn::ExprCall,
    place: &Expr,
    pins: &CallPins<'_>,
) -> Result<Option<(Vec<String>, Value)>> {
    let Some(pin) = exact_state_call(call, pins) else { return Ok(None) };
    let Some(path) = receiver_path(place) else { return Ok(None) };
    let Some(component) = projected_component(package, root, &path)? else { return Ok(None) };
    let declaration = &component.declaration;
    let Some(callee) = package.tables["functions"].get(&pin.callee_impl_hash) else { return Ok(None) };
    let callee_signature = package.function_signature(callee).map_err(validation)?.typed;
    if callee_signature["result"] != "I64"
        || !declaration.parents.is_empty()
        || declaration.fields.iter().any(|field| {
            !matches!(&field.kind, MemberType::Scalar(kind) if supported_scalar(kind))
        })
    {
        return Ok(None);
    }
    let Some(field) = shared_projection(
        package, callee, &callee_signature, &component.revision, declaration,
    ) else { return Ok(None) };
    let mut read_path = path.clone();
    read_path.push(field);
    let mut observation = json!({
        "reads": [read_path], "callee_impl_hash": pin.callee_impl_hash,
        "required_contract_hash": pin.required_contract_hash,
    });
    let projection_key = if component.only_parents { "parent_projection" } else { "component_projection" };
    observation[projection_key] = json!(component.pins);
    Ok(Some((path, observation)))
}

fn exact_state_call(call: &syn::ExprCall, pins: &CallPins<'_>) -> Option<ResolvedCall> {
    let Expr::Path(function) = call.func.as_ref() else { return None };
    if function.qself.is_some() || !function.path.is_ident("call") || call.args.len() != 3 {
        return None;
    }
    let pin = native::direct_pin(call).ok()?;
    pins.contains(&(pin.callee_impl_hash.as_str(), pin.required_contract_hash.as_str())).then_some(pin)
}

struct ProjectedComponent {
    revision: String,
    declaration: Declaration,
    pins: Vec<Value>,
    only_parents: bool,
}

fn projected_component(package: &Package, root: &str, path: &[String]) -> Result<Option<ProjectedComponent>> {
    let mut revision = root.to_owned();
    let mut declaration = native_record::declaration(package, root)?;
    let mut pins = Vec::new();
    let mut only_parents = true;
    for member in path {
        let Some(MemberType::Structure { struct_impl_hash }) = native_record::member_type(&declaration, member) else {
            return Ok(None);
        };
        only_parents &= declaration.parents.iter().any(|parent| &parent.name == member);
        revision = struct_impl_hash;
        declaration = native_record::declaration(package, &revision)?;
        pins.push(json!({"name": member, "struct_impl_hash": revision}));
    }
    Ok(Some(ProjectedComponent { revision, declaration, pins, only_parents }))
}

fn static_scopes(package: &Package, scopes: &[Value]) -> bool {
    scopes.iter().all(|scope| {
        let contract = scope["contract_hash"].as_str().expect("exact state contract pin");
        package.tables["contracts"][contract]["state_signature"]["compatibility"] == "static"
    })
}

/// Recognize a direct borrow or a single shared loan used as the call argument.
fn composed_observer_call(statements: &[Stmt]) -> Option<(&syn::ExprCall, &Expr)> {
    let (call, reference) = match statements {
        [Stmt::Expr(Expr::Call(call), None)] => {
            let Expr::Reference(reference) = call.args.iter().nth(2)? else { return None };
            (call, reference)
        }
        [Stmt::Local(local), Stmt::Expr(Expr::Call(call), None)] => {
            (call, local_call_reference(local, call.args.iter().nth(2)?)?)
        }
        _ => return None,
    };
    reference.mutability.is_none().then_some((call, reference.expr.as_ref()))
}

fn local_call_reference<'a>(local: &'a syn::Local, argument: &Expr) -> Option<&'a syn::ExprReference> {
    let Pat::Ident(alias) = &local.pat else { return None };
    let initializer = local.init.as_ref()?;
    if alias.ident == "self" || alias.by_ref.is_some() || alias.mutability.is_some()
        || alias.subpat.is_some() || initializer.diverge.is_some()
        || scalar_name(argument)? != alias.ident.to_string()
    {
        return None;
    }
    let Expr::Reference(reference) = initializer.expr.as_ref() else { return None };
    Some(reference)
}

fn composed_invariant_scopes(
    package: &Package,
    root: &str,
    rules_by_contract: &BTreeMap<&str, Vec<&Value>>,
    write_paths: &[&[String]],
) -> Result<Option<Vec<Value>>> {
    let mut scopes = Vec::new();
    let mut pending = vec![(Vec::<String>::new(), root.to_owned())];
    while let Some((path, revision)) = pending.pop() {
        let declaration = native_record::declaration(package, &revision)?;
        if declaration.copy_policy != CopyPolicy::Copyable || declaration.cleanup.is_some() {
            return Ok(None);
        }
        if let Some(contract) = declaration.contract_hash.as_deref() {
            let Some(rules) = rules_by_contract.get(contract) else { return Ok(None) };
            if !write_paths.is_empty() && !write_paths.iter().any(|write_path| write_path.starts_with(&path))
                && rules.iter().any(|rule| rule["kind"] == "transition")
            {
                return Ok(None);
            }
            scopes.push(json!({
                "component_path": path, "struct_impl_hash": revision,
                "contract_hash": contract, "rules": rules,
            }));
        }
        push_component_paths(&mut pending, path, declaration);
    }
    Ok(Some(scopes))
}

fn composed_assignments(statements: &[Stmt]) -> Option<Vec<(&Expr, &Expr)>> {
    let (loan, assignments) = match statements {
        [Stmt::Local(local), assignments @ ..] => (Some(local), assignments),
        assignments => (None, assignments),
    };
    if !(1..=2).contains(&assignments.len()) {
        return None;
    }
    let borrowed = match loan {
        Some(local) => Some(composed_scalar_loan(local)?),
        None => None,
    };
    assignments.iter().map(|statement| {
        let Stmt::Expr(Expr::Assign(write), _) = statement else { return None };
        let place = match &borrowed {
            Some((binding, place)) if &dereference(&write.left)? == binding => *place,
            Some(_) => return None,
            None => write.left.as_ref(),
        };
        Some((place, write.right.as_ref()))
    }).collect()
}

fn composed_scalar_loan(local: &syn::Local) -> Option<(String, &Expr)> {
    let Pat::Ident(binding) = &local.pat else { return None };
    let initializer = local.init.as_ref()?;
    let Expr::Reference(reference) = initializer.expr.as_ref() else { return None };
    if !local.attrs.is_empty() || !binding.attrs.is_empty() || !reference.attrs.is_empty()
        || binding.ident == "self" || binding.by_ref.is_some() || binding.mutability.is_some()
        || binding.subpat.is_some() || initializer.diverge.is_some() || reference.mutability.is_none()
    {
        return None;
    }
    Some((binding.ident.to_string(), reference.expr.as_ref()))
}

/// Both scalar loans are live before either write. Each must be used once.
fn disjoint_parent_assignments(statements: &[Stmt]) -> Option<[(&Expr, &Expr); 2]> {
    let [Stmt::Local(one), Stmt::Local(two), Stmt::Expr(Expr::Assign(first), _),
         Stmt::Expr(Expr::Assign(second), _)] = statements else { return None };
    let (one, one_place) = composed_scalar_loan(one)?;
    let (two, two_place) = composed_scalar_loan(two)?;
    let first_alias = dereference(&first.left)?;
    let second_alias = dereference(&second.left)?;
    if one == two || !first.attrs.is_empty() || !second.attrs.is_empty() {
        return None;
    }
    let (first_place, second_place) = if first_alias == one && second_alias == two {
        (one_place, two_place)
    } else if first_alias == two && second_alias == one {
        (two_place, one_place)
    } else {
        return None;
    };
    Some([(first_place, &first.right), (second_place, &second.right)])
}

fn composed_write_path(package: &Package, root: &str, expression: &Expr, parents_only: bool)
    -> Result<Option<Vec<String>>>
{
    let Some(path) = receiver_path(expression) else { return Ok(None) };
    if path.len() < 2 {
        return Ok(None);
    }
    let (field, components) = path.split_last().expect("field path length checked");
    let mut declaration = native_record::declaration(package, root)?;
    for component in components {
        if parents_only && !declaration.parents.iter().any(|parent| &parent.name == component) {
            return Ok(None);
        }
        let Some(MemberType::Structure { struct_impl_hash }) = native_record::member_type(&declaration, component) else {
            return Ok(None);
        };
        declaration = native_record::declaration(package, &struct_impl_hash)?;
    }
    Ok((field_kind(&declaration, field) == Some("I64")).then_some(path))
}

fn receiver_path(expression: &Expr) -> Option<Vec<String>> {
    let mut base = expression;
    let mut path = Vec::new();
    while let Expr::Field(field) = base {
        if !field.attrs.is_empty() {
            return None;
        }
        let Member::Named(name) = &field.member else { return None };
        path.push(name.to_string());
        base = &field.base;
    }
    if path.is_empty()
        || !matches!(base, Expr::Path(receiver)
            if receiver.attrs.is_empty() && receiver.qself.is_none() && receiver.path.is_ident("self"))
    {
        return None;
    }
    path.reverse();
    Some(path)
}

fn push_component_paths(
    pending: &mut Vec<(Vec<String>, String)>,
    path: Vec<String>,
    declaration: Declaration,
) {
    let children = declaration.parents.into_iter().map(|parent| (parent.name, parent.struct_impl_hash))
        .chain(declaration.fields.into_iter().filter_map(|field| match field.kind {
            MemberType::Structure { struct_impl_hash } => Some((field.name, struct_impl_hash)),
            _ => None,
        }));
    for (alias, child) in children {
        let mut child_path = path.clone();
        child_path.push(alias);
        pending.push((child_path, child));
    }
}

#[derive(Clone)]
enum InitialValue {
    Literal(Value),
    Parameter(String),
}

/// Project the replayed typed record AST into the same construction job as
/// historical source. Track each scalar copy back to a literal or original
/// parameter. Repeated reads of one argument share a single solver symbol.
pub(super) fn unified_construction(
    body: &llmlang_spg::canonical_ast::ScalarBody,
    parameters: &[Value],
) -> Option<Value> {
    use llmlang_spg::canonical_ast::{BodyType, Expression as E, Statement as S};
    let parameters_by_name = scalar_parameters(parameters)?;
    if super::record_values::extended(body) {
        let names = parameters.iter().map(|p| p["name"].as_str()).collect::<Option<Vec<_>>>()?;
        return Some(json!({"parameters":parameters_by_name, "fields":{}, "field_arguments":{},
            "record_expression":body, "ordered_inputs":names}));
    }
    let mut bindings = parameters
        .iter()
        .map(|p| Some(InitialValue::Parameter(p["name"].as_str()?.to_owned())))
        .collect::<Option<Vec<_>>>()?;
    let scalar = |expr: &E, bindings: &[InitialValue]| -> Option<InitialValue> {
        Some(match expr {
            E::Binding { id } => bindings.get(*id as usize)?.clone(),
            E::Bool { value } => InitialValue::Literal(json!(value)),
            E::I64 { value } => InitialValue::Literal(json!(value)),
            E::Integer { value, .. } => InitialValue::Literal(serde_json::from_str(value).ok()?),
            E::CheckedArithmetic { .. } | E::IntegerConversion { .. } if parameters.is_empty() => {
                if let Some((_, n)) = llmlang_spg::structure_layout::closed_signed(expr) {
                    InitialValue::Literal(json!(n))
                } else {
                    let (_, n) = llmlang_spg::structure_layout::closed_unsigned(expr)?;
                    InitialValue::Literal(json!(n))
                }
            }
            _ => return None,
        })
    };
    let (prefix, fields) = match body.statements.as_slice() {
        [prefix @ .., S::Return {
            value: E::RecordLiteral { fields, .. },
        }] => (prefix, fields),
        [prefix @ .., S::Let {
            id,
            initializer: E::RecordLiteral { fields, .. },
            ..
        }, S::Return {
            value: E::Binding { id: result },
        }] if id == result => (prefix, fields),
        _ => return None,
    };
    for step in prefix {
        let S::Let {
            id,
            ty: BodyType::Scalar(_),
            initializer,
        } = step
        else {
            return None;
        };
        if *id as usize != bindings.len() {
            return None;
        }
        bindings.push(scalar(initializer, &bindings)?);
    }
    let mut literals = BTreeMap::new();
    let mut arguments = BTreeMap::new();
    for field in fields {
        match scalar(&field.value, &bindings)? {
            InitialValue::Literal(value) => {
                literals.insert(&field.name, value);
            }
            InitialValue::Parameter(name) => {
                arguments.insert(&field.name, name);
            }
        }
    }
    Some(json!({"fields":literals,"field_arguments":arguments,"parameters":parameters_by_name}))
}

fn construction(
    statements: &[Stmt],
    hash: &str,
    declaration: &Declaration,
    parameters: &[Value],
) -> Option<Value> {
    let (Stmt::Expr(Expr::Struct(record), None), bindings) = statements.split_last()? else {
        return None;
    };
    if record.qself.is_some()
        || record.rest.is_some()
        || !record.attrs.is_empty()
        || native_record::exact_path(&record.path).as_deref() != Some(hash)
        || record.fields.len() != declaration.fields.len()
    {
        return None;
    }
    let parameters = scalar_parameters(parameters)?;
    // A local copies a resolved scalar. Keep its original parameter or literal
    // so the solver checks the constructed state without assuming an entry invariant.
    let mut locals = BTreeMap::new();
    for statement in bindings {
        let Stmt::Local(local) = statement else { return None };
        let Pat::Ident(binding) = &local.pat else { return None };
        let initializer = local.init.as_ref()?;
        let name = binding.ident.to_string();
        if !local.attrs.is_empty() || !binding.attrs.is_empty()
            || binding.by_ref.is_some() || binding.mutability.is_some() || binding.subpat.is_some()
            || initializer.diverge.is_some() || name.starts_with("r#")
            || parameters.contains_key(name.as_str()) || locals.contains_key(&name)
        {
            return None;
        }
        let value = construction_value(&initializer.expr, None, &parameters, &locals)?;
        locals.insert(name, value);
    }
    let mut fields = BTreeMap::new();
    let mut arguments = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for field in &record.fields {
        let Member::Named(name) = &field.member else {
            return None;
        };
        let name = name.to_string();
        let kind = field_kind(declaration, &name)?;
        if !field.attrs.is_empty() || !seen.insert(name.clone()) {
            return None;
        }
        match construction_value(&field.expr, Some(kind), &parameters, &locals)?.1 {
            InitialValue::Literal(value) => fields.insert(name, value),
            InitialValue::Parameter(parameter) => arguments.insert(name, json!(parameter)),
        };
    }
    Some(json!({"fields": fields, "field_arguments": arguments, "parameters": parameters}))
}

fn construction_value<'a>(
    expression: &Expr,
    expected: Option<&'a str>,
    parameters: &BTreeMap<&str, &'a str>,
    locals: &BTreeMap<String, (&'a str, InitialValue)>,
) -> Option<(&'a str, InitialValue)> {
    let resolved = match expression {
        Expr::Path(path) if path.attrs.is_empty() => {
            let name = scalar_name(expression)?;
            if let Some(value) = locals.get(&name) {
                value.clone()
            } else {
                (*parameters.get(name.as_str())?, InitialValue::Parameter(name))
            }
        }
        Expr::Paren(group) if group.attrs.is_empty() => {
            return construction_value(&group.expr, expected, parameters, locals);
        }
        Expr::Group(group) if group.attrs.is_empty() => {
            return construction_value(&group.expr, expected, parameters, locals);
        }
        expression if exact_literal(expression) => {
            let kind = expected.or_else(|| suffixed_literal_kind(expression))?;
            (kind, InitialValue::Literal(literal(kind, expression)?))
        }
        _ => return None,
    };
    expected.is_none_or(|kind| kind == resolved.0).then_some(resolved)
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
    observer: impl Fn(&syn::ExprCall) -> Option<Value>,
) -> Option<Value> {
    let has_aliases = statements.iter().any(|statement| matches!(
        statement, Stmt::Local(local)
            if local.init.as_ref().is_some_and(|init| matches!(init.expr.as_ref(), Expr::Reference(_)))
    ));
    if !has_aliases {
        return mutation(statements, declaration, parameters, observer);
    }

    // A direct borrow of a scalar field has no state effect. Resolve each
    // dereference to its exact receiver field before deriving the footprint.
    let mut last_uses = BTreeMap::new();
    for (index, statement) in statements.iter().enumerate() {
        let operands: &[&Expr] = match statement {
            Stmt::Expr(Expr::Assign(write), _) => &[&write.left, &write.right],
            Stmt::Local(local) => &[&local.init.as_ref()?.expr],
            _ => &[],
        };
        for name in operands.iter().filter_map(|expr| dereference(expr)) {
            last_uses.insert(name, index);
        }
    }
    let mut aliases = BTreeMap::<String, FieldAlias<'_>>::new();
    let mut expanded = Vec::new();
    let mut scalar_locals = std::collections::BTreeSet::new();
    for (index, statement) in statements.iter().enumerate() {
        match statement {
            Stmt::Local(local) => {
                let syn::Pat::Ident(binding) = &local.pat else {
                    return None;
                };
                let initializer = local.init.as_ref()?;
                let name = binding.ident.to_string();
                let Expr::Reference(reference) = initializer.expr.as_ref() else {
                    if aliases.contains_key(&name) {
                        return None;
                    }
                    scalar_locals.insert(name);
                    let mut scalar = local.clone();
                    *scalar.init.as_mut()?.expr = alias_place(&initializer.expr, &aliases, index, false)?.clone();
                    expanded.push(Stmt::Local(scalar));
                    continue;
                };
                if name == "self"
                    || binding.by_ref.is_some()
                    || binding.mutability.is_some()
                    || binding.subpat.is_some()
                    || initializer.diverge.is_some()
                    || scalar_locals.contains(&name)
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
            Stmt::Expr(Expr::Call(_), Some(_))
                if aliases.values().all(|alias| alias.last_use.is_none_or(|last| last < index)) =>
            {
                expanded.push(statement.clone());
            }
            _ => return None,
        }
    }
    if expanded.is_empty() {
        return None;
    }
    mutation(&expanded, declaration, parameters, observer)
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

fn mutation(
    statements: &[Stmt],
    declaration: &Declaration,
    parameters: &[Value],
    resolve_call: impl Fn(&syn::ExprCall) -> Option<Value>,
) -> Option<Value> {
    let parameters = scalar_parameters(parameters)?;
    let mut scope = MutationScope {
        declaration,
        parameters: &parameters,
        locals: BTreeMap::new(),
    };
    let mut steps = Vec::new();
    let mut has_record_write = false;
    let mut exclusive_calls = 0;
    for statement in statements {
        let step = match statement {
            Stmt::Local(local) => scope.define(local)?,
            Stmt::Expr(Expr::Assign(write), _) => scope.assign(write)?,
            Stmt::Expr(Expr::Call(call), Some(_)) => resolve_call(call)?,
            _ => return None,
        };
        has_record_write |= step.get("write").is_some();
        exclusive_calls += usize::from(step.get("exclusive_call").is_some());
        steps.push(step);
    }
    (exclusive_calls == 1 || (exclusive_calls == 0 && has_record_write)).then(|| json!({"steps": steps, "parameters": parameters}))
}

fn exclusive_assignments(
    package: &Package,
    row: &Value,
    signature: &Value,
    hash: &str,
    declaration: &Declaration,
) -> Option<Vec<Value>> {
    let [receiver] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    if receiver["name"] != "self"
        || receiver_type(&receiver["type"]) != Some((hash, ReceiverMode::Exclusive))
        || signature["result"] != "Unit"
        || signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || native::requires_unsafe_call(&package.manifest.language_version, signature, row)
    {
        return None;
    }
    let body: syn::Block = syn::parse_str(row["canonical_body"].as_str()?).ok()?;
    if body.stmts.is_empty() {
        return None;
    }
    let scope = MutationScope {
        declaration,
        parameters: &BTreeMap::new(),
        locals: BTreeMap::new(),
    };
    body.stmts
        .iter()
        .map(|statement| {
            let Stmt::Expr(Expr::Assign(write), _) = statement else {
                return None;
            };
            scope.assign(write)
        })
        .collect()
}

fn shared_projection(
    package: &Package,
    row: &Value,
    signature: &Value,
    hash: &str,
    declaration: &Declaration,
) -> Option<String> {
    let [receiver] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    if receiver["name"] != "self"
        || receiver_type(&receiver["type"]) != Some((hash, ReceiverMode::Shared))
        || signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || native::requires_unsafe_call(&package.manifest.language_version, signature, row)
    {
        return None;
    }
    let body: syn::Block = syn::parse_str(row["canonical_body"].as_str()?).ok()?;
    let [statement] = body.stmts.as_slice() else {
        return None;
    };
    let expression = match statement {
        Stmt::Expr(Expr::Return(result), _) => result.expr.as_deref()?,
        Stmt::Expr(expression, None) => expression,
        _ => return None,
    };
    let field = receiver_field(expression)?;
    (signature["result"] == field_kind(declaration, &field)?).then_some(field)
}

fn state_call(
    package: &Package,
    call: &syn::ExprCall,
    hash: &str,
    declaration: &Declaration,
    pins: &CallPins<'_>,
) -> Option<Value> {
    let pin = exact_state_call(call, pins)?;
    let Expr::Reference(argument) = &call.args[2] else {
        return None;
    };
    let Expr::Unary(reborrow) = argument.expr.as_ref() else {
        return None;
    };
    if !matches!(reborrow.op, UnOp::Deref(_))
        || !matches!(reborrow.expr.as_ref(), Expr::Path(path) if path.qself.is_none() && path.path.is_ident("self"))
    {
        return None;
    }
    let row = package.tables["functions"].get(&pin.callee_impl_hash)?;
    let signature = package.function_signature(row).ok()?.typed;
    let mut context = json!({
        "callee_impl_hash": pin.callee_impl_hash,
        "required_contract_hash": pin.required_contract_hash,
    });
    if argument.mutability.is_some() {
        context["steps"] = json!(exclusive_assignments(package, row, &signature, hash, declaration)?);
        Some(json!({"exclusive_call": context}))
    } else {
        let field = shared_projection(package, row, &signature, hash, declaration)?;
        context["reads"] = json!([[field]]);
        Some(json!({"observe": context}))
    }
}

struct MutationScope<'a> {
    declaration: &'a Declaration,
    parameters: &'a BTreeMap<&'a str, &'a str>,
    locals: BTreeMap<String, ScalarLocal>,
}

struct ScalarLocal {
    kind: String,
    writable: bool,
}

impl MutationScope<'_> {
    fn define(&mut self, local: &syn::Local) -> Option<Value> {
        let Pat::Ident(binding) = &local.pat else {
            return None;
        };
        let initializer = local.init.as_ref()?;
        if binding.ident == "self"
            || binding.by_ref.is_some()
            || binding.subpat.is_some()
            || initializer.diverge.is_some()
        {
            return None;
        }
        let name = binding.ident.to_string();
        let (kind, value, reads) = self.operand(&initializer.expr, None)?;
        self.locals.insert(
            name.clone(),
            ScalarLocal {
                kind,
                writable: binding.mutability.is_some(),
            },
        );
        Some(json!({"bind_local": name, "reads": reads, "value": value}))
    }

    fn assign(&self, write: &syn::ExprAssign) -> Option<Value> {
        if let Some(name) = receiver_field(&write.left) {
            let kind = field_kind(self.declaration, &name)?;
            let (_, value, reads) = self.operand(&write.right, Some(kind))?;
            return Some(json!({"write": [name], "reads": reads, "value": value}));
        }
        let name = scalar_name(&write.left)?;
        let local = self.locals.get(&name).filter(|local| local.writable)?;
        let (_, value, reads) = self.operand(&write.right, Some(&local.kind))?;
        Some(json!({"bind_local": name, "reads": reads, "value": value}))
    }

    fn operand(
        &self,
        expression: &Expr,
        expected: Option<&str>,
    ) -> Option<(String, Value, Vec<Vec<String>>)> {
        let expression = match expression {
            Expr::Paren(wrapped) => return self.operand(&wrapped.expr, expected),
            Expr::Group(wrapped) => return self.operand(&wrapped.expr, expected),
            expression => expression,
        };
        let (kind, value, reads) = if let Some(name) = receiver_field(expression) {
            let kind = field_kind(self.declaration, &name)?;
            (kind, json!({"field": name}), vec![vec![name]])
        } else if let Some(name) = scalar_name(expression) {
            if let Some(local) = self.locals.get(&name) {
                (local.kind.as_str(), json!({"local": name}), Vec::new())
            } else {
                (
                    *self.parameters.get(name.as_str())?,
                    json!({"parameter": name}),
                    Vec::new(),
                )
            }
        } else {
            let kind = expected.or_else(|| suffixed_literal_kind(expression))?;
            (
                kind,
                json!({"literal": literal(kind, expression)?}),
                Vec::new(),
            )
        };
        expected
            .is_none_or(|expected| expected == kind)
            .then(|| (kind.into(), value, reads))
    }
}

fn suffixed_literal_kind(expression: &Expr) -> Option<&'static str> {
    let expression = match expression {
        Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => unary.expr.as_ref(),
        expression => expression,
    };
    let Expr::Lit(expression) = expression else {
        return None;
    };
    match &expression.lit {
        Lit::Bool(_) => Some("Bool"),
        Lit::Int(value) => ["I8", "I16", "I32", "I64", "U8", "U16", "U32", "U64"]
            .into_iter()
            .find(|kind| llmlang_spg::scalar_integer_kind(kind) == Some(value.suffix())),
        _ => None,
    }
}

fn scalar_name(expression: &Expr) -> Option<String> {
    let Expr::Path(path) = expression else {
        return None;
    };
    path.path
        .get_ident()
        .filter(|_| path.qself.is_none())
        .map(ToString::to_string)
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
        MemberType::Structure { .. } | MemberType::Constant { .. } | MemberType::FixedArray { .. } => None,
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
