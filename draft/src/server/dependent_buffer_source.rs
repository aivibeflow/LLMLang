//! Call-site checks for direct forwarding of dependent byte-buffer loans.

use super::{
    changes::pinned_package_requirement, hash, native::Target,
    obligations::{self, ResolvedCall},
    syscall_contracts::{ByteCountResult, ByteTransferPremise},
    validation, Package, Program, Result, Server, ServerError,
};
use llmlang_spg::{
    canonical_ast::{
        decode_body, encode_body,
        dependent_call::{self, BooleanOperand, BranchCondition, CallSite, ExtentAccess, ExtentObligation, SiteEvidence, SiteScope},
        dependent_call::{extent, reachability},
        AstEnvelope, BodyType, Expression, PackageCall, PackageCallSignature,
        ScalarBody, Statement, AST_ENCODING_VERSION,
    },
    check_forwarded_byte_buffers, resolve_function_signature,
    unified_imports::{from_rows, resolve_qualified_interface, slot_prefixes_interface, Import, ImportType},
    DependentByteBuffer, FunctionSignature, Manifest,
};
use serde::Serialize;
use serde_json::{json, Value};
use syn::{Block, Expr, Stmt};

/// Project a returning call or both branches of a returning Boolean choice.
/// This subset has no local bindings, assignments, or other uses that could
/// change the identity of the incoming buffer or its extent. Passing this
/// check supplies operand correspondence only. Publication requires proof
/// of the extent and the callee's outcome and memory effects.
pub(super) fn project_forwarding<'a>(
    package: &mut Package,
    signature: &FunctionSignature,
    source: &str,
    owner: &'a str,
    provided: &'a str,
    (arch, os): Target<'a>,
) -> Result<ForwardingProjection<'a>> {
    if signature.typed.get("safety").is_some()
        || signature.typed.get("callable_kind").is_some()
        || signature.typed.get("type_parameters").is_some()
    {
        return Err(validation("dependent forwarding requires a synchronous, safe, monomorphic signature"));
    }
    let caller = signature.dependent_byte_buffers().map_err(validation)?;
    let block: Block = syn::parse_str(source).map_err(validation)?;
    let origin = ForwardingOrigin {
        caller_package: owner,
        source_hash: hash(&("llmlang-dependent-forwarding-source/v1", source))?,
        function_signature_hash: package.stage_function_signature(&signature.typed).map_err(validation)?,
        provided_contract_hash: provided,
        arch,
        os,
    };
    let transfer = Forwarding {
        package,
        origin: &origin,
        parameters: signature.typed["parameters"].as_array()
            .ok_or_else(|| validation("missing caller parameter list"))?,
        result: &signature.typed["result"],
        caller: &caller,
    }.project_expression(tail(&block)?, &mut Vec::new())?;
    let canonical_candidate = match (dependent_call::prototype(signature).map_err(validation)?, transfer.comparison_statement()?) {
        (Some(caller), Some(statement)) => {
            let body = ScalarBody {
                callable_form: Default::default(),
                callable_kind: Default::default(),
                parameters: caller.parameters,
                result: BodyType::Scalar(caller.result),
                statements: vec![statement],
            };
            let ast = serde_json::to_value(AstEnvelope { encoding_version: AST_ENCODING_VERSION, body })?;
            let bytes = encode_body(&ast).map_err(validation)?;
            let decoded: AstEnvelope = serde_json::from_value(decode_body(&bytes).map_err(validation)?)?;
            let resolve_requirement = |reference: &PackageCall| {
                super::changes::exact_package_requirement_admission(package)(reference)?;
                retained_signature(package, reference)
            };
            let call_sites = dependent_call::call_sites(&decoded.body, signature, resolve_requirement)
                .map_err(validation)?;
            let mut sites = call_sites.iter();
            if !transfer.matches_sites(&mut sites) || sites.next().is_some() {
                return Err(validation("dependent call obligations differ between source and decoded body"));
            }
            let named = llmlang_spg::named_function_text::NamedFunctionText::from_dependent_comparison(
                &decoded, signature,
            ).map_err(validation)?;
            let restored = named.dependent_comparison_body(signature, resolve_requirement).map_err(validation)?;
            if restored != decoded {
                return Err(validation("dependent named text changes the decoded body"));
            }
            let body_hash = decoded.body.body_hash().map_err(validation)?;
            let entry_loans = extent::entry_loans(signature).map_err(validation)?;
            let checks = call_sites.iter().enumerate().map(|(call_site, site)| {
                let scope = reachability::Scope {
                    caller_package: origin.caller_package,
                    body_hash: &body_hash,
                    function_signature_hash: &origin.function_signature_hash,
                    provided_contract_hash: origin.provided_contract_hash,
                    arch: origin.arch,
                    os: origin.os,
                    call_site,
                };
                let evidence = SiteEvidence::construct(scope, &entry_loans, site)?;
                evidence.check(scope, &entry_loans, site)?;
                Ok((evidence.path, (evidence.extents, evidence.separation)))
            }).collect::<llmlang_spg::Result<Vec<_>>>().map_err(validation)?;
            let (path_checks, memory_checks): (Vec<_>, Vec<_>) = checks.into_iter().unzip();
            let (extent_checks, separation_checks) = memory_checks.into_iter().unzip();
            Some(ComparisonBody {
                body_hash, ast: decoded, named, call_sites, path_checks, entry_loans, extent_checks, separation_checks,
                entry_separation: extent::ENTRY_SEPARATION,
            })
        }
        _ => None,
    };
    Ok(ForwardingProjection { origin, status: "UNPROVED", canonical_candidate, transfer })
}

/// Identifies the uncommitted source and its signature, contract and target.
/// Source identity preserves exact text and has its own hash domain.
#[derive(Serialize)]
struct ForwardingOrigin<'a> {
    caller_package: &'a str,
    source_hash: String,
    function_signature_hash: String,
    provided_contract_hash: &'a str,
    arch: &'a str,
    os: &'a str,
}

#[derive(Serialize)]
pub(super) struct ForwardingProjection<'a> {
    #[serde(flatten)]
    origin: ForwardingOrigin<'a>,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    canonical_candidate: Option<ComparisonBody>,
    transfer: ReturningTransfer,
}

#[derive(serde::Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ResultRangeRule {
    rule_hash: String,
    min: i64,
    max: i64,
}

#[derive(Default, serde::Deserialize, Serialize)]
pub(super) struct ForwardingRules {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    result_range_rules: Vec<ResultRangeRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    read_prefix_rule: Option<String>,
}

/// Recover supported postconditions from the candidate's exact contract membership.
pub(super) fn declared_forwarding_rules(package: &Package, provided: &str) -> Result<ForwardingRules> {
    super::changes::check_exact_function_contract(package, provided)?;
    let mut rules = ForwardingRules::default();
    for rule in package.tables["contract_rules"].values().filter(|rule| {
        rule["contract_hash"] == provided && rule["kind"] == "ensures"
    }) {
        let rule_hash = rule["rule_hash"].as_str().ok_or_else(|| validation("missing exact result range rule"))?;
        if super::syscall_contracts::is_range(&rule["predicate"]) {
            let (min, max) = super::syscall_contracts::parse_range(&rule["predicate"])?;
            rules.result_range_rules.push(ResultRangeRule { rule_hash: rule_hash.into(), min, max });
        } else if rule["predicate"] == super::syscall_contracts::READ_PREFIX {
            rules.read_prefix_rule = Some(rule_hash.into());
        }
    }
    Ok(rules)
}

