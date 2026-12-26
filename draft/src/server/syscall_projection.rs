//! U124 conformance evidence for consumers of the builtin interface.
//!
//! The historical channel starts at a trusted ADR-059 declaration and the
//! native wrapper decoder. The candidate channel parses the input syntax and
//! resolves ordinary package calls against the converted provider. Neither
//! channel authorizes a new catalog or an executable continuation.

use super::*;
use llmlang_spg::{
    canonical_ast::{
        decode_body, encode_body,
        syscall_adapter::{SyscallAdapter, SyscallTail, Transfer},
        PackageCall,
    },
    semantic_identity::{body_hash, interface_hash, SemanticFunction, UnifiedInterface},
    unified_imports::{resolve_qualified_interface, Import, ImportType},
};
use syscall_contracts::projection::{historical, Witness};

mod closure;
mod selection;
pub(crate) use selection::stamp as stamp_comparison_selection;
mod words;

const SCHEMA: &str = "llmlang-syscall-consumer-projection/v1";

fn field<'a>(row: &'a Value, key: &str) -> Result<&'a str> {
    row[key]
        .as_str()
        .ok_or_else(|| validation(format!("missing {key}")))
}

fn exactly_one<T>(mut rows: impl Iterator<Item = T>, what: &str) -> Result<T> {
    let first = rows
        .next()
        .ok_or_else(|| validation(format!("missing {what}")))?;
    if rows.next().is_some() {
        return Err(validation(format!("ambiguous {what}")));
    }
    Ok(first)
}

// The historical resolver starts with an exact implementation pin. Derive
// the required v2 prototype without consulting the converted catalog.
fn retained(builtin: &Package, implementation: &str) -> Result<PackageCall> {
    let binding = exactly_one(
        builtin.tables["bindings"]
            .values()
            .filter(|row| row["impl_hash"] == implementation),
        "historical binding",
    )?;
    let interface = builtin.tables["interfaces"]
        .get(field(binding, "interface_hash")?)
        .ok_or_else(|| validation("historical binding lost its interface"))?;
    let function = builtin.tables["functions"]
        .get(implementation)
        .ok_or_else(|| validation("historical binding lost its function"))?;
    let name = field(interface, "name")?;
    let contract = field(interface, "public_contract_hash")?;
    let legacy_signature = field(function, "function_signature_hash")?;
    let signature = if name == "builtin.syscall" {
        let typed = builtin.function_signature(function).map_err(validation)?.typed;
        if typed["result"] != "AbiResult" || llmlang_spg::target_scope(function).map_err(validation)? != native::LINUX_X86_64 {
            return Err(validation("expected the historical Linux syscall signature"));
        }
        let mut typed = typed;
        typed["result"] = json!("I64");
        for parameter in typed["parameters"].as_array_mut()
            .ok_or_else(|| validation("missing historical syscall parameters"))?
        {
            if parameter["type"] != "Usize" {
                return Err(validation("wrong historical syscall parameter type"));
            }
            parameter["type"] = json!("USize");
        }
        Package::empty(builtin.manifest.clone()).stage_function_signature(&typed).map_err(validation)?
    } else {
        legacy_signature.into()
    };
    Ok(PackageCall {
        package_slot: BUILTIN.into(),
        qualified_interface: name.into(),
        required_interface_hash: interface_hash(name, contract, &signature).map_err(validation)?,
        required_contract_hash: contract.into(),
        function_signature_hash: signature,
    })
}

fn legacy(builtin: &Package, witness: &Witness) -> Result<SyscallAdapter> {
    let transfer = match (witness.mode, &witness.trap) {
        ("ordinary", None) => Transfer::Return,
        ("rt_sigreturn", Some(pin)) => Transfer::RestoreSignalContext {
            on_return: retained(builtin, pin)?,
        },
        ("vfork", None) => Transfer::SharedStackChild,
        ("uretprobe", None) => Transfer::ReturnProbeTrampoline,
        _ => return Err(validation("invalid historical transfer or trap pin")),
    };
    Ok(SyscallAdapter {
        call: retained(builtin, &witness.primitive)?,
        number_operand: witness.number,
        words: words::historical(&witness.parameters)?,
        transfer,
    })
}

