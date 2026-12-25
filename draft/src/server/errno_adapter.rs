//! Conditional admission for current Linux errno storage and descriptor calls.
use super::{
    changes, dependent_syscall, hash, native,
    obligations::{self, ResolvedCall},
    primitive_contracts, publication, syscall_contracts,
    unified_resolution::RequiredPins,
    unified_source, validation, Package, Program, Result, Server,
};
pub(super) use llmlang_spg::canonical_ast::errno_adapter::Op;
use llmlang_spg::{
    canonical_ast::{errno_adapter::KIND, PackageCall},
    semantic_identity::SemanticFunction,
    unified_imports::{self, ImportType},
};
use quote::ToTokens;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Block};

const BUILTIN: &str = "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc";
const SYSCALLS: &str = "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d";
const TARGET: native::Target<'static> = native::LINUX_X86_64;
pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == KIND
}

pub(super) fn contract(
    package: &Package,
    op: Op,
    provided: &str,
    target: native::Target<'_>,
) -> Result<Value> {
    changes::check_exact_function_contract(package, provided)?;
    let mut rules = package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == provided);
    let rule = rules
        .next()
        .ok_or_else(|| validation("missing errno postcondition"))?;
    if target != TARGET
        || rules.next().is_some()
        || rule["kind"] != "ensures"
        || rule["predicate"] != op.predicate()
        || !rule["check_boundary"].is_null()
    {
        return Err(validation("expected exact Linux errno postcondition"));
    }
    Ok(rule["rule_hash"].clone())
}

pub(super) struct Plan {
    pub op: Op,
    pub refs: Vec<PackageCall>,
    pub calls: Vec<ResolvedCall>,
    pub proof: Value,
    pub edges: BTreeMap<String, Value>,
}

// The lseek model permits the entire signed word domain. Only the Linux
// error interval is negated. In particular INT64_MIN is forwarded unchanged.
fn error_bounds() -> Result<Value> {
    use super::linear_certificate::{implies, Inequality};
    let bound = |sign, upper| Inequality {
        coefficients: [sign, 0, 0],
        upper,
    };
    let guard = [bound(-1, 4095), bound(1, -1)];
    if !implies(&guard, &[0], bound(-1, i32::MAX.into())) || !implies(&guard, &[1], bound(1, -1)) {
        return Err(validation("unproved errno conversion"));
    }
    Ok(json!({"guard":guard,"stored":"-raw","unchanged":[[i64::MIN,-4096],[0,i64::MAX]]}))
}

fn descriptor(server: &Server, provider: &Program, id: &str, op: Op) -> Result<Value> {
    let row = &provider.tables["functions"][id];
    let requirement = dependent_syscall::scoped_requirement(&row["canonical_body"])?
        .ok_or_else(|| validation("missing descriptor primitive"))?;
    let members =
        publication::verification_members(server, provider, TARGET, &BTreeSet::from([id]))?;
    let package = server.combined_package(provider)?;
    let bindings = native::CallBindings {
        package_links: members.links,
        dependent_bindings: members.dependent_bindings,
        ..Default::default()
    };
    let primitive = dependent_syscall::resolved_scoped_call(&package, row, requirement, &bindings)?;
    let function = SemanticFunction::from_row(id, row).map_err(validation)?;
    let reviewed = dependent_syscall::ordinary_review(&package, &function, &primitive)?
        .ok_or_else(|| validation("unapproved errno provider"))?;
    let valid = match op {
        Op::Close => {
            syscall_contracts::is_recorded_close_effect(&reviewed["conditional_descriptor"])?
        }
        Op::Seek => reviewed["conditional_seek"]["rule"]["syscall"] == "lseek",
        _ => false,
    };
    let (key, edge) = obligations::compatibility_row(
        &provider.manifest,
        id,
        &function.provided_contract_hash,
        &primitive.required_contract_hash,
        &primitive,
    )?;
    let mut stored = provider.tables["verification_obligations"]
        .iter()
        .filter(|(_, e)| e["kind"] == "call_compatibility" && e["caller_impl_hash"] == id);
    if !valid || stored.next() != Some((&key, &edge)) || stored.next().is_some() {
        return Err(validation("changed descriptor premise or obligation"));
    }
    Ok(reviewed)
}