#[derive(Serialize)]
struct ComparisonBody {
    body_hash: String,
    ast: AstEnvelope,
    named: llmlang_spg::named_function_text::NamedFunctionText,
    call_sites: Vec<CallSite>,
    path_checks: Vec<reachability::Evidence>,
    entry_loans: Vec<extent::EntryLoan>,
    extent_checks: Vec<Vec<extent::Evidence>>,
    separation_checks: Vec<extent::SeparationEvidence>,
    entry_separation: &'static str,
}

/// Typed source projection for diagnostics. Positions refer to the caller
/// unless a field explicitly names the callee. Publication requires an
/// equivalent projection from the resolved SPG and checks of every premise.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum ReturningTransfer {
    Call {
        call_site_hash: String,
        path_conditions: Vec<BranchCondition>,
        requirement: PackageCall,
        pinned_version_hash: String,
        argument_parameters: Vec<usize>,
        extent_obligations: Vec<ExtentObligation>,
        #[serde(skip)]
        comparison_signature: Option<PackageCallSignature>,
    },
    If {
        condition: BooleanOperand,
        then_transfer: Box<ReturningTransfer>,
        else_transfer: Box<ReturningTransfer>,
    },
}

impl ReturningTransfer {
    /// Check one-to-one, ordered correspondence to decoded call sites.
    fn matches_sites<'a>(&self, sites: &mut impl Iterator<Item = &'a CallSite>) -> bool {
        match self {
            Self::Call { path_conditions, requirement, argument_parameters, extent_obligations, .. } =>
                sites.next().is_some_and(|site| {
                    &site.path_conditions == path_conditions && &site.requirement == requirement
                        && &site.argument_parameters == argument_parameters && &site.extent_obligations == extent_obligations
                }),
            Self::If { then_transfer, else_transfer, .. } =>
                then_transfer.matches_sites(sites) && else_transfer.matches_sites(sites),
        }
    }

    /// Build the ordinary canonical call tree from the checked projection.
    /// A prototype outside the comparison subset leaves the diagnostic intact.
    fn comparison_statement(&self) -> Result<Option<Statement>> {
        let binding = |slot| u32::try_from(slot).map(|id| Expression::Binding { id })
            .map_err(|_| validation("dependent call parameter index exceeds u32"));
        let statement = match self {
            Self::Call { requirement, argument_parameters, comparison_signature: Some(signature), .. } => {
                Statement::Return { value: Expression::PackageCall {
                    reference: requirement.clone(),
                    signature: signature.clone(),
                    arguments: argument_parameters.iter().copied().map(binding).collect::<Result<_>>()?,
                } }
            }
            Self::Call { comparison_signature: None, .. } => return Ok(None),
            Self::If { condition, then_transfer, else_transfer } => {
                let (Some(then_statement), Some(else_statement)) =
                    (then_transfer.comparison_statement()?, else_transfer.comparison_statement()?)
                else { return Ok(None) };
                let condition = match condition {
                    BooleanOperand::Literal(value) => Expression::Bool { value: *value },
                    BooleanOperand::Parameter(slot) => binding(*slot)?,
                };
                Statement::If { condition, then_branch: vec![then_statement], else_branch: vec![else_statement] }
            }
        };
        Ok(Some(statement))
    }
}

/// Add the actual target binding to each projected call on authoring refusal.
/// This only follows the declared pin. Proof and publication remain gated.
pub(super) fn with_provider_selection(server: &Server, caller: &Program, mut error: ServerError) -> ServerError {
    let Some(report) = error.verification.as_deref_mut()
        .and_then(|verification| verification.get_mut("dependent_buffer_forwarding")) else {
        return error;
    };
    let (Some(arch), Some(os)) = (report["arch"].as_str(), report["os"].as_str()) else {
        return error;
    };
    let (arch, os) = (arch.to_owned(), os.to_owned());
    let mut transfer = report["transfer"].take();
    let candidate = &report["canonical_candidate"];
    let comparison = comparison_inputs(&caller.manifest, report).ok();
    let sites = comparison.as_ref().map_or(&[][..], |(sites, _)| sites.as_slice());
    let scope = (|| Some(SiteScope {
        caller_package: report["caller_package"].as_str()?,
        body_hash: candidate["body_hash"].as_str()?,
        function_signature_hash: report["function_signature_hash"].as_str()?,
        provided_contract_hash: report["provided_contract_hash"].as_str()?,
        arch: &arch,
        os: &os,
        call_site: 0,
    }))();
    let mut checked = vec![None; sites.len()];
    let mut sites = sites.iter().enumerate();
    annotate_transfer(&mut transfer, &mut sites, &mut |reference, pin, canonical_site| {
        let projection = canonical_site.zip(scope).zip(comparison.as_ref())
            .map(|(((call_site, site), scope), (_, signature))| ProjectedSite {
                scope: SiteScope { call_site, ..scope }, site, signature,
            });
        let selected = selected_provider(server, caller, reference, pin, (&arch, &os), projection)?;
        if let Some((index, _)) = canonical_site {
            checked[index] = selected.evidence;
        }
        Ok(selected.report)
    });
    if let Some((scope, (_, signature))) = scope.zip(comparison.as_ref()) {
        let body = serde_json::from_value::<AstEnvelope>(candidate["ast"].clone());
        let rules = serde_json::from_value::<ForwardingRules>(report.clone());
        if let (Ok(body), Ok(rules)) = (body, rules) {
            if let Ok(Some(coverage)) = forwarding_coverage(&caller.manifest, scope, &body.body, signature, &checked, &rules) {
                report["conditional_coverage"] = coverage;
            }
        }
    }
    report["transfer"] = transfer;
    error
}

/// Re-decode the projected caller and check its reported typed occurrences.
pub(super) fn comparison_inputs(manifest: &Manifest, report: &Value) -> Result<(Vec<CallSite>, FunctionSignature)> {
    let candidate = &report["canonical_candidate"];
    let signature_hash = report["function_signature_hash"].as_str()
        .ok_or_else(|| validation("missing dependent caller prototype identity"))?;
    let signature_text = candidate["named"]["scalar_signature"].as_str()
        .ok_or_else(|| validation("missing canonical dependent caller prototype"))?;
    let signature = resolve_function_signature(manifest, signature_hash, signature_text).map_err(validation)?;
    let body: AstEnvelope = serde_json::from_value(candidate["ast"].clone())?;
    body.validate().map_err(validation)?;
    if candidate["body_hash"] != body.body.body_hash().map_err(validation)? {
        return Err(validation("dependent diagnostic body has a different identity"));
    }
    let prototype = dependent_call::prototype(&signature).map_err(validation)?
        .ok_or_else(|| validation("unsupported dependent caller prototype"))?;
    if body.body.parameters != prototype.parameters || body.body.result != BodyType::Scalar(prototype.result) {
        return Err(validation("dependent diagnostic body has a different prototype"));
    }
    let sites = dependent_call::call_sites_from_body(&body.body).map_err(validation)?;
    let reported: Vec<CallSite> = serde_json::from_value(candidate["call_sites"].clone())?;
    if sites != reported {
        return Err(validation("dependent diagnostic call sites differ from its canonical body"));
    }
    Ok((sites, signature))
}

