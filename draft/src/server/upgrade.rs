//! One-time conversion of an offline copy of an earlier server state.

use super::*;

mod f16;
mod f80_copysign;
mod f80_integral;
mod f80_narrowing;
mod f80_integer_narrowings;
mod f80_widenings;
mod ieee_sqrt;
mod unsigned;

const IEEE_SQRT: ieee_sqrt::Sources<'static> = ieee_sqrt::Sources {
    f32: Some(include_str!("upgrade/f32_sqrt.llm")),
    f64: Some(include_str!("upgrade/f64_sqrt_archived.llm")),
    f80: Some(include_str!("upgrade/f80_sqrt_archived.llm")),
};

const ARCHIVED_SYSCALL_COPY: &str = include_str!("upgrade/syscall_copy.llm");

fn archived_syscall_copy_with_errno() -> &'static str {
    static BODY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BODY.get_or_init(|| unsigned::inline_archived_errno_message(ARCHIVED_SYSCALL_COPY.trim_end(), "-result"))
}

pub(super) fn archived_syscall_copy_uses_storage(version: &str, body: &str) -> bool {
    matches!(version,
        llmlang_spg::LANGUAGE_VERSION | llmlang_spg::SMALL_FLOAT_LANGUAGE_VERSION
        | llmlang_spg::UNSIGNED_LANGUAGE_VERSION
    ) && (body == ARCHIVED_SYSCALL_COPY.trim_end() || body == archived_syscall_copy_with_errno())
}

pub(super) const ARCHIVED_SYSCALL_COPIES: &[(&str, &str)] = &[
    ("sha256:8442149bb4e8bd39550e33fda538939f41e525c0c8765982efa2dfaec1aa71db",
     "8178733d692d7ada23cbb8f0a9206110200f7e61e4fdae0ff44d04e4b968c14a"),
    ("860c60eba591de6867b15a6f828664453b5779ae10ae234d08ab09254d6ef5bf",
     "89d9acdc33d1e9821e4aa693d76966208533f3b9e9bdfe5fbd4df6a339919f17"),
];

fn restore_archived_syscall_copy(implementation: &str, body: &str) -> Option<&'static str> {
    let &(_, digest) = ARCHIVED_SYSCALL_COPIES.iter().find(|(id, _)| *id == implementation)?;
    (format!("{:x}", Sha256::digest(body.as_bytes())) == digest)
        .then(archived_syscall_copy_with_errno)
}


// Legacy state may store a snapshot ID in a dependency field. Resolve it
// only while converting an offline copy, then persist the selected version.
fn legacy_dependency_id(server: &Server, name: &str, pin: &str) -> Result<String> {
    if let Some(program) = server.state.snapshots.get(pin) {
        if program.name == name && program.selection.binding_version.is_some() {
            return Ok(pin.to_owned());
        }
    }
    server.dependency(name, pin).map(|(id, _)| id.clone())
}