pub(super) fn derive(
    server: &Server,
    owner: &Program,
    id: &str,
    row: &Value,
    replay: bool,
) -> Result<Plan> {
    let package = owner.package();
    let function = SemanticFunction::from_row(id, row).map_err(validation)?;
    let (op, refs) = Op::decode(&function.canonical_body).map_err(validation)?;
    let provided = &function.provided_contract_hash;
    let rule = contract(&package, op, provided, (&function.arch, &function.os))?;
    if owner.name != "libc" || function.named_text.is_none() {
        return Err(validation("errno adapter requires an ordinary libc owner"));
    }
    llmlang_spg::resolve_function_signature(
        &package.manifest,
        &function.function_signature_hash,
        op.signature(),
    )
    .map_err(validation)?;
    let imports =
        unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let mut calls = vec![];
    let mut assumptions = vec![];
    let mut evidence = vec![];
    for reference in &refs {
        changes::exact_package_requirement_admission(&package)(reference).map_err(validation)?;
        let slot = &reference.package_slot;
        let import = unified_imports::resolve_import(&imports, slot, ImportType::NativePackage)
            .map_err(validation)?;
        let (_, provider) = pins
            .select(server, owner, import)?
            .ok_or_else(|| validation("missing errno dependency"))?;
        let inputs = provider.publication_inputs()?;
        let expected = if slot == "builtin" {
            (BUILTIN, json!({}))
        } else {
            (SYSCALLS, json!({"builtin:native_package":BUILTIN}))
        };
        if import.version.is_none()
            || inputs["version_hash"] != expected.0
            || inputs["imports"] != expected.1
        {
            return Err(validation(
                "errno adapter requires the reviewed provider graph",
            ));
        }
        let role = &reference.qualified_interface;
        let binding = publication::select_package_binding(provider, reference, role, TARGET)?;
        let pin = binding.implementation_hash;
        if binding.interface_hash != reference.required_interface_hash
            || provider.tables["functions"][pin]["provided_contract_hash"]
                != reference.required_contract_hash
        {
            return Err(validation("changed errno binding"));
        }
        if slot == "builtin" {
            let name = role.replace("builtin.", "builtin__");
            let model = llmlang_spg::primitive::errno_evidence(&name)
                .ok_or_else(|| validation("unknown errno registration"))?;
            let resolved =
                unified_source::registered_builtin_selection(provider, reference, &name, TARGET)?;
            let local = provider.package();
            let boundaries = primitive_contracts::resolve(
                &local,
                &BTreeSet::from([pin]),
                &BTreeMap::new(),
                TARGET,
            )?;
            let [boundary] = boundaries.rows.as_slice() else {
                return Err(validation("missing errno storage premise"));
            };
            if resolved != pin
                || !boundaries.missing.is_empty()
                || boundary["status"] != "ASSUMED"
                || boundary["primitive_contract"] != model
                || boundary["primitive"] != name
                || boundary["implementation_hash"] != pin
            {
                return Err(validation("wrong errno storage registration"));
            }
            assumptions.push(boundary["primitive_contract_hash"].clone());
            evidence.push(boundary.clone());
        } else {
            let review = descriptor(server, provider, pin, op)?;
            assumptions.push(json!(format!(
                "sha256:{}",
                review["catalog_digest"]
                    .as_str()
                    .ok_or_else(|| validation("missing catalog digest"))?
            )));
            evidence.push(review);
        }
        calls.push(ResolvedCall {
            callee_impl_hash: pin.into(),
            required_contract_hash: reference.required_contract_hash.clone(),
            binding: Some(binding.resolved_dependent_binding(TARGET, &inputs)?),
        });
    }
    let mut proof = json!({"status":"CHECKED_CONDITIONAL","rule_hash":rule,"operation":op.name(),"calls":calls,"providers":evidence,"assumptions":assumptions,"selector":["non_null_task","fallback_non_null_thread"],"bounds":op.syscall().map(|_|error_bounds()).transpose()?});
    let query = hash(&("llmlang-errno-adapter/v1", TARGET, &function, &proof))?;
    proof["query_hash"] = json!(query);
    let mut edges = BTreeMap::new();
    for call in &calls {
        let (_, mut edge) = obligations::compatibility_row(
            &package.manifest,
            id,
            provided,
            &call.required_contract_hash,
            call,
        )?;
        edge["verification_context_hash"] = json!(hash(&(
            "llmlang-errno-context/v1",
            &edge["verification_context_hash"],
            &query
        ))?);
        edge.as_object_mut().unwrap().remove("obligation_hash");
        let key = hash(&("llmlang-verification-obligation/v1", &edge))?;
        edge["obligation_hash"] = json!(key);
        edges.insert(key, edge);
    }
    if edges.len() != calls.len()
        || replay
            && !package.tables["verification_obligations"]
                .iter()
                .filter(|(_, e)| e["kind"] == "call_compatibility" && e["caller_impl_hash"] == id)
                .eq(edges.iter())
    {
        return Err(validation("changed errno call obligations"));
    }
    Ok(Plan {
        op,
        refs,
        calls,
        proof,
        edges,
    })
}