/// Preserve branch placement and match each source leaf to its ordered
/// canonical site before using that site to substitute a provider premise.
fn annotate_transfer<'a>(
    transfer: &mut Value,
    sites: &mut impl Iterator<Item = (usize, &'a CallSite)>,
    select: &mut impl FnMut(&PackageCall, &str, Option<(usize, &CallSite)>) -> Result<Value>,
) {
    match transfer["kind"].as_str() {
        Some("if") => {
            annotate_transfer(&mut transfer["then_transfer"], sites, select);
            annotate_transfer(&mut transfer["else_transfer"], sites, select);
        }
        Some("call") => {
            let site = sites.next();
            let result = (|| {
                let reference: PackageCall = serde_json::from_value(transfer["requirement"].clone())?;
                let pin = transfer["pinned_version_hash"].as_str()
                    .ok_or_else(|| validation("missing dependent forwarding version pin"))?;
                let canonical_site = site.filter(|(_, site)| {
                    site.requirement == reference
                        && json!(site.path_conditions) == transfer["path_conditions"]
                        && json!(site.argument_parameters) == transfer["argument_parameters"]
                        && json!(site.extent_obligations) == transfer["extent_obligations"]
                });
                select(&reference, pin, canonical_site)
            })();
            transfer["provider_selection"] = match result {
                Ok(selection) => selection,
                Err(error) => json!({
                    "status": "UNRESOLVED", "code": error.code, "message": error.message,
                }),
            };
        }
        _ => (),
    }
}

/// One projected occurrence and the entry capabilities of its caller.
struct ProjectedSite<'a> {
    scope: SiteScope<'a>,
    site: &'a CallSite,
    signature: &'a FunctionSignature,
}

struct ProviderSelection {
    report: Value,
    evidence: Option<ResolvedTransferEvidence>,
}

/// Select the same published implementation used by the target build.
fn selected_provider(
    server: &Server,
    caller: &Program,
    reference: &PackageCall,
    pin: &str,
    target: super::native::Target<'_>,
    site: Option<ProjectedSite<'_>>,
) -> Result<ProviderSelection> {
    reference.validate().map_err(validation)?;
    let import = Import {
        library: reference.package_slot.clone(),
        kind: ImportType::NativePackage,
        version: Some(pin.to_owned()),
    };
    let mut pins = super::unified_resolution::RequiredPins::default();
    pins.path.push(caller.name.clone());
    let (_, provider) = pins.select(server, caller, &import)?
        .ok_or_else(|| pins.missing.expect("unresolved exact pin"))?;
    let selected = super::publication::select_package_binding(
        provider, reference, &reference.qualified_interface, target,
    )?;
    let provider_package = provider.package();
    let public = provider.tables["interfaces"][&selected.interface_hash]["public_contract_hash"]
        .as_str().ok_or_else(|| validation("missing selected public contract"))?;
    let provided = provider.tables["functions"][selected.implementation_hash]["provided_contract_hash"]
        .as_str().ok_or_else(|| validation("missing selected provided contract"))?;
    super::changes::check_exact_function_contract(&provider_package, public)?;
    if provided != public {
        super::changes::check_exact_function_contract(&provider_package, provided)?;
    }
    let exact_contract = selected.interface_hash == reference.required_interface_hash
        && public == reference.required_contract_hash && provided == public;
    let provider_inputs = provider.publication_inputs()?;
    let mut selection = json!({
        "status": "SELECTED",
        "version_hash": pin,
        "provider_imports": provider_inputs["imports"],
        "interface_hash": selected.interface_hash,
        "implementation_hash": selected.implementation_hash,
        "binding_arch": selected.binding_target.0,
        "binding_os": selected.binding_target.1,
        "provided_contract_hash": provided,
        "contract_match": {
            "status": if exact_contract { "EXACT" } else { "REFINEMENT_REQUIRED" },
            "required_contract_hash": reference.required_contract_hash,
            "public_contract_hash": public,
        },
    });
    let (premise, evidence) = if exact_contract {
        match super::syscall_contracts::selected_transfer_premise(
            server, provider, selected.implementation_hash, target,
        ).and_then(|premise| {
            let Some(premise) = premise.as_ref() else { return Ok(None) };
            let ProjectedSite { scope, site, signature } = site
                .filter(|projection| &projection.site.requirement == reference)
                .ok_or_else(|| validation("missing matching canonical dependent call site"))?;
            let conclusion = forward_premise(premise, &site.argument_parameters, &site.extent_obligations)?;
            let query = TransferQuery { scope, site, provider: &selection, premise };
            let call = ResolvedCall {
                callee_impl_hash: selected.implementation_hash.into(),
                required_contract_hash: reference.required_contract_hash.clone(),
                binding: Some(selected.resolved_dependent_binding(target, &provider_inputs)?),
            };
            let evidence = query.compose(&caller.manifest, &call, signature, &conclusion)?;
            let mut forwarded = serde_json::to_value(&conclusion)?;
            forwarded["canonical_site"] = json!({"body_hash": scope.body_hash, "call_site": scope.call_site});
            forwarded["substitution_query_hash"] = json!(query.identity(&conclusion)?);
            forwarded["resolved_candidate_evidence"] = serde_json::to_value(&evidence)?;
            Ok(Some((forwarded, evidence)))
        }) {
            Ok(Some((premise, evidence))) => (premise, Some(evidence)),
            Ok(None) => (json!({"status": "UNAVAILABLE"}), None),
            Err(error) => (json!({
                "status": "UNAVAILABLE", "code": error.code, "message": error.message,
            }), None),
        }
    } else {
        (json!({"status": "UNAVAILABLE", "message": "selected transfer requires caller contract refinement"}), None)
    };
    selection["transfer_premise"] = premise;
    Ok(ProviderSelection { report: selection, evidence })
}

/// Substitute the exact call operands in the registered transfer premise.
/// The caller must still prove extent, contract refinement and composition.
pub(super) fn forward_premise<'a>(
    premise: &'a ByteTransferPremise, slots: &[usize], loans: &[ExtentObligation],
) -> Result<ForwardedTransferPremise<'a>> {
    let mut matching = loans.iter().filter(|loan| loan.callee_parameter == premise.buffer_parameter);
    let (Some(loan), None) = (matching.next(), matching.next()) else {
        return Err(validation("registered transfer requires exactly one forwarded buffer loan"));
    };
    if loan.callee_extent_parameter != premise.count_parameter
        || slots.get(premise.buffer_parameter) != Some(&loan.buffer_parameter)
        || slots.get(premise.count_parameter) != Some(&loan.extent_parameter)
        || matches!(loan.requires, ExtentAccess::ExclusiveWritableRange) != premise.requires_writable_buffer
    {
        return Err(validation("registered transfer extent does not match the forwarded loan"));
    }
    Ok(ForwardedTransferPremise {
        status: "ASSUMED",
        provider_premise: premise,
        caller_buffer_parameter: loan.buffer_parameter,
        caller_count_parameter: loan.extent_parameter,
        caller_result: ForwardedByteCount { count_parameter: loan.extent_parameter, domain: premise.result },
        successful_read_frame: premise.successful_read_prefix.then_some(ForwardedFrame::PreserveReadSuffix {
            buffer_parameter: loan.buffer_parameter, count_parameter: loan.extent_parameter,
        }),
    })
}

