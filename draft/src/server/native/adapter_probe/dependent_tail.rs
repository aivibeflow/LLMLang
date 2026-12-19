//! Lower a restored dependent tail-call tree for the native comparison.
use super::*;
use crate::dependent_buffer_source::{forward_premise, ForwardedFrame, TransferQuery};
use llmlang_spg::{canonical_ast::dependent_call, named_function_text::NamedFunctionText};

/// Build the comparison caller around the selected offline syscall wrappers.
/// The bridges give the raw words their checked slice and descriptor types.
pub(super) fn comparison(
    provider: &Program, version: &str, builtin_impl: &str, io: &BTreeMap<String, IoAdapter>,
    premises: &BTreeMap<String, ByteTransferPremise>,
) -> Result<TokenStream> {
    let mut package = provider.package();
    let mut links = BTreeMap::new();
    let mut bridges = TokenStream::new();
    let approved: Value = serde_json::from_str(include_str!(
        "../../../../reports/implementation-073-075-linux-transfer-review.json"
    ))?;
    for (name, adapter) in io {
        let wrapper = &adapter.symbol;
        let contract = &adapter.function.provided_contract_hash;
        let (slice, pointer) = match name.as_str() {
            "read" => (quote!(&mut [u8]), quote!(bytes.as_mut_ptr())),
            "write" => (quote!(&[u8]), quote!(bytes.as_ptr())),
            _ => return Err(validation("unexpected dependent I/O provider")),
        };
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
        let symbol = source_symbol(&function.impl_hash);
        bridges.extend(quote! {
            fn #symbol(fd: u32, bytes: #slice, count: u64) -> i64 {
                assert!(count <= bytes.len() as u64);
                unsafe { #wrapper(fd as usize, #pointer as usize, count as usize) }
            }
        });
        links.insert(PackageCall {
            package_slot: "syscalls".into(), qualified_interface, required_interface_hash,
            required_contract_hash: contract.clone(), function_signature_hash,
        }, function.impl_hash.clone());
        package.tables.get_mut("functions").expect("function table")
            .insert(function.impl_hash.clone(), serde_json::to_value(function)?);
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
    let caller = SemanticFunction::new(
        &signature_hash, serde_json::to_value(&body)?, &requirements[0].required_contract_hash,
        "x86_64", "linux",
    ).map_err(validation)?;
    let row = serde_json::to_value(&caller)?;
    let bindings = CallBindings {
        package_links: links.iter().map(|(requirement, implementation)| {
            ((caller.impl_hash.clone(), requirement.clone()), implementation.clone())
        }).collect(),
        ..CallBindings::default()
    };
    let lower = |bindings: &CallBindings, target| super::super::dependent_tail::lower(&package, &row, bindings, target);
    let projection = super::super::dependent_tail::resolve(&package, &row, &bindings, LINUX_X86_64)?;
    use dependent_call::{extent, reachability::{Assignment, Witness}, BooleanOperand, BranchCondition, ExtentAccess, SiteEvidence, SiteScope};
    assert_eq!(projection.sites.len(), 2);
    let entry = extent::entry_loans(&projection.signature).map_err(validation)?;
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
            caller_package: "dependent_tail_probe",
            body_hash: &caller.body_hash,
            function_signature_hash: &caller.function_signature_hash,
            provided_contract_hash: &caller.provided_contract_hash,
            arch: LINUX_X86_64.0,
            os: LINUX_X86_64.1,
            call_site: ordinal,
        };
        let evidence = SiteEvidence::construct(scope, &entry, &resolved.site).map_err(validation)?;
        evidence.check(scope, &entry, &resolved.site).map_err(validation)?;
        assert_eq!(evidence.path.witness, Witness::SatisfyingAssignment {
            assignments: vec![Assignment { parameter: 3, value: ordinal == 0 }],
        });
        assert_eq!(evidence.extents[0].entry_loan_index, ordinal);
        let other_scope = SiteScope { call_site: 1 - ordinal, ..scope };
        assert!(evidence.check(other_scope, &entry, &resolved.site).is_err());
        assert!(evidence.check(scope, &entry, &projection.sites[1 - ordinal].site).is_err());
        let premise = premises.get(&resolved.implementation)
            .ok_or_else(|| validation("missing approved transfer premise for the selected implementation"))?;
        assert_eq!(premise.primitive_call.callee_impl_hash, builtin_impl);
        assert_eq!(premise.primitive_call.builtin_version_hash.as_deref(), Some(version));
        let provider = json!({
            "implementation_hash": resolved.implementation,
            "interface_hash": resolved.site.requirement.required_interface_hash,
            "provided_contract_hash": resolved.site.requirement.required_contract_hash,
            "provider_imports": {"builtin:native_package": version},
        });
        let query = TransferQuery { scope, site: &resolved.site, provider: &provider, premise };
        let outcome = forward_premise(premise, &resolved.site.argument_parameters, &resolved.site.extent_obligations)?;
        let witness = query.identity(&outcome)?;
        query.check(&outcome, &witness)?;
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
        let mut incomplete = evidence;
        incomplete.extents.clear();
        assert!(incomplete.check(scope, &entry, &resolved.site).is_err());
    }
    let (tail, resolved) = lower(&bindings, LINUX_X86_64)?;
    assert_eq!(resolved.iter().map(|edge| &edge.callee_impl_hash).collect::<BTreeSet<_>>(),
        links.values().collect());
    assert!(lower(&CallBindings::default(), LINUX_X86_64).is_err());
    assert!(lower(&bindings, MACOS_AARCH64).is_err());
    let mut stale = package.clone();
    stale.tables.get_mut("functions").expect("function table").get_mut(&links[&requirements[0]])
        .expect("read implementation")["body_hash"] = json!("ff".repeat(32));
    let refused = super::super::dependent_tail::resolve(&stale, &row, &bindings, LINUX_X86_64)
        .err().expect("stale provider row");
    assert!(refused.message.contains("semantic function identity mismatch"), "{refused}");
    let mut substituted = bindings;
    substituted.package_links.insert((caller.impl_hash, requirements[0].clone()), links[&requirements[1]].clone());
    assert!(lower(&substituted, LINUX_X86_64).is_err());

    let prototype = dependent_call::prototype(&signature).map_err(validation)?.expect("native comparison prototype");
    let types = prototype.parameters.iter().map(super::super::dependent_tail::parameter_type)
        .collect::<Result<Vec<_>>>()?;
    let parameters = ["dst", "input", "n", "pick_read", "fd"].map(|name| format_ident!("{name}"));
    Ok(quote!(#bridges fn transfer(#(#parameters: #types),*) -> i64 #tail))
}