struct Provider {
    imports: [Import; 1],
    names: Vec<(String, String)>,
    references: BTreeMap<String, PackageCall>,
    // Evidence only. Selection never enters the consumer's call identity.
    selected: BTreeMap<String, String>,
}

impl Provider {
    fn from_program(program: &Program) -> Result<Self> {
        if program.name != BUILTIN
            || !program.unified
            || program.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        {
            return Err(validation("expected an adopted unified builtin provider"));
        }
        let version = Server::unified_version_hash(program)?;
        let mut provider = Self {
            imports: [Import {
                library: BUILTIN.into(),
                kind: ImportType::NativePackage,
                version: Some(version.into()),
            }],
            names: vec![],
            references: BTreeMap::new(),
            selected: BTreeMap::new(),
        };
        for (name, registration, arch, os) in [
            ("builtin.syscall", "builtin__syscall", "x86_64", "linux"),
            ("builtin.trap", "builtin__trap", "", ""),
        ] {
            let (key, row) = exactly_one(
                program.tables["interfaces"]
                    .iter()
                    .filter(|(_, row)| row["name"] == name),
                name,
            )?;
            let interface = UnifiedInterface::from_row(key, row).map_err(validation)?;
            let reference = PackageCall {
                package_slot: BUILTIN.into(),
                qualified_interface: interface.name,
                required_interface_hash: interface.interface_hash,
                required_contract_hash: interface.public_contract_hash,
                function_signature_hash: interface.function_signature_hash,
            };
            let pin = unified_source::registered_builtin_selection(
                program, &reference, registration, (arch, os),
            )?;
            provider.names.push((BUILTIN.into(), name.into()));
            provider.references.insert(name.into(), reference);
            provider.selected.insert(name.into(), pin);
        }
        Ok(provider)
    }

    fn resolve(&self, authored: &str) -> Result<PackageCall> {
        let (_, interface) = resolve_qualified_interface(authored, &self.imports, &self.names)
            .map_err(validation)?;
        self.references
            .get(interface)
            .cloned()
            .ok_or_else(|| validation("missing exact prototype"))
    }
}

fn parameters(signature: &Value) -> Result<Vec<(String, String)>> {
    signature["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing parameters"))?
        .iter()
        .map(|p| Ok((field(p, "name")?.into(), field(p, "type")?.into())))
        .collect()
}

fn candidate(provider: &Provider, signature: &Value, source: &str) -> Result<SyscallAdapter> {
    let params = parameters(signature)?;
    let SyscallTail {
        main,
        number: number_operand,
        args,
        fallback,
    } = syn::parse_str(source).map_err(validation)?;
    let call = provider.resolve(&main)?;
    if call.qualified_interface != "builtin.syscall" || args.len() != params.len() {
        return Err(validation(
            "invalid builtin.syscall prototype or argument count",
        ));
    }
    for (arg, (name, _)) in args.iter().zip(&params) {
        if arg != name.as_str() {
            return Err(validation("argument is not the next declared parameter"));
        }
    }
    // A continuation is not implied by the result type. In particular,
    // vfork has the same result surface as a returning wrapper.
    let transfer = match (
        number_operand,
        field(signature, "result")?,
        params.len(),
        fallback,
    ) {
        (15, "Never", 0, Some(trap)) => {
            let on_return = provider.resolve(&trap)?;
            if on_return.qualified_interface != "builtin.trap" {
                return Err(validation("restore signal context must trap on return"));
            }
            Transfer::RestoreSignalContext { on_return }
        }
        (58, "AbiResult", 0, None) => Transfer::SharedStackChild,
        (335, "NativeContinuation", 0, None) => Transfer::ReturnProbeTrampoline,
        (15 | 58 | 335, _, _, _) => return Err(validation("wrong dedicated continuation shape")),
        (2 | 3 | 72 | 257, "I64", _, None) => Transfer::Return,
        (_, "AbiResult", _, None) => Transfer::Return,
        _ => return Err(validation("invalid response or unexpected fallback")),
    };
    Ok(SyscallAdapter {
        call,
        number_operand,
        words: words::project(&params)?,
        transfer,
    })
}