/// Positive implication from a selected provider's byte-transfer premise
/// to the result and frame of one direct returning call.
#[derive(Clone, Copy)]
pub(super) struct TransferQuery<'a> {
    pub scope: SiteScope<'a>,
    pub site: &'a CallSite,
    pub provider: &'a Value,
    pub premise: &'a ByteTransferPremise,
}

impl TransferQuery<'_> {
    /// Commit to the exact caller, resolved provider and proposed conclusion.
    pub(super) fn identity(&self, conclusion: &ForwardedTransferPremise<'_>) -> Result<String> {
        self.scope.validate().map_err(validation)?;
        hash(&(
            "llmlang-dependent-transfer-substitution/v1",
            self.scope, self.site, self.provider, self.premise, conclusion,
        ))
    }

    /// Replay the substitution directly from the call operands. The
    /// provider's result and frame remain explicit assumptions.
    pub(super) fn check(&self, conclusion: &ForwardedTransferPremise<'_>, evidence: &str) -> Result<()> {
        if evidence != self.identity(conclusion)? {
            return Err(validation("dependent transfer evidence belongs to a different query"));
        }
        let premise = self.premise;
        let subject = &premise.subject;
        let requirement = &self.site.requirement;
        requirement.validate().map_err(validation)?;
        let interface = llmlang_spg::semantic_identity::interface_hash(
            &requirement.qualified_interface, &subject.provided_contract_hash, &subject.function_signature_hash,
        ).map_err(validation)?;
        if self.provider["implementation_hash"] != subject.implementation_hash
            || self.provider["interface_hash"] != interface
            || requirement.required_interface_hash != interface
            || self.provider["provided_contract_hash"] != subject.provided_contract_hash
            || requirement.required_contract_hash != subject.provided_contract_hash
            || requirement.function_signature_hash != subject.function_signature_hash
            || (self.scope.arch, self.scope.os) != (subject.arch.as_str(), subject.os.as_str())
        {
            return Err(validation("dependent transfer premise belongs to a different resolved wrapper"));
        }
        if self.provider["provider_imports"]["builtin:native_package"] != json!(premise.primitive_call.builtin_version_hash) {
            return Err(validation("dependent transfer premise belongs to a different builtin version"));
        }
        let operand = |slot| self.site.argument_parameters.get(slot).copied()
            .ok_or_else(|| validation("dependent transfer requires the selected provider operand"));
        let buffer = operand(premise.buffer_parameter)?;
        let count = operand(premise.count_parameter)?;
        let mut loans = self.site.extent_obligations.iter()
            .filter(|loan| loan.callee_parameter == premise.buffer_parameter);
        let (Some(loan), None) = (loans.next(), loans.next()) else {
            return Err(validation("checked transfer requires one corresponding loan"));
        };
        if loan.callee_extent_parameter != premise.count_parameter
            || (loan.buffer_parameter, loan.extent_parameter) != (buffer, count)
            || matches!(loan.requires, ExtentAccess::ExclusiveWritableRange) != premise.requires_writable_buffer
        {
            return Err(validation("checked transfer premise differs from the resolved loan"));
        }
        let frame = premise.successful_read_prefix.then_some(ForwardedFrame::PreserveReadSuffix {
            buffer_parameter: buffer,
            count_parameter: count,
        });
        if conclusion.status != "ASSUMED" || conclusion.provider_premise != premise
            || conclusion.caller_buffer_parameter != buffer || conclusion.caller_count_parameter != count
            || conclusion.caller_result.count_parameter != count || conclusion.caller_result.domain != premise.result
            || conclusion.successful_read_frame != frame
        {
            return Err(validation("dependent transfer conclusion differs from the selected provider premise"));
        }
        Ok(())
    }

    /// Check the selected edge before relating the conditional outcome to its obligation.
    fn check_edge(&self, edge: &ResolvedCall) -> Result<()> {
        let binding = edge.binding.as_ref().ok_or_else(|| validation("missing resolved transfer binding"))?;
        let requirement = &self.site.requirement;
        let target = (self.scope.arch, self.scope.os);
        let binding_target = (binding.binding_arch.as_str(), binding.binding_os.as_str());
        let inputs_hash = obligations::dependent_provider_inputs(&binding.interface.version_hash, &self.provider["provider_imports"])?;
        if edge.callee_impl_hash != self.provider["implementation_hash"]
            || edge.required_contract_hash != requirement.required_contract_hash
            || binding.interface.name != requirement.qualified_interface
            || binding.interface.interface_hash != requirement.required_interface_hash
            || binding.interface.required_contract_hash != requirement.required_contract_hash
            || binding.interface.version_hash != self.provider["version_hash"]
            || binding.provider_inputs_hash.as_deref() != Some(inputs_hash.as_str())
            || (binding.target_arch.as_str(), binding.target_os.as_str()) != target
            || binding.binding_arch != self.provider["binding_arch"]
            || binding.binding_os != self.provider["binding_os"]
            || !llmlang_spg::target_matches(binding_target, target)
        {
            return Err(validation("resolved transfer evidence has a different call binding"));
        }
        Ok(())
    }

    /// Replay the entry implication and bind it to the candidate call obligation.
    pub(super) fn compose(
        &self, manifest: &Manifest, edge: &ResolvedCall, signature: &FunctionSignature,
        outcome: &ForwardedTransferPremise<'_>,
    ) -> Result<ResolvedTransferEvidence> {
        self.check_edge(edge)?;
        self.check(outcome, &self.identity(outcome)?)?;
        let text = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
        let signature = resolve_function_signature(manifest, self.scope.function_signature_hash, &text)
            .map_err(validation)?;
        let loans = extent::entry_loans(&signature).map_err(validation)?;
        let entry = SiteEvidence::construct(self.scope, &loans, self.site).map_err(validation)?;
        entry.check(self.scope, &loans, self.site).map_err(validation)?;
        let caller = llmlang_spg::semantic_identity::implementation_hash(
            self.scope.function_signature_hash, self.scope.body_hash, self.scope.provided_contract_hash,
            self.scope.arch, self.scope.os,
        ).map_err(validation)?;
        let (obligation_hash, row) = obligations::compatibility_row(manifest, &caller,
            self.scope.provided_contract_hash, &self.premise.subject.provided_contract_hash, edge)?;
        let mut evidence = ResolvedTransferEvidence {
            entry,
            result_domain: outcome.caller_result.domain,
            successful_read_frame: outcome.successful_read_frame,
            caller_impl_hash: caller,
            obligation_hash,
            verification_context_hash: row["verification_context_hash"].as_str().expect("derived context hash").into(),
            query_hash: String::new(),
        };
        evidence.query_hash = self.resolved_identity(&evidence, outcome)?;
        Ok(evidence)
    }

    /// Bind the composition to the exact obligation, implication and entry evidence.
    fn resolved_identity(&self, evidence: &ResolvedTransferEvidence, outcome: &ForwardedTransferPremise<'_>) -> Result<String> {
        hash(&("llmlang-resolved-transfer/v1", &evidence.caller_impl_hash, self.identity(outcome)?,
            &evidence.obligation_hash, &evidence.verification_context_hash, &evidence.entry))
    }
}