pub(super) fn migrate(server: &mut Server, format: u8) -> Result<Value> {
    if !matches!(format, 6..=11) {
        return Err(invalid("expected a state format between v6 and v11"));
    }
    let old = &server.state;
    for (id, workspace) in &old.workspaces {
        if workspace.committed.is_none()
            && (workspace.revision != 0 || !workspace.requests.is_empty())
        {
            return Err(conflict(format!("workspace {id} has uncommitted changes")));
        }
    }
    check_state_layout(old)?;

    let mut dependencies = BTreeMap::new();
    for (id, program) in &old.snapshots {
        if snapshot_id(program)? != *id {
            return Err(validation(format!(
                "snapshot {id} failed its identity check"
            )));
        }
        let pins = program
            .manifest
            .dependencies
            .iter()
            .map(|(name, pin)| legacy_dependency_id(server, name, pin))
            .collect::<Result<Vec<_>>>()?;
        dependencies.insert(id.clone(), pins);
    }
    let mut unsigned = if format == 9 {
        unsigned::Migration::new(old, &dependencies)?
    } else {
        unsigned::Migration::default()
    };
    let old = std::mem::take(&mut server.state);

    let mut converted = BTreeMap::new();
    let mut signature_ids = BTreeMap::new();
    let mut implementation_ids = BTreeMap::new();
    let mut remaining = old.snapshots.keys().collect::<BTreeSet<_>>();
    let mut smoke_snapshot = None;
    let mut smoke_executable = false;
    while !remaining.is_empty() {
        let old_id = remaining
            .iter()
            .copied()
            .find(|id| {
                dependencies[*id]
                    .iter()
                    .all(|dep| converted.contains_key(dep))
            })
            .ok_or_else(|| validation("dependency cycle in the old catalog"))?;
        remaining.remove(old_id);
        let mut program = old.snapshots[old_id].clone();
        for (version, dependency_id) in program
            .manifest
            .dependencies
            .values_mut()
            .zip(&dependencies[old_id])
        {
            *version = old.snapshots[dependency_id]
                .selection
                .binding_version
                .as_ref()
                .expect("legacy lookup selected a published version")
                .clone();
        }
        if format == 6 {
            convert_bindings(&mut program)?;
        }
        let migrate_unsigned = unsigned.includes(old_id);
        if format < 8 {
            convert_language(&mut program, &mut signature_ids)?;
        } else if format < 11 {
            convert_registry_digest(&mut program.manifest)?;
            if !migrate_unsigned {
                convert_signature_ids(&mut program)?;
            }
        }
        if format < 10 {
            for function in program.tables.get_mut("functions").unwrap().values_mut() {
                let fields = function.as_object_mut().ok_or_else(|| validation("invalid function"))?;
                if fields.contains_key("arch") || fields.contains_key("os") {
                    return Err(validation("old function unexpectedly has target fields"));
                }
                fields.insert("arch".into(), json!(""));
                fields.insert("os".into(), json!(""));
            }
            if format < 9 {
                convert_contracts(server, &mut program)?;
            } else if migrate_unsigned {
                unsigned.convert(server, old_id, &dependencies[old_id], &mut program)?;
            } else {
                scope_v9_syscalls(server, &mut program)?;
            }
        }
        if format == 11 {
            f80_copysign::convert_v11(&mut program)?;
            if program.manifest.dependencies != old.snapshots[old_id].manifest.dependencies {
                for table in ["verification_obligations", "verification_runs"] {
                    program.tables.get_mut(table).unwrap().clear();
                }
            }
        } else if !migrate_unsigned {
            convert_implementation_ids(server, &mut program, &mut implementation_ids)?;
        }
        verification_runs::migrate_rows(&mut program)?;
        server.validate_edit(&mut program)?;
        let id = snapshot_id(&program)?;
        server.check_binding_version(&program, &id)?;

        if !smoke_executable && !program.tables["bindings"].is_empty() {
            let mut package = server.combined_package(&program)?;
            match server.native_output(&program, &mut package, native::LINUX_X86_64) {
                Ok(output) if output.executable || smoke_snapshot.is_none() => {
                    smoke_snapshot = Some(id.clone());
                    smoke_executable = output.executable;
                }
                Ok(_) => {}
                Err(error) if error.code == "MissingImplementation" => {}
                Err(error) => return Err(error),
            }
        }
        server.state.snapshots.insert(id.clone(), program);
        converted.insert(old_id.clone(), id);
    }

    server.state.sequence = old.sequence;
    for (id, mut workspace) in old.workspaces {
        workspace.base_snapshot = mapped_id(&converted, &workspace.base_snapshot)?.to_owned();
        if let Some(committed) = workspace.committed.as_mut() {
            *committed = mapped_id(&converted, committed)?.to_owned();
        }
        workspace.program = server.state.snapshots[workspace
            .committed
            .as_ref()
            .unwrap_or(&workspace.base_snapshot)]
        .clone();
        // Requests and verification reports certify the old revision context.
        workspace.requests.clear();
        workspace.reports.clear();
        server.state.workspaces.insert(id, workspace);
    }

    regenerate_packages(server, &old.snapshots, &converted)?;
    Ok(json!({"snapshot_ids": converted, "smoke_snapshot_id": smoke_snapshot}))
}

fn convert_registry_digest(manifest: &mut Manifest) -> Result<()> {
    let registry = llmlang_spg::language_component_registry_digest();
    if manifest.language_component_registry_digest.strip_prefix("sha256:") != Some(&registry) {
        return Err(validation("unknown legacy language component registry digest"));
    }
    manifest.language_component_registry_digest = registry;
    Ok(())
}

fn convert_signature_ids(program: &mut Program) -> Result<()> {
    let signatures = program.tables.get_mut("function_signatures").unwrap();
    for (old, mut row) in std::mem::take(signatures) {
        let hash = old
            .strip_prefix("sha256:")
            .filter(|_| row["function_signature_hash"] == old)
            .ok_or_else(|| validation("invalid legacy signature key"))?;
        let text = row["function_signature_content"]
            .as_str()
            .ok_or_else(|| validation("missing legacy signature text"))?;
        llmlang_spg::resolve_function_signature(&program.manifest, hash, text)
            .map_err(validation)?;
        row["function_signature_hash"] = json!(hash);
        signatures.insert(hash.into(), row);
    }
    for row in program.tables.get_mut("functions").unwrap().values_mut() {
        let hash = row["function_signature_hash"]
            .as_str()
            .and_then(|hash| hash.strip_prefix("sha256:"))
            .ok_or_else(|| validation("invalid legacy signature reference"))?;
        row["function_signature_hash"] = json!(hash);
    }
    Ok(())
}