fn compare(expected: &SyscallAdapter, projected: &SyscallAdapter) -> Result<String> {
    let expected_hash = hash(&json!([SCHEMA, expected]))?;
    let actual = hash(&json!([SCHEMA, projected]))?;
    if expected_hash != actual || expected != projected {
        return Err(validation(
            "the historical and candidate syscall projections differ",
        ));
    }
    Ok(actual)
}

/// Reconstruct the historical control transfer without using the candidate
/// encoder. The old call pins and native operand casts are already resolved.
fn historical_ast(expected: &SyscallAdapter) -> Value {
    let transfer = match &expected.transfer {
        Transfer::Return => json!({"kind": "return"}),
        Transfer::RestoreSignalContext { on_return } => {
            json!({"kind": "restore_signal_context", "on_return": on_return})
        }
        Transfer::SharedStackChild => json!({"kind": "shared_stack_child"}),
        Transfer::ReturnProbeTrampoline => json!({"kind": "return_probe_trampoline"}),
    };
    json!({
        "encoding_version": 1,
        "body": {
            "kind": "syscall_adapter", "call": expected.call,
            "number_operand": expected.number_operand, "words": expected.words,
            "transfer": transfer,
        }
    })
}

/// No unified package is created. Exact scope, signature and provided
/// contract come from the verified historical row. The consumer references
/// the public requirement, independently of the selected implementation.
fn compare_identity(
    row: &Value,
    expected: &SyscallAdapter,
    projected: &SyscallAdapter,
) -> Result<(String, SemanticFunction)> {
    let historical = historical_ast(expected);
    let canonical = projected.canonical_body().map_err(validation)?;
    let bytes = encode_body(&canonical).map_err(validation)?;
    let reread = decode_body(&bytes).map_err(validation)?;
    let old_hash = body_hash(&historical).map_err(validation)?;
    let function = SemanticFunction::new(
        field(row, "function_signature_hash")?,
        reread,
        field(row, "provided_contract_hash")?,
        field(row, "arch")?,
        field(row, "os")?,
    )
    .map_err(validation)?;
    if historical != function.canonical_body || old_hash != function.body_hash {
        return Err(validation(
            "syscall adapter BodyHash or canonical bytes disagree",
        ));
    }
    Ok((old_hash, function))
}

fn load_publication(name: &str) -> Result<(Program, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let (program, id) = Server::load_snapshot(&root.join(name))?;
    if program.name != name || program.unified {
        return Err(validation("wrong source publication"));
    }
    Ok((program, id))
}

struct ConvertedProvider {
    program: Program,
    mapping: Value,
    archive: PathBuf,
    _state: tempfile::TempDir,
}

/// Exercise the real offline conversion and load its result. Only the
/// provider is converted. RF-15 still blocks publication of the consumer.
fn convert_provider(old_id: &str) -> Result<ConvertedProvider> {
    let directory = tests::private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::File)?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/builtin");
    let receipt = server.import(&source)?;
    if receipt["snapshot_id"] != old_id {
        return Err(validation("imported another builtin snapshot"));
    }
    let original = &server.state.snapshots[old_id];
    let destination = server.package_path(original)?;
    fs::create_dir_all(destination.parent().unwrap())?;
    upgrade::copy_package_entry(&source, &destination)?;
    write_atomic(&directory.path().join("state.json"), &server.state)?;
    drop(server);
    let converted = Server::migrate_unified_copy(directory.path(), None, None)?;
    let inputs = &converted["publications"][old_id];
    let key = unified_key(field(inputs, "package")?);
    let reopened = Server::open_with_store(directory.path(), StateStore::File)?;
    let provider = reopened
        .state
        .snapshots
        .get(&key)
        .ok_or_else(|| validation("missing converted provider"))?
        .clone();
    let mapping: Value = read_object(&directory.path().join(migration::MAPPING_FILE))?;
    if inputs["version_hash"] != Server::unified_version_hash(&provider)?
        || inputs["imports"] != provider.publication_inputs()?["imports"]
    {
        return Err(validation("migration report differs from converted provider"));
    }
    check_mapping(&mapping, old_id, &provider)?;
    publication::check_import(&reopened, &provider)?;
    let archive = reopened.package_path(&provider)?;
    Ok(ConvertedProvider {
        program: provider,
        mapping,
        archive,
        _state: directory,
    })
}