/// Compare the call-entry and transfer implications as one checked claim
/// over an exact resolved SPG edge. ABI and caller capabilities remain premises.
#[cfg(test)]
pub(super) struct ResolvedTransferQuery<'a> {
    pub transfer: TransferQuery<'a>,
    pub package: &'a Package,
    pub caller: &'a str,
    pub edge: &'a super::obligations::ResolvedCall,
}

#[derive(Clone, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ResolvedTransferEvidence {
    pub entry: SiteEvidence,
    result_domain: ByteCountResult,
    successful_read_frame: Option<ForwardedFrame>,
    pub caller_impl_hash: String,
    pub obligation_hash: String,
    pub verification_context_hash: String,
    pub query_hash: String,
}

/// Bind individually replayed transfer queries to every reachable leaf of the exact forwarding body.
pub(super) fn forwarding_coverage(
    manifest: &Manifest, scope: SiteScope<'_>, body: &ScalarBody, signature: &FunctionSignature,
    checked: &[Option<ResolvedTransferEvidence>], rules: &ForwardingRules,
) -> Result<Option<Value>> {
    scope.validate().map_err(validation)?;
    if scope.call_site != 0 || body.body_hash().map_err(validation)? != scope.body_hash {
        return Err(validation("forwarding coverage has a different caller body"));
    }
    let text = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
    resolve_function_signature(manifest, scope.function_signature_hash, &text).map_err(validation)?;
    let prototype = dependent_call::prototype(signature).map_err(validation)?
        .ok_or_else(|| validation("missing forwarding coverage prototype"))?;
    if prototype.parameters != body.parameters || BodyType::Scalar(prototype.result) != body.result {
        return Err(validation("forwarding coverage has a different caller prototype"));
    }
    let sites = dependent_call::call_sites_from_body(body).map_err(validation)?;
    if sites.len() != checked.len() {
        return Err(validation("forwarding coverage requires one entry per decoded leaf"));
    }
    let loans = extent::entry_loans(signature).map_err(validation)?;
    let expected_frame = rules.read_prefix_rule.as_ref().and_then(|_| destination_frame(signature, &loans));
    let caller = llmlang_spg::semantic_identity::implementation_hash(
        scope.function_signature_hash, scope.body_hash, scope.provided_contract_hash, scope.arch, scope.os,
    ).map_err(validation)?;
    let mut leaves = Vec::new();
    let mut lower = i64::MAX;
    let mut upper = i64::MIN;
    let mut unsupported_frame_sites = Vec::new();
    for (call_site, (site, evidence)) in sites.iter().zip(checked).enumerate() {
        let scope = SiteScope { call_site, ..scope };
        let path = reachability::construct(scope, &site.path_conditions).map_err(validation)?;
        reachability::check(scope, &site.path_conditions, &path).map_err(validation)?;
        if !matches!(path.witness, reachability::Witness::SatisfyingAssignment { .. }) {
            leaves.push(json!({"call_site": call_site, "unreachable": path}));
            continue;
        }
        let Some(evidence) = evidence else { return Ok(None) };
        if evidence.caller_impl_hash != caller {
            return Err(validation("forwarding coverage has evidence for a different caller"));
        }
        evidence.entry.check(scope, &loans, site).map_err(validation)?;
        llmlang_spg::check_hash(&evidence.query_hash).map_err(validation)?;
        if rules.read_prefix_rule.is_some()
            && (expected_frame.is_none() || evidence.successful_read_frame != expected_frame)
        {
            unsupported_frame_sites.push(call_site);
        }
        for (min, max) in evidence.result_domain.ranges(None) {
            lower = lower.min(min);
            upper = upper.max(max);
        }
        leaves.push(json!({"call_site": call_site, "resolved_query_hash": evidence.query_hash}));
    }
    if lower > upper {
        return Err(validation("forwarding coverage has no reachable result domain"));
    }
    let coverage_hash = hash(&("llmlang-dependent-forwarding-coverage/v1", scope, &leaves))?;
    let mut checks = Vec::new();
    for rule in &rules.result_range_rules {
        llmlang_spg::check_hash(&rule.rule_hash).map_err(validation)?;
        let implied = rule.min <= lower && upper <= rule.max;
        checks.push(json!({
            "rule_hash": rule.rule_hash,
            "status": if implied { "CONDITIONAL" } else { "NOT_IMPLIED" },
            "requested": [rule.min, rule.max],
            "query_hash": hash(&("llmlang-dependent-forwarding-result-range/v1", &coverage_hash, rule, lower, upper))?,
        }));
    }
    let mut report = json!({
        "status": "CONDITIONAL",
        "coverage_hash": coverage_hash,
        "leaves": leaves,
        "result_range": [lower, upper],
        "result_range_checks": checks,
    });
    if let Some(rule_hash) = &rules.read_prefix_rule {
        llmlang_spg::check_hash(rule_hash).map_err(validation)?;
        report["read_prefix_check"] = json!({
            "rule_hash": rule_hash,
            "status": if unsupported_frame_sites.is_empty() { "CONDITIONAL" } else { "NOT_IMPLIED" },
            "destination": expected_frame,
            "unsupported_call_sites": unsupported_frame_sites,
            "query_hash": hash(&("llmlang-dependent-forwarding-read-prefix/v1", &coverage_hash, rule_hash, expected_frame))?,
        });
    }
    Ok(Some(report))
}

/// Find the exact writable entry range named by the established read-prefix predicate.
fn destination_frame(signature: &FunctionSignature, loans: &[extent::EntryLoan]) -> Option<ForwardedFrame> {
    let dst = signature.typed["parameters"].as_array()?.iter().position(|parameter| parameter["name"] == "dst")?;
    let loan = loans.iter().find(|loan| loan.buffer_parameter == dst && loan.requires == ExtentAccess::ExclusiveWritableRange)?;
    Some(ForwardedFrame::PreserveReadSuffix { buffer_parameter: dst, count_parameter: loan.extent_parameter })
}

