//! Lower a restored dependent tail-call tree for the native comparison.
use super::*;
use crate::dependent_buffer_source::{forward_premise, ForwardedFrame, ResolvedTransferQuery, TransferQuery};
use crate::dependent_syscall::{Call as AbiCall, Operand, OrdinaryTransfer, Width};
use crate::syscall_contracts::ByteCountResult;
use llmlang_spg::{canonical_ast::dependent_call, named_function_text::NamedFunctionText};

pub(super) struct Comparison {
    pub source: String,
    pub sites: [ObservedSite; 2],
}

pub(super) struct ObservedSite {
    pub query_hash: String,
    domain: ByteCountResult,
    successful_read_frame: bool,
}

#[derive(Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Observation {
    query_hash: String,
    requested: u64,
    result: i64,
    before: [u8; 8],
    after: [u8; 8],
}

impl ObservedSite {
    /// Compare one concrete execution with the conditional result and read frame.
    fn check(&self, observation: &Observation) -> Result<()> {
        let Observation { query_hash, requested, result, before, after } = observation;
        if query_hash != &self.query_hash || *requested > before.len() as u64 {
            return Err(validation("native observation has a different call query or buffer extent"));
        }
        if !self.domain.ranges(Some(*requested)).iter().any(|&(min, max)| (min..=max).contains(result)) {
            return Err(validation("native observation is outside the conditional result domain"));
        }
        if self.successful_read_frame {
            if let Some(prefix) = self.domain.read_prefix(*requested, *result) {
                if before[prefix.end as usize..] != after[prefix.end as usize..] {
                    return Err(validation("native observation changed the preserved read suffix"));
                }
            }
        }
        Ok(())
    }
}

impl Comparison {
    /// Check the bounded native trace and mutations against the resolved sites.
    pub(super) fn check_trace(&self, stdout: &[u8]) -> Result<()> {
        let observed: [Observation; 5] = serde_json::from_slice(stdout)?;
        let [read, write] = &self.sites;
        for (observation, (site, requested, result)) in observed.iter().zip([
            (write, 6, 6), (read, 8, 6), (read, 8, 0), (read, 8, -9), (write, 8, -9),
        ]) {
            assert_eq!((observation.requested, observation.result), (requested, result));
            site.check(observation)?;
        }
        let mut forged = observed[1].clone();
        assert!(write.check(&forged).is_err());
        forged.result = 9;
        assert!(read.check(&forged).is_err());
        forged.result = -4096;
        assert!(read.check(&forged).is_err());
        forged.result = 6;
        forged.after[6] ^= 1;
        assert!(read.check(&forged).is_err());
        forged = observed[2].clone();
        forged.after[0] ^= 1;
        assert!(read.check(&forged).is_err());
        forged = observed[3].clone();
        forged.after[0] ^= 1;
        read.check(&forged)?;
        forged.requested = 9;
        assert!(read.check(&forged).is_err());
        Ok(())
    }
}