fn convert_implementation_ids(
    server: &Server,
    program: &mut Program,
    migrated: &mut BTreeMap<String, String>,
) -> Result<()> {
    unsigned::retire_archived_builtin_wrappers(program);
    let package = server.combined_package(program)?;
    let catalogs = server.native_catalogs(program)?;
    let functions = program.tables.get_mut("functions").unwrap();
    let mut pending = BTreeMap::new();
    for (old, row) in std::mem::take(functions) {
        let source = row["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("missing legacy function body"))?;
        let pins = if source.contains("call") && !native::is_syscall_wrapper(&program.name, &row) {
            exact_call_pins(source)?
        } else {
            Vec::new()
        };
        pending.insert(old, (row, pins));
    }

    let local: BTreeSet<_> = pending.keys().cloned().collect();
    let mut converted = BTreeMap::new();
    while !pending.is_empty() {
        let old = pending
            .iter()
            .find(|(_, (_, pins))| {
                pins.iter()
                    .all(|(_, callee)| !local.contains(callee) || converted.contains_key(callee))
            })
            .map(|(id, _)| id.clone())
            .ok_or_else(|| validation("cycle among legacy exact calls"))?;
        let (mut row, mut pins) = pending.remove(&old).unwrap();
        let original = row["canonical_body"].clone();
        let mut source = original.as_str().unwrap().to_owned();
        pins.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        for (range, callee) in pins {
            let new = converted
                .get(&callee)
                .or_else(|| migrated.get(&callee))
                .ok_or_else(|| validation(format!("unresolved legacy exact call {callee}")))?;
            if &callee != new {
                source.replace_range(range, &format!("\"{new}\""));
            }
        }
        let archived_tcp = unsigned::rewrite_archived_tcp_echo(&old, source.clone());
        let original_source = original.as_str().unwrap();
        let replayed = restore_archived_syscall_copy(&old, original_source)
            .map(str::to_owned)
            .unwrap_or_else(|| unsigned::rewrite_archived_balance_transfer(&old, original_source, archived_tcp));
        let replayed = unsigned::rewrite_archived_errno_message(&program.name, &old, original_source, replayed);
        let replayed = f80_copysign::rewrite(&program.name, &old, original_source)
            .or_else(|| f16::rewrite(&program.name, &old, original_source))
            .or_else(|| IEEE_SQRT.rewrite(&program.name, &old, original_source))
            .unwrap_or(replayed);
        let rewritten = replayed != source;
        row["canonical_body"] = json!(replayed);
        let signature = package.function_signature(&row).map_err(validation)?;
        let contract = row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing legacy provided contract"))?;
        let target = llmlang_spg::target_scope(&row).map_err(validation)?;
        let hash = if rewritten {
            native::implementation_identity(&program.name, &package, &row, &catalogs.interfaces[&old])?
        } else if old
            == changes::function_identity(&signature.typed, &original, contract, target)?
        {
            changes::function_identity(&signature.typed, &row["canonical_body"], contract, target)?
        } else {
            let catalog = &catalogs.interfaces[&old];
            let expected = native::implementation_identity_for_body(
                &program.name,
                &package,
                &row,
                catalog,
                &original,
            )?;
            if old.strip_prefix("sha256:").unwrap_or(&old) != expected {
                return Err(validation("legacy function implementation hash mismatch"));
            }
            native::implementation_identity(&program.name, &package, &row, catalog)?
        };
        row["impl_hash"] = json!(hash);
        if let Some(existing) = functions.insert(hash.clone(), row.clone()) {
            if existing != row {
                return Err(conflict("legacy implementations map to conflicting rows"));
            }
        }
        converted.insert(old, hash);
    }
    for (old, new) in converted {
        if migrated.get(&old).is_some_and(|previous| previous != &new) {
            return Err(conflict(
                "legacy implementation maps to different identities",
            ));
        }
        migrated.insert(old, new);
    }

    for row in program.tables.get_mut("bindings").unwrap().values_mut() {
        let old = row["impl_hash"]
            .as_str()
            .ok_or_else(|| validation("missing binding implementation"))?;
        row["impl_hash"] = json!(mapped_id(migrated, old)?);
    }
    if let Some(old) = &mut program.selection.entry_point {
        *old = mapped_id(migrated, old)?.into();
    }
    let package = program.package();
    for (version, row) in program.tables.get_mut("versions").unwrap() {
        row["binding_hash"] = json!(changes::binding_identity(&package, version)?);
    }
    // Old evidence certifies old identities and context. Call obligations are derived again.
    for table in ["verification_obligations", "verification_runs"] {
        program.tables.get_mut(table).unwrap().clear();
    }
    Ok(())
}

pub(crate) fn exact_call_pins(source: &str) -> Result<Vec<(std::ops::Range<usize>, String)>> {
    use syn::spanned::Spanned;
    use syn::visit_mut::{self, VisitMut};

    #[derive(Default)]
    struct Pins(Vec<(std::ops::Range<usize>, String)>);

    impl VisitMut for Pins {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if matches!(call.func.as_ref(), syn::Expr::Path(path) if path.path.is_ident("call")) {
                if let Some(syn::Expr::Lit(literal)) = call.args.first() {
                    if let syn::Lit::Str(text) = &literal.lit {
                        self.0.push((literal.span().byte_range(), text.value()));
                    }
                }
            }
            visit_mut::visit_expr_call_mut(self, call);
        }
    }

    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let mut pins = Pins::default();
    pins.visit_block_mut(&mut block);
    Ok(pins.0)
}

