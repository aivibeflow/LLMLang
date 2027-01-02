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

mod scalar_emission;

const TARGET: native::Target<'static> = native::LINUX_X86_64;
pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == KIND
}

pub(super) mod forward;

pub(super) fn contract(
    package: &Package,
    op: Op,
    provided: &str,
    target: native::Target<'_>,
) -> Result<Value> {
    if target != TARGET {
        return Err(validation("expected exact Linux errno postcondition"));
    }
    public_rule(package, op, provided)
}

fn public_rule(package: &Package, op: Op, provided: &str) -> Result<Value> {
    changes::check_exact_function_contract(package, provided)?;
    let mut rules = package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == provided);
    let rule = rules
        .next()
        .ok_or_else(|| validation("missing errno postcondition"))?;
    if rules.next().is_some()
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

/// Check the success cast against the exact selected scalar domain. The
/// encoded errors are disjoint from success and covered by error_bounds.
fn scalar_bounds(review: &Value, op: Op) -> Result<Value> {
    use super::linear_certificate::{implies, Inequality};
    let rule = &review["conditional_scalar"]["rule"];
    let fd = matches!(op, Op::Dup | Op::Dup3);
    let maximum = if fd { i32::MAX } else { 0 };
    if rule["state"] != "recorded"
        || rule["syscall"].as_str() != op.syscall()
        || rule["outcome"]
            != json!({"kind":"value_range","min_success":0,"max_success":maximum,"can_fail":true,"meaning":if fd {"file_descriptor"} else {"status"}})
    {
        return Err(validation("wrong scalar errno domain"));
    }
    let bound = |sign, upper| Inequality {
        coefficients: [sign, 0, 0],
        upper,
    };
    let success = [bound(-1, 0), bound(1, maximum.into())];
    if !implies(&success, &[0], bound(-1, 0)) || !implies(&success, &[1], bound(1, i32::MAX.into()))
    {
        return Err(validation("unproved descriptor narrowing"));
    }
    let mut proof = error_bounds()?;
    proof["caller_premises"] =
        json!(["exclusive_current_errno_slot", "no_intervening_slot_change"]);
    proof["unchanged"] = json!([[0, maximum]]);
    proof["success"] = json!({"premises":success,"result":"raw as I32","errno":"unchanged"});
    Ok(proof)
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
        Op::Dup | Op::Dup3 | Op::Fsync | Op::Ftruncate | Op::Fchmod => {
            // The full range check is attached to the caller query below.
            reviewed["conditional_scalar"]["rule"]["syscall"].as_str()
                == op.syscall()
        }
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
    if function.named_text.is_none() {
        return Err(validation("errno adapter requires named source"));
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
    let authority = syscall_contracts::primitive_owner()?;
    let primitive_version = syscall_contracts::primitive_version()?;
    for (reference, role) in refs.iter().zip(op.roles()) {
        changes::exact_package_requirement_admission(&package)(reference).map_err(validation)?;
        let slot = &reference.package_slot;
        let import = unified_imports::resolve_import(&imports, slot, ImportType::NativePackage)
            .map_err(validation)?;
        let (_, provider) = pins
            .select(server, owner, import)?
            .ok_or_else(|| validation("missing errno dependency"))?;
        let inputs = provider.publication_inputs()?;
        let storage = matches!(role, llmlang_spg::canonical_ast::errno_adapter::TASK
            | llmlang_spg::canonical_ast::errno_adapter::THREAD);
        if storage {
            if slot != authority || import.version.as_deref() != Some(primitive_version)
                || inputs["version_hash"] != primitive_version || inputs["imports"] != json!({}) {
                return Err(validation("errno adapter requires the reviewed primitive authority"));
            }
        } else {
            if import.version.as_deref() != Some(syscall_contracts::descriptor_version()?) {
                return Err(validation("errno adapter requires the reviewed descriptor version"));
            }
            syscall_contracts::check_descriptor(provider, reference, role)?;
        }
        let binding = publication::select_package_binding(provider, reference, &reference.qualified_interface, TARGET)?;
        let pin = binding.implementation_hash;
        if binding.interface_hash != reference.required_interface_hash
            || provider.tables["functions"][pin]["provided_contract_hash"]
                != reference.required_contract_hash
        {
            return Err(validation("changed errno binding"));
        }
        if storage {
            let name = format!("builtin__{role}");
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
    let bounds = match op {
        Op::Close | Op::Seek => Some(error_bounds()?),
        Op::Dup | Op::Dup3 | Op::Fsync | Op::Ftruncate | Op::Fchmod => {
            Some(scalar_bounds(&evidence[0], op)?)
        }
        _ => None,
    };
    let mut proof = json!({"status":"CHECKED_CONDITIONAL","rule_hash":rule,"operation":format!("{}.{}", owner.name, op.role()),"calls":calls,"providers":evidence,"assumptions":assumptions,"selector":["non_null_task","fallback_non_null_thread"],"bounds":bounds});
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

// Compare parameter names as well as widths. In particular, interchanging
// oldfd and newfd leaves both the Rust types and the body tokens unchanged.
fn check_signature(op: Op, symbol: &syn::Ident, item: &syn::ItemFn) -> Result<()> {
    let (args, result) = match op {
        Op::Location => ("", "*mut I32"),
        Op::Get => ("", "I32"),
        Op::Set => ("value: I32", "()"),
        Op::Close | Op::Dup | Op::Fsync => ("fd: I32", "I32"),
        Op::Seek => ("fd: I32, offset: i64, whence: I32", "i64"),
        Op::Dup3 => ("oldfd: I32, newfd: I32, flags: I32", "I32"),
        Op::Ftruncate => ("fd: I32, length: i64", "I32"),
        Op::Fchmod => ("fd: I32, mode: u32", "I32"),
    };
    let safety = if op == Op::Location { "unsafe " } else { "" };
    let expected: syn::Signature = syn::parse_str(&format!(
        "{safety}fn {symbol}({args}) -> core::result::Result<{result}, LlmlangError>"
    ))
    .map_err(validation)?;
    if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed assembled {} signature", op.role())));
    }
    Ok(())
}

impl Plan {
    pub(super) fn annotate(&self, hash: &str, check: &mut Value) {
        check["implementation_hash"] = json!(hash);
        check["predicate"] = json!(self.op.predicate());
        check["rule_hash"] = self.proof["rule_hash"].clone();
        check["errno_adapter"] = self.proof.clone();
        if matches!(self.op, Op::Dup | Op::Dup3) {
            // A checked integer conversion cannot mint or displace an owner.
            check["descriptor_authority"] = json!({
                "status": "UNSUPPORTED", "profile": "linux_file_descriptor",
                "scalar_query_hash": self.proof["query_hash"],
                "missing_relation": if self.op == Op::Dup3 {
                    "atomic_replacement_with_destination_authority"
                } else { "fresh_acquisition_from_borrowed_source" },
            });
        }
    }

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
            _ => {
                let provider = symbol(0);
                let call: syn::Expr = match self.op {
                    Op::Close | Op::Dup | Op::Fsync => parse_quote!(#provider(fd as u32)?),
                    Op::Seek => parse_quote!(#provider(fd as u32,offset,whence as u32)?),
                    Op::Dup3 => parse_quote!(#provider(oldfd as u32,newfd as u32,flags)?),
                    Op::Fchmod => parse_quote!(#provider(fd as u32,mode as u16)?),
                    Op::Ftruncate => parse_quote!(#provider(fd as u32,length)?),
                    _ => unreachable!(),
                };
                let success: syn::Expr = match self.op {
                    Op::Close => parse_quote!(0i32),
                    Op::Seek => parse_quote!(raw),
                    _ => parse_quote!(raw as i32),
                };
                parse_quote!({let raw=#call;if raw>=-4095i64&&raw<0i64{let slot=#active;unsafe{*slot=(-raw) as i32;}Ok(-1)}else{Ok(#success)}})
            }
        })
    }
    pub(super) fn check_assembled(&self, id: &str, file: &syn::File) -> Result<()> {
        let f = crate::scoped_emission::unique(file, id)?;
        check_signature(self.op, &native::source_symbol(id), f)?;
        scalar_emission::check(self, f, file)?;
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
            _ => {
                let (operands, result) = match self.op {
                    Op::Seek => ("fd as u32,offset,whence as u32", "raw"),
                    Op::Close => ("fd as u32", "0i32"),
                    Op::Dup | Op::Fsync => ("fd as u32", "raw as i32"),
                    Op::Dup3 => ("oldfd as u32,newfd as u32,flags", "raw as i32"),
                    Op::Ftruncate => ("fd as u32,length", "raw as i32"),
                    Op::Fchmod => ("fd as u32,mode as u16", "raw as i32"),
                    _ => unreachable!(),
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

/// The result and pointer names come from the enclosing declarations.
/// The slot initializer runs before the pointer is bound.
fn access_selector(op: Op, body: &Block) -> Result<&Block> {
    use syn::{ext::IdentExt, Expr, Pat, Stmt};
    let [Stmt::Expr(Expr::Unsafe(scope), None)] = body.stmts.as_slice() else {
        return Err(validation("missing errno scope"));
    };
    if op == Op::Location {
        return Ok(&scope.block);
    }
    let (stmts, raw) = if op.syscall().is_some() {
        let [Stmt::Local(result), Stmt::Expr(Expr::If(branch), None)] =
            scope.block.stmts.as_slice()
        else {
            return Err(validation("missing error branch"));
        };
        let Pat::Ident(name) = &result.pat else {
            return Err(validation("expected syscall result binding"));
        };
        (&branch.then_branch.stmts, Some(&name.ident))
    } else {
        (&scope.block.stmts, None)
    };
    let Some(Stmt::Local(binding)) = stmts.first() else {
        return Err(validation("expected current slot binding"));
    };
    let Pat::Ident(name) = &binding.pat else {
        return Err(validation("expected current slot name"));
    };
    let pointer = &name.ident;
    if raw.is_some_and(|result| result.unraw() == pointer.unraw())
        || (op == Op::Set && pointer.unraw() == "value")
    {
        return Err(validation("current slot captures the stored value"));
    }
    let Some(Expr::Block(slot)) = binding.init.as_ref().map(|i| i.expr.as_ref()) else {
        return Err(validation("expected current slot selector"));
    };
    let actual: Block = syn::parse2(quote::quote!({#(#stmts)*})).map_err(validation)?;
    let block = &slot.block;
    let expected: Block = match (op, raw) {
        (Op::Get, None) => parse_quote!({let #pointer=#block; *#pointer}),
        (Op::Set, None) => parse_quote!({let #pointer=#block; *#pointer=value;}),
        (Op::Seek, Some(result)) => {
            parse_quote!({let #pointer=#block; *#pointer=(-#result) as I32; -1i64})
        }
        (_, Some(result)) => {
            parse_quote!({let #pointer=#block; *#pointer=(-#result) as I32; -1i32})
        }
        _ => return Err(validation("missing syscall result")),
    };
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("changed current slot access"));
    }
    Ok(block)
}

/// Recover the selector from the actual named body, and check both task
/// presence cases against the reachable primitive edges. Only the exact
/// single load/store or guarded error store can consume the selected slot.
pub(super) fn origin(
    package: &Package,
    row: &Value,
    id: &str,
    plan: &Plan,
    boundaries: &primitive_contracts::Boundaries<'_>,
    mut check: Value,
) -> Result<Value> {
    let source = row["named_text"]["text"]
        .as_str()
        .ok_or_else(|| validation("missing errno source"))?;
    let body = syn::parse_str::<Block>(source).map_err(validation)?;
    let slot = access_selector(plan.op, &body)?;
    let selector = quote::quote!({unsafe #slot}).to_string();
    super::pointer_origin::current_errno(package, &selector, id, boundaries, &mut check)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errno_slot_access_distinguishes_shadowing_from_capture() {
        let source = "{ unsafe {
            let status = syscalls::close(fd as U32);
            if status >= -4095i64 && status < 0i64 {
                let cell = {
                    let cell = builtin::libc_task_errno_slot();
                    let fallback = builtin::libc_thread_errno_slot();
                    if c_is_null(cell) { fallback } else { cell }
                };
                *cell = (-status) as I32; -1i32
            } else { 0i32 }
        } }";
        assert_eq!(
            Op::paths(source).unwrap(),
            ["syscalls.close", "builtin.libc_task_errno_slot", "builtin.libc_thread_errno_slot"]
        );
        let checked = |op, text: &str| {
            let block = syn::parse_str(text).unwrap();
            access_selector(op, &block).is_ok()
        };
        assert!(checked(Op::Close, source));
        assert!(!checked(Op::Close, &source.replace("status", "cell")));
        assert!(!checked(Op::Close, &source.replace("-status", "-fd")));
        assert!(!checked(
            Op::Set,
            "{unsafe {let value = {p}; *value = value;}}"
        ));
    }

    #[test]
    fn errno_assembly_rejects_same_body_with_changed_parameters_or_result() {
        let symbol = native::source_symbol(&"a".repeat(64));
        let dup3: syn::ItemFn = parse_quote!(
            fn #symbol(oldfd: I32, newfd: I32, flags: I32) -> core::result::Result<I32, LlmlangError> {
                Ok(oldfd)
            }
        );
        check_signature(Op::Dup3, &symbol, &dup3).unwrap();
        let mut swapped = dup3.clone();
        let mut args = swapped.sig.inputs.iter_mut();
        std::mem::swap(args.next().unwrap(), args.next().unwrap());
        assert!(check_signature(Op::Dup3, &symbol, &swapped).is_err());
        let mut narrowed = dup3;
        narrowed.sig.output = parse_quote!(-> core::result::Result<i16, LlmlangError>);
        assert!(check_signature(Op::Dup3, &symbol, &narrowed).is_err());
        for (op, item) in [
            (Op::Fchmod, parse_quote!(fn #symbol(fd: I32, mode: u16) -> core::result::Result<I32, LlmlangError> {})),
            (Op::Ftruncate, parse_quote!(fn #symbol(fd: I32, length: I32) -> core::result::Result<I32, LlmlangError> {})),
            (Op::Seek, parse_quote!(fn #symbol(fd: I32, offset: u64, whence: I32) -> core::result::Result<i64, LlmlangError> {})),
            (Op::Location, parse_quote!(fn #symbol() -> core::result::Result<*mut I32, LlmlangError> {})),
        ] {
            assert!(check_signature(op, &symbol, &item).is_err());
        }
    }

    #[test]
    fn errno_scalar_bounds_reject_other_roles_and_changed_success_intervals() -> Result<()> {
        let packet = &crate::syscall_contracts::archive()?.packets.scalars;
        for op in [Op::Dup, Op::Dup3, Op::Fsync, Op::Ftruncate, Op::Fchmod] {
            let name = op.syscall().unwrap();
            let rule = packet["contract_rules"].as_object().unwrap().values()
                .map(|r| &r["predicate"]["syscall_boundary"]["entry"])
                .find(|rule| rule["syscall"] == name).unwrap();
            let review = json!({"conditional_scalar":{"rule":rule}});
            let max = if matches!(op, Op::Dup | Op::Dup3) { i32::MAX } else { 0 };
            assert_eq!(scalar_bounds(&review, op)?["unchanged"], json!([[0,max]]));
            for (field, value) in [
                ("min_success", json!(-1)),
                ("max_success", json!(i64::from(max) + 1)),
                ("can_fail", json!(false)),
            ] {
                let mut changed = review.clone();
                changed["conditional_scalar"]["rule"]["outcome"][field] = value;
                assert!(scalar_bounds(&changed, op).is_err());
            }
            let mut changed = review.clone();
            changed["conditional_scalar"]["rule"]["syscall"] = json!("close");
            assert!(scalar_bounds(&changed, op).is_err());
        }
        Ok(())
    }
}