#[cfg(test)]
impl ResolvedTransferQuery<'_> {
    /// Recover the entry loans and the exact obligation from resolved rows.
    fn inputs(&self) -> Result<(Vec<extent::EntryLoan>, Value)> {
        let row = self.package.tables["functions"].get(self.caller)
            .ok_or_else(|| validation("missing resolved dependent caller"))?;
        let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(self.caller, row).map_err(validation)?;
        let scope = self.transfer.scope;
        if scope.body_hash != function.body_hash
            || scope.function_signature_hash != function.function_signature_hash
            || scope.provided_contract_hash != function.provided_contract_hash
            || !llmlang_spg::target_matches((function.arch.as_str(), function.os.as_str()), (scope.arch, scope.os))
        {
            return Err(validation("resolved transfer evidence has the wrong caller scope"));
        }
        let signature = self.package.function_signature(row).map_err(validation)?;
        let envelope: AstEnvelope = serde_json::from_value(function.canonical_body)?;
        let sites = dependent_call::call_sites(&envelope.body, &signature, |reference| {
            retained_signature(self.package, reference)
        }).map_err(validation)?;
        if sites.get(scope.call_site) != Some(self.transfer.site) {
            return Err(validation("resolved transfer evidence has a different caller occurrence"));
        }
        self.transfer.check_edge(self.edge)?;
        let rows = super::obligations::rows(self.package, &std::collections::BTreeMap::from([
            (self.caller.into(), std::collections::BTreeSet::from([self.edge.clone()])),
        ]))?;
        let row = rows.into_values().next().expect("one resolved call");
        Ok((extent::entry_loans(&signature).map_err(validation)?, row))
    }

    /// Bind the composition to the exact obligation, implication and entry evidence.
    pub(super) fn identity(&self, evidence: &ResolvedTransferEvidence, outcome: &ForwardedTransferPremise<'_>) -> Result<String> {
        self.transfer.resolved_identity(evidence, outcome)
    }

    /// Construct the comparison evidence from the exact typed occurrence.
    pub(super) fn construct(&self, outcome: &ForwardedTransferPremise<'_>) -> Result<ResolvedTransferEvidence> {
        let (loans, row) = self.inputs()?;
        let mut evidence = ResolvedTransferEvidence {
            entry: SiteEvidence::construct(self.transfer.scope, &loans, self.transfer.site).map_err(validation)?,
            result_domain: outcome.caller_result.domain,
            successful_read_frame: outcome.successful_read_frame,
            caller_impl_hash: self.caller.into(),
            obligation_hash: row["obligation_hash"].as_str().expect("derived obligation hash").into(),
            verification_context_hash: row["verification_context_hash"].as_str().expect("derived context hash").into(),
            query_hash: String::new(),
        };
        evidence.query_hash = self.identity(&evidence, outcome)?;
        Ok(evidence)
    }

    /// Replay the composition without trusting the stored evidence digest.
    pub(super) fn check(&self, evidence: &ResolvedTransferEvidence, outcome: &ForwardedTransferPremise<'_>) -> Result<()> {
        let (loans, row) = self.inputs()?;
        if evidence.caller_impl_hash != self.caller
            || evidence.result_domain != outcome.caller_result.domain
            || evidence.successful_read_frame != outcome.successful_read_frame
            || row["obligation_hash"] != evidence.obligation_hash
            || row["verification_context_hash"] != evidence.verification_context_hash
            || evidence.query_hash != self.identity(evidence, outcome)?
        {
            return Err(validation("resolved transfer evidence differs from the derived obligation"));
        }
        evidence.entry.check(self.transfer.scope, &loans, self.transfer.site).map_err(validation)?;
        self.transfer.check(outcome, &self.transfer.identity(outcome)?)
    }
}

/// The selected provider's premise substituted into the caller's parameter
/// space. This projection carries an open assumption for each returning call.
#[derive(Serialize)]
pub(super) struct ForwardedTransferPremise<'a> {
    status: &'static str,
    provider_premise: &'a ByteTransferPremise,
    caller_buffer_parameter: usize,
    caller_count_parameter: usize,
    pub(super) caller_result: ForwardedByteCount,
    pub(super) successful_read_frame: Option<ForwardedFrame>,
}

#[derive(Serialize)]
pub(super) struct ForwardedByteCount {
    pub(super) count_parameter: usize,
    #[serde(flatten)]
    pub(super) domain: ByteCountResult,
}

/// The successful-read frame preserves in-bounds indices at or after the
/// returned byte count. The result domain must admit that count as success.
#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum ForwardedFrame {
    PreserveReadSuffix { buffer_parameter: usize, count_parameter: usize },
}

fn tail(block: &Block) -> Result<&Expr> {
    match block.stmts.as_slice() {
        [Stmt::Expr(expression, None)] => Ok(expression),
        _ => Err(validation("dependent forwarding requires one tail expression per block")),
    }
}

struct Forwarding<'a> {
    package: &'a Package,
    origin: &'a ForwardingOrigin<'a>,
    parameters: &'a [Value],
    result: &'a Value,
    caller: &'a [DependentByteBuffer],
}