fn mapped_id<'a>(converted: &'a BTreeMap<String, String>, old: &str) -> Result<&'a str> {
    converted
        .get(old)
        .map(String::as_str)
        .ok_or_else(|| validation(format!("no migration mapping for identity {old}")))
}

fn convert_bindings(program: &mut Program) -> Result<()> {
    let bindings = program.tables.get_mut("bindings").unwrap();
    for (key, mut row) in std::mem::take(bindings) {
        let revision = row["version_hash"]
            .as_str()
            .ok_or_else(|| validation("invalid v6 version hash"))?
            .to_owned();
        let interface = row["interface_hash"]
            .as_str()
            .ok_or_else(|| validation("invalid v6 interface hash"))?
            .to_owned();
        let fields = row
            .as_object_mut()
            .ok_or_else(|| validation("invalid v6 binding"))?;
        let platform = fields
            .remove("platform")
            .filter(Value::is_string)
            .ok_or_else(|| validation("missing v6 binding platform"))?;
        let platform = platform.as_str().unwrap();
        if key != format!("{revision}:{interface}:{platform}")
            || fields.contains_key("arch")
            || fields.contains_key("os")
        {
            return Err(validation("invalid v6 binding key or target columns"));
        }
        let (arch, os) = if platform.is_empty() {
            ("", "")
        } else {
            llmlang_spg::BUILD_TARGETS
                .iter()
                .copied()
                .find(|(arch, os)| platform == format!("{}_{arch}", os.replace('-', "_")))
                .ok_or_else(|| validation(format!("no v7 mapping for v6 platform {platform:?}")))?
        };
        fields.insert("arch".into(), json!(arch));
        fields.insert("os".into(), json!(os));
        if bindings
            .insert(format!("{revision}:{interface}:{arch}:{os}"), row)
            .is_some()
        {
            return Err(conflict("v6 bindings map to the same v7 row"));
        }
    }
    let local = program.package();
    for (version, row) in program.tables.get_mut("versions").unwrap() {
        row["binding_hash"] = json!(changes::binding_identity(&local, version)?);
    }
    Ok(())
}