impl Plan {
    pub(super) fn lower(
        &self,
        id: &str,
        bindings: &native::CallBindings,
        target: native::Target<'_>,
    ) -> Result<Block> {
        for (reference, call) in self.refs.iter().zip(&self.calls) {
            let site = (id.to_owned(), reference.clone());
            if target != TARGET
                || bindings.package_links.get(&site) != Some(&call.callee_impl_hash)
                || bindings.dependent_bindings.get(&site) != call.binding.as_ref()
            {
                return Err(validation("unlinked errno provider"));
            }
        }
        let symbol = |i: usize| native::source_symbol(&self.calls[i].callee_impl_hash);
        let n = self.calls.len();
        let task = symbol(n - 2);
        let thread = symbol(n - 1);
        let active: Block = parse_quote!({let task=unsafe{#task()};let thread_slot=unsafe{#thread()};if task.is_null(){thread_slot}else{task}});
        Ok(match self.op {
            Op::Location => parse_quote!({Ok(#active)}),
            Op::Get => parse_quote!({let slot=#active;Ok(unsafe{*slot})}),
            Op::Set => parse_quote!({let slot=#active;unsafe{*slot=value;}Ok(())}),
            Op::Close | Op::Seek => {
                let provider = symbol(0);
                let call: syn::Expr = if self.op == Op::Close {
                    parse_quote!(#provider(fd as u32)?)
                } else {
                    parse_quote!(#provider(fd as u32,offset,whence as u32)?)
                };
                let success: syn::Expr = if self.op == Op::Close {
                    parse_quote!(0i32)
                } else {
                    parse_quote!(raw)
                };
                parse_quote!({let raw=#call;if raw>=-4095i64&&raw<0i64{let slot=#active;unsafe{*slot=(-raw) as i32;}Ok(-1)}else{Ok(#success)}})
            }
        })
    }
    pub(super) fn check_assembled(&self, id: &str, file: &syn::File) -> Result<()> {
        let symbol = native::source_symbol(id);
        let mut found = None;
        for item in &file.items {
            let items = match item {
                syn::Item::Mod(m) => m
                    .content
                    .as_ref()
                    .map_or(&[][..], |(_, items)| items.as_slice()),
                _ => std::slice::from_ref(item),
            };
            for item in items {
                if let syn::Item::Fn(f) = item {
                    if f.sig.ident == symbol && found.replace(f).is_some() {
                        return Err(validation("duplicate errno emission"));
                    }
                }
            }
        }
        let f = found.ok_or_else(|| validation("missing errno emission"))?;
        let pins = self
            .calls
            .iter()
            .map(|call| format!("llmlang_source_{}", call.callee_impl_hash))
            .collect::<Vec<_>>();
        let slot=format!("{{let task=unsafe{{{}()}};let thread_slot=unsafe{{{}()}};if task.is_null(){{thread_slot}}else{{task}}}}",pins[pins.len()-2],pins[pins.len()-1]);
        let expected = match self.op {
            Op::Location => format!("{{Ok({slot})}}"),
            Op::Get => format!("{{let slot={slot};Ok(unsafe{{*slot}})}}"),
            Op::Set => format!("{{let slot={slot};unsafe{{*slot=value;}}Ok(())}}"),
            Op::Seek | Op::Close => {
                let (operands, result) = if self.op == Op::Seek {
                    ("fd as u32,offset,whence as u32", "raw")
                } else {
                    ("fd as u32", "0i32")
                };
                format!("{{let raw={}({operands})?;if raw >= -4095i64 && raw < 0i64 {{let slot={slot};unsafe{{*slot=(-raw) as i32;}}Ok(-1)}}else{{Ok({result})}}}}",pins[0])
            }
        };
        let expected: Block = syn::parse_str(&expected).map_err(validation)?;
        if f.block.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(validation(
                "assembled errno selection, effect or result changed",
            ));
        }
        Ok(())
    }
}

/// Recover the selector from the actual named body, and check both task
/// presence cases against the reachable primitive edges. Only the exact
/// single load/store or guarded error store can consume the selected slot.
pub(super) fn origin(
    row: &Value,
    id: &str,
    plan: &Plan,
    boundaries: &primitive_contracts::Boundaries<'_>,
    mut check: Value,
) -> Result<Value> {
    use syn::{Expr, Stmt};
    let source = row["named_text"]["text"]
        .as_str()
        .ok_or_else(|| validation("missing errno source"))?;
    let body = syn::parse_str::<Block>(source).map_err(validation)?;
    let [Stmt::Expr(Expr::Unsafe(scope), None)] = body.stmts.as_slice() else {
        return Err(validation("missing errno scope"));
    };
    let slot = match plan.op {
        Op::Location => &scope.block,
        Op::Get | Op::Set | Op::Seek | Op::Close => {
            let stmts = if plan.op.syscall().is_some() {
                let [Stmt::Local(_), Stmt::Expr(Expr::If(branch), None)] =
                    scope.block.stmts.as_slice()
                else {
                    return Err(validation("missing error branch"));
                };
                &branch.then_branch.stmts
            } else {
                &scope.block.stmts
            };
            let Some(Stmt::Local(binding)) = stmts.first() else {
                return Err(validation("expected current slot binding"));
            };
            let Some(Expr::Block(slot)) = binding.init.as_ref().map(|i| i.expr.as_ref()) else {
                return Err(validation("expected current slot selector"));
            };
            let actual: Block = syn::parse2(quote::quote!({#(#stmts)*})).map_err(validation)?;
            let block = &slot.block;
            let expected: Block = match plan.op {
                Op::Get => parse_quote!({let slot=#block; *slot}),
                Op::Set => parse_quote!({let slot=#block; *slot=value;}),
                Op::Seek => parse_quote!({let slot=#block; *slot=(-raw) as I32; -1i64}),
                Op::Close => parse_quote!({let slot=#block; *slot=(-raw) as I32; -1i32}),
                Op::Location => unreachable!(),
            };
            if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
                return Err(validation("changed current slot access"));
            }
            block
        }
    };
    let selector = quote::quote!({unsafe #slot}).to_string();
    super::pointer_origin::current_errno(&selector, id, boundaries, &mut check)
        .ok_or_else(|| validation("unverified active errno pointer"))?;
    if check["status"] != "VERIFIED"
        || check["primitive_assumptions"]
            != json!(&plan.proof["assumptions"].as_array().unwrap()[plan.calls.len() - 2..])
    {
        return Err(validation("mismatched errno origin assumptions"));
    }
    check["access"] = json!(match plan.op {
        Op::Location => "location",
        Op::Get => "read",
        Op::Set => "write",
        _ => "error_store",
    });
    Ok(check)
}