fn check_mapping(mapping: &Value, previous: &str, provider: &Program) -> Result<()> {
    let Some([record]) = mapping["packages"].as_array().map(Vec::as_slice) else {
        return Err(validation("expected exactly one converted provider"));
    };
    if record["package"] != BUILTIN
        || record["old_snapshot_id"] != previous
        || record["import_pins"] != provider.publication_inputs()?["imports"]
        || record["new_version_hash"] != Server::unified_version_hash(provider)?
    {
        return Err(validation(
            "provider mapping differs from the selected inputs",
        ));
    }
    Ok(())
}

fn check_selection(provider: &Provider, mapping: &Value, name: &str, old: &str) -> Result<()> {
    let rows = mapping["packages"][0]["functions"]
        .as_array()
        .ok_or_else(|| validation("unavailable provider mapping"))?;
    let pair = exactly_one(
        rows.iter().filter(|row| row["old_impl_hash"] == old),
        "provider migration",
    )?;
    if provider.selected.get(name).map(String::as_str) != Some(field(pair, "new_impl_hash")?) {
        return Err(validation(
            "the migrated implementation differs from the selected binding",
        ));
    }
    Ok(())
}

pub(crate) struct Evidence {
    pub hashes: BTreeMap<String, (String, String)>,
    pub(super) report: Value,
    pub(super) rule_keys: BTreeMap<String, String>,
    pub(super) transfer_review: Value,
}

pub(crate) fn evaluate(package: &Package) -> Result<Evidence> {
    evaluate_inner(package, false)
}