fn convert_language(
    program: &mut Program,
    signature_ids: &mut BTreeMap<String, String>,
) -> Result<()> {
    if program.manifest.language_version != "0.1.0"
        || !program
            .manifest
            .language_component_registry_digest
            .is_empty()
    {
        return Err(validation(
            "no migration mapping for the old language definition",
        ));
    }
    program.manifest.language_version = llmlang_spg::LANGUAGE_VERSION.into();
    program.manifest.language_component_registry_digest =
        llmlang_spg::language_component_registry_digest();

    let mut package = program.package();
    let old_signatures = std::mem::take(package.tables.get_mut("function_signatures").unwrap());
    for (old_hash, row) in old_signatures {
        let text = row["function_signature_content"]
            .as_str()
            .ok_or_else(|| validation("missing old signature text"))?;
        let (profile, new_text) = text
            .split_once(' ')
            .ok_or_else(|| validation("missing old signature profile"))?;
        if profile != "linux-x86_64-native-v1" || row["function_signature_hash"] != old_hash {
            return Err(validation("invalid old signature profile or key"));
        }
        let mut digest = Sha256::new();
        digest.update(b"llmlang-function-signature/v1\0");
        digest.update(profile.as_bytes());
        digest.update(b"\0");
        digest.update(text.as_bytes());
        if old_hash != format!("sha256:{:x}", digest.finalize()) {
            return Err(validation("old function signature hash mismatch"));
        }
        let signature = llmlang_spg::parse_function_signature(&program.manifest, new_text)
            .map_err(validation)?;
        let new_hash = package
            .stage_function_signature(&signature.typed)
            .map_err(validation)?;
        signature_ids.insert(old_hash, new_hash);
    }
    for row in package.tables.get_mut("functions").unwrap().values_mut() {
        let old_hash = row["function_signature_hash"]
            .as_str()
            .ok_or_else(|| validation("missing old function signature hash"))?;
        row["function_signature_hash"] = json!(mapped_id(signature_ids, old_hash)?);
    }
    program.tables = package.tables;
    Ok(())
}

fn convert_contracts(server: &Server, program: &mut Program) -> Result<()> {
    unsigned::retire_archived_builtin_wrappers(program);
    let mut package = program.package();
    let mut contract_ids = BTreeMap::new();
    let mut interface_ids = BTreeMap::new();
    let rules = &package.tables["contract_rules"];
    let owned_rules: BTreeMap<_, BTreeSet<_>> = package.tables["contracts"]
        .keys()
        .map(|hash| {
            (
                hash.clone(),
                rules
                    .values()
                    .filter(|row| row["contract_hash"] == *hash)
                    .filter_map(|row| row["rule_hash"].as_str().map(str::to_owned))
                    .collect(),
            )
        })
        .collect();
    for (old, mut row) in std::mem::take(package.tables.get_mut("contracts").unwrap()) {
        let kind = row["contract_kind"]
            .as_str()
            .ok_or_else(|| validation("missing old contract kind"))?
            .to_owned();
        let fields = row
            .as_object_mut()
            .ok_or_else(|| validation("invalid old contract"))?;
        if fields.remove("profile").is_none() {
            return Err(validation("missing old contract profile"));
        }
        if kind == "function" && fields.remove("typed_signature").is_none() {
            return Err(validation("missing old function contract signature"));
        }
        let hash = changes::contract_identity(
            &package.manifest,
            &kind,
            &row["state_signature"],
            owned_rules[&old].iter(),
        )?;
        row["contract_hash"] = json!(hash);
        let contracts = package.tables.get_mut("contracts").unwrap();
        if let Some(existing) = contracts.get_mut(&hash) {
            for field in ["user_request_texts", "review_records"] {
                let mut entries = existing[field].as_array().cloned().unwrap_or_default();
                for item in row[field].as_array().into_iter().flatten() {
                    if !entries.contains(item) {
                        entries.push(item.clone());
                    }
                }
                existing[field] = json!(entries);
                row[field] = existing[field].clone();
            }
            if existing != &row {
                return Err(validation("conflicting migrated contract rows"));
            }
        } else {
            contracts.insert(hash.clone(), row);
        }
        contract_ids.insert(old.clone(), hash);
    }
    let rules = package.tables.get_mut("contract_rules").unwrap();
    for (_, mut row) in std::mem::take(rules) {
        let owner = mapped_id(
            &contract_ids,
            row["contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing rule owner"))?,
        )?;
        let rule = row["rule_hash"]
            .as_str()
            .ok_or_else(|| validation("missing rule hash"))?;
        let key = format!("{owner}:{rule}");
        row["contract_hash"] = json!(owner);
        rules.insert(key, row);
    }
    let interfaces = std::mem::take(package.tables.get_mut("interfaces").unwrap());
    for (old, mut row) in interfaces {
        let public = row["public_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing public contract"))?;
        let contract = mapped_id(&contract_ids, public)?;
        let name = row["name"]
            .as_str()
            .ok_or_else(|| validation("missing public name"))?;
        let identity = changes::interface_identity(name, contract)?;
        row["interface_hash"] = json!(identity);
        row["public_contract_hash"] = json!(contract);
        package
            .tables
            .get_mut("interfaces")
            .unwrap()
            .insert(identity.clone(), row);
        interface_ids.insert(old, identity);
    }
    for row in package.tables.get_mut("bindings").unwrap().values_mut() {
        row["interface_hash"] = json!(mapped_id(
            &interface_ids,
            row["interface_hash"]
                .as_str()
                .ok_or_else(|| validation("missing binding interface"))?
        )?);
    }
    for row in package.tables.get_mut("structures").unwrap().values_mut() {
        if let Some(old) = row["contract_hash"].as_str() {
            row["contract_hash"] = json!(mapped_id(&contract_ids, old)?);
        }
    }
    for table in ["verification_obligations", "verification_runs"] {
        package.tables.get_mut(table).unwrap().clear();
    }
    changes::rebuild_selection(&program.name, &mut package, &program.selection)?;
    program.tables = package.tables;
    let combined = server.combined_package(program)?;
    let catalogs = server.native_catalogs(program)?;
    let mut mapped = BTreeMap::new();
    let functions = program.tables.get_mut("functions").unwrap();
    for (old, mut row) in std::mem::take(functions) {
        let contract = mapped_id(
            &contract_ids,
            row["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing provided contract"))?,
        )?;
        row["provided_contract_hash"] = json!(contract);
        let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing legacy function body"))?;
        row["canonical_body"] = if let Some(copy) = restore_archived_syscall_copy(&old, source) {
            json!(copy)
        } else {
            let archived_tcp = unsigned::rewrite_archived_tcp_echo(&old, source.to_owned());
            let rewritten = unsigned::rewrite_archived_balance_transfer(&old, source, archived_tcp);
            json!(unsigned::rewrite_archived_errno_message(&program.name, &old, source, rewritten))
        };
        let hash =
            native::implementation_identity(&program.name, &combined, &row, &catalogs.interfaces[&old])?;
        row["impl_hash"] = json!(hash);
        functions.insert(hash.clone(), row);
        mapped.insert(old, hash);
    }
    for row in program.tables.get_mut("bindings").unwrap().values_mut() {
        row["impl_hash"] = json!(mapped_id(
            &mapped,
            row["impl_hash"]
                .as_str()
                .ok_or_else(|| validation("missing binding implementation"))?
        )?);
    }
    if let Some(old) = &mut program.selection.entry_point {
        *old = mapped_id(&mapped, old)?.into();
    }
    let mut package = program.package();
    changes::rebuild_selection(&program.name, &mut package, &program.selection)?;
    program.tables = package.tables;
    Ok(())
}

