//! Check one logical parent occurrence against both its declared revision and
//! its physical slot. Repeated declarations in a diamond have distinct paths.
mod assembly;
mod expressions;
mod joins;
mod plain;
mod scalars;
pub(super) use scalars::calls as scalar_calls;
use super::{
    changes, native, native_record, structural_result::CheckedRow, validation, Package, Result,
};
use llmlang_spg::{
    named_function_text::{
        parent_record::{self, Initializer},
        NamedFunctionText,
    },
    structure::MemberType,
    structure_layout::{ByteOrder, ExactLayout},
    FunctionSignature,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

// ADR-063 uses the ordinary associated target binding. The selected
// public contract is the implicit caller requirement, never the body claim.
pub(super) fn bounded(package: &Package, contract: &str) -> Result<bool> {
    changes::check_exact_function_contract(package, contract)?;
    bounded_rules(package.tables["contract_rules"].values().filter(|r| r["contract_hash"] == contract))
}

fn bounded_rules<'a>(mut rules: impl Iterator<Item = &'a Value>) -> Result<bool> {
    match (rules.next(), rules.next()) {
        (None, None) => Ok(false),
        (Some(rule), None) if rule["kind"] == "scheduling_effects" => Ok(true),
        _ => Err(validation("expected an empty or scheduling-only record contract")),
    }
}

pub(super) fn release<'a>(package: &'a Package, name: &str) -> Result<(&'a Value, &'a str, &'a Value)> {
    let table = &package.tables;
    let mut matches = table["bindings"].values().filter_map(|binding| {
        let interface = table["interfaces"].get(binding["interface_hash"].as_str()?)?;
        (interface["name"] == name && binding["arch"] == "x86_64" && binding["os"] == "linux")
            .then_some((binding, interface))
    });
    let (binding, interface) = matches.next().ok_or_else(|| validation(format!("missing exact {name} binding")))?;
    let id = binding["impl_hash"].as_str().ok_or_else(|| validation("missing cleanup pin"))?;
    let provider = table["functions"].get(id).ok_or_else(|| validation("missing cleanup provider"))?;
    let required = interface["public_contract_hash"].as_str().ok_or_else(|| validation("missing cleanup requirement"))?;
    let provided = provider["provided_contract_hash"].as_str().ok_or_else(|| validation("missing cleanup declaration"))?;
    if matches.next().is_some() || provider["impl_hash"] != id
        || llmlang_spg::target_scope(provider).map_err(validation)? != native::LINUX_X86_64
        || bounded(package, required)? != bounded(package, provided)?
    {
        return Err(validation(format!("ambiguous or incompatible {name} cleanup binding")));
    }
    if provider["function_signature_hash"] != interface["function_signature_hash"] {
        llmlang_spg::signature_bindings::check_binding(
            package, interface, provider, binding["version_hash"].as_str(), native::LINUX_X86_64,
        ).map_err(validation)?;
    }
    Ok((provider, required, interface))
}

struct Plan<'a> {
    package: &'a Package,
    available: BTreeMap<String, ExactLayout>,
    used: BTreeMap<String, ExactLayout>,
    jobs: Vec<Value>,
    cleanups: Vec<Value>,
    move_types: Option<Vec<String>>,
}

