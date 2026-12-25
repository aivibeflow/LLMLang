//! Check one logical parent occurrence against both its declared revision and
//! its physical slot. Repeated declarations in a diamond have distinct paths.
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

struct Plan<'a> {
    package: &'a Package,
    available: BTreeMap<String, ExactLayout>,
    used: BTreeMap<String, ExactLayout>,
    jobs: Vec<Value>,
    cleanups: Vec<Value>,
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
            if let Some(layout) = super::record_call::retained_layout(self.package, name)? {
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

    fn construct(
        &mut self,
        node: &Initializer,
        pin: &str,
        layout: &str,
        path: &mut Vec<String>,
    ) -> Result<BTreeMap<String, i64>> {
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
        if let Some(operation) = &d.cleanup {
            // Complete 2.5.8.1.1 owners run their operation before
            // recursively dropping parents and own fields in layout order.
            if d.resource.is_some() || d.contract_hash.is_none() {
                return Err(validation("only static non-resource cleanup is modeled"));
            }
            let name = format!("{}.{operation}", d.name);
            let empty = changes::contract_identity(
                &self.package.manifest,
                "function",
                &Value::Null,
                std::iter::empty(),
            )?;
            let provider = super::decimal_write::provider(self.package, &name, &empty)?;
            if provider["canonical_body"]["body"]["kind"]
                != llmlang_spg::named_function_text::record_mutation::KIND
            {
                return Err(validation("unmodeled parent cleanup provider"));
            }
            let (_, job) = super::record_mutation::checked(self.package, provider)?;
            if job["cleanup_provider"] != true
                || (job["rules"][0]["struct_impl_hash"] != pin && job["struct_impl_hash"] != pin)
            {
                return Err(validation("wrong exact parent cleanup operation"));
            }
            self.cleanups
                .push(json!({"component_path":path,"struct_impl_hash":pin,
                "callee_impl_hash":provider["impl_hash"],"required_contract_hash":empty,
                "type_hash":exact.type_hash().map_err(validation)?,"layout_hash":layout}));
        }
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
            let values = self.construct(child, &parent.struct_impl_hash, nested, path)?;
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
                let values = self.construct(value, struct_impl_hash, nested, path)?;
                path.pop();
                for (key, v) in values {
                    fields.insert(format!("{name}.{key}"), v);
                }
                continue;
            }
            let Initializer::I64(value) = value else {
                return Err(validation("expected direct I64 initializer"));
            };
            if &field.name != name
                || field.kind != MemberType::Scalar("I64".into())
                || exact.field_byte_order(name) != ByteOrder::Host
            {
                return Err(validation(
                    "initialize host I64 fields in declaration order",
                ));
            }
            fields.insert(name.clone(), *value);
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
    pub call: super::obligations::ResolvedCall,
}

impl Factory {
    pub fn select(
        self,
        package: &Package,
        catalog: &native::Catalog,
    ) -> Result<Vec<super::obligations::ResolvedCall>> {
        super::decimal_write::select_named_bindings(package, catalog, [self.call], [&self.name])
    }
}

pub(super) fn factory(row: &Value) -> Result<Option<Factory>> {
    if row["canonical_body"]["body"]["kind"] != parent_record::KIND {
        return Ok(None);
    }
    let Some(name) = parent_record::factory_name(
        row["named_text"]["text"]
            .as_str()
            .ok_or_else(|| validation("missing named initializer"))?,
    )
    .map_err(validation)?
    else {
        return Ok(None);
    };
    let invalid = || validation("expected a pinned first parent factory");
    let init: Initializer =
        serde_json::from_value(row["canonical_body"]["body"]["initializer"].clone())?;
    let Initializer::Fallible { complete, .. } = init else {
        return Err(invalid());
    };
    let Initializer::Record { members, .. } = *complete else {
        return Err(invalid());
    };
    let Some((_, Initializer::Factory { reference, .. })) = members.into_iter().next() else {
        return Err(invalid());
    };
    reference.validate().map_err(validation)?;
    Ok(Some(Factory {
        name,
        call: super::obligations::ResolvedCall {
            callee_impl_hash: reference.impl_hash,
            required_contract_hash: reference.required_contract_hash,
            binding: None,
        },
    }))
}