fn requires_v9_scope(owner: &str, row: &Value) -> Result<bool> {
    // "syscalls" is the merged syscall package name; "linux.syscalls" remains
    // recognized for archived snapshots and libc test fixtures.
    Ok(matches!(owner, "syscalls" | "linux.syscalls")
        || (owner == BUILTIN && native::requires_platform(owner, row)?))
}

fn scope_v9_syscalls(server: &Server, program: &mut Program) -> Result<()> {
    if !matches!(program.name.as_str(), "syscalls" | "linux.syscalls" | BUILTIN) {
        return Ok(());
    }
    let combined = server.combined_package(program)?;
    let catalogs = server.native_catalogs(program)?;
    let functions = program.tables.get_mut("functions").unwrap();
    let mut replacements = BTreeMap::new();
    for (old, mut row) in std::mem::take(functions) {
        if !requires_v9_scope(&program.name, &row)? {
            functions.insert(old, row);
            continue;
        }
        let signature = combined.function_signature(&row).map_err(validation)?;
        let previous = |scope| changes::function_identity(
            &signature.typed, &row["canonical_body"],
            row["provided_contract_hash"].as_str().unwrap_or_default(), scope,
        );
        let authored = previous(("", ""))? == old;
        if !authored
            && native::implementation_identity(&program.name, &combined, &row, &catalogs.interfaces[&old])?
                != old.strip_prefix("sha256:").unwrap_or(&old)
        {
            return Err(validation("invalid v9 syscall implementation identity"));
        }
        let hash = if authored {
            previous(native::LINUX_X86_64)?
        } else {
            let mut scoped = row.clone();
            scoped["arch"] = json!(native::LINUX_X86_64.0);
            scoped["os"] = json!(native::LINUX_X86_64.1);
            native::implementation_identity(&program.name, &combined, &scoped, &catalogs.interfaces[&old])?
        };
        row["arch"] = json!(native::LINUX_X86_64.0);
        row["os"] = json!(native::LINUX_X86_64.1);
        row["impl_hash"] = json!(hash);
        if functions.insert(hash.clone(), row).is_some() {
            return Err(validation("conflicting migrated syscall implementation"));
        }
        replacements.insert(old, hash);
    }
    for binding in program.tables.get_mut("bindings").unwrap().values_mut() {
        if let Some(new) = binding["impl_hash"].as_str().and_then(|id| replacements.get(id)) {
            binding["impl_hash"] = json!(new);
        }
    }
    if let Some(new) = program.selection.entry_point.as_ref().and_then(|id| replacements.get(id)) {
        program.selection.entry_point = Some(new.clone());
    }
    let mut package = program.package();
    changes::rebuild_selection(&program.name, &mut package, &program.selection)?;
    program.tables = package.tables;
    Ok(())
}