impl Plan<'_> {
    fn selected(&self, name: &str) -> Result<String> {
        let mut selections = self.package.tables["structure_bindings"]
            .values()
            .filter(|r| {
                r["structure_name"] == name
                    && r["target_abi_profile"]["abi"] == llmlang_spg::LINUX_X86_64_C_ABI
                    && r["target_abi_profile"]["version"] == 1
            });
        let first = selections.next();
        if first.is_none() && self.package.is_unified_profile() {
            if let Some(layout) = super::record_call::retained_layout(self.package, name, &self.available)? {
                return Ok(layout);
            }
        }
        let ty = first
            .and_then(|r| r["type_hash"].as_str())
            .filter(|_| selections.next().is_none())
            .ok_or_else(|| {
                validation(format!(
                    "missing unique Linux parent layout selection for {name}"
                ))
            })?;
        self.package.tables["structure_types"]
            .get(ty)
            .and_then(|r| r["layout_hash"].as_str())
            .map(str::to_owned)
            .ok_or_else(|| validation("missing selected parent type"))
    }

    fn operation(&mut self, d: &llmlang_spg::structure::Declaration, pin: &str,
        layout: &str, exact: &ExactLayout, path: &[String]) -> Result<()> {
        if d.cleanup.is_some() {
            // Complete 2.5.8.1.1 owners run their operation before
            // recursively dropping parents and own fields in layout order.
            if d.resource.is_some() || d.contract_hash.is_none() {
                return Err(validation("only static non-resource cleanup is modeled"));
            }
            let name = super::native_record::cleanup_interface(d)?;
            let (provider, required, interface) = release(self.package, &name)?;
            if provider["canonical_body"]["body"]["kind"]
                != llmlang_spg::named_function_text::record_mutation::KIND
            {
                return Err(validation("unmodeled parent cleanup provider"));
            }
            let signature = self.package.function_signature(provider).map_err(validation)?;
            if signature.typed["parameters"][0]["name"] != "self"
                || llmlang_spg::structure::receiver_type(&signature.typed["parameters"][0]["type"])
                    != Some((pin, llmlang_spg::structure::ReceiverMode::Exclusive))
            {
                return Err(validation("cleanup must borrow this exact receiver exclusively"));
            }
            let (_, job) = super::record_mutation::checked(self.package, provider)?;
            if job["cleanup_provider"] != true
                || (job["rules"][0]["struct_impl_hash"] != pin && job["struct_impl_hash"] != pin)
            {
                return Err(validation("wrong exact parent cleanup operation"));
            }
            let mut edge = json!({"component_path":path,"struct_impl_hash":pin,
                "callee_impl_hash":provider["impl_hash"],"required_contract_hash":required,
                "type_hash":exact.type_hash().map_err(validation)?,"layout_hash":layout});
            // Preserve existing empty-contract evidence byte for byte.
            if bounded(self.package, required)? {
                edge["interface_hash"] = interface["interface_hash"].clone();
                edge["provided_contract_hash"] = provider["provided_contract_hash"].clone();
            }
            self.cleanups.push(edge);
        }
        Ok(())
    }

    fn construct(
        &mut self,
        node: &Initializer,
        pin: &str,
        layout: &str,
        path: &mut Vec<String>,
        inputs: Option<&[String]>,
    ) -> Result<BTreeMap<String, Value>> {
        if let (Some(parameters), Initializer::Choice { test, yes, no }) = (inputs, node) {
            return self.choice(test, yes, no, pin, layout, path, parameters);
        }
        let Initializer::Record {
            struct_impl_hash,
            members,
        } = node
        else {
            return Err(validation("parent requires explicit initialization"));
        };
        let d = native_record::declaration(self.package, pin)?;
        let exact = self
            .available
            .get(layout)
            .ok_or_else(|| validation("missing parent layout"))?
            .clone();
        if pin != struct_impl_hash
            || exact.declaration_hash() != pin
            || self.selected(&d.name)? != layout
        {
            return Err(validation(format!(
                "stale parent declaration or layout at {path:?}"
            )));
        }
        if inputs.is_some() && (d.copy_policy != llmlang_spg::structure::CopyPolicy::Copyable
            || d.cleanup.is_some() || (path.is_empty() && d.contract_hash.is_none())) {
            return Err(validation("conditional components require copyable records and a contracted root"));
        }
        self.operation(&d, pin, layout, &exact, path)?;
        if d.resource.is_some()
            || d.variants.is_some()
            || members.len() != d.parents.len() + d.fields.len()
        {
            return Err(validation(
                "expected complete parent initialization without implicit cleanup",
            ));
        }
        self.used.insert(pin.into(), exact.clone());
        let mut fields = BTreeMap::new();
        let mut entries = members.iter();
        for parent in &d.parents {
            let (name, child) = entries.next().unwrap();
            if name != &parent.name {
                return Err(validation("initialize parents first in declaration order"));
            }
            let nested = exact
                .nested_layout_hash(name)
                .ok_or_else(|| validation("missing parent layout pin"))?;
            path.push(name.clone());
            let values = self.construct(child, &parent.struct_impl_hash, nested, path, inputs)?;
            path.pop();
            for (field, value) in values {
                fields.insert(format!("{name}.{field}"), value);
            }
        }
        for field in &d.fields {
            let (name, value) = entries.next().unwrap();
            if let MemberType::Structure { struct_impl_hash } = &field.kind {
                if *name != field.name {
                    return Err(validation("initialize record fields in declaration order"));
                }
                let nested = exact
                    .nested_layout_hash(name)
                    .ok_or_else(|| validation("missing nested field layout pin"))?;
                path.push(name.clone());
                let values = self.construct(value, struct_impl_hash, nested, path, inputs)?;
                path.pop();
                for (key, v) in values {
                    fields.insert(format!("{name}.{key}"), v);
                }
                continue;
            }
            if let MemberType::Constant {constant_hash} = &field.kind {
                let (selected,variant,args) = match value {
                    Initializer::Variant {constant_hash,name} => (constant_hash,name,&[][..]),
                    Initializer::Payload {constant_hash,name,values} => (constant_hash,name,values.as_slice()),
                    _ => return Err(validation("expected exact enum constructor")),
                };
                if *name != field.name || selected != constant_hash {
                    return Err(validation("wrong nominal record enum or field"));
                }
                let tag = expressions::ordinal(self.package,selected,variant)?;
                let variants = expressions::variants(self.package,selected)?;
                let expected = variants[tag]["payload"].as_array().expect("validated payload");
                if args.len() != expected.len() { return Err(validation("wrong constructor arity")); }
                for (arg,ty) in args.iter().zip(expected) {
                    let kind = match arg {
                        Initializer::I64(_) => "I64",
                        Initializer::Bool(_) => "Bool",
                        Initializer::Pod(n) => n.typed(exact.target_abi_profile()).map_err(validation)?.0,
                        _ => return Err(validation("expected scalar payload")),
                    };
                    if kind != ty { return Err(validation("wrong constructor payload type")); }
                }
                // State views can compare unit-only enums. A payload tuple
                // cannot be represented by the discriminant alone.
                if !expressions::has_payload(variants) { fields.insert(name.clone(),json!(tag)); }
                continue;
            }
            if &field.name != name || exact.field_byte_order(name) != ByteOrder::Host {
                return Err(validation("initialize host-order fields in declaration order"));
            }
            let MemberType::Scalar(kind)=&field.kind else {return Err(validation("expected a scalar field"))};
            fields.insert(name.clone(), joins::scalar(value,inputs.or(self.move_types.as_deref()),kind,exact.target_abi_profile())?);
        }
        if let Some(contract) = d.contract_hash {
            let state = self.package.tables["contracts"]
                .get(&contract)
                .ok_or_else(|| validation("missing parent contract"))?;
            let rules = self.package.tables["contract_rules"]
                .values()
                .filter(|r| r["contract_hash"] == contract)
                .collect::<Vec<_>>();
            if state["contract_kind"] != "structure"
                || state["state_signature"]["compatibility"] != "static"
                || !rules.iter().any(|r| r["kind"] == "invariant")
                || rules.iter().any(|r| {
                    !matches!(r["kind"].as_str(), Some("invariant" | "transition"))
                        || !matches!(
                            r["check_boundary"].as_str(),
                            Some("write" | "operation_exit")
                        )
                })
            {
                return Err(validation(
                    "parent construction requires static structure invariants",
                ));
            }
            self.jobs.push(json!({"struct_impl_hash":pin,"contract_hash":contract,"type_hash":exact.type_hash().map_err(validation)?,
                "layout_hash":layout,"signature":state["state_signature"],"rules":rules,
                "construction":{"fields":fields,"parameters":{},"field_arguments":{},"component_path":path}}));
        }
        Ok(fields)
    }
}

pub(super) struct Factory {
    pub name: String,
    pub type_argument: Option<String>,
    pub call: super::obligations::ResolvedCall,
}

impl Factory {
    pub fn select(
        self,
        package: &Package,
        catalog: &native::Catalog,
    ) -> Result<Vec<super::obligations::ResolvedCall>> {
        let name = changes::selected_local_name(catalog, &self.name)?;
        super::decimal_write::select_named_bindings(package, catalog, [self.call], [name])
    }
}

pub(super) fn factory(row: &Value) -> Result<Option<Factory>> {
    if row["canonical_body"]["body"]["kind"] != parent_record::KIND {
        return Ok(None);
    }
    let Some(site) = parent_record::factory_site(
        row["named_text"]["text"]
            .as_str()
            .ok_or_else(|| validation("missing named initializer"))?,
    )
    .map_err(validation)?
    else {
        return Ok(None);
    };
    let invalid = || validation("expected a pinned parent factory");
    let init: Initializer =
        serde_json::from_value(row["canonical_body"]["body"]["initializer"].clone())?;
    let Initializer::Fallible { complete, .. } = init else {
        return Err(invalid());
    };
    let Initializer::Record { members, .. } = *complete else {
        return Err(invalid());
    };
    let Some((
        _,
        Initializer::Factory {
            reference,
            type_hash,
            moved_argument,
            ..
        },
    )) = members.into_iter().nth(site.index)
    else {
        return Err(invalid());
    };
    reference.validate().map_err(validation)?;
    Ok(Some(Factory {
        name: site.name,
        type_argument: moved_argument.map(|_| type_hash),
        call: super::obligations::ResolvedCall {
            callee_impl_hash: reference.impl_hash,
            required_contract_hash: reference.required_contract_hash,
            binding: None,
        },
    }))
}