fn evaluate_inner(package: &Package, controls: bool) -> Result<Evidence> {
    let (original, builtin_id) = load_publication(BUILTIN)?;
    let (program, syscalls_id) = load_publication("syscalls")?;
    if package.tables != program.tables || package.manifest != program.manifest {
        return Err(validation(
            "classification must use the exact syscalls publication",
        ));
    }
    let builtin = original.package();
    let witnesses = historical(package, &builtin)?;
    let mut identities = BTreeMap::new();
    let mut transfers = BTreeMap::new();
    let mut descriptors = BTreeMap::new();
    let mut functions = BTreeMap::new();
    let mut hashes = BTreeMap::new();
    let converted = convert_provider(&builtin_id)?;
    let provider = Provider::from_program(&converted.program)?;
    let mut transfer_catalog = Package::empty(converted.program.manifest.clone());
    let mut descriptor_catalog = Package::empty(converted.program.manifest.clone());
    let mut rows = BTreeMap::new();
    let mut modes = BTreeMap::new();
    let mut numbers = BTreeSet::new();
    let catalog = syscall_contracts::migration_literal(&package.tables["contract_rules"])?
        .ok_or_else(|| validation("expected the trusted historical catalog gate"))?;
    for (id, row) in &package.tables["functions"] {
        let witness = witnesses
            .get(id)
            .ok_or_else(|| validation("missing historical evidence"))?;
        let typed = package.function_signature(row).map_err(validation)?.typed;
        let expected = legacy(&builtin, witness).map_err(|error| {
            validation(format!(
                "{} ({id}) {:?}: {error}",
                witness.syscall, witness.parameters
            ))
        })?;
        let projected = candidate(&provider, &typed, field(row, "canonical_body")?)
            .map_err(|error| validation(format!("{} ({id}): {error}", witness.syscall)))?;
        let named: SyscallTail = syn::parse_str(field(row, "canonical_body")?).map_err(validation)?;
        let rendered = named.render_named();
        let replay: SyscallTail = syn::parse_str(&rendered).map_err(validation)?;
        assert_eq!(replay.render_named(), rendered, "{id}");
        let restored = candidate(&provider, &typed, &rendered)?;
        assert_eq!(restored, projected, "{id}");
        let (_, replay_function) = compare_identity(row, &expected, &restored)?;
        if matches!(witness.syscall.as_str(), "read" | "write") {
            assert_eq!(witness.outcome["kind"], "byte_count");
            assert_eq!(witness.outcome["buffer_parameter"], typed["parameters"][1]["name"]);
            assert_eq!(witness.outcome["count_parameter"], typed["parameters"][2]["name"]);
            assert_eq!(witness.outcome["buffer_access"], if witness.syscall == "read" {
                "writable"
            } else {
                "readable_initialized"
            });
            let mut active = typed.clone();
            active["result"] = json!("I64");
            active["parameters"][2]["type"] = json!("USize");
            let tail: SyscallTail = syn::parse_str(field(row, "canonical_body")?).map_err(validation)?;
            tail.check_byte_transfer_signature(&active).map_err(validation)?;
            let active_adapter = tail.byte_transfer(projected.call.clone()).map_err(validation)?;
            compare(&expected, &active_adapter)?;
            let independent_ast = historical_ast(&expected);
            let named = llmlang_spg::named_function_text::NamedFunctionText::from_syscall_adapter(
                &tail, &active, projected.call.clone(),
            ).map_err(validation)?;
            assert_eq!(independent_ast, named.syscall_adapter_body().map_err(validation)?);
            let signature = transfer_catalog.stage_function_signature(&active).map_err(validation)?;
            assert_ne!(signature, field(row, "function_signature_hash")?);
            let mut active_function = SemanticFunction::new(
                &signature, independent_ast, field(row, "provided_contract_hash")?, "x86_64", "linux",
            ).map_err(validation)?;
            active_function.named_text = Some(named);
            active_function.validate().map_err(validation)?;
            assert_ne!(active_function.impl_hash, *id);
            let (rule_key, rule) = exactly_one(package.tables["contract_rules"].iter().filter(|(_, rule)| {
                rule["predicate"]["syscall_boundary"]["implementation_hash"] == *id
            }), "historical transfer declaration")?;
            let old_fact = &rule["predicate"]["syscall_boundary"];
            assert_eq!(old_fact["entry"]["outcome"], witness.outcome);
            assert_eq!(old_fact["entry"]["number"], active_adapter.number_operand);
            syscall_contracts::projection::stage_io_review_rule(
                &mut transfer_catalog, package, rule, &active_function, &provider.selected["builtin.syscall"],
            )?;
            transfer_catalog.tables.get_mut("functions").expect("function table")
                .insert(active_function.impl_hash.clone(), active_function.to_row().map_err(validation)?);
            transfers.insert(witness.syscall.clone(), json!({
                "historical": {
                    "implementation_hash": id, "signature": llmlang_spg::function_signature_text(&typed).map_err(validation)?,
                    "function_signature_hash": row["function_signature_hash"], "rule_key": rule_key,
                    "rule": old_fact,
                },
                "unified_candidate": {
                    "implementation_hash": active_function.impl_hash, "signature": llmlang_spg::function_signature_text(&active).map_err(validation)?,
                    "function_signature_hash": active_function.function_signature_hash,
                    "body_hash": active_function.body_hash, "canonical_ast": active_function.canonical_body,
                    "formatted_body": active_function.named_text.as_ref().map(|text| &text.text),
                    "provided_contract_hash": active_function.provided_contract_hash,
                    "selected_builtin_implementation": provider.selected["builtin.syscall"],
                    "selected_builtin_version": Server::unified_version_hash(&converted.program)?,
                    "status": "comparison_only",
                },
            }));
            if controls {
                eprintln!("{}: {id} -> {} (BodyHash {})",
                    witness.syscall, active_function.impl_hash, active_function.body_hash);
            }
        }
        if matches!(witness.syscall.as_str(), "close" | "fcntl" | "open" | "openat") {
            let mut active = typed.clone();
            active["result"] = json!("I64");
            let projected = candidate(&provider, &active, field(row, "canonical_body")?)?;
            compare(&expected, &projected)?;
            let independent_ast = historical_ast(&expected);
            let signature = descriptor_catalog.stage_function_signature(&active).map_err(validation)?;
            let function = SemanticFunction::new(
                &signature, independent_ast, field(row, "provided_contract_hash")?, "x86_64", "linux",
            ).map_err(validation)?;
            let (_, rule) = exactly_one(package.tables["contract_rules"].iter().filter(|(_, rule)| {
                rule["predicate"]["syscall_boundary"]["implementation_hash"] == *id
            }), "historical descriptor declaration")?;
            syscall_contracts::projection::stage_io_review_rule(
                &mut descriptor_catalog, package, rule, &function, &provider.selected["builtin.syscall"],
            )?;
            descriptor_catalog.tables.get_mut("functions").expect("function table")
                .insert(function.impl_hash.clone(), function.to_row().map_err(validation)?);
            descriptors.insert(witness.syscall.clone(), json!({
                "historical_implementation": id,
                "signature": llmlang_spg::function_signature_text(&active).map_err(validation)?,
                "signature_hash": signature,
                "body_hash": function.body_hash,
                "implementation_hash": function.impl_hash,
            }));
        }
        let digest = compare(&expected, &projected)
            .map_err(|error| validation(format!("{} ({id}): {error}", witness.syscall)))?;
        let (old_hash, function) = compare_identity(row, &expected, &projected)
            .map_err(|error| validation(format!("{} ({id}): {error}", witness.syscall)))?;
        assert_eq!(replay_function.body_hash, function.body_hash, "{id}");
        assert_eq!(replay_function.impl_hash, function.impl_hash, "{id}");
        hashes.insert(id.clone(), (old_hash, function.body_hash.clone()));
        identities.insert(
            id.clone(),
            json!({
                "body_hash": function.body_hash, "impl_hash": function.impl_hash,
            }),
        );
        functions.insert(id.clone(), function);
        check_selection(&provider, &converted.mapping, "builtin.syscall", &witness.primitive)?;
        if let Some(trap) = &witness.trap {
            check_selection(&provider, &converted.mapping, "builtin.trap", trap)?;
        }
        assert!(
            numbers.insert(witness.number),
            "duplicate number {}",
            witness.number
        );
        *modes.entry(witness.mode).or_insert(0usize) += 1;
        rows.insert(id, json!({
            "name": witness.syscall, "number": witness.number, "mode": witness.mode,
            "projection": projected, "projection_digest": digest, "outcome_digest": hash(&witness.outcome)?,
            "outcome_class": witness.outcome["kind"],
            "signature": row["function_signature_hash"], "contract": row["provided_contract_hash"],
        }));
    }
    assert_eq!(rows.len(), witnesses.len());
    assert_eq!(rows.len(), 358);
    assert_eq!(
        modes,
        BTreeMap::from([
            ("ordinary", 355),
            ("rt_sigreturn", 1),
            ("vfork", 1),
            ("uretprobe", 1)
        ])
    );
    let facts =
        syscall_contracts::projection::candidate_catalog(package, &functions, &provider.selected)?;
    let candidate = syscall_contracts::projection::audit_catalog(
        package,
        &facts,
        &functions,
        &provider.selected,
    )?;
    if controls {
        syscall_contracts::projection::test_catalog_mutations(
            package,
            &facts,
            &functions,
            &provider.selected,
        )?;
    }
    let candidate_rules: BTreeMap<_, _> = facts.tables["contract_rules"].iter()
        .map(|(key, row)| (row["predicate"]["syscall_boundary"]["implementation_hash"].as_str().unwrap(), key))
        .collect();
    let rule_keys = package.tables["contract_rules"].iter().map(|(key, row)| {
        let old = row["predicate"]["syscall_boundary"]["implementation_hash"].as_str().unwrap();
        let mapped = &functions[old].impl_hash;
        (key.clone(), candidate_rules[mapped.as_str()].clone())
    }).collect();
    let (candidate_version_hash, provider_closure) =
        closure::replay(&program, facts, &transfer_catalog, &functions, &converted, &provider, controls)?;
    let report = json!({
        "candidate_version_hash":candidate_version_hash,
        "provider_closure": provider_closure,
        "canonical_identities": identities, "candidate_catalog_digest": candidate,
        "schema": SCHEMA, "historical_catalog": catalog, "modes": modes,
        "package_snapshot": syscalls_id, "historical_provider_snapshot": builtin_id,
        "provider_version": Server::unified_version_hash(&converted.program)?,
        "selected_implementations": provider.selected, "rows": rows,
    });
    let descriptor_review = syscall_contracts::projection::descriptor_review_catalog(&descriptor_catalog)?;
    let combined_io_review = syscall_contracts::projection::combined_io_review_catalog(&transfer_catalog, &descriptor_catalog)?;
    let transfer_review = json!({
        "schema": "llmlang-linux-transfer-review/v3",
        "target": "linux-x86_64",
        "proposed_catalog": syscall_contracts::projection::transfer_review_catalog(&transfer_catalog)?,
        "descriptor_catalog": {
            "digest": descriptor_review["digest"],
            "status": descriptor_review["status"],
            "selected_builtin_version": report["provider_version"],
            "selected_builtin_implementation": provider.selected["builtin.syscall"],
            "rule_keys": descriptor_catalog.tables["contract_rules"].keys().collect::<Vec<_>>(),
            "contract_rules": descriptor_catalog.tables["contract_rules"],
        },
        "descriptors": descriptors,
        "combined_catalog_digest": combined_io_review["digest"],
        "historical_package_snapshot": syscalls_id,
        "historical_catalog": catalog,
        "transfers": transfers
    });
    assert_eq!(transfers.len(), 2);
    if controls {
        syscall_contracts::projection::check_transfer_catalog_mutations(&transfer_catalog)?;
        syscall_contracts::projection::check_descriptor_catalog_mutation(&descriptor_catalog)?;
    }
    Ok(Evidence { hashes, report, rule_keys, transfer_review })
}