fn regenerate_packages(
    server: &Server,
    old: &BTreeMap<String, Program>,
    converted: &BTreeMap<String, String>,
) -> Result<()> {
    let root = server.root.join("packages");
    let scratch = tempfile::tempdir_in(&server.root)?;
    let fresh = scratch.path().join("packages");
    fs::create_dir(&fresh)?;
    for name in fs::read_dir(&root)? {
        let name = name?;
        for version in fs::read_dir(name.path())? {
            let version = version?;
            let metadata: PackageMetadata = read_json(&version.path().join("package.json"))?;
            let previous = old
                .get(&metadata.snapshot_id)
                .ok_or_else(|| validation("saved package is missing from the snapshot catalog"))?;
            if server.package_path(previous)? != version.path()
                || metadata.name != previous.name
                || metadata.selection.binding_version != previous.selection.binding_version
                || metadata.selection.entry_point != previous.selection.entry_point
            {
                return Err(validation(
                    "saved package metadata disagrees with its snapshot",
                ));
            }
            let id = mapped_id(converted, &metadata.snapshot_id)?;
            let program = &server.state.snapshots[id];
            let destination = fresh.join(name.file_name()).join(version.file_name());
            fs::create_dir_all(destination.parent().unwrap())?;
            llmlang_spg::save(
                &destination,
                &program.package(),
                SaveOptions {
                    write_text_dump: true,
                },
            )
            .map_err(validation)?;
            write_atomic(
                &destination.join("package.json"),
                &PackageMetadata {
                    name: program.name.clone(),
                    selection: program.selection.clone(),
                    snapshot_id: id.to_owned(),
                },
            )?;
            for entry in fs::read_dir(version.path())? {
                let entry = entry?;
                let target = destination.join(entry.file_name());
                if !target.try_exists()? {
                    copy_package_entry(&entry.path(), &target)?;
                }
            }
        }
    }
    let state = scratch.path().join("state.json");
    write_atomic(&state, &server.state)?;
    let previous = scratch.path().join("old-packages");
    fs::rename(&root, &previous)?;
    if let Err(error) = fs::rename(&fresh, &root) {
        fs::rename(previous, root)?;
        return Err(error.into());
    }
    if let Err(error) = fs::rename(state, server.root.join("state.json")) {
        fs::rename(&root, fresh)?;
        fs::rename(previous, root)?;
        return Err(error.into());
    }
    Ok(())
}