/// Build the comparison caller around the selected offline syscall wrappers.
/// The bridges give the raw words their checked slice and descriptor types.
pub(super) fn comparison(
    server: &mut Server, provider: &Program, version: &str, builtin_impl: &str, io: &BTreeMap<String, IoAdapter>,
    premises: &BTreeMap<String, ByteTransferPremise>,
) -> Result<Comparison> {
    let mut package = provider.package();
    let mut links = BTreeMap::new();
    let mut primitive_calls = BTreeMap::new();
    let mut ordinary_transfers = BTreeMap::new();
    let builtin = &server.state.snapshots[&unified_key(BUILTIN)];
    let primitive = &builtin.tables["functions"][builtin_impl];
    let signature_hash = primitive["function_signature_hash"].as_str().expect("primitive signature hash");
    package.tables.get_mut("function_signatures").expect("signature table")
        .insert(signature_hash.into(), builtin.tables["function_signatures"][signature_hash].clone());
    package.tables.get_mut("functions").expect("function table").insert(builtin_impl.into(), primitive.clone());
    let approved: Value = serde_json::from_str(include_str!(
        "../../../../reports/implementation-073-075-linux-transfer-review.json"
    ))?;
    for (name, adapter) in io {
        let contract = &adapter.function.provided_contract_hash;
        let function_signature_hash = package.stage_function_signature(&adapter.active_signature).map_err(validation)?;
        let qualified_interface = format!("syscalls.{name}");
        let required_interface_hash = llmlang_spg::semantic_identity::interface_hash(
            &qualified_interface, contract, &function_signature_hash,
        ).map_err(validation)?;
        // These checked comparison rows feed the production link/lowering
        // path in memory. They never enter the live provider catalog.
        let function = SemanticFunction::new(
            &function_signature_hash, adapter.function.canonical_body.clone(), contract, "x86_64", "linux",
        ).map_err(validation)?;
        let reviewed = &approved["transfers"][name]["unified_candidate"];
        if approved["proposed_catalog"]["status"] != "approved"
            || reviewed["function_signature_hash"] != function.function_signature_hash
            || reviewed["implementation_hash"] != function.impl_hash
            || reviewed["body_hash"] != function.body_hash
            || reviewed["selected_builtin_version"] != version
            || reviewed["selected_builtin_implementation"] != builtin_impl
        {
            return Err(validation("native comparison requires the approved read/write identities"));
        }
        links.insert(PackageCall {
            package_slot: "syscalls".into(), qualified_interface, required_interface_hash,
            required_contract_hash: contract.clone(), function_signature_hash,
        }, function.impl_hash.clone());
        let selected = package.tables["functions"].get(&function.impl_hash)
            .ok_or_else(|| validation("missing approved transfer comparison row"))?;
        let selected_function = SemanticFunction::from_row(&function.impl_hash, selected).map_err(validation)?;
        if selected_function.canonical_body != function.canonical_body || selected_function.body_hash != function.body_hash {
            return Err(validation("selected transfer differs from the reviewed canonical body"));
        }
        let call = AbiCall::from_comparison(&package, selected)?;
        let edge = crate::dependent_syscall::resolve_builtin(builtin, &call.requirement)?;
        let diagnostic = call.diagnostic(&package, selected, &edge)?;
        assert_eq!(diagnostic["matching_reviewed_catalog"], approved["proposed_catalog"]["digest"]);
        let ordinary = &diagnostic["ordinary_candidate"];
        let body = &ordinary["body"];
        let encoded = llmlang_spg::canonical_ast::encode_body(body).map_err(validation)?;
        assert_eq!(llmlang_spg::canonical_ast::decode_body(&encoded).map_err(validation)?, *body);
        assert_ne!(ordinary["implementation_hash"], function.impl_hash);
        assert_eq!(ordinary["call_compatibility"]["caller_impl_hash"], ordinary["implementation_hash"]);
        let ordinary_row = SemanticFunction::new(&function.function_signature_hash, body.clone(),
            &function.provided_contract_hash, "x86_64", "linux").map_err(validation)?;
        let reviewed = &ordinary["reviewed_correspondence"];
        assert_eq!(reviewed["status"], "CONDITIONAL");
        assert_eq!(reviewed["catalog_digest"], approved["proposed_catalog"]["digest"]);
        assert_eq!(reviewed["reviewed_implementation_hash"], function.impl_hash);
        assert_eq!(reviewed["ordinary_implementation_hash"], ordinary["implementation_hash"]);
        assert_eq!(reviewed["primitive_obligation_hash"], ordinary["call_compatibility"]["obligation_hash"]);
        let transfer: OrdinaryTransfer = serde_json::from_value(reviewed["conditional_transfer"].clone())?;
        let premise = &premises[&function.impl_hash];
        assert_eq!((transfer.buffer_parameter, transfer.count_parameter), (premise.buffer_parameter, premise.count_parameter));
        assert_eq!(transfer.requires_writable_buffer, premise.requires_writable_buffer);
        assert_eq!(transfer.successful_read_frame.is_some(), premise.successful_read_prefix);
        assert!(transfer.result == premise.result);
        ordinary_transfers.insert(function.impl_hash.clone(), transfer);
        assert_eq!(crate::dependent_syscall::ordinary_review(&package, &ordinary_row, &edge)?.as_ref(), Some(reviewed));
        let mut repinned = edge.clone();
        repinned.binding.as_mut().expect("primitive binding").interface.version_hash = "ff".repeat(32);
        assert!(crate::dependent_syscall::ordinary_review(&package, &ordinary_row, &repinned)?.is_none());
        let mut wrong_reference = edge.clone();
        wrong_reference.binding.as_mut().expect("primitive binding").interface.interface_hash = "ff".repeat(32);
        assert!(crate::dependent_syscall::ordinary_review(&package, &ordinary_row, &wrong_reference).is_err());
        let mut wrong_extent = body.clone();
        wrong_extent["body"]["statements"][0]["value"]["signature"]["abi_operands"][2]["extent_operand"] = json!(1);
        assert!(llmlang_spg::canonical_ast::encode_body(&wrong_extent).is_err());
        let mut wrong_access = body.clone();
        wrong_access["body"]["statements"][0]["value"]["signature"]["abi_operands"][2]["role"] =
            json!(if name == "read" { "shared" } else { "exclusive" });
        assert!(llmlang_spg::canonical_ast::encode_body(&wrong_access).is_err());
        assert_eq!(diagnostic["call_compatibility"]["obligation_hash"], premise.primitive_call.obligation_hash);
        assert_eq!(diagnostic["call_compatibility"]["verification_context_hash"], premise.primitive_call.verification_context_hash);
        let writable = name == "read";
        assert_eq!(call.arguments, [
            Operand::Literal { value: u16::from(!writable) },
            Operand::Unsigned { parameter: 0, width: Width::U32 },
            Operand::BufferAddress { parameter: 1, extent_parameter: 2, writable },
            Operand::Unsigned { parameter: 2, width: Width::USize },
            Operand::Literal { value: 0 },
            Operand::Literal { value: 0 },
            Operand::Literal { value: 0 },
        ]);
        for (slot, changed) in [
            (0, Operand::Literal { value: u16::from(writable) }),
            (2, Operand::BufferAddress { parameter: 1, extent_parameter: 2, writable: !writable }),
            (2, Operand::BufferAddress { parameter: 1, extent_parameter: 0, writable }),
            (6, Operand::Literal { value: 1 }),
        ] {
            let mut forged = AbiCall { requirement: call.requirement.clone(), arguments: call.arguments };
            forged.arguments[slot] = changed;
            assert!(forged.check_comparison(&selected_function.canonical_body).is_err());
        }
        primitive_calls.insert(function.impl_hash, edge);
    }

    let signature = llmlang_spg::parse_authored_function_signature(&package.manifest,
        "(dst: WriteBuffer<n>, input: ReadBuffer<n>, n: USize, pick_read: Bool, fd: U32) -> I64",
        |_| unreachable!(),
    ).map_err(validation)?;
    let mut requirements: Vec<_> = links.keys().cloned().collect();
    requirements.sort_by(|left, right| left.qualified_interface.cmp(&right.qualified_interface));
    let text: NamedFunctionText = serde_json::from_value(json!({
        "version": 1,
        "text": "{\n    if pick_read {\n        syscalls::read(fd, dst, n)\n    } else {\n        syscalls::write(fd, input, n)\n    }\n}",
        "scalar_signature": llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?,
        "package_references": requirements,
    }))?;
    let body = text.dependent_comparison_body(&signature, |reference| {
        let implementation = links.get(reference)
            .ok_or_else(|| llmlang_spg::Error::Invalid("unexpected dependent comparison requirement".into()))?;
        package.function_signature(&package.tables["functions"][implementation])
    }).map_err(validation)?;
    let signature_hash = package.stage_function_signature(&signature.typed).map_err(validation)?;
    let predicates = ["abi_result_range(-4095, 2147479552)", "abi_result_range(0, 2147479552)", "abi_result_range(-4095, 8)", "read_writes_prefix(dst)"];
    let rules = predicates.into_iter().map(|predicate| {
        let rule = json!({"kind": "ensures", "predicate": predicate});
        Ok((crate::changes::rule_identity(&rule)?, rule))
    }).collect::<Result<BTreeMap<_, _>>>()?;
    let caller_contract = crate::changes::contract_identity(&package.manifest, "function", &Value::Null, rules.keys())?;
    package.tables.get_mut("contracts").expect("contract table").insert(caller_contract.clone(), json!({
        "contract_hash": caller_contract, "contract_kind": "function",
        "user_request_texts": [], "review_records": [],
    }));
    for (rule_hash, mut rule) in rules {
        rule["rule_hash"] = json!(rule_hash);
        rule["contract_hash"] = json!(caller_contract);
        package.tables.get_mut("contract_rules").expect("rule table").insert(format!("{caller_contract}:{rule_hash}"), rule);
    }
    let rules = crate::dependent_buffer_source::declared_forwarding_rules(&package, &caller_contract)?;
    let caller = SemanticFunction::new(
        &signature_hash, serde_json::to_value(&body)?, &caller_contract,
        "x86_64", "linux",
    ).map_err(validation)?;
    let row = serde_json::to_value(&caller)?;
    let provider_version = Server::unified_version_hash(provider)?;
    let provider_imports = provider.publication_inputs()?["imports"].clone();
    let mut candidate = Package::empty(package.manifest.clone());
    use llmlang_spg::unified_imports::{self, Import, ImportType};
    candidate.tables.insert("imports".into(), unified_imports::to_rows(&[Import {
        library: provider.name.clone(), kind: ImportType::NativePackage, version: Some(provider_version.into()),
    }], true).map_err(validation)?);
    candidate.tables.get_mut("function_signatures").expect("signature table")
        .insert(signature_hash.clone(), package.tables["function_signatures"][&signature_hash].clone());
    candidate.tables.get_mut("contracts").expect("contract table").insert(
        caller.provided_contract_hash.clone(),
        package.tables["contracts"][&caller.provided_contract_hash].clone(),
    );
    candidate.tables.get_mut("contract_rules").expect("rule table").extend(
        package.tables["contract_rules"].iter().filter(|(_, row)| row["contract_hash"] == caller_contract)
            .map(|(key, row)| (key.clone(), row.clone())),
    );
    candidate.tables.get_mut("functions").expect("function table").insert(caller.impl_hash.clone(), row.clone());
    // Stamp a claimed selection for comparison without publishing the gated body.
    use llmlang_spg::selected_manifest::{ContractRequest, FunctionBinding, SelectedManifest};
    let name = "dependent_tail_probe.transfer";
    let interface = llmlang_spg::semantic_identity::interface_hash(
        name, &caller.provided_contract_hash, &signature_hash,
    ).map_err(validation)?;
    candidate.tables.get_mut("interfaces").expect("interface table").insert(interface.clone(), json!({
        "interface_hash": interface, "name": name, "public_contract_hash": caller.provided_contract_hash,
        "function_signature_hash": signature_hash,
    }));
    let selection = SelectedManifest {
        profile: candidate.manifest.language_version.clone(),
        implementations: vec![caller.impl_hash.clone()],
        interfaces: vec![interface.clone()],
        bindings: vec![FunctionBinding {
            interface_hash: interface, impl_hash: caller.impl_hash.clone(),
            arch: caller.arch.clone(), os: caller.os.clone(),
        }],
        imports: unified_imports::from_rows(&candidate.tables["imports"], true).map_err(validation)?,
        contract_requests: vec![ContractRequest {
            contract_hash: caller.provided_contract_hash.clone(), user_request_texts: BTreeSet::new(),
        }],
        roots: vec![], structure_bindings: vec![], exports: vec![], constants: vec![],
        structures: vec![], static_variables: vec![],
    };
    crate::syscall_projection::stamp_comparison_selection(&mut candidate, selection)?;
    let program = Program { name: "dependent_tail_probe".into(), manifest: candidate.manifest,
        tables: candidate.tables, selection: Default::default(), unified: true };
    server.state.snapshots.insert(unified_key(&provider.name), provider.clone());
    let roots = BTreeSet::from([caller.impl_hash.as_str()]);
    // The conditional caller cannot supply an active publication root.
    // Replay the same resolver and obligation generator on its exact pins,
    // independently of the lowering that emits the two native calls.
    let refusal = "dependent package-call bodies require checked extent, outcome and frame evidence";
    let rejected = crate::publication::verification_members(server, &program, LINUX_X86_64, &roots)
        .err().expect("comparison entered active verification");
    assert!(rejected.message.contains(refusal), "{rejected}");
    let dependencies = server.resolve_unified_dependencies(&program)?;
    let selected = dependencies.get(&unified_key(&provider.name))
        .ok_or_else(|| validation("missing transfer comparison provider"))?;
    assert_eq!(Server::unified_version_hash(selected)?, provider_version);
    let (direct, sites) = crate::obligations::from_ir(&program.package())?;
    assert!(direct.values().all(BTreeSet::is_empty));
    assert_eq!(sites, BTreeMap::from([(caller.impl_hash.clone(), links.keys().cloned().collect())]));
    let mut bindings = CallBindings {
        byte_transfer_comparisons: primitive_calls,
        ..CallBindings::default()
    };
    for reference in &sites[&caller.impl_hash] {
        let binding = crate::publication::select_package_binding(
            selected, reference, &reference.qualified_interface, LINUX_X86_64,
        )?;
        assert_eq!(binding.interface_hash, reference.required_interface_hash);
        assert_eq!(binding.implementation_hash, links[reference]);
        let key = (caller.impl_hash.clone(), reference.clone());
        bindings.package_links.insert(key.clone(), binding.implementation_hash.into());
        bindings.dependent_bindings.insert(key,
            binding.resolved_dependent_binding(LINUX_X86_64, &selected.publication_inputs()?)?);
    }
    let mut repinned = program.clone();
    repinned.tables.insert("imports".into(), unified_imports::to_rows(&[Import {
        library: provider.name.clone(), kind: ImportType::NativePackage, version: Some("ff".repeat(32)),
    }], true).map_err(validation)?);
    let refused = server.resolve_unified_dependencies(&repinned)
        .err().expect("repinned wrapper unavailable");
    assert_eq!(refused.code, "MissingDependency");
    package.tables.get_mut("functions").expect("function table").insert(caller.impl_hash.clone(), row.clone());
    let lower = |bindings: &CallBindings, target| super::super::dependent_tail::lower(&package, &row, bindings, target);
    let projection = super::super::dependent_tail::resolve(&package, &row, &bindings, LINUX_X86_64)?;
    use llmlang_spg::canonical_ast::{Expression, Statement};
    use dependent_call::{extent, reachability::{Assignment, Witness}, BooleanOperand, BranchCondition, ExtentAccess, SiteScope};
    assert_eq!(projection.sites.len(), 2);
    let mut forced_body = projection.envelope.body.clone();
    let [Statement::If { condition, .. }] = forced_body.statements.as_mut_slice() else {
        return Err(validation("expected the fixture's two-way branch"));
    };
    *condition = Expression::Bool { value: true };
    let forced_hash = forced_body.body_hash().map_err(validation)?;
    let forced_sites = dependent_call::call_sites_from_body(&forced_body).map_err(validation)?;
    let entry = extent::entry_loans(&projection.signature).map_err(validation)?;
    let (_, emitted) = lower(&bindings, LINUX_X86_64)?;
    let obligations = crate::obligations::rows(&package, &BTreeMap::from([(caller.impl_hash.clone(), emitted.clone())]))?;
    let rejected = server.call_rows(&program, &package).expect_err("comparison granted active obligations");
    assert!(rejected.message.contains(refusal), "{rejected}");
    let calls = super::super::dependent_tail::resolved_calls(&package, &row, &bindings, LINUX_X86_64)?;
    assert_eq!(crate::obligations::rows(&package, &BTreeMap::from([(caller.impl_hash.clone(), calls)]))?, obligations);
    let mut observed_sites = Vec::new();
    let mut checked_sites = Vec::new();
    for (ordinal, (arguments, requires)) in [
        ([4, 0, 2], ExtentAccess::ExclusiveWritableRange),
        ([4, 1, 2], ExtentAccess::InitializedReadableRange),
    ].into_iter().enumerate() {
        let resolved = &projection.sites[ordinal];
        assert_eq!(resolved.implementation, links[&requirements[ordinal]]);
        assert_eq!(resolved.site.requirement, requirements[ordinal]);
        assert_eq!(resolved.site.argument_parameters, arguments);
        assert_eq!(resolved.site.path_conditions, [BranchCondition {
            condition: BooleanOperand::Parameter(3), expected: ordinal == 0,
        }]);
        let [extent] = resolved.site.extent_obligations.as_slice() else {
            return Err(validation("expected one byte extent per resolved comparison call"));
        };
        assert_eq!((extent.callee_parameter, extent.callee_extent_parameter), (1, 2));
        assert_eq!((extent.buffer_parameter, extent.extent_parameter, extent.requires),
            (arguments[1], arguments[2], requires));
        let scope = SiteScope {
            caller_package: &program.name,
            body_hash: &caller.body_hash,
            function_signature_hash: &caller.function_signature_hash,
            provided_contract_hash: &caller.provided_contract_hash,
            arch: LINUX_X86_64.0,
            os: LINUX_X86_64.1,
            call_site: ordinal,
        };
        let premise = premises.get(&resolved.implementation)
            .ok_or_else(|| validation("missing approved transfer premise for the selected implementation"))?;
        assert_eq!(premise.primitive_call.callee_impl_hash, builtin_impl);
        assert_eq!(premise.primitive_call.builtin_version_hash.as_deref(), Some(version));
        let edge = resolved.call();
        let binding = edge.binding.as_ref().expect("resolved wrapper binding");
        let provider = json!({
            "version_hash": provider_version,
            "implementation_hash": resolved.implementation,
            "interface_hash": resolved.site.requirement.required_interface_hash,
            "provided_contract_hash": resolved.site.requirement.required_contract_hash,
            "provider_imports": provider_imports,
            "binding_arch": binding.binding_arch,
            "binding_os": binding.binding_os,
        });
        let query = TransferQuery { scope, site: &resolved.site, provider: &provider, premise };
        let outcome = forward_premise(premise, &resolved.site.argument_parameters, &resolved.site.extent_obligations)?;
        let witness = query.identity(&outcome)?;
        let composed = ResolvedTransferQuery {
            transfer: query, package: &package, caller: &caller.impl_hash, edge: &edge,
        };
        let evidence = serde_json::from_value(serde_json::to_value(composed.construct(&outcome)?)?)?;
        composed.check(&evidence, &outcome)?;
        let candidate = query.compose(&package.manifest, &edge, &projection.signature, &outcome)?;
        assert!(candidate == evidence);
        checked_sites.push(Some(evidence.clone()));
        if ordinal == 0 {
            let forced_scope = SiteScope { body_hash: &forced_hash, ..scope };
            let forced_query = TransferQuery { scope: forced_scope, site: &forced_sites[0], ..query };
            let forced_evidence = forced_query.compose(&package.manifest, &edge, &projection.signature, &outcome)?;
            let covered = crate::dependent_buffer_source::forwarding_coverage(
                &package.manifest, forced_scope, &forced_body, &projection.signature, &[Some(forced_evidence), None], &rules,
            )?.ok_or_else(|| validation("the literal-false branch requires no provider evidence"))?;
            assert_eq!(covered["leaves"][1]["unreachable"]["witness"], json!({"kind": "contradictory_literal", "guard": 0}));
            let frame = &covered["read_prefix_check"];
            assert_eq!(frame["status"], "CONDITIONAL");
            assert_eq!(frame["destination"], json!({
                "kind": "preserve_read_suffix", "buffer_parameter": 0, "count_parameter": 2,
            }));
            assert_eq!(frame["unsupported_call_sites"], json!([]));
            let mut forged = serde_json::to_value(&evidence)?;
            forged["successful_read_frame"]["buffer_parameter"] = json!(1);
            assert!(composed.check(&serde_json::from_value(forged)?, &outcome).is_err());
        }
        observed_sites.push(ObservedSite {
            query_hash: evidence.query_hash.clone(),
            domain: ordinary_transfers[&resolved.implementation].result,
            successful_read_frame: ordinary_transfers[&resolved.implementation].successful_read_frame.is_some(),
        });
        let obligation = &obligations[&evidence.obligation_hash];
        assert_eq!(obligation["callee_impl_hash"], resolved.implementation);
        assert_eq!(obligation["verification_context_hash"], evidence.verification_context_hash);
        let mut repinned_edge = edge.clone();
        let repinned_binding = repinned_edge.binding.as_mut().expect("resolved wrapper binding");
        repinned_binding.provider_inputs_hash = Some(crate::obligations::dependent_provider_inputs(
            provider_version, &json!({"builtin:native_package": "ff".repeat(32)}),
        )?);
        assert_eq!(repinned_binding.interface.version_hash, binding.interface.version_hash);
        let repinned_obligations = crate::obligations::rows(&package,
            &BTreeMap::from([(caller.impl_hash.clone(), BTreeSet::from([repinned_edge.clone()]))]))?;
        let repinned_row = repinned_obligations.values().next().expect("repinned wrapper call");
        assert_eq!(obligation["callee_impl_hash"], repinned_row["callee_impl_hash"]);
        assert_ne!(obligation["obligation_hash"], repinned_row["obligation_hash"]);
        assert_ne!(obligation["verification_context_hash"], repinned_row["verification_context_hash"]);
        let stale = ResolvedTransferQuery { edge: &repinned_edge, ..composed };
        assert!(stale.check(&evidence, &outcome).is_err());
        assert_eq!(evidence.entry.path.witness, Witness::SatisfyingAssignment {
            assignments: vec![Assignment { parameter: 3, value: ordinal == 0 }],
        });
        assert_eq!(evidence.entry.extents[0].entry_loan_index, ordinal);
        let other_scope = SiteScope { call_site: 1 - ordinal, ..scope };
        assert!(evidence.entry.check(other_scope, &entry, &resolved.site).is_err());
        assert!(evidence.entry.check(scope, &entry, &projection.sites[1 - ordinal].site).is_err());
        assert_eq!(outcome.caller_result.count_parameter, 2);
        assert_eq!(outcome.caller_result.domain.ranges(Some(8)), [(-4095, -1), (0, 8)]);
        match (ordinal, outcome.successful_read_frame.as_ref()) {
            (0, Some(ForwardedFrame::PreserveReadSuffix { buffer_parameter: 0, count_parameter: 2 }))
            | (1, None) => {}
            _ => return Err(validation("resolved transfer frame was substituted onto the wrong caller buffer")),
        }
        let mut wrong_provider = provider.clone();
        wrong_provider["implementation_hash"] = json!(projection.sites[1 - ordinal].implementation);
        let wrong_query = TransferQuery { provider: &wrong_provider, ..query };
        assert!(wrong_query.check(&outcome, &witness).is_err());
        let rehashed = wrong_query.identity(&outcome)?;
        assert!(wrong_query.check(&outcome, &rehashed).is_err());
        let mut wrong_interface = provider.clone();
        wrong_interface["interface_hash"] = json!(requirements[1 - ordinal].required_interface_hash);
        let wrong_query = TransferQuery { provider: &wrong_interface, ..query };
        assert!(wrong_query.check(&outcome, &wrong_query.identity(&outcome)?).is_err());
        for version in [Value::Null, json!("ff".repeat(32))] {
            let mut repinned = provider.clone();
            repinned["provider_imports"]["builtin:native_package"] = version;
            let repinned = TransferQuery { provider: &repinned, ..query };
            let evidence = repinned.identity(&outcome)?;
            let error = repinned.check(&outcome, &evidence).expect_err("changed builtin pin");
            assert!(error.message.contains("different builtin version"), "{error}");
        }
        let mut wrong_loan: dependent_call::CallSite = serde_json::from_value(serde_json::to_value(&resolved.site)?)?;
        wrong_loan.extent_obligations[0].requires = if ordinal == 0 {
            ExtentAccess::InitializedReadableRange
        } else {
            ExtentAccess::ExclusiveWritableRange
        };
        let forged = TransferQuery { site: &wrong_loan, ..query };
        let forged_digest = forged.identity(&outcome)?;
        assert!(forged.check(&outcome, &forged_digest).is_err());
        let mut incomplete = evidence.clone();
        incomplete.entry.extents.clear();
        incomplete.query_hash = composed.identity(&incomplete, &outcome)?;
        assert!(composed.check(&incomplete, &outcome).is_err());
        let mut wrong_context = evidence.clone();
        wrong_context.verification_context_hash = "ff".repeat(32);
        wrong_context.query_hash = composed.identity(&wrong_context, &outcome)?;
        assert!(composed.check(&wrong_context, &outcome).is_err());
        let mut wrong_outcome = forward_premise(premise, &resolved.site.argument_parameters, &resolved.site.extent_obligations)?;
        wrong_outcome.caller_result.count_parameter = 3;
        let mut wrong_result = evidence.clone();
        wrong_result.query_hash = composed.identity(&wrong_result, &wrong_outcome)?;
        assert!(composed.check(&wrong_result, &wrong_outcome).is_err());
        wrong_outcome.caller_result.count_parameter = 2;
        wrong_outcome.successful_read_frame = Some(ForwardedFrame::PreserveReadSuffix {
            buffer_parameter: 1, count_parameter: 2,
        });
        wrong_result.query_hash = composed.identity(&wrong_result, &wrong_outcome)?;
        assert!(composed.check(&wrong_result, &wrong_outcome).is_err());
        let mut wrong_edge = edge.clone();
        wrong_edge.binding.as_mut().expect("resolved wrapper binding").interface.version_hash = "ff".repeat(32);
        let wrong_binding = ResolvedTransferQuery { edge: &wrong_edge, ..composed };
        let error = wrong_binding.check(&evidence, &outcome).expect_err("wrong wrapper version");
        assert!(error.message.contains("different call binding"), "{error}");
        assert!(query.compose(&package.manifest, &wrong_edge, &projection.signature, &outcome).is_err());
        let mut wrong_scope = edge.clone();
        let binding = wrong_scope.binding.as_mut().expect("resolved wrapper binding");
        binding.binding_arch = MACOS_AARCH64.0.into();
        binding.binding_os = MACOS_AARCH64.1.into();
        let mut forged_provider = provider.clone();
        forged_provider["binding_arch"] = json!(MACOS_AARCH64.0);
        forged_provider["binding_os"] = json!(MACOS_AARCH64.1);
        let wrong_binding = TransferQuery { provider: &forged_provider, ..query };
        assert!(wrong_binding.compose(&package.manifest, &wrong_scope, &projection.signature, &outcome).is_err());
        let mut no_loan = projection.signature.clone();
        no_loan.typed["parameters"][arguments[1]]["type"] = json!("U8");
        assert!(query.compose(&package.manifest, &edge, &no_loan, &outcome).is_err());
        let another = ResolvedTransferQuery { transfer: TransferQuery { scope: other_scope, ..query }, ..composed };
        let mut wrong_site = evidence;
        wrong_site.query_hash = another.identity(&wrong_site, &outcome)?;
        let error = another.check(&wrong_site, &outcome).expect_err("wrong branch ordinal");
        assert!(error.message.contains("different caller occurrence"), "{error}");
    }
    let scope = SiteScope {
        caller_package: &program.name, body_hash: &caller.body_hash,
        function_signature_hash: &caller.function_signature_hash,
        provided_contract_hash: &caller.provided_contract_hash,
        arch: LINUX_X86_64.0, os: LINUX_X86_64.1, call_site: 0,
    };
    let coverage = |checked: &[Option<_>]| crate::dependent_buffer_source::forwarding_coverage(
        &package.manifest, scope, &projection.envelope.body, &projection.signature, checked, &rules,
    );
    let covered = coverage(&checked_sites)?.ok_or_else(|| validation("both native branches require checked coverage"))?;
    assert_eq!(covered["status"], "CONDITIONAL");
    assert_eq!(covered["result_range"], json!([-4095, 2147479552]));
    assert_eq!(covered["read_prefix_check"]["status"], "NOT_IMPLIED");
    assert_eq!(covered["read_prefix_check"]["unsupported_call_sites"], json!([1]));
    let checks = covered["result_range_checks"].as_array().expect("declared range checks");
    assert_eq!(checks.len(), 3);
    for (range, status) in [
        (json!([-4095, 2147479552]), "CONDITIONAL"),
        (json!([0, 2147479552]), "NOT_IMPLIED"),
        (json!([-4095, 8]), "NOT_IMPLIED"),
    ] {
        let check = checks.iter().find(|check| check["requested"] == range).expect("exact declared range");
        assert_eq!(check["status"], status);
    }
    assert_eq!(covered["leaves"], json!([
        {"call_site": 0, "resolved_query_hash": observed_sites[0].query_hash},
        {"call_site": 1, "resolved_query_hash": observed_sites[1].query_hash},
    ]));
    assert!(coverage(&checked_sites[..1]).is_err());
    checked_sites.swap(0, 1);
    assert!(coverage(&checked_sites).is_err());
    checked_sites.swap(0, 1);
    checked_sites[1] = None;
    assert!(coverage(&checked_sites)?.is_none());
    let resolved = emitted;
    assert_eq!(resolved.iter().map(|edge| &edge.callee_impl_hash).collect::<BTreeSet<_>>(),
        links.values().collect());
    for edge in &resolved {
        let pin = &edge.binding.as_ref().expect("dependent call binding").interface;
        assert_eq!(pin.version_hash, provider_version);
        assert_eq!(pin.required_contract_hash, edge.required_contract_hash);
    }
    let obligation = |edges| crate::obligations::rows(&package, &BTreeMap::from([(caller.impl_hash.clone(), edges)]));
    let original = obligation(resolved.clone())?;
    let repinned = resolved.iter().cloned().map(|mut edge| {
        edge.binding.as_mut().expect("transfer binding").interface.version_hash = "ff".repeat(32);
        edge
    }).collect();
    let repinned = obligation(repinned)?;
    assert_eq!(original.len(), 2);
    assert_eq!(repinned.len(), original.len());
    for row in original.values() {
        let changed = repinned.values().find(|candidate| candidate["callee_impl_hash"] == row["callee_impl_hash"])
            .expect("same selected implementation");
        assert_ne!(changed["verification_context_hash"], row["verification_context_hash"]);
        assert_ne!(changed["obligation_hash"], row["obligation_hash"]);
    }
    assert!(lower(&CallBindings::default(), LINUX_X86_64).is_err());
    let missing_binding = CallBindings { package_links: bindings.package_links.clone(), ..Default::default() };
    let Err(error) = lower(&missing_binding, LINUX_X86_64) else {
        return Err(validation("native lowering accepted missing selected binding evidence"));
    };
    assert!(error.message.contains("missing exact dependent native binding"), "{error}");
    let mut without_inputs = CallBindings {
        package_links: bindings.package_links.clone(),
        dependent_bindings: bindings.dependent_bindings.clone(),
        ..Default::default()
    };
    let key = (caller.impl_hash.clone(), requirements[0].clone());
    without_inputs.dependent_bindings.get_mut(&key).unwrap().provider_inputs_hash = None;
    let refused = lower(&without_inputs, LINUX_X86_64).err().expect("missing publication input fingerprint");
    assert!(refused.message.contains("missing dependent native provider inputs"), "{refused}");
    assert!(lower(&bindings, MACOS_AARCH64).is_err());
    let mut stale = package.clone();
    stale.tables.get_mut("functions").expect("function table").get_mut(&links[&requirements[0]])
        .expect("read implementation")["body_hash"] = json!("ff".repeat(32));
    let refused = super::super::dependent_tail::resolve(&stale, &row, &bindings, LINUX_X86_64)
        .err().expect("stale provider row");
    assert!(refused.message.contains("semantic function identity mismatch"), "{refused}");
    let exports = BTreeMap::from([(name.into(), caller.impl_hash.clone())]);
    let native = super::super::lower(&program.name, &package, &exports, &bindings, &BTreeMap::new(),
        LINUX_X86_64, None, None, None)?;
    assert_eq!(native.calls[&caller.impl_hash], resolved);
    for (wrapper, primitive) in &bindings.byte_transfer_comparisons {
        assert_eq!(native.calls[wrapper], BTreeSet::from([primitive.clone()]));
        let mut missing_inputs = primitive.clone();
        missing_inputs.binding.as_mut().expect("primitive binding").provider_inputs_hash = None;
        let refused = super::super::dependent_tail::lower_transfer_comparison(
            &package, &package.tables["functions"][wrapper], &missing_inputs, LINUX_X86_64,
        ).err().expect("native lowering accepted missing reviewed primitive inputs");
        assert!(refused.message.contains("requires the reviewed provider inputs"), "{refused}");
    }
    let mut substituted = bindings;
    substituted.byte_transfer_comparisons.clear();
    assert!(super::super::lower(&program.name, &package, &exports, &substituted, &BTreeMap::new(),
        LINUX_X86_64, None, None, None).is_err());
    substituted.package_links.insert((caller.impl_hash, requirements[0].clone()), links[&requirements[1]].clone());
    assert!(lower(&substituted, LINUX_X86_64).is_err());

    let symbol = native.exports[name].as_str().ok_or_else(|| validation("missing lowered comparison export"))?;
    Ok(Comparison {
        source: format!("mod dependent_comparison {{\n{}\n}}\nuse dependent_comparison::{symbol} as transfer;", native.source),
        sites: observed_sites.try_into().map_err(|_| validation("expected two observed comparison sites"))?,
    })
}