pub(super) fn project(
    package: &Package,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value, CheckedRow, Vec<Value>)> {
    changes::check_exact_function_contract(package, provided)?;
    if target != native::LINUX_X86_64
        || package.tables["contract_rules"]
            .values()
            .any(|r| r["contract_hash"] == provided)
    {
        return Err(validation(
            "parent record requires Linux x86-64 and an empty function contract",
        ));
    }
    let mut plan = Plan {
        package,
        available: changes::exact_layouts(package, &[])?,
        used: BTreeMap::new(),
        jobs: Vec::new(),
        cleanups: Vec::new(),
    };
    let root = sig.typed["result"]["struct_impl_hash"]
        .as_str()
        .or_else(|| sig.typed["result"]["result"][0]["struct_impl_hash"].as_str())
        .ok_or_else(|| validation("missing parent record result"))?;
    let declaration = native_record::declaration(package, root)?;
    if declaration.parents.is_empty() {
        return Err(validation("missing parent declaration"));
    }
    let layout = plan.selected(&declaration.name)?;
    let ty = plan
        .available
        .get(&layout)
        .ok_or_else(|| validation("missing selected root layout"))?
        .type_hash()
        .map_err(validation)?;
    use llmlang_spg::{
        canonical_ast::{BodyType, DirectCall, RecordCallSignature},
        named_function_text::ScalarReference,
    };
    let mut refs = Vec::new();
    let mut initializer = None;
    if let Some(name) = parent_record::factory_name(source).map_err(validation)? {
        let provider = super::decimal_write::provider(package, &name, provided)?;
        let body = &provider["canonical_body"]["body"];
        if body["kind"] != parent_record::KIND
            || !body["initializer"]["record"].is_object()
            || parent_record::factory_name(
                provider["named_text"]["text"]
                    .as_str()
                    .ok_or_else(|| validation("missing factory source"))?,
            )
            .map_err(validation)?
            .is_some()
        {
            return Err(validation("expected a closed nullary record factory"));
        }
        // Acyclic by construction: the selected factory has only literal
        // inputs. Replay it before using its return value as a proof term.
        checked(package, provider)?;
        let type_hash = body["type_hash"]
            .as_str()
            .ok_or_else(|| validation("missing factory type"))?;
        let reference = DirectCall {
            impl_hash: provider["impl_hash"]
                .as_str()
                .ok_or_else(|| validation("missing factory pin"))?
                .into(),
            required_contract_hash: provided.into(),
        };
        initializer = Some((
            reference.clone(),
            type_hash,
            serde_json::from_value::<Initializer>(body["initializer"].clone())?,
        ));
        refs.push(ScalarReference::RecordDirect {
            reference,
            signature: RecordCallSignature {
                parameters: Vec::new(),
                result: BodyType::Record(type_hash.into()),
            },
        });
    }
    let (named, mut node) =
        parent_record::project_with_factory(&sig.typed, source, &ty, &refs).map_err(validation)?;
    let ast = node.ast(&ty).map_err(validation)?;
    let mut syntax: syn::Block = syn::parse_str(&named.text).map_err(validation)?;
    let mut evidence = None;
    if let Some((reference, type_hash, value)) = initializer {
        let Initializer::Fallible { complete, .. } = &mut node else {
            return Err(validation("missing guarded factory"));
        };
        let Initializer::Record { members, .. } = complete.as_mut() else {
            return Err(validation("missing factory destination"));
        };
        let (field, slot) = members
            .first_mut()
            .ok_or_else(|| validation("missing first parent"))?;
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
        *slot = value;
        let Some(syn::Stmt::Local(local)) = syntax.stmts.first_mut() else {
            return Err(validation("missing factory local"));
        };
        let Some(syn::Expr::Call(call)) = local.init.as_mut().map(|init| init.expr.as_mut()) else {
            return Err(validation("missing factory call"));
        };
        let symbol = native::source_symbol(&reference.impl_hash);
        call.func = Box::new(syn::parse_quote!(#symbol));
        evidence = Some(
            json!({"component_path":[field],"callee_impl_hash":reference.impl_hash,"required_contract_hash":provided,"type_hash":type_hash}),
        );
    }
    let mut failure = None;
    let complete = if let Initializer::Fallible {
        complete,
        initialized,
        error,
    } = &node
    {
        let owned = declaration
            .fields
            .iter()
            .take_while(|f| matches!(f.kind, MemberType::Structure { .. }))
            .count();
        if *initialized > declaration.parents.len() + owned || declaration.contract_hash.is_none() {
            return Err(validation("invalid partial constructor prefix"));
        }
        failure = Some((*initialized, *error));
        complete.as_ref()
    } else {
        &node
    };
    plan.construct(complete, root, &layout, &mut Vec::new())?;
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
            let sequence = prefix
                .iter()
                .rev()
                .flat_map(|parent| {
                    plan.cleanups
                        .iter()
                        .filter(move |c| c["component_path"][0] == **parent)
                })
                .collect::<Vec<_>>();
            job["partial_initialization"] =
                json!({"initialized":prefix,"error":error,"cleanup_sequence":sequence});
        }
        if !plan.cleanups.is_empty() {
            job["cleanup_sequence"] = json!(plan.cleanups);
        }
        job["root_type_hash"] = json!(ty);
        job["root_layout_hash"] = json!(layout);
        job["construction"]["root_struct_impl_hash"] = json!(root);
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

// Walk physical occurrences, not just unique revisions. A shared declaration
// reached through left and right denotes two independent sets of facts.
pub(super) fn mutation(
    package: &Package,
    body: &llmlang_spg::named_function_text::record_mutation::Body,
    syntax: syn::Block,
    projections: &[Vec<String>],
    cleanup: bool,
) -> Result<(CheckedRow, Value)> {
    use llmlang_spg::{
        named_function_text::record_mutation::Step,
        structure::{receiver_type, CopyPolicy},
    };
    let (root, _) =
        receiver_type(&body.parameters[0]).ok_or_else(|| validation("expected parent owner"))?;
    let mut plan = Plan {
        package,
        available: changes::exact_layouts(package, &[])?,
        used: BTreeMap::new(),
        jobs: Vec::new(),
        cleanups: Vec::new(),
    };
    let root_layout = plan.selected(&native_record::declaration(package, root)?.name)?;
    let mut pending = vec![(root.to_owned(), root_layout.clone(), Vec::<String>::new())];
    let mut fields = std::collections::BTreeSet::new();
    let mut scopes = Vec::new();
    while let Some((pin, layout, path)) = pending.pop() {
        let decl = native_record::declaration(package, &pin)?;
        let exact = plan
            .available
            .get(&layout)
            .ok_or_else(|| validation("missing parent mutation layout"))?;
        if exact.declaration_hash() != pin
            || plan.selected(&decl.name)? != layout
            // Projected arguments are checked reborrows. Only the scalar
            // leaves are copied, even when their containing owner is linear.
            || (!cleanup && decl.cleanup.is_some())
            || (!cleanup && projections.is_empty() && decl.copy_policy != CopyPolicy::Copyable)
            || (cleanup && path.is_empty() && decl.cleanup.is_none())
            || decl.resource.is_some()
            || decl.variants.is_some()
        {
            return Err(validation(
                "parent mutation requires compatible selected parent layouts",
            ));
        }
        for field in decl.fields {
            if let MemberType::Structure { struct_impl_hash } = field.kind {
                let nested = exact
                    .nested_layout_hash(&field.name)
                    .ok_or_else(|| validation("missing nested field layout"))?;
                let mut key = path.clone();
                key.push(field.name);
                pending.push((struct_impl_hash, nested.to_owned(), key));
                continue;
            }
            if field.kind != MemberType::Scalar("I64".into())
                || exact.field_byte_order(&field.name) != ByteOrder::Host
            {
                return Err(validation("parent mutation requires host I64 fields"));
            }
            let mut key = path.clone();
            key.push(field.name);
            fields.insert(key);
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
        if !fields.contains(&path) {
            return Err(validation("unknown projected record field"));
        }
        Ok(path)
    };
    use llmlang_spg::named_function_text::record_mutation::Read;
    for step in &body.steps {
        match step {
            Step::ParentWrite { path, value } if projections.is_empty() && !cleanup => {
                if !fields.contains(path) {
                    return Err(validation("unknown parent field path"));
                }
                writes.push(json!({"path":path,"value":value}));
            }
            Step::Write { slot, field, value } => {
                let path = place(*slot, field)?;
                writes.push(match value {
                    Read::I64(v) => json!({"path":path,"value":v}),
                    Read::Field { slot, field } if !cleanup => {
                        json!({"path":path,"source":place(*slot,field)?})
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
    let root_type = plan.used[root].type_hash().map_err(validation)?;
    if !scopes.iter().any(|s| s["struct_impl_hash"] == root) {
        return Err(validation("missing enclosing structure invariant"));
    }
    let job = json!({"struct_impl_hash":root,"root_type_hash":root_type,"root_layout_hash":root_layout,"signature":{"roles":[]},
        "composed_mutation":{"scopes":scopes,"writes":writes,"explicit_parent":true,"disjoint_parent_writes":writes.len()>1}});
    Ok((
        CheckedRow {
            body: syntax,
            layouts: plan.used,
        },
        job,
    ))
}