pub(crate) fn copy_package_entry(source: &Path, destination: &Path) -> Result<()> {
    let kind = fs::symlink_metadata(source)?.file_type();
    if kind.is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(source)?, destination)?;
    } else if kind.is_dir() {
        fs::create_dir(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_package_entry(&entry.path(), &destination.join(entry.file_name()))?;
        }
    } else {
        fs::copy(source, destination)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::private_state_directory;

    #[test]
    fn migrates_existing_verification_runs_on_an_offline_copy() {
        let directory = private_state_directory();
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
        for dependency in ["builtin", "syscalls", "darwin_io"] {
            server.import(&packages.join(dependency)).unwrap();
        }
        let imported = server.import(&packages.join("stdlib")).unwrap();
        let current_id = imported["snapshot_id"].as_str().unwrap();
        let mut legacy = server.state.snapshots.remove(current_id).unwrap();
        let runs = legacy.tables.get_mut("verification_runs").unwrap();
        let expected = runs.clone();
        let first = runs.values_mut().next().unwrap();
        first["obsolete_column"] = json!("value from an old row");
        let legacy_id = snapshot_id(&legacy).unwrap();

        let path = server.package_path(&legacy).unwrap();
        fs::create_dir_all(&path).unwrap();
        write_atomic(
            &path.join("package.json"),
            &PackageMetadata {
                name: legacy.name.clone(),
                selection: legacy.selection.clone(),
                snapshot_id: legacy_id.clone(),
            },
        )
        .unwrap();
        server.state.snapshots.insert(legacy_id.clone(), legacy);
        write_atomic(&directory.path().join("state.json"), &server.state).unwrap();
        drop(server);

        let error = Server::open_with_store(directory.path(), StateStore::Json).err().unwrap();
        assert_eq!(error.code, "UnsupportedProfile");
        let migrated = Server::migrate(directory.path(), 11).unwrap();
        assert_eq!(migrated["snapshot_ids"][&legacy_id], current_id);
        let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
        assert_eq!(
            reopened.state.snapshots[current_id].tables["verification_runs"],
            expected,
        );
        let published: PackageMetadata = read_json(&path.join("package.json")).unwrap();
        assert_eq!(published.snapshot_id, current_id);
        let package = llmlang_spg::load(&path, VERSIONS, LoadOptions::default()).unwrap();
        assert_eq!(package.tables["verification_runs"], expected);
    }

    #[test]
    fn remaps_legacy_native_ids_and_rehashes_exact_callers() {
        let directory = private_state_directory();
        let server = Server::open(directory.path()).unwrap();
        let mut package = Package::empty(Manifest {
            language_version: llmlang_spg::LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let signature = json!({"parameters": [], "result": "Unit"});
        let signature_hash = package.stage_function_signature(&signature).unwrap();
        let contract = "a".repeat(64);
        let mut callee = json!({
            "canonical_body": "{ () }", "provided_contract_hash": contract,
            "function_signature_hash": signature_hash, "arch": "", "os": "",
        });
        let hash =
            native::implementation_identity("test", &package, &callee, &BTreeMap::new()).unwrap();
        let old_callee = format!("sha256:{hash}");
        callee["impl_hash"] = json!(old_callee);
        let mut caller = callee.clone();
        caller["canonical_body"] = json!(format!(
            "{{ /* π */ call(r#\"{old_callee}\"#, \"{contract}\"); }}"
        ));
        let old_caller =
            changes::function_identity(&signature, &caller["canonical_body"], &contract, ("", ""))
                .unwrap();
        caller["impl_hash"] = json!(old_caller);
        package.tables.insert(
            "functions".into(),
            BTreeMap::from([(old_callee.clone(), callee), (old_caller.clone(), caller)]),
        );
        let mut program = Program {
            name: "test".into(),
            selection: Selection::default(),
            manifest: package.manifest,
            tables: package.tables,
            unified: false,
        };

        let mut migrated = BTreeMap::new();
        convert_implementation_ids(&server, &mut program, &mut migrated).unwrap();
        assert_eq!(migrated[&old_callee], hash);
        let caller = &program.tables["functions"][&migrated[&old_caller]];
        assert_ne!(caller["impl_hash"], old_caller);
        assert_eq!(
            caller["canonical_body"],
            format!("{{ /* π */ call(\"{hash}\", \"{contract}\"); }}")
        );
    }

    #[test]
    fn migrates_v9_syscall_scopes_for_both_syscall_package_names() {
        let directory = private_state_directory();
        let server = Server::open(directory.path()).unwrap();
        let signature = json!({"parameters": [], "result": "I64"});
        let contract = "a".repeat(64);
        let body = json!("{ builtin::syscall(257, df, path, flags, mode) }");
        let authored = changes::function_identity(&signature, &body, &contract, ("", "")).unwrap();
        let program = |name: &str| -> Program {
            let mut package = Package::empty(Manifest {
                language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
                language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
                dependencies: BTreeMap::new(),
            });
            let signature_hash = package.stage_function_signature(&signature).unwrap();
            let row = json!({
                "canonical_body": body.clone(), "provided_contract_hash": contract,
                "function_signature_hash": signature_hash, "impl_hash": authored,
            });
            package.tables.get_mut("functions").unwrap().insert(authored.clone(), row);
            Program {
                name: name.into(),
                selection: Selection::default(),
                manifest: package.manifest,
                tables: package.tables,
                unified: false,
            }
        };

        for name in ["syscalls", "linux.syscalls"] {
            let mut migrated = program(name);
            scope_v9_syscalls(&server, &mut migrated).unwrap();
            let scoped = migrated.tables["functions"].keys().next().unwrap().clone();
            assert_eq!(scoped, changes::function_identity(
                &signature, &body, &contract, native::LINUX_X86_64).unwrap());
            let row = &migrated.tables["functions"][&scoped];
            assert_eq!(row["arch"], json!(native::LINUX_X86_64.0));
            assert_eq!(row["os"], json!(native::LINUX_X86_64.1));
        }

        let mut untouched = program("other");
        scope_v9_syscalls(&server, &mut untouched).unwrap();
        // The guard returns before touching any table, so the authored
        // implementation identity stays selected unchanged.
        assert!(untouched.tables["functions"].contains_key(&authored));
        assert_eq!(untouched.tables["functions"].len(), 1);
    }
}