impl Forwarding<'_> {
    fn parameter(&self, expression: &Expr) -> Option<usize> {
        let Expr::Path(path) = expression else { return None };
        if !path.attrs.is_empty() || path.qself.is_some() {
            return None;
        }
        let name = path.path.get_ident()?.to_string();
        self.parameters.iter().position(|parameter| parameter["name"].as_str() == Some(name.as_str()))
    }

    fn project_expression(
        &self, expression: &Expr, path: &mut Vec<BranchCondition>,
    ) -> Result<ReturningTransfer> {
        match expression {
            Expr::Call(call) if call.attrs.is_empty() => self.project_call(call, path),
            Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() =>
                self.project_expression(tail(&block.block)?, path),
            Expr::If(branch) if branch.attrs.is_empty() => {
                let condition = self.boolean_operand(&branch.cond)?;
                let Some((_, otherwise)) = &branch.else_branch else {
                    return Err(validation("dependent forwarding requires a returning else branch"));
                };
                path.push(BranchCondition { condition, expected: true });
                let then_transfer = Box::new(self.project_expression(tail(&branch.then_branch)?, path)?);
                path.pop();
                path.push(BranchCondition { condition, expected: false });
                let else_transfer = Box::new(self.project_expression(otherwise, path)?);
                path.pop();
                Ok(ReturningTransfer::If { condition, then_transfer, else_transfer })
            }
            _ => Err(validation("unsupported dependent byte-buffer forwarding expression")),
        }
    }

    fn boolean_operand(&self, expression: &Expr) -> Result<BooleanOperand> {
        if let Expr::Lit(syn::ExprLit { attrs, lit: syn::Lit::Bool(literal) }) = expression {
            if attrs.is_empty() {
                return Ok(BooleanOperand::Literal(literal.value));
            }
        }
        self.parameter(expression)
            .filter(|&slot| self.parameters[slot]["type"] == "Bool")
            .map(BooleanOperand::Parameter)
            .ok_or_else(|| validation("dependent forwarding requires a Boolean literal or parameter condition"))
    }

    fn project_call(&self, call: &syn::ExprCall, path: &[BranchCondition]) -> Result<ReturningTransfer> {
        let Expr::Path(function) = call.func.as_ref() else {
            return Err(validation("dependent forwarding requires a qualified package call"));
        };
        if !function.attrs.is_empty() || function.qself.is_some() || function.path.leading_colon.is_some()
            || function.path.segments.len() < 2
            || function.path.segments.iter().any(|segment| !segment.arguments.is_empty())
        {
            return Err(validation("dependent forwarding requires a qualified package call"));
        }
        let name = function.path.segments.iter().map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>().join("::");
        let (reference, version, callee) = self.resolve(&name)?;
        let loans = callee.dependent_byte_buffers().map_err(validation)?;
        let parameters = callee.typed["parameters"].as_array()
            .ok_or_else(|| validation("missing callee parameter list"))?;
        if loans.is_empty() || &callee.typed["result"] != self.result
            || callee.typed.get("safety").is_some()
            || callee.typed.get("callable_kind").is_some()
            || callee.typed.get("type_parameters").is_some()
            || call.args.len() != parameters.len()
        {
            return Err(validation("incompatible dependent byte-buffer call prototype"));
        }
        let slots: Vec<_> = call.args.iter().map(|argument| self.parameter(argument)).collect();
        check_forwarded_byte_buffers(self.caller, &loans, &slots).map_err(validation)?;
        let argument_parameters = slots.into_iter().collect::<Option<Vec<_>>>()
            .ok_or_else(|| validation("dependent forwarding requires matching direct argument types"))?;
        for (slot, (parameter, &actual)) in parameters.iter().zip(&argument_parameters).enumerate() {
            if loans.iter().any(|loan| loan.parameter == slot) {
                continue;
            }
            if self.parameters[actual]["type"] != parameter["type"] {
                return Err(validation("dependent forwarding requires matching direct argument types"));
            }
        }
        let extent_obligations = loans.into_iter()
            .map(|loan| dependent_call::extent_obligation(loan, &argument_parameters))
            .collect::<llmlang_spg::Result<Vec<_>>>().map_err(validation)?;
        let call_site_hash = hash(&(
            "llmlang-dependent-forwarding-site/v1", self.origin, path, &reference, &version,
            &argument_parameters, &extent_obligations,
        ))?;
        let comparison_signature = dependent_call::prototype(&callee).map_err(validation)?
            .map(|prototype| PackageCallSignature::Dependent {
                dependent_parameters: prototype.parameters, result: prototype.result,
            });
        Ok(ReturningTransfer::Call {
            call_site_hash,
            path_conditions: path.to_vec(),
            requirement: reference,
            pinned_version_hash: version,
            argument_parameters,
            extent_obligations,
            comparison_signature,
        })
    }

    fn resolve(&self, authored: &str) -> Result<(PackageCall, String, FunctionSignature)> {
        let imports = from_rows(&self.package.tables["imports"], false).map_err(validation)?;
        let mut candidates = Vec::new();
        for import in imports.iter().filter(|import| import.kind == ImportType::NativePackage) {
            for interface in self.package.tables["interfaces"].values() {
                let name = interface["name"].as_str().ok_or_else(|| validation("missing interface name"))?;
                if slot_prefixes_interface(&import.library, name).map_err(validation)? {
                    candidates.push((import.library.clone(), name.into()));
                }
            }
        }
        let (slot, name) = resolve_qualified_interface(authored, &imports, &candidates).map_err(validation)?;
        let reference = pinned_package_requirement(self.package, slot, name)?;
        let version = imports.iter().find(|import| import.library == slot && import.kind == ImportType::NativePackage)
            .and_then(|import| import.version.clone())
            .ok_or_else(|| validation(format!("operation requires an exact {slot} version pin")))?;
        let signature = retained_signature(self.package, &reference).map_err(validation)?;
        Ok((reference, version, signature))
    }
}