pub(super) fn check_move_contract(
    package: &Package,
    contract: &str,
    target: native::Target<'_>,
) -> Result<()> {
    changes::check_exact_function_contract(package, contract)?;
    if target != native::LINUX_X86_64
        || package.tables["contract_rules"]
            .values()
            .any(|r| r["contract_hash"] == contract)
    {
        return Err(validation(
            "generic move requires Linux x86-64 and an empty contract",
        ));
    }
    Ok(())
}

pub(super) fn checked_move(package: &Package, row: &Value) -> Result<syn::Block> {
    use llmlang_spg::named_function_text::parametric_move;
    check_move_contract(
        package,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing move contract"))?,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    let sig = package.function_signature(row).map_err(validation)?;
    let text = parametric_move::project(
        &sig.typed,
        row["named_text"]["text"]
            .as_str()
            .ok_or_else(|| validation("missing generic move source"))?,
    )
    .map_err(validation)?;
    if serde_json::to_value(&text)? != row["named_text"]
        || row["canonical_body"] != parametric_move::body()
    {
        return Err(validation("generic move projection mismatch"));
    }
    syn::parse_str(&text.text).map_err(validation)
}

pub(super) fn project(
    package: &Package,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value, CheckedRow, Vec<Value>)> {
    changes::check_exact_function_contract(package, provided)?;
    let rules = super::record_result::ordinary_rules(package, provided);
    let relation = matches!(rules.as_slice(), [r] if super::record_result::is_record_result(r));
    let scheduled = !relation && bounded_rules(rules.iter().copied())?;
    if target != native::LINUX_X86_64 || (!rules.is_empty() && !relation && !scheduled) {
        return Err(validation("parent record requires Linux x86-64 and an empty, scheduling-only or record_result contract"));
    }
    let mut plan = Plan {
        package,
        available: changes::exact_layouts(package, &[])?,
        used: BTreeMap::new(),
        jobs: Vec::new(),
        cleanups: Vec::new(),
        move_types: None,
    };
    let root = sig.typed["result"]["struct_impl_hash"]
        .as_str()
        .or_else(|| sig.typed["result"]["result"][0]["struct_impl_hash"].as_str())
        .ok_or_else(|| validation("missing parent record result"))?;
    let declaration = native_record::declaration(package, root)?;
    // No state premises or universal mapping are needed for a total
    // field-to-field copy. Keep this separate from ancestor projections.
    if rules.is_empty() && declaration.contract_hash.is_none() && declaration.parents.is_empty()
        && sig.typed["result"]["struct_impl_hash"].is_string()
        && parent_record::projection_candidate(&sig.typed, source)
        && package.tables["contract_rules"].values().any(|r|
            r["contract_hash"] == provided && r["kind"] == "function_case")
    {
        return plain::project(&plan, sig, source, root);
    }
    let nested_literal = declaration.parents.is_empty()
        && !parent_record::projection_candidate(&sig.typed, source)
        && !parent_record::conditional_candidate(source);
    if nested_literal && (!sig.typed["result"]["struct_impl_hash"].is_string()
        || sig.typed["parameters"] != json!([])
        || !declaration.fields.iter().any(|field| matches!(field.kind, MemberType::Structure { .. })))
    {
        return Err(validation("expected a closed nested structure constructor"));
    }
    let layout = plan.selected(&declaration.name)?;
    let ty = plan
        .available
        .get(&layout)
        .ok_or_else(|| validation("missing selected root layout"))?
        .type_hash()
        .map_err(validation)?;
    use llmlang_spg::{
        canonical_ast::{BodyType, DirectCall, RecordCallSignature, ScalarType},
        named_function_text::ScalarReference,
    };
    let mut refs = Vec::new();
    let mut initializer = None;
    if let Some(site) = parent_record::factory_site(source).map_err(validation)? {
        let provider = changes::named_local_provider(package, &site.name, provided)?;
        let reference = DirectCall {
            impl_hash: provider["impl_hash"]
                .as_str()
                .ok_or_else(|| validation("missing factory pin"))?
                .into(),
            required_contract_hash: provided.into(),
        };
        if let Some(argument) = site.moved_argument {
            checked_move(package, provider)?;
            let Initializer::Record {
                struct_impl_hash, ..
            } = argument.as_ref()
            else {
                return Err(validation("missing concrete record argument"));
            };
            let argument_decl = native_record::declaration(package, struct_impl_hash)?;
            let argument_layout = plan.selected(&argument_decl.name)?;
            let selected = plan
                .available
                .get(&argument_layout)
                .ok_or_else(|| validation("missing concrete argument layout"))?;
            if selected.declaration_hash() != struct_impl_hash {
                return Err(validation("stale explicit record argument"));
            }
            let type_hash = selected.type_hash().map_err(validation)?;
            let item = BodyType::Record(type_hash.clone());
            initializer = Some((site.index, None, reference.clone(), type_hash, *argument));
            refs.push(ScalarReference::RecordDirect {
                reference,
                signature: RecordCallSignature {
                    parameters: vec![item.clone()],
                    result: item,
                },
            });
        } else {
            let fallible = site.guard.is_some();
            let body = &provider["canonical_body"]["body"];
            if body["kind"] != parent_record::KIND
                || !body["initializer"][if fallible { "fallible" } else { "record" }].is_object()
                || parent_record::factory_site(
                    provider["named_text"]["text"]
                        .as_str()
                        .ok_or_else(|| validation("missing factory source"))?,
                )
                .map_err(validation)?
                .is_some()
            {
                return Err(validation("expected a closed matching record factory"));
            }
            // Acyclic by construction: the selected factory has only literal
            // inputs. Replay it before using its return value as a proof term.
            let (_, jobs) = checked(package, provider)?;
            let type_hash = body["type_hash"]
                .as_str()
                .ok_or_else(|| validation("missing factory type"))?;
            let value = serde_json::from_value::<Initializer>(body["initializer"].clone())?;
            let result = BodyType::Record(type_hash.into());
            let (value, nested, parameters, result) =
                if let Initializer::Fallible { complete, .. } = value {
                    let partial = jobs
                        .first()
                        .and_then(|j| j.get("partial_initialization"))
                        .ok_or_else(|| validation("missing nested prefix proof"))?;
                    (
                        *complete,
                        Some(partial.clone()),
                        vec![BodyType::Scalar(ScalarType::Bool)],
                        BodyType::Result(
                            Box::new(result),
                            Box::new(BodyType::Scalar(ScalarType::I32)),
                        ),
                    )
                } else {
                    (value, None, Vec::new(), result)
                };
            initializer = Some((
                site.index,
                nested,
                reference.clone(),
                type_hash.to_owned(),
                value,
            ));
            refs.push(ScalarReference::RecordDirect {
                reference,
                signature: RecordCallSignature { parameters, result },
            });
        }
    }
    if parent_record::projection_candidate(&sig.typed, source) {
        refs = scalars::references(package,source)?;
    }
    let (named, mut node) =
        parent_record::project_with_factory(&sig.typed, source, &ty, &refs).map_err(validation)?;
    let ast = node.ast(&ty).map_err(validation)?;
    let closed = sig.typed["parameters"] == json!([]) && matches!(&node, Initializer::Record {..});
    fn arithmetic(n: &Initializer) -> bool {
        match n {
            Initializer::Record { members, .. } => members.iter().any(|(_, v)| arithmetic(v)),
            Initializer::Fallible { complete, .. } => arithmetic(complete),
            Initializer::Arithmetic { .. } => true,
            _ => false,
        }
    }
    if arithmetic(&node) && !(closed && relation) {
        return Err(validation("closed component arithmetic requires record_result"));
    }
    if nested_literal || (closed && relation) {
        // The additional ADR-062 shape has no parent, factory, moves,
        // fallible completion or cleanup. Validate before specialization.
        llmlang_spg::structure_layout::closed_nested_return(&node, root, &layout, &|pin, hash| {
            Some((native_record::declaration(package, pin).ok()?, plan.available.get(hash)?))
        }).map_err(validation)?;
    }
    let mut syntax: syn::Block = syn::parse_str(&named.text).map_err(validation)?;
    let mut evidence = None;
    let mut nested_failure = None;
    if let Some((index, nested, reference, type_hash, value)) = initializer {
        let Initializer::Fallible { complete, .. } = &mut node else {
            return Err(validation("missing guarded factory"));
        };
        let Initializer::Record { members, .. } = complete.as_mut() else {
            return Err(validation("missing factory destination"));
        };
        let (field, slot) = members
            .get_mut(index)
            .ok_or_else(|| validation("missing factory component"))?;
        let selected = plan.available[&layout]
            .nested_layout_hash(field)
            .and_then(|h| plan.available.get(h))
            .ok_or_else(|| validation("missing selected factory layout"))?;
        if !matches!(slot, Initializer::Factory { .. })
            || selected.type_hash().map_err(validation)? != type_hash
        {
            return Err(validation(
                "factory result differs from selected parent type",
            ));
        }
        let specialized = matches!(
            slot,
            Initializer::Factory {
                moved_argument: Some(_),
                ..
            }
        );
        *slot = value;
        let Some(syn::Stmt::Local(local)) = syntax.stmts.get_mut(index) else {
            return Err(validation("missing factory local"));
        };
        let expr = local
            .init
            .as_mut()
            .ok_or_else(|| validation("missing initializer"))?
            .expr
            .as_mut();
        let expr = if let (Some(partial), syn::Expr::Try(t)) = (nested, &mut *expr) {
            nested_failure = Some((index, field.clone(), partial));
            t.expr.as_mut()
        } else {
            expr
        };
        let syn::Expr::Call(call) = expr else {
            return Err(validation("missing factory call"));
        };
        let symbol = native::source_symbol(&reference.impl_hash);
        call.func = if specialized {
            let syn::Expr::Path(p) = &*call.func else {
                return Err(validation("missing explicit specialization"));
            };
            let arguments = &p.path.segments[1].arguments;
            Box::new(syn::parse_quote!(self::#symbol #arguments))
        } else {
            Box::new(syn::parse_quote!(self::#symbol))
        };
        let mut call = json!({
            "component_path":[field], "callee_impl_hash":reference.impl_hash,
            "required_contract_hash":provided, "type_hash":type_hash
        });
        if specialized {
            call["type_arguments"] = json!([type_hash]);
        }
        evidence = Some(call);
    }
    let (owners, node) = match &node {
        Initializer::Assembly {owners, value} => (Some(owners.as_slice()), value.as_ref()),
        other => (None, other),
    };
    let mut failure = None;
    let complete = if let Initializer::Fallible {
        complete,
        initialized,
        error,
    } = node
    {
        let owned = declaration
            .fields
            .iter()
            .take_while(|f| matches!(f.kind, MemberType::Structure { .. } | MemberType::Constant { .. }))
            .count();
        if *initialized > declaration.parents.len() + owned || declaration.contract_hash.is_none() {
            return Err(validation("invalid partial constructor prefix"));
        }
        failure = Some((*initialized, *error));
        complete.as_ref()
    } else {
        node
    };
    if relation && !closed && !matches!(&node, Initializer::Projected {guard:false,..} | Initializer::Sources {..}) {
        return Err(validation("typed record_result needs a direct projected constructor"));
    }
    if relation {
        super::record_result::validate_projection(package,&sig.typed,rules[0])?;
    }
    if let Some(owners) = owners {
        plan.assemble(root, &layout, owners, complete, failure)?;
    } else if let Initializer::Sources { value, .. } = complete {
        if !relation { return Err(validation("multiple record sources require record_result")); }
        plan.sources(sig, root, &layout, value)?;
    } else if let Initializer::Projected { struct_impl_hash, guard, value } = complete {
        plan.projected(sig, root, &layout, struct_impl_hash, *guard, value, &mut syntax, relation)?;
    } else if let Initializer::Conditional { parameters, value } = complete {
        let args = sig.typed["parameters"].as_array().ok_or_else(|| validation("missing constructor parameters"))?;
        let names = args.iter().map(|a| a["name"].as_str().ok_or_else(|| validation("missing constructor name")))
            .collect::<Result<Vec<_>>>()?;
        let types = names.iter().copied().zip(parameters).collect::<BTreeMap<_, _>>();
        if types.len() != parameters.len() || names.len() != parameters.len() {
            return Err(validation("ambiguous constructor parameters"));
        }
        plan.construct(value, root, &layout, &mut Vec::new(), Some(parameters))?;
        for job in &mut plan.jobs {
            job["construction"]["parameters"] = json!(types);
            job["construction"]["component_inputs"] = json!(names);
        }
    } else {
        plan.construct(complete, root, &layout, &mut Vec::new(), None)?;
        if closed && relation {
            for job in &mut plan.jobs {
                if job["construction"]["fields"].as_object().unwrap().values().any(|v| v.get("integer").is_some()) {
                    job["construction"]["component_inputs"] = json!([]);
                }
            }
        }
    }
    lower_word_literals(&mut syntax, plan.used[root].target_abi_profile())?;
    for job in &mut plan.jobs {
        if let Some(call) = &evidence {
            job["initializer_call"] = call.clone();
        }
        if let Some((count, error)) = failure {
            // Reverse completed subobjects. Each complete subobject retains
            // its own normal destructor order, including its nested parents.
            let prefix = declaration
                .parents
                .iter()
                .map(|p| &p.name)
                .chain(declaration.fields.iter().map(|f| &f.name))
                .take(count)
                .collect::<Vec<_>>();
            let cleanup_prefix = |len: usize| {
                prefix[..len]
                    .iter()
                    .rev()
                    .flat_map(|parent| {
                        plan.cleanups
                            .iter()
                            .filter(move |c| c["component_path"][0] == **parent)
                    })
                    .collect::<Vec<_>>()
            };
            let sequence = cleanup_prefix(count);
            job["partial_initialization"] =
                json!({"initialized":prefix,"error":error,"cleanup_sequence":sequence});
            if let Some(inventory) = job["projected_input"].get("guard_ownership").cloned() {
                let partial = &mut job["partial_initialization"];
                // ADR-063: staged locals first, then still-owned parameters.
                let remaining = inventory["parameter_cleanups"].as_array()
                    .ok_or_else(|| validation("missing outstanding owner cleanups"))?;
                partial["cleanup_sequence"].as_array_mut().unwrap().extend_from_slice(remaining);
                partial["ownership"] = inventory;
            }
            if let Some((index, field, partial)) = &nested_failure {
                // The callee has already dropped its own completed prefix
                // before ? returns through the enclosing initialized locals.
                let mut sequence = partial["cleanup_sequence"]
                    .as_array()
                    .ok_or_else(|| validation("missing nested cleanup"))?
                    .clone();
                for step in &mut sequence {
                    step["component_path"]
                        .as_array_mut()
                        .ok_or_else(|| validation("missing cleanup path"))?
                        .insert(0, json!(field));
                }
                sequence.extend(cleanup_prefix(*index).into_iter().cloned());
                job["partial_initialization"]["nested_failure"] = json!({
                    "initialized":prefix[..*index],"component_path":[field],"error":partial["error"],
                    "inner_initialized":partial["initialized"],"cleanup_sequence":sequence
                });
            }
        }
        if !plan.cleanups.is_empty() {
            job["cleanup_sequence"] = json!(plan.cleanups);
        }
        job["root_type_hash"] = json!(ty);
        job["root_layout_hash"] = json!(layout);
        job["construction"]["root_struct_impl_hash"] = json!(root);
    }
    if scheduled && (plan.cleanups.is_empty() || plan.jobs.is_empty()) {
        return Err(validation("bounded constructor requires a checked cleanup plan"));
    }
    let checked = CheckedRow {
        body: syntax,
        layouts: plan.used,
    };
    Ok((named, ast, checked, plan.jobs))
}

pub(super) fn checked(package: &Package, row: &Value) -> Result<(CheckedRow, Vec<Value>)> {
    let sig = package.function_signature(row).map_err(validation)?;
    let (named, body, checked, mut jobs) = project(
        package,
        &sig,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing contract"))?,
        row["named_text"]["text"]
            .as_str()
            .ok_or_else(|| validation("missing named initializer"))?,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    if serde_json::to_value(named)? != row["named_text"] || body != row["canonical_body"] {
        return Err(validation("parent initialization projection mismatch"));
    }
    for job in &mut jobs {
        job["implementation_hash"] = row["impl_hash"].clone();
    }
    Ok((checked, jobs))
}

pub(super) fn local_borrowed_leaf(
    package: &Package,
    body: &llmlang_spg::named_function_text::record_mutation::Body,
    mode: llmlang_spg::structure::ReceiverMode,
    declaration: &llmlang_spg::structure::Declaration,
) -> bool {
    // A direct scalar read on a flat borrowed receiver uses the same exact
    // host layout as a field write. Such declarations do not have a separate
    // local structure binding. Never bypass a binding or retained import.
    package.is_unified_profile()
        && body.steps.is_empty() && body.parameters.len() == 1
        && matches!(mode, llmlang_spg::structure::ReceiverMode::Shared | llmlang_spg::structure::ReceiverMode::Exclusive)
        && matches!(body.returned, llmlang_spg::named_function_text::record_mutation::Read::Field {slot:0,..})
        && declaration.parents.is_empty()
        && declaration.fields.iter().all(|field| matches!(field.kind, MemberType::Scalar(_)))
        && !package.tables["structure_bindings"].values().any(|row| row["structure_name"] == declaration.name)
        && !package.tables["imports"].values().any(|row|
            declaration.name.rsplit_once('.').is_some_and(|(owner,_)| row["library"] == owner))
}

// Walk physical occurrences, not just unique revisions. A shared declaration
// reached through left and right denotes two independent sets of facts.
pub(super) fn mutation(
    package: &Package,
    body: &llmlang_spg::named_function_text::record_mutation::Body,
    syntax: syn::Block,
    projections: &[Vec<String>],
    cleanup: bool,
) -> Result<(CheckedRow, Value)> {
    mutation_inner(package, body, syntax, projections, cleanup, false, false)
}

// Only the immutable transfer/loan checker uses this view. The ordinary
// projected constructor and whole-copy routes still require recursive Copy.
pub(super) fn immutable_input(package: &Package, pin: &str, transfer: bool) -> Result<(CheckedRow, Value)> {
    let body = llmlang_spg::named_function_text::record_mutation::Body::whole(
        &json!({"struct_impl_hash":pin}),
    ).map_err(validation)?;
    mutation_inner(package, &body, syn::parse_quote!({}), &[], false, true, transfer)
}

fn mutation_inner(
    package: &Package,
    body: &llmlang_spg::named_function_text::record_mutation::Body,
    syntax: syn::Block,
    projections: &[Vec<String>],
    cleanup: bool,
    immutable: bool,
    transfer: bool,
) -> Result<(CheckedRow, Value)> {
    use llmlang_spg::{
        named_function_text::record_mutation::Step,
        structure::{receiver_type, ReceiverMode},
    };
    let (root, mode) =
        receiver_type(&body.parameters[0]).ok_or_else(|| validation("expected parent owner"))?;
    let mut plan = Plan {
        package,
        available: changes::exact_layouts(package, &[])?,
        used: BTreeMap::new(),
        jobs: Vec::new(),
        cleanups: Vec::new(),
        move_types: None,
    };
    let declaration = native_record::declaration(package, root)?;
    let local_leaf = !cleanup && projections.is_empty()
        && local_borrowed_leaf(package, body, mode, &declaration);
    let root_layout = if local_leaf {
        let (_, _, ty) = super::structural_result::record_layout(package, root, "read", true)?;
        if ty != super::record_call::exact_type(package, root)? {
            return Err(validation("borrowed field has a different selected layout"));
        }
        package.tables["structure_types"][&ty]["layout_hash"].as_str()
            .ok_or_else(|| validation("missing borrowed field layout"))?.to_owned()
    } else {
        plan.selected(&declaration.name)?
    };
    let whole = body.steps.is_empty() && projections.is_empty() && !cleanup && !body.qualified();
    let direct = projections.is_empty() && (body.qualified() || cleanup);
    let abi = plan.available.get(&root_layout).ok_or_else(|| validation("missing root layout"))?
        .target_abi_profile().clone();
    let mut pending = vec![(root.to_owned(), root_layout.clone(), Vec::<String>::new())];
    let mut fields = BTreeMap::new();
    let mut scopes = Vec::new();
    while let Some((pin, layout, path)) = pending.pop() {
        let decl = native_record::declaration(package, &pin)?;
        let exact = plan
            .available
            .get(&layout)
            .ok_or_else(|| validation("missing parent mutation layout"))?.clone();
        // A single complete root can carry its selected release to the
        // result. Shared sources and nested cleanup remain excluded.
        let carry = transfer && immutable && whole && path.is_empty()
            && decl.copy_policy == llmlang_spg::structure::CopyPolicy::Forbidden;
        if exact.declaration_hash() != pin
            || (!path.is_empty() && plan.selected(&decl.name)? != layout)
            // Projected arguments are checked reborrows. Only the scalar
            // leaves are copied, even when their containing owner is linear.
            || (!carry && !cleanup && !direct && decl.cleanup.is_some())
            || (cleanup && path.is_empty() && decl.cleanup.is_none())
            || decl.resource.is_some()
            || decl.variants.is_some()
        {
            return Err(validation(
                "parent mutation requires compatible selected parent layouts",
            ));
        }
        if whole && ((!immutable && decl.copy_policy != llmlang_spg::structure::CopyPolicy::Copyable)
            || decl.contract_hash.is_none()
            || decl.fields.iter().any(|f| !matches!(&f.kind,
                MemberType::Structure { .. } | MemberType::Scalar(_))))
        {
            return Err(validation("whole record requires copyable static components"));
        }
        if carry || (direct && !cleanup) {
            plan.operation(&decl, &pin, &layout, &exact, &path)?;
        }
        for field in decl.fields.into_iter().rev() {
            if let MemberType::Structure { struct_impl_hash } = field.kind {
                let nested = exact
                    .nested_layout_hash(&field.name)
                    .ok_or_else(|| validation("missing nested field layout"))?;
                let mut key = path.clone();
                key.push(field.name);
                pending.push((struct_impl_hash, nested.to_owned(), key));
                continue;
            }
            if let MemberType::Constant {constant_hash} = field.kind {
                expressions::variants(package,&constant_hash)?;
                let mut key = path.clone();
                key.push(field.name);
                fields.insert(key,constant_hash);
                continue;
            }
            let MemberType::Scalar(kind) = field.kind else { return Err(validation("expected a scalar leaf")); };
            if exact.field_byte_order(&field.name) != ByteOrder::Host || exact.target_abi_profile() != &abi
                || !(llmlang_spg::scalar_integer_kind(&kind).is_some() || matches!(kind.as_str(),"Bool"|"IWord"|"UWord"))
            {
                return Err(validation("expected host-order Boolean or integer field on the selected ABI"));
            }
            let mut key = path.clone();
            key.push(field.name);
            fields.insert(key,kind);
        }
        for parent in decl.parents.into_iter().rev() {
            let nested = exact
                .nested_layout_hash(&parent.name)
                .ok_or_else(|| validation("missing nested layout"))?;
            let mut key = path.clone();
            key.push(parent.name);
            pending.push((parent.struct_impl_hash, nested.to_owned(), key));
        }
        if let Some(contract) = decl.contract_hash {
            let state = package.tables["contracts"]
                .get(&contract)
                .ok_or_else(|| validation("missing parent contract"))?;
            let rules = package.tables["contract_rules"]
                .values()
                .filter(|r| r["contract_hash"] == contract)
                .collect::<Vec<_>>();
            if state["contract_kind"] != "structure"
                || state["state_signature"]["compatibility"] != "static"
                || !rules.iter().any(|r| r["kind"] == "invariant")
                || rules.iter().any(|r| {
                    !matches!(r["kind"].as_str(), Some("invariant" | "transition"))
                        || !matches!(
                            r["check_boundary"].as_str(),
                            Some("write" | "operation_exit")
                        )
                })
            {
                return Err(validation(
                    "parent mutation requires static structure invariants",
                ));
            }
            scopes.push(json!({"component_path":path,"struct_impl_hash":pin,"type_hash":exact.type_hash().map_err(validation)?,
                "layout_hash":layout,"contract_hash":contract,"rules":rules}));
        }
        plan.used.insert(pin, exact.clone());
    }
    if whole {
        // Retain physical occurrence paths. Siblings can share a declaration
        // and rule hash but must never share a solver variable or receipt.
        let mut rules = Vec::new();
        let root_type = plan.used[root].type_hash().map_err(validation)?;
        for scope in scopes {
            for rule in scope["rules"].as_array().ok_or_else(|| validation("missing component rules"))? {
                if rule["kind"] != "invariant" {
                    return Err(validation("whole value requires invariant-only components"));
                }
                let mut rule = rule.clone();
                for key in ["component_path", "struct_impl_hash", "type_hash", "layout_hash", "contract_hash"] {
                    rule[key] = scope[key].clone();
                }
                rule["root_struct_impl_hash"] = json!(root);
                rule["root_type_hash"] = json!(root_type);
                rule["root_layout_hash"] = json!(root_layout);
                rule["parameter_index"] = json!(0);
                rules.push(rule);
            }
        }
        let mut leaves = BTreeMap::new();
        for (path, kind) in fields {
            if !llmlang_spg::named_function_text::record_mutation::scalar(&json!(kind))
                || leaves.insert(format!("p0_{}", path.join(".")), kind).is_some()
            {
                return Err(validation("expected unique fixed scalar leaves"));
            }
        }
        let record_fields = leaves.into_iter().map(|(name, ty)| json!({"name":name,"type":ty})).collect::<Vec<_>>();
        let mut job = json!({"signature":{"roles":[{"name":"p0","shape":{"struct_impl_hash":root}}],
            "compatibility":"static"},"rules":rules,
            "mutation":{"whole_value":true,"record_fields":record_fields,"parameters":{},"steps":[]}});
        if let Some(mut op) = plan.cleanups.pop() {
            let provider = &package.tables["functions"][op["callee_impl_hash"].as_str().unwrap()];
            op["function_signature_hash"] = provider["function_signature_hash"].clone();
            op["provided_contract_hash"] = provider["provided_contract_hash"].clone();
            job["root_release"] = op;
        }
        return Ok((CheckedRow {body:syntax, layouts:plan.used}, job));
    }
    let mut writes = Vec::new();
    let place = |slot: usize, field: &str| -> Result<Vec<String>> {
        let mut path = if cleanup && slot == 0 {
            Vec::new()
        } else {
            projections
                .get(slot)
                .ok_or_else(|| validation("missing projected argument"))?
                .clone()
        };
        path.push(field.into());
        if !fields.contains_key(&path) {
            return Err(validation("unknown projected record field"));
        }
        Ok(path)
    };
    use llmlang_spg::named_function_text::record_mutation::Read;
    let mut early = None;
    let mut error = None;
    let mut reads = Vec::new();
    let mut calculations = Vec::new();
    if direct {
        // Local bindings snapshot the scalar at this write position.
        // Keeping only the path would reread a later value after a swap.
        let mut locals = Vec::<Value>::new();
        let check_path = |path: &[String]| fields.get(path).ok_or_else(|| validation("unknown parent field path"));
        let mut inputs = expressions::Inputs {
            package, parameters:body.parameters.len(), fields:&fields, abi:&abi,
            reads:&mut reads, calculations:&mut calculations, branch:"both",
        };
        let scalar_result = body.result.is_string() && body.result != "Unit";
        for step in &body.steps {
            let (path, mut input) = match step {
                Step::Bind(v) => {
                    let frozen = inputs.transfer(v, &mut locals, writes.len())?;
                    locals.push(frozen);
                    continue;
                }
                Step::ReturnIf {value,..} => {
                    inputs.branch = "early";
                    if scalar_result && inputs.read(value, &locals, writes.len())?["kind"] != body.result {
                        return Err(validation("wrong early result field type"));
                    }
                    if let Read::Error(code) = value { error = Some(*code); }
                    early = Some(writes.len());
                    inputs.branch = "normal";
                    continue;
                }
                Step::ParentWrite {path,value} => (path.clone(),json!({"value":value,"kind":"I64"})),
                Step::WritePath {path,value} => (path.clone(),inputs.transfer(value,&mut locals,writes.len())?),
                Step::Write {slot:0,field,value} => (vec![field.clone()],inputs.transfer(value,&mut locals,writes.len())?),
                _ => return Err(validation("unexpected second record root")),
            };
            if input["kind"] != *check_path(&path)? {
                return Err(validation("record write requires exact scalar identity"));
            }
            input["path"] = json!(path);
            writes.push(input);
        }
        if scalar_result && inputs.read(&body.returned, &locals, writes.len())?["kind"] != body.result {
            return Err(validation("wrong result field type"));
        }
    } else {
        for step in &body.steps {
            match step {
                Step::ParentWrite { path, value } if projections.is_empty() && !cleanup => {
                    if fields.get(path).is_none_or(|ty| ty != "I64") {
                        return Err(validation("expected I64 parent field"));
                    }
                    writes.push(json!({"path":path,"value":value}));
                }
                Step::Write { slot, field, value } => {
                    let path = place(*slot, field)?;
                    writes.push(match value {
                        Read::I64(v) if fields[&path] == "I64" => json!({"path":path,"value":v}),
                        Read::Field { slot, field } if !cleanup => {
                            let source = place(*slot,field)?;
                            if fields[&source].len() == 64 && expressions::has_payload(expressions::variants(package,&fields[&source])?) {
                                return Err(validation("payload fields require exhaustive projection"));
                            }
                            if fields[&source] != fields[&path] { return Err(validation("projected field types differ")); }
                            json!({"path":path,"source":source})
                        }
                        _ => {
                            return Err(validation(
                                "expected direct I64 write or projected field read",
                            ))
                        }
                    });
                }
                _ => return Err(validation("expected direct projected writes")),
            }
        }
    }
    let mut syntax = syntax;
    lower_word_literals(&mut syntax, &abi)?;
    let root_type = plan.used[root].type_hash().map_err(validation)?;
    if !scopes.iter().any(|s| s["struct_impl_hash"] == root) {
        return Err(validation("missing enclosing structure invariant"));
    }
    let mut job = json!({"struct_impl_hash":root,"root_type_hash":root_type,"root_layout_hash":root_layout,"signature":{"roles":[]},
        "composed_mutation":{"scopes":scopes,"writes":writes,"explicit_parent":true,"disjoint_parent_writes":writes.len()>1}});
    if direct {
        if !calculations.is_empty() { job["calculations"] = json!(calculations); }
        if let Some(at) = early { job["early_exit_after"] = json!(at); }
        if writes.is_empty() {
            job["composed_mutation"]["observe"] = json!({"reads":reads.iter().map(|r| &r["source"]).collect::<Vec<_>>()});
        }
        if let Some(code) = error { job["early_error"] = json!(code); }
        if !cleanup && !plan.cleanups.is_empty() {
            job["selected_cleanups"] = json!(plan.cleanups);
            job["owner_exit"] = json!(match mode {
                ReceiverMode::Owned if body.result == body.parameters[0] || error.is_some() => "transfer",
                ReceiverMode::Owned => "destroy",
                _ => "borrow",
            });
        }
    }
    Ok((
        CheckedRow {
            body: syntax,
            layouts: plan.used,
        },
        job,
    ))
}

// The named readers only admit proof-checked integer conversions. Preserve them in
// identity and change their type names solely in the native syntax copy.
fn lower_word_literals(block: &mut syn::Block, abi: &llmlang_spg::structure_layout::TargetAbiProfile) -> Result<()> {
    struct Lower<'a>(&'a llmlang_spg::structure_layout::TargetAbiProfile, bool);
    impl syn::visit_mut::VisitMut for Lower<'_> {
        fn visit_local_mut(&mut self, local: &mut syn::Local) {
            syn::visit_mut::visit_local_mut(self,local);
            if let (syn::Pat::Type(t),Some(init)) = (&local.pat,&mut local.init) {
                let syn::Type::Path(ty) = t.ty.as_ref() else { self.1 = true; return };
                let Some(kind) = ty.path.get_ident().and_then(|id| llmlang_spg::scalar_integer_kind(&id.to_string()))
                    else { self.1 = true; return };
                let rust = syn::Ident::new(kind,proc_macro2::Span::call_site());
                let expr = &init.expr;
                init.expr = Box::new(syn::parse_quote!((#expr) as #rust));
                local.pat = (*t.pat).clone();
            }
        }
        fn visit_expr_cast_mut(&mut self, cast: &mut syn::ExprCast) {
            let syn::Type::Path(path) = cast.ty.as_ref() else { self.1 = true; return; };
            let Some(name) = path.path.get_ident() else { self.1 = true; return; };
            let target = name.to_string();
            self.visit_expr_mut(&mut cast.expr);
            let kind = match target.as_str() {
                fixed if llmlang_spg::scalar_integer_kind(fixed).is_some() => Ok(fixed),
                _ => llmlang_spg::target_word::record_scalar(self.0, &target),
            };
            let Ok(kind) = kind else {
                self.1 = true;
                return;
            };
            cast.ty = Box::new(syn::parse_str(&kind.to_ascii_lowercase()).expect("fixed integer spelling"));
        }
    }
    let mut lower = Lower(abi,false);
    syn::visit_mut::VisitMut::visit_block_mut(&mut lower,block);
    if lower.1 { return Err(validation("unresolved record conversion")); }
    Ok(())
}

pub(super) fn word_fields(row: &Value) -> bool {
    row["canonical_declaration"]["fields"].as_array().is_some_and(|fields|
        fields.iter().any(|f| matches!(f["type"].as_str(),Some("IWord"|"UWord"))))
}

// The current exact record profile admits only Linux x86-64. Do not
// infer an ABI from the host or from a scalar cross-build selection.
pub(super) fn word_scope(package: &Package) -> Result<Option<Value>> {
    let structures = &package.tables["structures"];
    if !structures.values().any(word_fields) { return Ok(None); }
    let layouts = changes::exact_layouts(package, &[])?;
    let mut subjects = BTreeMap::new();
    let mut profile = None;
    for (hash,layout) in layouts {
        if !word_fields(&structures[layout.declaration_hash()]) { continue; }
        let abi = layout.target_abi_profile();
        if profile.as_ref().is_some_and(|prior| prior != abi) {
            return Err(validation("ambiguous record word ABI"));
        }
        profile = Some(abi.clone());
        subjects.insert(hash,layout.declaration_hash().to_owned());
    }
    let Some(abi) = profile else { return Ok(None); };
    let layout = abi.word_layout().map_err(validation)?;
    Ok(Some(json!({"target_abi_profile":abi,"word_bits":layout.width.bits(),
        "alignment_bytes":layout.alignment_bytes,"size_bytes":layout.size_bytes(),"layouts":subjects})))
}

// Keep the flat receipt unchanged. A composed receipt appends the complete
// ordered list of descendants, including repeated physical occurrences.
pub(super) fn frame_operations(root: &Value) -> impl Iterator<Item=&Value> {
    std::iter::once(root).chain(root["components"].as_array().into_iter().flatten())
}

pub(super) fn frame_release(package: &Package, pin: &str) -> Result<Value> {
    let mut plan = Plan {
        package, available: changes::exact_layouts(package, &[])?,
        used: BTreeMap::new(), jobs: Vec::new(), cleanups: Vec::new(),
        move_types: None,
    };
    let layout = plan.selected(&native_record::declaration(package, pin)?.name)?;
    let abi = llmlang_spg::structure_layout::TargetAbiProfile::for_native_target(native::LINUX_X86_64)
        .map_err(validation)?;
    let mut pending = vec![(pin.to_owned(), layout, Vec::<String>::new())];
    let mut operations = Vec::new();
    while let Some((pin, layout, path)) = pending.pop() {
        let d = native_record::declaration(package, &pin)?;
        let exact = plan.available.get(&layout).ok_or_else(||validation("missing frame layout"))?.clone();
        if exact.declaration_hash() != pin || plan.selected(&d.name)? != layout
            || exact.target_abi_profile() != &abi || d.cleanup.is_none()
            || d.copy_policy != llmlang_spg::structure::CopyPolicy::Forbidden
            || d.variants.is_some() || d.resource.is_some()
        {
            return Err(validation("hosted capture requires complete static affine components"));
        }
        // Match native_record::definitions. Push in reverse so each
        // parent subtree precedes all own fields on the complete path.
        let mut push = |name:&str, child:&str| -> Result<()> {
            let nested = exact.nested_layout_hash(name).ok_or_else(||validation("missing frame component layout"))?;
            let mut child_path = path.clone();
            child_path.push(name.to_owned());
            pending.push((child.to_owned(), nested.to_owned(), child_path));
            Ok(())
        };
        for f in d.fields.iter().rev() {
            match &f.kind {
                MemberType::Structure { struct_impl_hash } => push(&f.name, struct_impl_hash)?,
                MemberType::Scalar(t) if t == "I64" && exact.field_byte_order(&f.name) == ByteOrder::Host => (),
                _ => return Err(validation("unsupported frame component field")),
            }
        }
        for parent in d.parents.iter().rev() {
            push(&parent.name, &parent.struct_impl_hash)?;
        }
        if d.parents.is_empty() && !d.fields.iter().any(|f| matches!(f.kind,MemberType::Structure{..})) {
            let (_, leaf, _) = super::structural_result::cleanup_layout(package, &pin)?;
            if leaf != exact { return Err(validation("changed frame leaf layout")); }
        }
        plan.operation(&d, &pin, &layout, &exact, &path)?;
        let edge = plan.cleanups.pop().ok_or_else(|| validation("missing frame release"))?;
        operations.push(checked_frame_edge(package, edge, d)?);
    }
    let mut edges = operations.into_iter();
    let mut root = edges.next().ok_or_else(||validation("missing frame root"))?;
    if edges.len() != 0 { root["components"] = Value::Array(edges.collect()); }
    Ok(root)
}

fn checked_frame_edge(package: &Package, mut edge: Value, d: llmlang_spg::structure::Declaration) -> Result<Value> {
    use llmlang_spg::named_function_text::record_mutation::{Body, Step, Read};
    let id = edge["callee_impl_hash"].as_str().ok_or_else(|| validation("missing frame release implementation"))?;
    let body: Body = serde_json::from_value(package.tables["functions"][id]["canonical_body"]["body"].clone())?;
    if !matches!(body.returned, Read::Unit) || !body.steps.iter().all(|s|
        matches!(s, Step::Write { value: Read::I64(_), .. })) {
        return Err(validation("unclassified frame release helper"));
    }
    let required = edge["required_contract_hash"].as_str().ok_or_else(||validation("missing frame requirement"))?;
    let provided = edge["provided_contract_hash"].as_str().ok_or_else(||validation("missing frame release scheduling declaration"))?;
    let mask = |hash:&str| {
        let bits = package.tables["contract_rules"].values()
            .find(|r| r["contract_hash"] == hash && r["kind"] == "scheduling_effects")
            .and_then(|r| r["predicate"]["scheduling_effects"]["allowed_mask"].as_u64())
            .and_then(|m| u32::try_from(m).ok()).ok_or_else(|| validation("missing frame release mask"))?;
        llmlang_spg::scheduling::SchedulingClause::from_mask(bits).map_err(validation)
    };
    let public = mask(required)?;
    if public != public.in_coroutine() || public.check_provider(Some(mask(provided)?)) != llmlang_spg::SchedulingExclusionCheck::Satisfied {
        return Err(validation("thread_block or wider provider in frame release"));
    }
    let provider = &package.tables["functions"][id];
    let contract = d.contract_hash.ok_or_else(|| validation("missing owner invariant"))?;
    let rules: Vec<_> = package.tables["contract_rules"].values().filter(|r| r["contract_hash"] == contract).collect();
    if rules.is_empty() || rules.iter().any(|r| r["kind"] != "invariant") {
        return Err(validation("hosted capture requires static invariant checks"));
    }
    edge["invariant_contract"] = json!(contract);
    edge["release_body_hash"] = provider["body_hash"].clone();
    edge["public_allowed_mask"] = json!(public.allowed_mask());
    Ok(edge)
}