#[test]
fn all_shipped_syscall_consumers_agree_with_the_registered_boundaries() -> Result<()> {
    let (program, _) = load_publication("syscalls")?;
    let evidence = evaluate_inner(&program.package(), true)?;
    let report = evidence.report;
    eprintln!(
        "U124 matching BodyHashes: {} rows, candidate catalog {}, report digest {}",
        evidence.hashes.len(),
        report["candidate_catalog_digest"],
        hash(&report)?
    );
    if let Some(path) = std::env::var_os("LLMLANG_SYSCALL_PROJECTION_REPORT") {
        write_atomic(Path::new(&path), &report)?;
    }
    if let Some(path) = std::env::var_os("LLMLANG_LINUX_TRANSFER_REVIEW") {
        write_atomic(Path::new(&path), &evidence.transfer_review)?;
    }
    Ok(())
}

#[test]
fn candidate_distinguishes_adapter_changes_and_rejects_noncanonical_transfers() -> Result<()> {
    let (_, builtin_id) = load_publication(BUILTIN)?;
    let ConvertedProvider {
        program: mut converted,
        mapping,
        ..
    } = convert_provider(&builtin_id)?;
    for field in [
        "package",
        "old_snapshot_id",
        "import_pins",
        "new_version_hash",
    ] {
        let mut stale = mapping.clone();
        stale["packages"][0][field] = json!("00".repeat(32));
        assert!(check_mapping(&stale, &builtin_id, &converted).is_err());
    }
    let provider = Provider::from_program(&converted)?;
    let socket = json!({"parameters":[
        {"name":"family","type":"I32"}, {"name":"type","type":"I32"}, {"name":"protocol","type":"I32"}
    ], "result":"AbiResult"});
    let input = "{ builtin::syscall(41, family, type, protocol) }";
    let original = candidate(&provider, &socket, input)?;
    let mut renamed = socket.clone();
    renamed["parameters"][1]["name"] = json!("kind");
    let variant = candidate(
        &provider,
        &renamed,
        "{ /* type */ builtin::syscall(41, family, kind, protocol) }",
    )?;
    compare(&original, &variant)?;
    for invalid in [
        "{ builtin::syscall(41, type, family, protocol) }",
        "{ builtin::syscall(41, family, family, protocol) }",
        "{ builtin::syscall(41, family, type, protocol + 1) }",
        "{ builtin::syscall(41_u16, family, type, protocol) }",
        "{ builtin::syscall(41, family, type, protocol); builtin::trap() }",
        "{ builtin__syscall(41, family, type, protocol) }",
        "{ other::syscall(41, family, type, protocol) }",
        "{ builtin::syscall(58, family, type, protocol) }",
    ] {
        assert!(candidate(&provider, &socket, invalid).is_err(), "{invalid}");
    }
    let different_number = candidate(&provider, &socket, &input.replace("41", "42"))?;
    assert!(compare(&original, &different_number).is_err());
    let mut unsigned = socket.clone();
    unsigned["parameters"][0]["type"] = json!("U32");
    assert!(compare(&original, &candidate(&provider, &unsigned, input)?).is_err());
    let mut stale = original.clone();
    stale.call.required_contract_hash = "1".repeat(64);
    assert!(compare(&original, &stale).is_err());
    let mut unexpected_word = original.clone();
    unexpected_word.words[5] = unexpected_word.words[1].clone();
    assert!(compare(&original, &unexpected_word).is_err());

    let nullary = |result: &str| json!({"parameters":[],"result":result});
    for (result, source) in [
        ("Never", "{ builtin::syscall(15) }"),
        ("Never", "{ builtin::syscall(15); builtin::trap(0) }"),
        ("Never", "{ builtin::syscall(15); builtin::syscall() }"),
        ("AbiResult", "{ builtin::syscall(335) }"),
        ("NativeContinuation", "{ builtin::syscall(58) }"),
        ("AbiResult", "{ builtin::syscall(15); builtin::trap() }"),
    ] {
        assert!(
            candidate(&provider, &nullary(result), source).is_err(),
            "{source}"
        );
    }
    let child = candidate(&provider, &nullary("AbiResult"), "{ builtin::syscall(58) }")?;
    let mut lost_transfer = child.clone();
    lost_transfer.transfer = Transfer::Return;
    assert!(compare(&child, &lost_transfer).is_err());

    // A provider with the same public contract still has to implement the
    // selected interface, and the conversion record must pin that function.
    let index = mapping["packages"][0]["functions"]
        .as_array()
        .unwrap()
        .iter()
        .position(|row| row["new_impl_hash"] == provider.selected["builtin.syscall"])
        .unwrap();
    let old = field(&mapping["packages"][0]["functions"][index], "old_impl_hash")?;
    check_selection(&provider, &mapping, "builtin.syscall", old)?;
    let mut forged = mapping.clone();
    forged["packages"][0]["functions"][index]["new_impl_hash"] = json!("0".repeat(64));
    assert!(check_selection(&provider, &forged, "builtin.syscall", old).is_err());
    let target = &provider.selected["builtin.syscall"];
    let replacement = &provider.selected["builtin.trap"];
    let binding = converted
        .tables
        .get_mut("bindings")
        .unwrap()
        .values_mut()
        .find(|row| row["impl_hash"] == *target)
        .unwrap();
    binding["impl_hash"] = json!(replacement);
    assert!(Provider::from_program(&converted).is_err());
    Ok(())
}