/// Read the exact signature retained by a package requirement.
fn retained_signature(package: &Package, reference: &PackageCall) -> llmlang_spg::Result<FunctionSignature> {
    let text = package.tables["function_signatures"].get(&reference.function_signature_hash)
        .and_then(|row| row["function_signature_content"].as_str())
        .ok_or_else(|| llmlang_spg::Error::Invalid("missing signature content".into()))?;
    resolve_function_signature(&package.manifest, &reference.function_signature_hash, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Identical operands in distinct arms must keep their canonical ordinal.
    #[test]
    fn provider_annotation_requires_the_matching_canonical_arm() {
        let reference = PackageCall {
            package_slot: "provider".into(),
            qualified_interface: "provider.read".into(),
            required_interface_hash: "aa".repeat(32),
            required_contract_hash: "bb".repeat(32),
            function_signature_hash: "cc".repeat(32),
        };
        let sites = [true, false].map(|expected| CallSite {
            path_conditions: vec![BranchCondition { condition: BooleanOperand::Parameter(2), expected }],
            requirement: reference.clone(),
            argument_parameters: vec![0, 1],
            extent_obligations: vec![ExtentObligation {
                callee_parameter: 0, callee_extent_parameter: 1,
                buffer_parameter: 0, extent_parameter: 1,
                requires: ExtentAccess::ExclusiveWritableRange,
            }],
        });
        let leaf = |site: &CallSite| {
            let mut value = json!(site);
            value["kind"] = json!("call");
            value["pinned_version_hash"] = json!("dd".repeat(32));
            value
        };
        let tree = json!({
            "kind": "if", "then_transfer": leaf(&sites[0]), "else_transfer": leaf(&sites[1]),
        });
        let mut select = |_: &PackageCall, _: &str, site: Option<(usize, &CallSite)>| {
            Ok(json!(site.map(|(index, _)| index)))
        };
        let mut matched = tree.clone();
        annotate_transfer(&mut matched, &mut sites.iter().enumerate(), &mut select);
        assert_eq!(matched["then_transfer"]["provider_selection"], 0);
        assert_eq!(matched["else_transfer"]["provider_selection"], 1);

        let mut swapped = tree.clone();
        annotate_transfer(&mut swapped, &mut sites.iter().rev().enumerate(), &mut select);
        assert!(swapped["then_transfer"]["provider_selection"].is_null());
        assert!(swapped["else_transfer"]["provider_selection"].is_null());

        let mut altered = tree;
        altered["then_transfer"]["argument_parameters"] = json!([1, 0]);
        annotate_transfer(&mut altered, &mut sites.iter().enumerate(), &mut select);
        assert!(altered["then_transfer"]["provider_selection"].is_null());
        assert_eq!(altered["else_transfer"]["provider_selection"], 1);
    }

    /// The live authoring path distinguishes stale pins and incompatible
    /// prototypes on separate arms, while leaving the candidate atomic.
    #[test]
    fn forwarding_reports_exact_provider_selection_without_admission() {
        use super::super::tests::{private_state_directory, publish_unified_provider};

        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (provider_id, pin) = publish_unified_provider(&mut server, "forward_provider", "1", 7);
        let (_, other_pin) = publish_unified_provider(&mut server, "other_provider", "1", 11);
        assert_ne!(pin, other_pin);
        let workspace = server.call("create_package", json!({
            "name": "forward_consumer", "unified": true,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let workspace_id = workspace["workspace_id"].as_str().unwrap();
        let caller = &server.state.workspaces[workspace_id].program;
        let provider = &server.state.snapshots[&provider_id];
        let (interface_hash, interface) = provider.tables["interfaces"].iter().next().unwrap();
        let implementation = provider.tables["functions"].keys().next().unwrap();
        let reference = PackageCall {
            package_slot: provider.name.clone(),
            qualified_interface: "forward_provider.value".into(),
            required_interface_hash: interface_hash.clone(),
            required_contract_hash: interface["public_contract_hash"].as_str().unwrap().into(),
            function_signature_hash: interface["function_signature_hash"].as_str().unwrap().into(),
        };
        assert_eq!(selected_provider(&server, caller, &reference, &pin, ("x86_64", "linux"), None).unwrap().report, json!({
            "status": "SELECTED", "version_hash": pin, "provider_imports": {}, "interface_hash": interface_hash,
            "implementation_hash": implementation,
            "binding_arch": "", "binding_os": "",
            "provided_contract_hash": provider.tables["functions"][implementation]["provided_contract_hash"],
            "contract_match": {
                "status": "EXACT",
                "required_contract_hash": reference.required_contract_hash,
                "public_contract_hash": reference.required_contract_hash,
            },
            "transfer_premise": {"status": "UNAVAILABLE"},
        }));
        let required_contract_hash = "ab".repeat(32);
        let required_interface_hash = llmlang_spg::semantic_identity::interface_hash(
            &reference.qualified_interface, &required_contract_hash, &reference.function_signature_hash,
        ).unwrap();
        let changed_requirement = PackageCall { required_contract_hash, required_interface_hash, ..reference.clone() };
        let selected = selected_provider(&server, caller, &changed_requirement, &pin,
            ("x86_64", "linux"), None).unwrap().report;
        assert_eq!(selected["implementation_hash"], implementation.as_str());
        assert_eq!(selected["contract_match"], json!({
            "status": "REFINEMENT_REQUIRED",
            "required_contract_hash": changed_requirement.required_contract_hash,
            "public_contract_hash": reference.required_contract_hash,
        }));
        assert_eq!(selected["transfer_premise"], json!({
            "status": "UNAVAILABLE", "message": "selected transfer requires caller contract refinement",
        }));

        let error = server.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": 0, "idempotency_key": "forward-dependent",
            "operations": [
                {"op":"put_import","library":"forward_provider","type":"native_package","version":pin},
                {"op":"put_import","library":"other_provider","type":"native_package","version":pin},
                {"op":"put_contract","id":"plain","rules":[]},
                {"op":"put_interface","id":"bad","name":"forward_provider.value",
                 "signature":"(dst: WriteBuffer<n>, n: USize) -> I64","public_contract":{"local":"plain"}},
                {"op":"put_interface","id":"stale","name":"other_provider.value",
                 "signature":"(n: USize, dst: WriteBuffer<n>) -> I64","public_contract":{"local":"plain"}},
                {"op":"put_function","id":"zz_forward","arch":"x86_64","os":"linux",
                 "signature":"(dst: WriteBuffer<n>, n: USize, choose: Bool) -> I64",
                 "canonical_body":"{ if choose { forward_provider::value(dst, n) } else { other_provider::value(n, dst) } }",
                 "provided_contract":{"local":"plain"}},
            ],
        })).unwrap_err();
        let verification = error.verification.as_ref().unwrap_or_else(|| panic!("{error}"));
        let report = &verification["dependent_buffer_forwarding"];
        assert_eq!(report["status"], "UNPROVED");
        let left = &report["transfer"]["then_transfer"]["provider_selection"];
        assert_eq!(left["status"], "UNRESOLVED");
        assert_eq!(left["message"], "selected prototype differs for forward_provider.value");
        let right = &report["transfer"]["else_transfer"]["provider_selection"];
        assert_eq!(right["status"], "UNRESOLVED");
        assert_eq!(right["code"], "MissingDependency");
        assert!(right["message"].as_str().unwrap().contains(&format!("active version {other_pin}")));
        let workspace = &server.state.workspaces[workspace_id];
        assert_eq!(workspace.revision, 0);
        assert!(workspace.program.tables["functions"].is_empty());
    }

    /// A same-version provider repin changes the exact publication inputs
    /// in the diagnostic while keeping the selected implementation.
    #[test]
    fn forwarding_reports_provider_pins_at_the_same_version() {
        use super::super::tests::{
            private_state_directory, publish_unified_provider, replace_unified_provider, republish_with_changed_pin,
        };

        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let (_, initial_leaf) = publish_unified_provider(&mut server, "forward_leaf", "1", 7);
        let (slot, _) = publish_unified_provider(&mut server, "forward_middle", "1", 1);
        let initial = republish_with_changed_pin(&mut server, &slot, "forward_leaf", &initial_leaf, "initial-pin");
        let version = initial["version_hash"].as_str().unwrap();
        let workspace = server.call("create_package", json!({
            "name": "forward_root", "unified": true,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let workspace_id = workspace["workspace_id"].as_str().unwrap();
        let provider = &server.state.snapshots[&slot];
        let (interface_hash, interface) = provider.tables["interfaces"].iter().next().unwrap();
        let reference = PackageCall {
            package_slot: "forward_middle".into(),
            qualified_interface: "forward_middle.value".into(),
            required_interface_hash: interface_hash.clone(),
            required_contract_hash: interface["public_contract_hash"].as_str().unwrap().into(),
            function_signature_hash: interface["function_signature_hash"].as_str().unwrap().into(),
        };
        let select = |server: &Server| {
            let caller = &server.state.workspaces[workspace_id].program;
            let target = super::super::native::LINUX_X86_64;
            let diagnostic = selected_provider(server, caller, &reference, version, target, None).unwrap().report;
            let provider = &server.state.snapshots[&slot];
            let selected = super::super::publication::select_package_binding(
                provider, &reference, &reference.qualified_interface, target,
            ).unwrap();
            let binding = selected.resolved_dependent_binding(target, &provider.publication_inputs().unwrap()).unwrap();
            let edge = ResolvedCall {
                callee_impl_hash: selected.implementation_hash.into(),
                required_contract_hash: reference.required_contract_hash.clone(),
                binding: Some(binding),
            };
            (diagnostic, edge)
        };
        let (first, first_edge) = select(&server);
        let (_, next_leaf) = replace_unified_provider(&mut server, "forward_leaf", "2", 8);
        let next = republish_with_changed_pin(&mut server, &slot, "forward_leaf", &next_leaf, "replacement-pin");
        let (second, second_edge) = select(&server);

        assert_eq!(next["version_hash"], version);
        assert_eq!(first["version_hash"], second["version_hash"]);
        assert_eq!(first["implementation_hash"], second["implementation_hash"]);
        assert_eq!(first["provider_imports"]["forward_leaf:native_package"], initial_leaf);
        assert_eq!(second["provider_imports"]["forward_leaf:native_package"], next_leaf);
        assert_eq!(second["contract_match"]["status"], "EXACT");
        let mut former = first_edge.binding.clone().unwrap();
        let current = second_edge.binding.clone().unwrap();
        assert_ne!(former.provider_inputs_hash, current.provider_inputs_hash);
        former.provider_inputs_hash.clone_from(&current.provider_inputs_hash);
        assert_eq!(former, current);
        let caller = &server.state.workspaces[workspace_id].program;
        let obligation = |edge| {
            let contract = &reference.required_contract_hash;
            obligations::compatibility_row(&caller.manifest, &"a0".repeat(32), contract, contract, edge).unwrap().1
        };
        let first = obligation(&first_edge);
        let second = obligation(&second_edge);
        assert_eq!(first["callee_impl_hash"], second["callee_impl_hash"]);
        assert_ne!(first["verification_context_hash"], second["verification_context_hash"]);
        assert_ne!(first["obligation_hash"], second["obligation_hash"]);
    }
}
